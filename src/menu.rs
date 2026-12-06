//! The standard macOS menus a desktop window has, and the modifier keys
//! (plan `docs/design/20261205_01_DESKTOP_APPS_PLAN.md`, decision 6 as
//! amended on 2026-12-06 at 12:20 EST).
//!
//! A desktop window on macOS always has the standard app menu: About,
//! Services, Hide, Hide Others, Show All and Quit, handled by AppKit. The
//! app turns on the other standard items through
//! [`MorphContext::menus`](crate::MorphContext::menus), at any time; those
//! that need the app reach
//! [`MorphApp::on_menu`](crate::MorphApp::on_menu). There are no menus of
//! the app's own. In the emulated window and on other platforms the calls
//! are kept and do nothing.

/// The standard menus and items the app has turned on.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Menus {
    settings: bool,
    window_list: bool,
    edit_menu: bool,
}

impl Menus {
    /// Settings… ⌘, in the app menu ("Preferences…" before macOS 13). It
    /// reaches [`MorphApp::on_menu`](crate::MorphApp::on_menu) with
    /// [`StandardItem::Settings`].
    pub fn enable_settings(&mut self) {
        self.settings = true;
    }

    pub fn disable_settings(&mut self) {
        self.settings = false;
    }

    /// The standard Window menu: Minimize ⌘M, Zoom, Bring All to Front and
    /// the list of windows.
    pub fn enable_window_list(&mut self) {
        self.window_list = true;
    }

    pub fn disable_window_list(&mut self) {
        self.window_list = false;
    }

    /// The standard Edit menu: Undo, Redo, Cut, Copy, Paste and Select All,
    /// sent to the app as their keys with ⌘ held (Redo with ⇧ too). While
    /// text input is active, Cut, Copy and Paste act on its text instead.
    pub fn enable_edit_menu(&mut self) {
        self.edit_menu = true;
    }

    pub fn disable_edit_menu(&mut self) {
        self.edit_menu = false;
    }

    #[must_use]
    pub fn settings(&self) -> bool {
        self.settings
    }

    #[must_use]
    pub fn window_list(&self) -> bool {
        self.window_list
    }

    #[must_use]
    pub fn edit_menu(&self) -> bool {
        self.edit_menu
    }
}

/// A standard menu item that reaches the app.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub enum StandardItem {
    /// Settings… (Preferences… before macOS 13).
    Settings,
}

/// The modifier keys held, as
/// [`MorphContext::modifiers`](crate::MorphContext::modifiers) reads them. Kept by the desktop
/// runner, and on Android from a hardware keyboard's or mouse's events
/// (Meta as `command`); on the web none are reported.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    /// Option on macOS.
    pub alt: bool,
    /// ⌘ on macOS; the Windows or Super key elsewhere.
    pub command: bool,
}

impl Modifiers {
    /// The host's shortcut modifier is held: ⌘ on macOS, Ctrl elsewhere
    /// (plan 20261206_01, decision 2). An app's own shortcuts, such as a
    /// new tab, test this rather than one key.
    pub fn shortcut(&self) -> bool {
        if cfg!(target_os = "macos") {
            self.command
        } else {
            self.control
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Menus;

    #[test]
    fn each_menu_turns_on_and_off_alone() {
        let mut menus = Menus::default();
        assert!(!menus.settings() && !menus.window_list() && !menus.edit_menu());
        menus.enable_settings();
        menus.enable_edit_menu();
        assert!(menus.settings() && !menus.window_list() && menus.edit_menu());
        let before = menus;
        menus.enable_window_list();
        assert_ne!(menus, before);
        menus.disable_settings();
        menus.disable_edit_menu();
        assert!(!menus.settings() && menus.window_list() && !menus.edit_menu());
        menus.disable_window_list();
        assert_eq!(menus, Menus::default());
    }
}
