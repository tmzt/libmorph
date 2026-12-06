//! How the app's window is made on the desktop (feature `desktop`; plan
//! `docs/design/20261205_01_DESKTOP_APPS_PLAN.md`, decision 2 and its
//! 2026-12-06 amendment).
//!
//! The window is chosen when the app starts, with
//! [`run_with`](crate::run_with) and a [`Launch`]: it has to exist before
//! [`MorphApp::init`](crate::MorphApp::init) makes the app.
//! [`run`](crate::run) is `run_with` with [`Window::Emulated`].
//! `--morph-window` overrides the choice for one run.
//!
//! A desktop window is made on macOS only. On Windows and Linux a
//! [`Window::Desktop`] is read as [`Window::Emulated`], with a warning
//! logged once; on Android and the web the choice does nothing.

/// What [`run_with`](crate::run_with) starts the app with.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Launch {
    /// How the window is made.
    pub window: Window,
}

impl Launch {
    /// Start in `window`.
    #[must_use]
    pub const fn new(window: Window) -> Self {
        Self { window }
    }
}

impl Default for Launch {
    /// The emulated device, as [`run`](crate::run) starts.
    fn default() -> Self {
        Self::new(Window::Emulated)
    }
}

/// How the app's window is made on the desktop.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Window {
    /// The emulated device, as without the `desktop` feature.
    Emulated,
    /// A desktop window.
    Desktop(DesktopWindow),
}

/// A desktop window: no emulated device, overlay or safe area, and
/// trackpad fingers are not touches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DesktopWindow {
    pub size: WindowSize,
    /// The smallest size the user may make it, in logical points.
    pub min: (u32, u32),
    pub resizable: bool,
    /// Kept in the app's data directory and restored at the next run, if
    /// it still fits a display. Only the window the app starts with is
    /// kept; for the others, see [`DesktopWindow::at`].
    pub remember_frame: bool,
    /// Where to open it, in place of its size and the usual placement: a
    /// frame read with [`MorphContext::window_frame`](crate::MorphContext::window_frame)
    /// in an earlier run (plan 20261206_01, decision 4). Used only if it
    /// still fits a display.
    pub at: Option<SavedFrame>,
}

impl DesktopWindow {
    /// A resizable window of `size`, at least 480 × 600 points, whose frame
    /// is kept between runs.
    #[must_use]
    pub const fn new(size: WindowSize) -> Self {
        Self {
            size,
            min: (480, 600),
            resizable: true,
            remember_frame: true,
            at: None,
        }
    }

    /// This window, opened at `frame` (if it still fits a display).
    #[must_use]
    pub const fn at(mut self, frame: SavedFrame) -> Self {
        self.at = Some(frame);
        self
    }
}

/// One of an app's desktop windows (plan 20261206_01, decision 4).
/// [`WindowId::MAIN`] is the window it starts with; others come from
/// [`MorphContext::open_window`](crate::MorphContext::open_window).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WindowId(pub(crate) u32);

impl WindowId {
    /// The window the app starts with.
    pub const MAIN: Self = Self(0);
}

/// A desktop window's size. Every size is clamped to the display's visible
/// area (without the menu bar and Dock).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum WindowSize {
    /// 1280 × 800 logical points.
    Standard,
    /// 1024 × 768.
    Compact,
    /// 1440 × 900.
    Large,
    /// The app's own size in logical points.
    Logical(u32, u32),
    /// This fraction of the display's visible area, centred.
    Fraction(f32),
}

impl WindowSize {
    /// The size in logical points on a display whose visible area is
    /// `visible` logical points (when known), clamped to it.
    #[must_use]
    pub(crate) fn logical(self, visible: Option<(f64, f64)>) -> (f64, f64) {
        let wanted = match self {
            Self::Standard => (1280.0, 800.0),
            Self::Compact => (1024.0, 768.0),
            Self::Large => (1440.0, 900.0),
            Self::Logical(width, height) => (f64::from(width), f64::from(height)),
            Self::Fraction(fraction) => {
                let fraction = f64::from(fraction.clamp(0.1, 1.0));
                let (width, height) = visible.unwrap_or((1280.0, 800.0));
                (width * fraction, height * fraction)
            }
        };
        match visible {
            Some((width, height)) => (wanted.0.min(width), wanted.1.min(height)),
            None => wanted,
        }
    }
}

