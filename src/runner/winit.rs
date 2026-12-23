//! Desktop and web: `winit` owns the loop.
//!
//! Desktop sizes the window to the emulated device and brings the GPU up
//! synchronously. The web injects a full-screen canvas and brings the GPU up
//! in a `spawn_local` task that reports back through an [`EventLoopProxy`].

use std::sync::Arc;

use libdevice::{DeviceSpec, InsetType};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy, OwnedDisplayHandle};
use winit::window::{Window, WindowId};

use super::shell::{FrameStatus, Shell};
use crate::config::Startup;
use crate::frames::FrameReason;
use crate::gpu::{self, BringUp, DeviceRequest};
use crate::input::{MouseOutput, MouseTouch, key_from_winit};
#[cfg(target_os = "macos")]
use crate::input::{PadMapping, PadTouch};
use crate::{GpuError, MorphApp, MorphContext, MorphError, SafeArea, Touch, TouchPhase};

#[cfg(all(feature = "desktop", target_os = "macos"))]
mod windows;

/// The GPU, and the surface it was chosen for, once bring-up finishes.
type Boot = Result<(BringUp, wgpu::Surface<'static>), GpuError>;

struct Ready(Boot);

/// What the loop's proxy carries: the web's GPU bring-up, and a wake from
/// another thread (a `FrameRequester`, a cpal error callback) so a waiting
/// loop runs an iteration.
enum UserEvent {
    /// Only the web brings the GPU up asynchronously.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    Ready(Box<Ready>),
    Wake,
}

/// Run `A` until its window closes.
///
/// On desktop this parses the command line first (see [`crate::MORPH_ARGS_HELP`];
/// `--morph-help` prints it and returns). On the web it returns at once and
/// the app keeps running in the browser's event loop.
///
/// # Errors
///
/// Bad options, a failed GPU bring-up or a failed window or event loop.
pub fn run<A: MorphApp>() -> Result<(), MorphError> {
    run_with::<A>(crate::Launch::default())
}

/// Run `A` until its window closes, started as `launch` says: its
/// [`FramePacing`](crate::FramePacing) and, with feature `desktop`, its
/// window. [`run`] is this with [`Launch::default`](crate::Launch).
/// `--morph-window` overrides the window for one run.
///
/// # Errors
///
/// As [`run`].
pub fn run_with<A: MorphApp>(launch: crate::Launch) -> Result<(), MorphError> {
    #[cfg(feature = "desktop")]
    let window = Some(launch.window);
    #[cfg(not(feature = "desktop"))]
    let window = None;
    start::<A>(window, launch.frame_pacing)
}

/// The window the runner makes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    /// The emulated device.
    Emulated,
    /// A desktop window (feature `desktop`, macOS).
    #[cfg(all(feature = "desktop", target_os = "macos"))]
    Desktop(crate::DesktopWindow),
}

impl Mode {
    fn desktop(self) -> bool {
        self != Self::Emulated
    }
}

/// The app's choice, overridden by `--morph-window`, as this host can make it.
#[cfg_attr(not(feature = "desktop"), allow(clippy::needless_pass_by_value))]
fn mode(app: Option<WindowChoice>, startup: &Startup) -> Mode {
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    {
        let window = crate::window::overridden(
            app.unwrap_or(crate::Window::Emulated),
            startup.options.window,
        );
        match window {
            crate::Window::Emulated => Mode::Emulated,
            #[cfg(target_os = "macos")]
            crate::Window::Desktop(window) => Mode::Desktop(window),
            #[cfg(not(target_os = "macos"))]
            crate::Window::Desktop(_) => {
                log::warn!(
                    "libmorph: desktop windows are macOS only for now: running in the emulated device"
                );
                Mode::Emulated
            }
        }
    }
    #[cfg(not(all(feature = "desktop", not(target_arch = "wasm32"))))]
    {
        let _ = (app, startup);
        Mode::Emulated
    }
}

#[cfg(feature = "desktop")]
type WindowChoice = crate::Window;
#[cfg(not(feature = "desktop"))]
type WindowChoice = std::convert::Infallible;

fn start<A: MorphApp>(
    app_window: Option<WindowChoice>,
    frame_pacing: crate::FramePacing,
) -> Result<(), MorphError> {
    #[cfg(not(target_arch = "wasm32"))]
    let launch = Startup::from_args(std::env::args())?;
    #[cfg(target_arch = "wasm32")]
    let launch = Startup::without_args();

    #[cfg(not(target_arch = "wasm32"))]
    if launch.options.help {
        println!("{}", Startup::help());
        return Ok(());
    }

    #[cfg(not(target_arch = "wasm32"))]
    if let Some(path) = launch.script.clone() {
        return run_script::<A>(launch, &path, app_window);
    }

    let mode = mode(app_window, &launch);
    #[cfg(target_os = "macos")]
    let pad = Pad::new(launch.options.trackpad, &launch.spec, mode.desktop());
    let mut builder = EventLoop::<UserEvent>::with_user_event();
    // A desktop window installs the standard menus itself.
    #[cfg(all(feature = "desktop", target_os = "macos"))]
    if mode.desktop() {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        builder.with_default_menu(false);
    }
    let event_loop = builder.build()?;
    let proxy = event_loop.create_proxy();
    let waker = proxy.clone();
    crate::frames::set_waker(Some(Box::new(move || {
        let _ = waker.send_event(UserEvent::Wake);
    })));
    #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
    let mut handler = Handler::<A> {
        launch: Some(launch),
        mode,
        frame_pacing,
        #[cfg(all(feature = "desktop", target_os = "macos"))]
        frame_file: frame_file::<A>(mode),
        proxy,
        display: event_loop.owned_display_handle(),
        window: None,
        shell: None,
        mouse: MouseTouch::default(),
        #[cfg(target_os = "macos")]
        pad,
        error: None,
        hidden: false,
        cursor: crate::Cursor::Arrow,
        #[cfg(all(feature = "desktop", target_os = "macos"))]
        menus: None,
        #[cfg(all(feature = "desktop", target_os = "macos"))]
        others: Vec::new(),
        #[cfg(all(feature = "desktop", target_os = "macos"))]
        active: crate::WindowId::MAIN,
    };

    #[cfg(not(target_arch = "wasm32"))]
    {
        event_loop.run_app(&mut handler)?;
        handler.error.map_or(Ok(()), Err)
    }
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn_app(handler);
        Ok(())
    }
}

