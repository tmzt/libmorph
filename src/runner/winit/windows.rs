//! Several desktop windows for one app (plan 20261206_01, decision 4).
//!
//! The app has one context. The window whose state is in it (its surface,
//! size and scale, its pointer and its mouse) is the *active* one; every
//! other open window keeps that state in an [`Other`]. Before an event or a
//! frame of another window, [`Handler::activate`] swaps its state in, so
//! the rest of the runner, and the app, work with one window at a time.
//! Between events the focused window is made active again
//! ([`Handler::go_home`]), so calls for the app as a whole see it.

use std::sync::Arc;

use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId as WinitId};

use super::{Handler, TITLE_BAR, app_name, place, visible_area};
use crate::context::Target;
use crate::input::MouseTouch;
use crate::window::{SavedFrame, WindowRequest};
use crate::{DesktopWindow, MorphApp, WindowId};

/// How far a new window is placed down and right of the focused one, in
/// points.
const CASCADE: f64 = 24.0;

/// A window that is open but not active: its state, kept until it is.
pub(super) struct Other {
    pub(super) id: WindowId,
    pub(super) window: Option<Arc<Window>>,
    pub(super) target: Option<Target>,
    pub(super) surface_size: (u32, u32),
    /// The pointer shape the app asked for over it, and the one shown.
    pub(super) cursor: crate::Cursor,
    pub(super) shown: crate::Cursor,
    pub(super) mouse: MouseTouch,
}

impl<A: MorphApp> Handler<A> {
    /// Make the window winit names active. `false` for a window that is no
    /// longer the app's (an event that arrived after it closed).
    pub(super) fn activate_winit(&mut self, id: WinitId) -> bool {
        match &self.window {
            None => return true,
            Some(window) if window.id() == id => return true,
            Some(_) => {}
        }
        let found = self
            .others
            .iter()
            .find(|other| other.window.as_ref().is_some_and(|w| w.id() == id))
            .map(|other| other.id);
        match found {
            Some(window) => {
                self.activate(window);
                true
            }
            None => false,
        }
    }

    /// Swap `id`'s state into the context, and the active window's out.
    pub(super) fn activate(&mut self, id: WindowId) {
        if id == self.active {
            return;
        }
        let Some(index) = self.others.iter().position(|other| other.id == id) else {
            return;
        };
        let Some(shell) = &mut self.shell else {
            return;
        };
        let other = &mut self.others[index];
        std::mem::swap(&mut self.window, &mut other.window);
        std::mem::swap(&mut shell.ctx.target, &mut other.target);
        std::mem::swap(&mut shell.ctx.surface_size, &mut other.surface_size);
        std::mem::swap(&mut shell.ctx.cursor, &mut other.cursor);
        std::mem::swap(&mut self.cursor, &mut other.shown);
        std::mem::swap(&mut self.mouse, &mut other.mouse);
        other.id = self.active;
        self.active = id;
        shell.ctx.windows.current = id;
        let size = shell.ctx.surface_size;
        if let Some(window) = &self.window {
            place(&mut shell.ctx, window, size, self.mode);
        }
    }

    /// The window calls for the app as a whole see: the focused one, else
    /// the main window, else the first open.
    pub(super) fn home(&self) -> WindowId {
        let Some(shell) = &self.shell else {
            return self.active;
        };
        let windows = &shell.ctx.windows;
        windows
            .focused
            .filter(|focused| windows.open.contains(focused))
            .or_else(|| {
                windows
                    .open
                    .contains(&WindowId::MAIN)
                    .then_some(WindowId::MAIN)
            })
            .or_else(|| windows.open.first().copied())
            .unwrap_or(self.active)
    }

    pub(super) fn go_home(&mut self) {
        let home = self.home();
        self.activate(home);
    }

    /// The window `id`, active or not.
    pub(super) fn window_of(&self, id: WindowId) -> Option<&Arc<Window>> {
        if id == self.active {
            return self.window.as_ref();
        }
        self.others
            .iter()
            .find(|other| other.id == id)
            .and_then(|other| other.window.as_ref())
    }

    /// The active window's frame, for `ctx.window_frame`.
    pub(super) fn record_frame(&mut self) {
        let (Some(shell), Some(window)) = (&mut self.shell, &self.window) else {
            return;
        };
        let scale = window.scale_factor();
        let Ok(position) = window.inner_position() else {
            return;
        };
        let position = position.to_logical::<f64>(scale);
        let size = window.inner_size().to_logical::<f64>(scale);
        shell.ctx.windows.set_frame(
            self.active,
            SavedFrame::new(position.x, position.y, size.width, size.height),
        );
    }