/// `--morph-window <emulated|standard|compact|large|WxH>`.
pub(crate) fn parse_window_option(value: &str) -> Option<Window> {
    let desktop = |size| Some(Window::Desktop(DesktopWindow::new(size)));
    match value {
        "emulated" => Some(Window::Emulated),
        "standard" => desktop(WindowSize::Standard),
        "compact" => desktop(WindowSize::Compact),
        "large" => desktop(WindowSize::Large),
        _ => {
            let (width, height) = value.split_once('x')?;
            let (width, height) = (width.parse().ok()?, height.parse().ok()?);
            (width > 0 && height > 0).then_some(())?;
            desktop(WindowSize::Logical(width, height))
        }
    }
}

/// The window an override gives, keeping the app's other choices (its
/// minimum, resizing and remembered frame) when it chose a desktop window.
pub(crate) fn overridden(app: Window, option: Option<Window>) -> Window {
    match (app, option) {
        (_, None) => app,
        (Window::Desktop(app), Some(Window::Desktop(option))) => Window::Desktop(DesktopWindow {
            size: option.size,
            ..app
        }),
        (_, Some(option)) => option,
    }
}

/// What the app asked of its windows, for the runner to carry out.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum WindowRequest {
    Open(WindowId, DesktopWindow),
    Close(WindowId),
    Title(WindowId, String),
}

/// The context's record of the app's desktop windows.
#[derive(Debug)]
pub(crate) struct Windows {
    /// The runner can open more than one (a desktop window on macOS).
    pub(crate) enabled: bool,
    pub(crate) open: Vec<WindowId>,
    /// The window the current call is for.
    pub(crate) current: WindowId,
    pub(crate) focused: Option<WindowId>,
    /// Each open window's frame, kept by the runner.
    pub(crate) frames: Vec<(WindowId, SavedFrame)>,
    pub(crate) requests: Vec<WindowRequest>,
    next: u32,
}

impl Default for Windows {
    fn default() -> Self {
        Self {
            enabled: false,
            open: vec![WindowId::MAIN],
            current: WindowId::MAIN,
            focused: None,
            frames: Vec::new(),
            requests: Vec::new(),
            next: 1,
        }
    }
}

impl Windows {
    pub(crate) fn open(&mut self, desktop: DesktopWindow) -> Option<WindowId> {
        if !self.enabled {
            return None;
        }
        let id = WindowId(self.next);
        self.next += 1;
        self.open.push(id);
        self.requests.push(WindowRequest::Open(id, desktop));
        Some(id)
    }

    /// A close or a title, for a window that is open.
    pub(crate) fn request(&mut self, request: WindowRequest) {
        let id = match &request {
            WindowRequest::Open(id, _) | WindowRequest::Close(id) | WindowRequest::Title(id, _) => {
                *id
            }
        };
        if self.open.contains(&id) {
            self.requests.push(request);
        }
    }

    /// The window is gone.
    pub(crate) fn closed(&mut self, id: WindowId) {
        self.open.retain(|open| *open != id);
        self.frames.retain(|(window, _)| *window != id);
        if self.focused == Some(id) {
            self.focused = None;
        }
    }

    pub(crate) fn set_frame(&mut self, id: WindowId, frame: SavedFrame) {
        match self.frames.iter_mut().find(|(window, _)| *window == id) {
            Some(entry) => entry.1 = frame,
            None => self.frames.push((id, frame)),
        }
    }
}

/// The file in the app's data directory a desktop window's frame is kept
/// in, when [`DesktopWindow::remember_frame`] is set.
pub(crate) const FRAME_FILE: &str = "libmorph-window-frame";