/// `--morph-script`: run the script headless instead of opening a window.
/// The script is loaded and checked before any GPU work.
#[cfg(not(target_arch = "wasm32"))]
#[cfg_attr(not(script_runner), allow(clippy::extra_unused_type_parameters))]
fn run_script<A: MorphApp>(
    launch: Startup,
    path: &std::path::Path,
    app_window: Option<WindowChoice>,
) -> Result<(), MorphError> {
    #[cfg(all(script_runner, feature = "desktop"))]
    let desktop = crate::script::desktop_size(crate::window::overridden(
        app_window.unwrap_or(crate::Window::Emulated),
        launch.options.window,
    ));
    #[cfg(not(all(script_runner, feature = "desktop")))]
    let desktop: Option<(u32, u32)> = {
        let _ = app_window;
        None
    };
    #[cfg(script_runner)]
    {
        use crate::script::{OutDir, Script, ScriptRun};
        let script = Script::load(path)?;
        let out = launch
            .out
            .map_or_else(|| OutDir::for_script(path), OutDir::Exact);
        crate::runner::run_script::<A>(
            &script,
            ScriptRun {
                spec: launch.spec,
                out,
                overlay: launch.options.overlay,
                fallback_adapter: launch.options.fallback_adapter,
                args: launch.args,
            },
            desktop,
        )?;
        Ok(())
    }
    #[cfg(not(script_runner))]
    {
        let _ = (launch.out, path, desktop);
        Err(crate::script::ScriptError::Disabled.into())
    }
}

struct Handler<A> {
    /// Taken when the GPU comes up.
    launch: Option<Startup>,
    mode: Mode,
    /// How frames are paced, from the app's `Launch`.
    frame_pacing: crate::FramePacing,
    /// Where a desktop window's frame is kept, when the app asked.
    #[cfg(all(feature = "desktop", target_os = "macos"))]
    frame_file: Option<std::path::PathBuf>,
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    proxy: EventLoopProxy<UserEvent>,
    display: OwnedDisplayHandle,
    window: Option<Arc<Window>>,
    shell: Option<Shell<A>>,
    mouse: MouseTouch,
    #[cfg(target_os = "macos")]
    pad: Pad,
    error: Option<MorphError>,
    /// The window is minimised or covered: the disk timer does not run.
    hidden: bool,
    /// The pointer's shape last shown.
    cursor: crate::Cursor,
    /// The menus last installed in a desktop window.
    #[cfg(all(feature = "desktop", target_os = "macos"))]
    menus: Option<crate::Menus>,
    /// The app's other desktop windows, while not active (`windows.rs`).
    #[cfg(all(feature = "desktop", target_os = "macos"))]
    others: Vec<windows::Other>,
    /// The window whose state is in the context and `window`.
    #[cfg(all(feature = "desktop", target_os = "macos"))]
    active: crate::WindowId,
}

/// Trackpad fingers as touches (macOS).
#[cfg(target_os = "macos")]
struct Pad {
    /// Off with `--morph-trackpad off`; installed with the window.
    enabled: bool,
    reader: Option<super::trackpad::Trackpad>,
    touch: PadTouch,
    /// The cursor, while it is over the surface.
    cursor: Option<(f32, f32)>,
}

#[cfg(target_os = "macos")]
impl Pad {
    /// No trackpad touches in a desktop window.
    fn new(option: crate::config::TrackpadOption, spec: &DeviceSpec, desktop: bool) -> Self {
        use crate::config::TrackpadOption;
        let mapping = match option {
            TrackpadOption::Fit | TrackpadOption::Off => PadMapping::Fit,
            TrackpadOption::Physical => PadMapping::Physical {
                px_per_mm: spec.px_per_mm(),
            },
        };
        Self {
            enabled: option != TrackpadOption::Off && !desktop,
            reader: None,
            touch: PadTouch::new(mapping),
            cursor: None,
        }
    }
}

