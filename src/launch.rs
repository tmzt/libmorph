//! What the app is started with: [`Launch`], given to
//! [`run_with`](crate::run_with) on the desktop and the web, and to
//! `run_android_with` on Android.

use crate::FramePacing;

/// What the app is started with: its window (feature `desktop`) and its
/// [`FramePacing`]. Set up once, with [`Launch::default`] (or
/// `Launch::new(window)`) and the builder methods, and handed to
/// [`run_with`](crate::run_with) or `run_android_with`.
///
/// ```ignore
/// let launch = libmorph::Launch::default().frame_pacing(libmorph::FramePacing::OnRequest);
/// libmorph::run_with::<MyApp>(launch)
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Launch {
    /// How the window is made (feature `desktop`; a desktop setting, not
    /// read on Android or the web).
    #[cfg(feature = "desktop")]
    pub(crate) window: crate::Window,
    pub(crate) frame_pacing: FramePacing,
}

impl Default for Launch {
    /// The emulated device, as [`run`](crate::run) starts, with
    /// [`FramePacing::Continuous`].
    fn default() -> Self {
        Self {
            #[cfg(feature = "desktop")]
            window: crate::Window::Emulated,
            frame_pacing: FramePacing::Continuous,
        }
    }
}

impl Launch {
    /// Start in `window`, with [`FramePacing::Continuous`].
    #[cfg(feature = "desktop")]
    #[must_use]
    pub const fn new(window: crate::Window) -> Self {
        Self {
            window,
            frame_pacing: FramePacing::Continuous,
        }
    }

    /// Start in `window` (feature `desktop`).
    #[cfg(feature = "desktop")]
    #[must_use]
    pub const fn window(mut self, window: crate::Window) -> Self {
        self.window = window;
        self
    }

    /// Pace frames this way: [`FramePacing::Continuous`] (the default)
    /// draws every vsync; [`FramePacing::OnRequest`] draws only when the app
    /// or libmorph asks.
    #[must_use]
    pub const fn frame_pacing(mut self, frame_pacing: FramePacing) -> Self {
        self.frame_pacing = frame_pacing;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::Launch;
    use crate::FramePacing;

    #[test]
    fn the_default_is_continuous_in_the_emulated_device() {
        let launch = Launch::default();
        assert_eq!(launch.frame_pacing, FramePacing::Continuous);
        #[cfg(feature = "desktop")]
        assert_eq!(launch.window, crate::Window::Emulated);
    }

    #[test]
    fn each_builder_method_sets_only_its_own_field() {
        let launch = Launch::default().frame_pacing(FramePacing::OnRequest);
        assert_eq!(launch.frame_pacing, FramePacing::OnRequest);
        #[cfg(feature = "desktop")]
        {
            use crate::{DesktopWindow, Window, WindowSize};
            assert_eq!(launch.window, Window::Emulated);
            let desktop = Window::Desktop(DesktopWindow::new(WindowSize::Standard));
            let launch = launch.window(desktop);
            assert_eq!(launch.window, desktop);
            assert_eq!(launch.frame_pacing, FramePacing::OnRequest);
            let launch = Launch::new(desktop);
            assert_eq!(launch.frame_pacing, FramePacing::Continuous);
        }
    }
}