/// A desktop window's frame in logical points: its content's top-left
/// corner on the desktop and its content's size. Read with
/// [`MorphContext::window_frame`](crate::MorphContext::window_frame), and
/// given back with [`DesktopWindow::at`] to reopen a window where it was.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct SavedFrame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl SavedFrame {
    /// A frame: the content's top-left corner and its size, in points.
    #[must_use]
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// `x y width height`, as [`Self::to_line`] writes it.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let mut numbers = text.split_whitespace().map(str::parse::<f64>);
        let mut next = || numbers.next()?.ok().filter(|n| n.is_finite());
        let frame = Self {
            x: next()?,
            y: next()?,
            width: next()?,
            height: next()?,
        };
        (frame.width >= 1.0 && frame.height >= 1.0).then_some(frame)
    }

    pub(crate) fn to_line(self) -> String {
        format!(
            "{} {} {} {}\n",
            self.x.round(),
            self.y.round(),
            self.width.round(),
            self.height.round()
        )
    }

    /// Whether the frame lies wholly on one of `displays` (each `x y width
    /// height` in logical points) and is at least `min`.
    pub(crate) fn fits(self, displays: &[(f64, f64, f64, f64)], min: (u32, u32)) -> bool {
        self.width >= f64::from(min.0)
            && self.height >= f64::from(min.1)
            && displays.iter().any(|&(x, y, width, height)| {
                self.x >= x
                    && self.y >= y
                    && self.x + self.width <= x + width
                    && self.y + self.height <= y + height
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{DesktopWindow, SavedFrame, Window, WindowSize, overridden, parse_window_option};

    #[test]
    fn presets_and_clamping() {
        assert_eq!(WindowSize::Standard.logical(None), (1280.0, 800.0));
        assert_eq!(WindowSize::Compact.logical(None), (1024.0, 768.0));
        assert_eq!(WindowSize::Large.logical(None), (1440.0, 900.0));
        assert_eq!(
            WindowSize::Large.logical(Some((1280.0, 775.0))),
            (1280.0, 775.0)
        );
        assert_eq!(
            WindowSize::Fraction(0.5).logical(Some((1920.0, 1055.0))),
            (960.0, 527.5)
        );
        assert_eq!(
            WindowSize::Logical(3000, 500).logical(Some((1920.0, 1055.0))),
            (1920.0, 500.0)
        );
    }

    #[test]
    fn the_option() {
        let desktop = |size| Some(Window::Desktop(DesktopWindow::new(size)));
        assert_eq!(parse_window_option("emulated"), Some(Window::Emulated));
        assert_eq!(
            parse_window_option("standard"),
            desktop(WindowSize::Standard)
        );
        assert_eq!(parse_window_option("compact"), desktop(WindowSize::Compact));
        assert_eq!(parse_window_option("large"), desktop(WindowSize::Large));
        assert_eq!(
            parse_window_option("900x700"),
            desktop(WindowSize::Logical(900, 700))
        );
        for bad in ["", "big", "0x700", "900x", "x700", "900x700x1", "-1x2"] {
            assert_eq!(parse_window_option(bad), None, "{bad}");
        }
    }

    #[test]
    fn an_override_keeps_the_apps_other_choices() {
        let app = Window::Desktop(DesktopWindow {
            min: (800, 600),
            resizable: false,
            ..DesktopWindow::new(WindowSize::Standard)
        });
        let Window::Desktop(window) = overridden(app, parse_window_option("compact")) else {
            panic!("a desktop window");
        };
        assert_eq!(window.size, WindowSize::Compact);
        assert_eq!(window.min, (800, 600));
        assert!(!window.resizable);
        assert_eq!(
            overridden(app, parse_window_option("emulated")),
            Window::Emulated
        );
        assert_eq!(overridden(app, None), app);
        assert_eq!(
            overridden(Window::Emulated, parse_window_option("large")),
            Window::Desktop(DesktopWindow::new(WindowSize::Large))
        );
    }

    #[test]
    fn a_saved_frame_reads_back_and_fits_its_display() {
        let frame = SavedFrame {
            x: 100.0,
            y: 60.0,
            width: 1280.0,
            height: 800.0,
        };
        assert_eq!(frame.to_line(), "100 60 1280 800\n");
        assert_eq!(SavedFrame::parse(&frame.to_line()), Some(frame));
        for bad in ["", "1 2 3", "1 2 3 x", "1 2 0 5", "1 2 NaN 5"] {
            assert_eq!(SavedFrame::parse(bad), None, "{bad}");
        }
        let display = (0.0, 0.0, 1920.0, 1080.0);
        assert!(frame.fits(&[display], (480, 600)));
        assert!(!frame.fits(&[display], (1300, 600)));
        assert!(!frame.fits(&[(0.0, 0.0, 1280.0, 800.0)], (480, 600)));
        assert!(!frame.fits(&[], (480, 600)));
        let left = SavedFrame {
            x: -1500.0,
            ..frame
        };
        assert!(left.fits(&[display, (-1600.0, 0.0, 1600.0, 900.0)], (480, 600)));
    }
}