impl<A: MorphApp> Handler<A> {
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: MorphError) {
        log::error!("libmorph: {error}");
        self.error = Some(error);
        self.shutdown(event_loop);
    }

    /// Every way out ends here: one `on_suspend` (see `Shell::shutdown`),
    /// then the surface, the app and the window are dropped.
    fn shutdown(&mut self, event_loop: &ActiveEventLoop) {
        self.save_frame();
        if let Some(shell) = self.shell.take() {
            shell.shutdown();
        }
        #[cfg(all(feature = "desktop", target_os = "macos"))]
        self.others.clear();
        #[cfg(target_os = "macos")]
        {
            self.pad.reader = None;
        }
        self.window = None;
        event_loop.exit();
    }

    /// Deliver the menu items chosen since the last event, and install the
    /// menus again when the app changed them (a desktop window only).
    #[cfg(all(feature = "desktop", target_os = "macos"))]
    fn apply_menus(&mut self) {
        if !self.mode.desktop() {
            return;
        }
        let Some(shell) = &mut self.shell else {
            return;
        };
        for action in super::menu_macos::take_actions() {
            match action {
                super::menu_macos::MenuAction::Settings => {
                    shell.menu(crate::StandardItem::Settings);
                }
                super::menu_macos::MenuAction::Edit { key, shift } => shell.edit_key(key, shift),
            }
        }
        if self.menus != Some(shell.ctx.menus) {
            self.menus = Some(shell.ctx.menus);
            super::menu_macos::install(shell.ctx.menus);
        }
    }

    /// Show the pointer's shape the app last asked for, when it changed.
    fn apply_cursor(&mut self) {
        let (Some(shell), Some(window)) = (&self.shell, &self.window) else {
            return;
        };
        if self.cursor != shell.ctx.cursor {
            self.cursor = shell.ctx.cursor;
            window.set_cursor(self.cursor.icon());
        }
    }

    /// Keep a desktop window's frame for the next run, if the app asked.
    fn save_frame(&self) {
        #[cfg(all(feature = "desktop", target_os = "macos"))]
        if let (Some(path), Some(window)) =
            (&self.frame_file, self.window_of(crate::WindowId::MAIN))
        {
            let scale = window.scale_factor();
            let Ok(position) = window.inner_position() else {
                return;
            };
            let position = position.to_logical::<f64>(scale);
            let size = window.inner_size().to_logical::<f64>(scale);
            let frame = crate::window::SavedFrame {
                x: position.x,
                y: position.y,
                width: size.width,
                height: size.height,
            };
            if let Err(error) = std::fs::write(path, frame.to_line()) {
                log::warn!("libmorph: the window's frame was not kept: {error}");
            }
        }
    }

    /// Called after every event that reaches the app.
    fn check_exit(&mut self, event_loop: &ActiveEventLoop) {
        self.apply_cursor();
        #[cfg(all(feature = "desktop", target_os = "macos"))]
        {
            self.apply_windows(event_loop);
            self.go_home();
            self.apply_menus();
        }
        if self.shell.as_ref().is_some_and(Shell::exit_requested) {
            self.shutdown(event_loop);
        }
    }

    fn create_window(&self, event_loop: &ActiveEventLoop) -> Result<Arc<Window>, MorphError> {
        let launch = self
            .launch
            .as_ref()
            .expect("launch is taken after the window");
        let spec = &launch.spec;
        #[cfg(all(feature = "desktop", target_os = "macos"))]
        if let Mode::Desktop(desktop) = self.mode {
            // An app's own tabs are the only tabs: macOS adds none.
            use winit::platform::macos::ActiveEventLoopExtMacOS;
            event_loop.set_allows_automatic_window_tabbing(false);
            return desktop_window(event_loop, &desktop, self.frame_file.as_deref());
        }
        let attributes =
            Window::default_attributes().with_title(format!("{} (libmorph)", spec.name));

        #[cfg(not(target_arch = "wasm32"))]
        let attributes = {
            let monitor = event_loop.primary_monitor().map(|monitor| {
                let size = monitor.size();
                (size.width, size.height)
            });
            let (width, height) = window_size(
                (spec.geometry.width, spec.geometry.height),
                monitor,
                launch.options.window_scale,
            );
            attributes
                .with_inner_size(winit::dpi::PhysicalSize::new(width, height))
                .with_resizable(false)
        };

        #[cfg(target_arch = "wasm32")]
        let attributes = {
            use winit::platform::web::WindowAttributesExtWebSys;
            attributes.with_append(true)
        };

        let window = event_loop
            .create_window(attributes)
            .map_err(MorphError::Window)?;
        #[cfg(target_arch = "wasm32")]
        fill_page(&window);
        Ok(Arc::new(window))
    }

    /// Start GPU bring-up for `window`; [`Self::ready`] finishes it.
    fn boot(&mut self, event_loop: &ActiveEventLoop, window: Arc<Window>) {
        let fallback = self
            .launch
            .as_ref()
            .is_some_and(|l| l.options.fallback_adapter);
        let display: Box<dyn wgpu::wgt::WgpuHasDisplayHandle> = Box::new(self.display.clone());
        let boot = async move {
            let instance = gpu::instance(Some(display)).await;
            let surface = instance
                .create_surface(window)
                .map_err(GpuError::CreateSurface)?;
            let request = DeviceRequest {
                force_fallback_adapter: fallback,
                pipeline_cache: false,
            };
            let gpu = gpu::bring_up(
                instance,
                Some(&surface),
                request,
                A::limits,
                A::features,
                A::MEMORY_HINTS,
            )
            .await?;
            Ok((gpu, surface))
        };

        #[cfg(not(target_arch = "wasm32"))]
        self.ready(event_loop, pollster::block_on(boot));

        #[cfg(target_arch = "wasm32")]
        {
            let _ = event_loop;
            let proxy = self.proxy.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let _ = proxy.send_event(UserEvent::Ready(Box::new(Ready(boot.await))));
            });
        }
    }

    fn ready(&mut self, event_loop: &ActiveEventLoop, boot: Boot) {
        let (gpu, surface) = match boot {
            Ok(boot) => boot,
            Err(error) => return self.fail(event_loop, error.into()),
        };
        let (Some(window), Some(launch)) = (self.window.clone(), self.launch.take()) else {
            return;
        };
        let size = window.inner_size();
        let size = (size.width, size.height);
        let mut ctx = MorphContext::new(
            gpu,
            launch.spec,
            launch.args,
            crate::Audio::open(super::audio_setup::<A>()),
        );
        ctx.frames.set_pacing(self.frame_pacing);
        ctx.frames.set_period(refresh_period(&window));
        place(&mut ctx, &window, size, self.mode);
        #[cfg(all(feature = "desktop", target_os = "macos"))]
        {
            ctx.windows.enabled = self.mode.desktop();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            (ctx.data_dir, ctx.cache_dir) = crate::storage::desktop(A::APP_ID);
        }
        #[cfg(all(target_os = "macos", feature = "secure-store"))]
        {
            let namespace =
                crate::secure_store::app_namespace(A::KEY_NAMESPACE, A::SECURE_STORE_ID);
            ctx.secure_store = Some(crate::SecureStore::keychain(&namespace));
            ctx.key_store = crate::Vault::named(&namespace).ok();
        }

        match Shell::<A>::start(ctx, surface, size) {
            Ok(shell) => {
                #[cfg(not(target_arch = "wasm32"))]
                let shell = {
                    let mut shell = shell;
                    if launch.options.overlay && !self.mode.desktop() {
                        shell.enable_overlay();
                    }
                    shell
                };
                self.shell = Some(shell);
                #[cfg(all(feature = "desktop", target_os = "macos"))]
                self.record_frame();
                // The first frame was requested by the start (`Surface`).
                self.schedule_frames();
            }
            Err(error) => self.fail(event_loop, error),
        }
    }

    fn touch(&mut self, touch: Touch) {
        if let Some(shell) = &mut self.shell {
            shell.touch(touch);
        }
    }

    fn mouse(&mut self, output: Option<MouseOutput>) {
        let (Some(shell), Some(output)) = (&mut self.shell, output) else {
            return;
        };
        match output {
            MouseOutput::Touch(touch) => shell.touch(touch),
            MouseOutput::Hover(x, y) => shell.hover(x, y),
        }
    }

    /// Deliver the trackpad frames read since the last call.
    #[cfg(target_os = "macos")]
    fn drain_pad(&mut self) {
        let Some(reader) = &self.pad.reader else {
            return;
        };
        let frames = reader.drain();
        let surface = self.surface_size();
        let scale = self.shell.as_ref().map_or((1.0, 1.0), |shell| {
            let device = shell.ctx.device_spec().geometry;
            (
                surface.0 as f32 / device.width as f32,
                surface.1 as f32 / device.height as f32,
            )
        });
        for frame in frames {
            log::debug!("trackpad: {frame:?}");
            let was_active = self.pad.touch.active();
            let touches = self
                .pad
                .touch
                .frame(&frame, self.pad.cursor, surface, scale);
            if !was_active && self.pad.touch.active() {
                let output = self.mouse.interrupt();
                self.mouse(output);
            }
            for touch in touches {
                self.touch(touch);
            }
        }
    }

    /// Cancel every trackpad finger still down.
    #[cfg(target_os = "macos")]
    fn cancel_pad(&mut self) {
        for touch in self.pad.touch.cancel() {
            self.touch(touch);
        }
    }

    /// The surface size the mouse is tested against.
    fn surface_size(&self) -> (u32, u32) {
        self.window.as_ref().map_or((0, 0), |window| {
            let size = window.inner_size();
            (size.width, size.height)
        })
    }
}

