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
    /// it still fits a display.
    pub remember_frame: bool,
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
        }
    }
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

#[cfg(test)]
mod tests {
    use super::{DesktopWindow, Window, WindowSize, overridden, parse_window_option};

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
}