    /// The active window closes: by its user (`tell_app`, which calls
    /// `on_window_closed`) or by `ctx.close_window`. The last window's
    /// closing quits; otherwise another window becomes active.
    pub(super) fn close_active(&mut self, event_loop: &ActiveEventLoop, tell_app: bool) {
        let last = self
            .shell
            .as_ref()
            .is_none_or(|shell| shell.ctx.windows.open.len() <= 1);
        if last || self.others.is_empty() {
            return self.shutdown(event_loop);
        }
        let id = self.active;
        if id == WindowId::MAIN {
            self.save_frame();
        }
        let Some(shell) = &mut self.shell else {
            return;
        };
        if tell_app {
            shell.window_closed(id);
        }
        shell.ctx.windows.closed(id);
        log::info!("libmorph: window {} closed", id.0);
        let next = self.others.remove(0);
        // The closing window's surface goes before its window.
        shell.ctx.target = next.target;
        self.window = next.window;
        shell.ctx.surface_size = next.surface_size;
        shell.ctx.cursor = next.cursor;
        self.cursor = next.shown;
        self.mouse = next.mouse;
        self.active = next.id;
        shell.ctx.windows.current = next.id;
        let size = shell.ctx.surface_size;
        if let Some(window) = &self.window {
            place(&mut shell.ctx, window, size, self.mode);
            shell.ctx.frames.request(crate::frames::FrameReason::Shown);
            window.request_redraw();
        }
    }

    /// Carry out what the app asked of its windows since the last event.
    pub(super) fn apply_windows(&mut self, event_loop: &ActiveEventLoop) {
        let Some(shell) = &mut self.shell else {
            return;
        };
        let requests = std::mem::take(&mut shell.ctx.windows.requests);
        for request in requests {
            match request {
                WindowRequest::Open(id, desktop) => self.open(event_loop, id, desktop),
                WindowRequest::Close(id) => {
                    self.activate(id);
                    if self.active == id {
                        self.close_active(event_loop, false);
                    }
                    if self.shell.is_none() {
                        return;
                    }
                }
                WindowRequest::Title(id, title) => {
                    if let Some(window) = self.window_of(id) {
                        window.set_title(&title);
                    }
                }
            }
        }
    }

    /// Open window `id`: at its kept frame if that still fits a display,
    /// else at its size, down and right of the focused window.
    fn open(&mut self, event_loop: &ActiveEventLoop, id: WindowId, desktop: DesktopWindow) {
        use winit::dpi::{LogicalPosition, LogicalSize};
        let (width, height) = desktop.size.logical(visible_area());
        let attributes = Window::default_attributes()
            .with_title(app_name())
            .with_inner_size(LogicalSize::new(width, height))
            .with_min_inner_size(LogicalSize::new(desktop.min.0, desktop.min.1))
            .with_resizable(desktop.resizable);
        let at = desktop
            .at
            .filter(|frame| frame_fits(event_loop, *frame, desktop.min));
        let attributes = match at {
            Some(frame) => attributes
                .with_inner_size(LogicalSize::new(frame.width, frame.height))
                .with_position(LogicalPosition::new(frame.x, frame.y)),
            None => match self.window_of(self.home()).and_then(|window| {
                let scale = window.scale_factor();
                window
                    .inner_position()
                    .ok()
                    .map(|position| position.to_logical::<f64>(scale))
            }) {
                Some(position) => attributes.with_position(LogicalPosition::new(
                    position.x + CASCADE,
                    position.y + CASCADE,
                )),
                None => attributes,
            },
        };
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                log::error!("libmorph: window {} did not open: {error}", id.0);
                if let Some(shell) = &mut self.shell {
                    shell.ctx.windows.closed(id);
                }
                return;
            }
        };
        let Some(shell) = &mut self.shell else {
            return;
        };
        let size = window.inner_size();
        let size = (size.width, size.height);
        let target = match shell.instance().create_surface(window.clone()) {
            Ok(surface) => shell.configure_window(surface, size),
            Err(error) => {
                log::error!("libmorph: window {}: {error}", id.0);
                None
            }
        };
        let Some(target) = target else {
            log::error!("libmorph: window {} has no surface: not opened", id.0);
            shell.ctx.windows.closed(id);
            return;
        };
        log::info!("libmorph: window {} opened", id.0);
        self.others.push(Other {
            id,
            window: Some(window.clone()),
            target: Some(target),
            surface_size: size,
            cursor: crate::Cursor::Arrow,
            shown: crate::Cursor::Arrow,
            mouse: MouseTouch::default(),
        });
        self.activate(id);
        self.record_frame();
        if let Some(shell) = &mut self.shell {
            shell.ctx.frames.request(crate::frames::FrameReason::Shown);
        }
        window.request_redraw();
    }
}

/// Whether `frame` (a window's content, in points) lies wholly on a
/// display with its title bar, and is at least `min`.
pub(super) fn frame_fits(event_loop: &ActiveEventLoop, frame: SavedFrame, min: (u32, u32)) -> bool {
    let displays: Vec<_> = event_loop
        .available_monitors()
        .map(|monitor| {
            let scale = monitor.scale_factor();
            let position = monitor.position().to_logical::<f64>(scale);
            let size = monitor.size().to_logical::<f64>(scale);
            (position.x, position.y, size.width, size.height)
        })
        .collect();
    SavedFrame::new(
        frame.x,
        frame.y - TITLE_BAR,
        frame.width,
        frame.height + TITLE_BAR,
    )
    .fits(&displays, min)
}