/// The refresh period of the window's display, where winit reports its
/// rate.
fn refresh_period(window: &Window) -> Option<std::time::Duration> {
    // winit's web monitors cannot be read.
    if cfg!(target_arch = "wasm32") {
        return None;
    }
    let millihertz = window.current_monitor()?.refresh_rate_millihertz()?;
    (millihertz > 0).then(|| std::time::Duration::from_secs_f64(1000.0 / f64::from(millihertz)))
}

/// Bring the context's size-dependent values in line with the window.
fn place(ctx: &mut MorphContext, window: &Window, (width, height): (u32, u32), mode: Mode) {
    if mode.desktop() {
        // The host itself: no emulated device, insets or cutouts.
        let scale = window.scale_factor() as f32;
        ctx.spec.id = "desktop";
        ctx.spec.name = "Desktop";
        ctx.spec.geometry.width = width;
        ctx.spec.geometry.height = height;
        ctx.spec.pixel_ratio = scale;
        ctx.spec.insets = libdevice::SystemInsets::default();
        ctx.spec.cutouts = &[];
        ctx.spec.corners = libdevice::Corners::default();
        ctx.safe_area = SafeArea::NONE;
        ctx.scale_factor = scale;
    } else if cfg!(target_arch = "wasm32") {
        // The real page: no emulated insets, the browser's own scale.
        ctx.spec.geometry.width = width;
        ctx.spec.geometry.height = height;
        ctx.safe_area = SafeArea::NONE;
        ctx.scale_factor = window.scale_factor() as f32;
    } else {
        ctx.safe_area = emulated_safe_area(&ctx.spec, (width, height));
        // A window smaller than the device shows the same dp layout.
        ctx.scale_factor = ctx.spec.pixel_ratio * width as f32 / ctx.spec.geometry.width as f32;
    }
}

/// A desktop window (plan 20261205_01, decisions 1 to 3): the app's name as
/// its title, its size in logical points clamped to the display's visible
/// area, resizable unless the app said not.
#[cfg(all(feature = "desktop", target_os = "macos"))]
fn desktop_window(
    event_loop: &ActiveEventLoop,
    desktop: &crate::DesktopWindow,
    frame_file: Option<&std::path::Path>,
) -> Result<Arc<Window>, MorphError> {
    use winit::dpi::{LogicalPosition, LogicalSize};
    let (width, height) = desktop.size.logical(visible_area());
    let attributes = Window::default_attributes()
        .with_title(app_name())
        .with_inner_size(LogicalSize::new(width, height))
        .with_min_inner_size(LogicalSize::new(desktop.min.0, desktop.min.1))
        .with_resizable(desktop.resizable);
    let attributes = match saved_frame(event_loop, desktop, frame_file) {
        Some(frame) => attributes
            .with_inner_size(LogicalSize::new(frame.width, frame.height))
            .with_position(LogicalPosition::new(frame.x, frame.y)),
        None => attributes,
    };
    let window = event_loop
        .create_window(attributes)
        .map_err(MorphError::Window)?;
    Ok(Arc::new(window))
}

/// Where the app's desktop window keeps its frame: its data directory, when
/// it chose a desktop window that remembers one.
#[cfg(all(feature = "desktop", target_os = "macos"))]
fn frame_file<A: MorphApp>(mode: Mode) -> Option<std::path::PathBuf> {
    let Mode::Desktop(desktop) = mode else {
        return None;
    };
    if !desktop.remember_frame {
        return None;
    }
    let (data, _) = crate::storage::desktop(A::APP_ID);
    Some(data?.join(crate::window::FRAME_FILE))
}

/// The frame kept at the last run, if it is still wholly on a display (with
/// its title bar) and at least the window's minimum size.
#[cfg(all(feature = "desktop", target_os = "macos"))]
fn saved_frame(
    event_loop: &ActiveEventLoop,
    desktop: &crate::DesktopWindow,
    frame_file: Option<&std::path::Path>,
) -> Option<crate::window::SavedFrame> {
    let text = std::fs::read_to_string(frame_file?).ok()?;
    let frame = crate::window::SavedFrame::parse(&text)?;
    let displays: Vec<_> = event_loop
        .available_monitors()
        .map(|monitor| {
            let scale = monitor.scale_factor();
            let position = monitor.position().to_logical::<f64>(scale);
            let size = monitor.size().to_logical::<f64>(scale);
            (position.x, position.y, size.width, size.height)
        })
        .collect();
    let outer = crate::window::SavedFrame {
        y: frame.y - TITLE_BAR,
        height: frame.height + TITLE_BAR,
        ..frame
    };
    if outer.fits(&displays, (desktop.min.0, desktop.min.1)) {
        Some(frame)
    } else {
        log::info!("libmorph: the kept window frame no longer fits a display: not used");
        None
    }
}

/// A wheel's line, in points, for wheels that report lines.
#[cfg(all(feature = "desktop", target_os = "macos"))]
const LINE: f64 = 40.0;

/// The height of a standard title bar, in points, which the window's
/// content leaves room for.
#[cfg(all(feature = "desktop", target_os = "macos"))]
const TITLE_BAR: f64 = 28.0;

/// The main display's area without the menu bar, the Dock and a title bar,
/// in logical points.
#[cfg(all(feature = "desktop", target_os = "macos"))]
fn visible_area() -> Option<(f64, f64)> {
    let mtm = objc2_foundation::MainThreadMarker::new()?;
    let screen = objc2_app_kit::NSScreen::mainScreen(mtm)?;
    let frame = screen.visibleFrame();
    Some((frame.size.width, (frame.size.height - TITLE_BAR).max(1.0)))
}

/// The bundle's name when the app runs from an .app, else the binary's.
#[cfg(all(feature = "desktop", target_os = "macos"))]
fn app_name() -> String {
    super::menu_macos::app_name()
}

/// The window size, in host physical pixels, for a device of `device`
/// pixels on a display of `monitor` pixels. `Fit` leaves room for the menu
/// bar, Dock and title bar, and never enlarges the device.
#[cfg(not(target_arch = "wasm32"))]
fn window_size(
    (width, height): (u32, u32),
    monitor: Option<(u32, u32)>,
    scale: crate::config::WindowScale,
) -> (u32, u32) {
    let factor = match (scale, monitor) {
        (crate::config::WindowScale::Factor(factor), _) => factor,
        (crate::config::WindowScale::Fit, None) => 1.0,
        (crate::config::WindowScale::Fit, Some((monitor_width, monitor_height))) => 1f32
            .min(0.9 * monitor_width as f32 / width as f32)
            .min(0.85 * monitor_height as f32 / height as f32),
    };
    let scaled = |length: u32| ((length as f32 * factor).round() as u32).max(1);
    (scaled(width), scaled(height))
}

/// The spec's safe area, scaled if the window manager did not grant the
/// device's exact size.
fn emulated_safe_area(spec: &DeviceSpec, (width, height): (u32, u32)) -> SafeArea {
    SafeArea::from(spec.insets(InsetType::SafeDrawing)).scaled(
        width as f32 / spec.geometry.width as f32,
        height as f32 / spec.geometry.height as f32,
    )
}

impl<A: MorphApp> ApplicationHandler<UserEvent> for Handler<A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        crate::system_events::publish(crate::system_events::SystemEvent::Visible(true));
        // Before the first resume there is no shell yet, and the stream is
        // already playing.
        if let Some(shell) = &self.shell {
            shell.ctx.audio.resume();
        }
        self.resume(event_loop);
        self.check_exit(event_loop);
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        crate::system_events::publish(crate::system_events::SystemEvent::Visible(false));
        #[cfg(target_os = "macos")]
        self.cancel_pad();
        if let Some(shell) = &mut self.shell {
            // Voices and sources pause with the app.
            shell.ctx.audio.pause();
            shell.detach();
        }
        self.check_exit(event_loop);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(target_os = "macos")]
        self.drain_pad();
        if let Some(shell) = &mut self.shell {
            #[cfg(not(target_arch = "wasm32"))]
            shell.poll_disk(self.hidden);
            shell.pump();
        }
        self.poll_gpu();
        self.schedule_frames();
        self.set_control_flow(event_loop);
        self.check_exit(event_loop);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Ready(ready) => self.ready(event_loop, ready.0),
            // `about_to_wait` follows: the pumps and the schedule run there.
            UserEvent::Wake => {}
        }
        self.check_exit(event_loop);
    }

    /// The loop is ending for a reason of its own (e.g. Cmd-Q on macOS).
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.save_frame();
        if let Some(shell) = self.shell.take() {
            shell.shutdown();
        }
        #[cfg(all(feature = "desktop", target_os = "macos"))]
        self.others.clear();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        #[cfg(all(feature = "desktop", target_os = "macos"))]
        {
            if !self.activate_winit(id) {
                return;
            }
            if let (WindowEvent::Focused(focused), Some(shell)) = (&event, &mut self.shell) {
                let windows = &mut shell.ctx.windows;
                if *focused {
                    windows.focused = Some(self.active);
                } else if windows.focused == Some(self.active) {
                    windows.focused = None;
                }
            }
        }
        #[cfg(not(all(feature = "desktop", target_os = "macos")))]
        let _ = id;
        self.handle_window_event(event_loop, event);
        self.check_exit(event_loop);
    }
}

impl<A: MorphApp> Handler<A> {
    /// The release clock and the restore retry (plan 20261111_03, decisions
    /// 8 and 10). A retried restore that succeeds attaches its surface,
    /// which requests a frame.
    fn poll_gpu(&mut self) {
        if let Some(shell) = &mut self.shell {
            shell.poll_gpu();
        }
    }

    /// Turn pending frame requests into a redraw of the active window
    /// (plan 20261213_01, step 3): only with a surface and a device, so a
    /// suspended app, or a releasing app's hidden window, waits rather
    /// than spins. What stays pending is asked for when a surface comes.
    fn schedule_frames(&mut self) {
        let (Some(shell), Some(window)) = (&mut self.shell, &self.window) else {
            return;
        };
        if shell.has_surface()
            && shell.has_device()
            && shell.ctx.frames.poll(web_time::Instant::now())
        {
            window.request_redraw();
        }
    }

    /// Wait for the next event, or no later than the earliest deadline:
    /// the GPU release clock and restore retry, the disk timer, audio
    /// recovery, memory samples and the next requested frame time (one
    /// refresh period early). A requested redraw wakes the loop by itself.
    fn set_control_flow(&self, event_loop: &ActiveEventLoop) {
        let deadline = self
            .shell
            .as_ref()
            .and_then(|shell| shell.next_deadline(self.hidden));
        event_loop.set_control_flow(match deadline {
            Some(at) => winit::event_loop::ControlFlow::WaitUntil(at),
            None => winit::event_loop::ControlFlow::Wait,
        });
    }

    /// The window was covered or minimised (`true`), or shown again
    /// (decision 11). Only for an app that releases its device: it is then
    /// a suspension, so frames stop and the release clock starts; showing
    /// the window attaches a new surface, restoring first if released. A
    /// `Keep` app's loop is unchanged.
    fn occluded(&mut self, event_loop: &ActiveEventLoop, occluded: bool) {
        // The disk timer stops while the window is hidden, for every app,
        // and reads once when it is shown again.
        #[cfg(not(target_arch = "wasm32"))]
        if std::mem::replace(&mut self.hidden, occluded)
            && !occluded
            && let Some(shell) = &mut self.shell
        {
            shell.disk_resume();
        }
        if !Shell::<A>::releases() {
            // A `Keep` app keeps its surface: shown again, it draws again.
            if !occluded && let Some(shell) = &mut self.shell {
                shell.ctx.frames.request(FrameReason::Shown);
            }
            return;
        }
        let Some(shell) = &mut self.shell else {
            return;
        };
        if occluded {
            if shell.has_surface() {
                log::info!("libmorph: the window is hidden: suspended");
                #[cfg(target_os = "macos")]
                self.cancel_pad();
                if let Some(shell) = &mut self.shell {
                    shell.detach();
                }
            }
        } else if !shell.has_surface() {
            log::info!("libmorph: the window is shown again: resumed");
            self.resume(event_loop);
        }
    }

    fn resume(&mut self, event_loop: &ActiveEventLoop) {
        let window = match self.window.clone() {
            Some(window) => window,
            None => match self.create_window(event_loop) {
                Ok(window) => {
                    #[cfg(target_os = "macos")]
                    if self.pad.enabled {
                        self.pad.reader = super::trackpad::Trackpad::new(&window);
                        if self.pad.reader.is_none() {
                            log::warn!("libmorph: trackpad touches are unavailable");
                        }
                    }
                    self.window = Some(window.clone());
                    window
                }
                Err(error) => return self.fail(event_loop, error),
            },
        };
        let Some(shell) = &mut self.shell else {
            if self.launch.is_some() {
                self.boot(event_loop, window);
            }
            return;
        };
        if shell.has_surface() {
            return;
        }
        match shell.instance().create_surface(window.clone()) {
            // Attaching requests the frame (`Surface`).
            Ok(surface) => {
                let size = window.inner_size();
                shell.attach(surface, (size.width, size.height));
            }
            Err(error) => self.fail(event_loop, GpuError::CreateSurface(error).into()),
        }
    }

    /// The surface and the context follow the window, and the app hears
    /// the new size; a minimised window's zero size is not passed on.
    fn resized(&mut self, size: (u32, u32)) {
        let (Some(shell), Some(window)) = (&mut self.shell, &self.window) else {
            return;
        };
        shell.resize(size);
        place(&mut shell.ctx, window, size, self.mode);
        if size.0 > 0 && size.1 > 0 {
            shell.resized(crate::Resize::from_physical(
                size,
                window.scale_factor() as f32,
            ));
        }
    }

    /// The active window is the one the app started with, or the app has
    /// only one: its hiding suspends the app. Another window's does not.
    fn primary(&self) -> bool {
        #[cfg(all(feature = "desktop", target_os = "macos"))]
        return self.active == crate::WindowId::MAIN;
        #[cfg(not(all(feature = "desktop", target_os = "macos")))]
        true
    }

    fn handle_window_event(&mut self, event_loop: &ActiveEventLoop, event: WindowEvent) {
        match event {
            #[cfg(all(feature = "desktop", target_os = "macos"))]
            WindowEvent::CloseRequested if self.mode.desktop() => {
                self.close_active(event_loop, true);
            }
            WindowEvent::CloseRequested => self.shutdown(event_loop),
            #[cfg(all(feature = "desktop", target_os = "macos"))]
            WindowEvent::Moved(_) => self.record_frame(),
            WindowEvent::Resized(size) => {
                self.resized((size.width, size.height));
                #[cfg(all(feature = "desktop", target_os = "macos"))]
                self.record_frame();
                // Minimising is reported as a resize on some desktops.
                if self.primary()
                    && let Some(minimized) = self.window.as_ref().and_then(|w| w.is_minimized())
                {
                    self.occluded(event_loop, minimized);
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(shell) = &mut self.shell {
                    shell.ctx.frames.request(FrameReason::Scale);
                }
                if let Some(size) = self.window.as_ref().map(|window| window.inner_size()) {
                    self.resized((size.width, size.height));
                }
            }
            // The system's light or dark appearance.
            WindowEvent::ThemeChanged(_) => {
                if let Some(shell) = &mut self.shell {
                    shell.ctx.frames.request(FrameReason::Appearance);
                }
            }
            WindowEvent::Occluded(occluded) if self.primary() => {
                self.occluded(event_loop, occluded);
            }
            WindowEvent::Occluded(_) => {}
            WindowEvent::RedrawRequested => {
                #[cfg(target_os = "macos")]
                self.drain_pad();
                // `update` runs once a frame: in the frames of the window
                // calls for the app see (plan 20261206_01, decision 4).
                #[cfg(all(feature = "desktop", target_os = "macos"))]
                let held = self.active != self.home();
                let (Some(shell), Some(window)) = (&mut self.shell, &self.window) else {
                    return;
                };
                #[cfg(all(feature = "desktop", target_os = "macos"))]
                {
                    shell.update_held = held;
                }
                // When the frame is expected on screen: one refresh period
                // from now, where winit gives the display's rate.
                let now = web_time::Instant::now();
                let target = shell.ctx.frames.period().map_or(now, |period| now + period);
                if shell.frame(target) == FrameStatus::Lost {
                    match shell.instance().create_surface(window.clone()) {
                        Ok(surface) => {
                            let size = window.inner_size();
                            shell.attach(surface, (size.width, size.height));
                            shell.ctx.frames.request(FrameReason::Rebuilt);
                        }
                        Err(error) => {
                            return self.fail(event_loop, GpuError::CreateSurface(error).into());
                        }
                    }
                }
                // The next frame of this window, if this one asked for it
                // (under `Continuous`, always). Without a surface the loop
                // waits rather than spins; attaching one asks again.
                self.schedule_frames();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let size = self.surface_size();
                let (x, y) = (position.x as f32, position.y as f32);
                let output = self.mouse.moved(x, y, size);
                #[cfg(target_os = "macos")]
                let output = {
                    let inside =
                        (0.0..size.0 as f32).contains(&x) && (0.0..size.1 as f32).contains(&y);
                    self.pad.cursor = inside.then_some((x, y));
                    // No hover while trackpad fingers are touches.
                    output.filter(|output| {
                        !(self.pad.touch.active() && matches!(output, MouseOutput::Hover(..)))
                    })
                };
                self.mouse(output);
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                let pressed = state == ElementState::Pressed;
                // Presses during a trackpad session (three-finger drag) are
                // not a second source of touches.
                #[cfg(target_os = "macos")]
                if pressed && self.pad.touch.active() {
                    return;
                }
                let output = self.mouse.button(pressed);
                self.mouse(output);
            }
            #[cfg(all(feature = "desktop", target_os = "macos"))]
            WindowEvent::MouseWheel { delta, phase, .. } if self.mode.desktop() => {
                let scale = self.window.as_ref().map_or(1.0, |w| w.scale_factor());
                let (dx, dy) = match delta {
                    winit::event::MouseScrollDelta::LineDelta(x, y) => {
                        (f64::from(x) * LINE * scale, f64::from(y) * LINE * scale)
                    }
                    winit::event::MouseScrollDelta::PixelDelta(position) => {
                        (position.x, position.y)
                    }
                };
                let phase = match phase {
                    winit::event::TouchPhase::Started => TouchPhase::Started,
                    winit::event::TouchPhase::Moved => TouchPhase::Moved,
                    winit::event::TouchPhase::Ended => TouchPhase::Ended,
                    winit::event::TouchPhase::Cancelled => TouchPhase::Cancelled,
                };
                if let Some(shell) = &mut self.shell {
                    shell.scroll(dx as f32, dy as f32, phase);
                }
            }
            #[cfg(all(feature = "desktop", target_os = "macos"))]
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } if self.mode.desktop() => {
                if let Some(shell) = &mut self.shell {
                    let (x, y) = self.mouse.position();
                    shell.secondary_click(x, y);
                }
            }
            WindowEvent::CursorLeft { .. } => {
                #[cfg(target_os = "macos")]
                {
                    self.pad.cursor = None;
                }
                let output = self.mouse.left();
                self.mouse(output);
            }
            #[cfg(target_os = "macos")]
            WindowEvent::Focused(false) => self.cancel_pad(),
            // Presses only: no releases, no auto-repeat, and no synthetic
            // presses for keys already held when the window gains focus.
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed && !event.repeat => {
                if let Some(shell) = &mut self.shell {
                    if shell.ctx.text_input_active {
                        use winit::keyboard::{Key as WinitKey, NamedKey};
                        match &event.logical_key {
                            WinitKey::Named(NamedKey::Escape) => {
                                shell.ctx.stop_text_input();
                                shell.text_input(crate::TextInputEvent::Dismissed);
                            }
                            WinitKey::Named(NamedKey::Backspace) => {
                                shell.ctx.text_input_value.pop();
                                let text = shell.ctx.text_input_value.clone();
                                shell.text_input(crate::TextInputEvent::Changed(text));
                            }
                            WinitKey::Named(NamedKey::Enter) => {
                                let action = shell.ctx.text_input_options.action;
                                shell.text_input(crate::TextInputEvent::Action(action));
                            }
                            // In a desktop window, ⌘ with a key edits rather than types.
                            WinitKey::Character(c)
                                if shell.ctx.modifiers.command && self.mode.desktop() =>
                            {
                                if let Some(key) = c.chars().next() {
                                    shell.edit_key(
                                        key.to_ascii_lowercase(),
                                        shell.ctx.modifiers.shift,
                                    );
                                }
                            }
                            _ => {
                                if let Some(s) = event.text.as_deref() {
                                    shell.ctx.text_input_value.push_str(s);
                                    let text = shell.ctx.text_input_value.clone();
                                    shell.text_input(crate::TextInputEvent::Changed(text));
                                }
                            }
                        }
                    } else if let Some(key) = key_from_winit(&event.logical_key) {
                        // winit takes no default action on keys: the status is unused.
                        let _ = shell.key(key);
                    }
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                if let Some(shell) = &mut self.shell {
                    let state = modifiers.state();
                    shell.ctx.modifiers = crate::Modifiers {
                        shift: state.shift_key(),
                        control: state.control_key(),
                        alt: state.alt_key(),
                        command: state.super_key(),
                    };
                }
            }
            WindowEvent::TouchpadPressure { pressure, .. } => {
                let output = self.mouse.pressure(pressure);
                self.mouse(output);
            }
            WindowEvent::Touch(touch) => self.touch(Touch {
                id: touch.id,
                phase: match touch.phase {
                    winit::event::TouchPhase::Started => TouchPhase::Started,
                    winit::event::TouchPhase::Moved => TouchPhase::Moved,
                    winit::event::TouchPhase::Ended => TouchPhase::Ended,
                    winit::event::TouchPhase::Cancelled => TouchPhase::Cancelled,
                },
                x: touch.location.x as f32,
                y: touch.location.y as f32,
                pressure: touch.force.map(|force| force.normalized() as f32),
            }),
            _ => {}
        }
    }
}

/// Make the canvas cover the viewport and keep the page from scrolling or
/// turning touches into gestures.
#[cfg(target_arch = "wasm32")]
fn fill_page(window: &Window) {
    use winit::platform::web::WindowExtWebSys;

    let set = |style: web_sys::CssStyleDeclaration, properties: &[(&str, &str)]| {
        for (name, value) in properties {
            let _ = style.set_property(name, value);
        }
    };
    if let Some(body) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.body())
    {
        set(body.style(), &[("margin", "0"), ("overflow", "hidden")]);
    }
    if let Some(canvas) = window.canvas() {
        set(
            canvas.style(),
            &[
                ("position", "fixed"),
                ("inset", "0"),
                ("width", "100vw"),
                ("height", "100vh"),
                ("display", "block"),
                ("touch-action", "none"),
            ],
        );
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::run_script;
    use crate::config::Startup;
    use crate::{Frame, MorphApp, MorphContext, RenderStatus};

    struct Never;

    impl MorphApp for Never {
        fn init(_ctx: &mut MorphContext) -> Self {
            unreachable!("no GPU work before the script is loaded")
        }

        fn render(&mut self, _ctx: &mut MorphContext, _frame: &Frame<'_>) -> RenderStatus {
            unreachable!("no GPU work before the script is loaded")
        }
    }

    #[cfg(not(script_runner))]
    #[test]
    fn script_without_the_feature_is_disabled() {
        let launch = Startup::from_args(["app", "--morph-script", "x.morph"]).unwrap();
        let error = run_script::<Never>(launch, std::path::Path::new("x.morph"), None).unwrap_err();
        assert!(matches!(
            error,
            crate::MorphError::Script(crate::script::ScriptError::Disabled)
        ));
    }

    #[cfg(script_runner)]
    #[test]
    fn a_bad_script_fails_before_any_gpu_work() {
        let dir = std::env::temp_dir().join(format!("libmorph-cli-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bad.morph");
        std::fs::write(&path, "frames 1\nscreenshot a\nscreenshot a\n").unwrap();
        let launch = Startup::from_args(["app"]).unwrap();
        let error = run_script::<Never>(launch, &path, None).unwrap_err();
        assert!(matches!(
            error,
            crate::MorphError::Script(crate::script::ScriptError::Parse { line: 3, .. })
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod window_size_tests {
    use super::window_size;
    use crate::config::WindowScale;

    const S24: (u32, u32) = (1080, 2340);

    #[test]
    fn fit_shrinks_a_tall_device_onto_a_laptop_display() {
        // A 14-inch MacBook Pro.
        assert_eq!(
            window_size(S24, Some((3024, 1964)), WindowScale::Fit),
            (770, 1669)
        );
    }

    #[test]
    fn fit_never_enlarges() {
        assert_eq!(window_size(S24, Some((7680, 4320)), WindowScale::Fit), S24);
        assert_eq!(window_size(S24, None, WindowScale::Fit), S24);
    }

    #[test]
    fn a_factor_is_exact() {
        let display = Some((3024, 1964));
        assert_eq!(window_size(S24, display, WindowScale::Factor(1.0)), S24);
        assert_eq!(
            window_size(S24, display, WindowScale::Factor(0.5)),
            (540, 1170)
        );
    }
}
