//! The macOS menu bar of a desktop window (plan 20261205_01, decision 6 as
//! amended on 2026-12-06): the standard app menu always, and the Settings
//! item, the Edit menu and the Window menu when the app turned them on.
//! winit's own default menu is not installed for a desktop window.
//!
//! Items AppKit handles itself (About, Hide, Quit, Minimize, ...) use the
//! standard actions with no target. Settings and the Edit items go to a
//! small target object, which queues them for the runner to deliver after
//! the event that chose them.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, Sel};
use objc2::{ClassType, DeclaredClass, declare_class, msg_send_id, mutability, sel};
use objc2_app_kit::{
    NSApplication, NSEventModifierFlags, NSMenu, NSMenuItem, NSRunningApplication,
};
use objc2_foundation::{MainThreadMarker, NSProcessInfo, NSString, ns_string};

use crate::Menus;

/// What a menu item asked of the app.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MenuAction {
    Settings,
    /// An Edit item: its key, with ⇧ for Redo.
    Edit {
        key: char,
        shift: bool,
    },
}

thread_local! {
    static QUEUE: RefCell<Vec<MenuAction>> = const { RefCell::new(Vec::new()) };
    static TARGET: RefCell<Option<Retained<MenuTarget>>> = const { RefCell::new(None) };
}

/// The actions chosen since the last call, oldest first.
pub(crate) fn take_actions() -> Vec<MenuAction> {
    QUEUE.with(|queue| std::mem::take(&mut *queue.borrow_mut()))
}

fn push(action: MenuAction) {
    QUEUE.with(|queue| queue.borrow_mut().push(action));
}

/// The Edit items' tags, in the order they are listed.
const EDIT: [(&str, char, bool); 6] = [
    ("Undo", 'z', false),
    ("Redo", 'z', true),
    ("Cut", 'x', false),
    ("Copy", 'c', false),
    ("Paste", 'v', false),
    ("Select All", 'a', false),
];

declare_class!(
    struct MenuTarget;

    unsafe impl ClassType for MenuTarget {
        type Super = NSObject;
        type Mutability = mutability::MainThreadOnly;
        const NAME: &'static str = "LibmorphMenuTarget";
    }

    impl DeclaredClass for MenuTarget {}

    unsafe impl NSObjectProtocol for MenuTarget {}

    unsafe impl MenuTarget {
        #[method(libmorphSettings:)]
        fn settings(&self, _sender: Option<&AnyObject>) {
            push(MenuAction::Settings);
        }

        #[method(libmorphEdit:)]
        fn edit(&self, sender: Option<&NSMenuItem>) {
            // SAFETY: reading a menu item's tag on the main thread.
            let tag = sender.map_or(-1, |item| unsafe { item.tag() });
            if let Some(&(_, key, shift)) = usize::try_from(tag).ok().and_then(|i| EDIT.get(i)) {
                push(MenuAction::Edit { key, shift });
            }
        }
    }
);

impl MenuTarget {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc().set_ivars(());
        unsafe { msg_send_id![super(this), init] }
    }
}

fn target(mtm: MainThreadMarker) -> Retained<MenuTarget> {
    TARGET.with(|target| {
        target
            .borrow_mut()
            .get_or_insert_with(|| MenuTarget::new(mtm))
            .clone()
    })
}

/// The app's name as the menu shows it: the bundle's name when it runs
/// from an .app, else the process's (the binary's) name.
pub(crate) fn app_name() -> String {
    // SAFETY: reading the current application's name on any thread.
    unsafe { NSRunningApplication::currentApplication().localizedName() }.map_or_else(
        || NSProcessInfo::processInfo().processName().to_string(),
        |name| name.to_string(),
    )
}

/// Install the menu bar for `menus`, replacing the one there.
pub(crate) fn install(menus: Menus) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    let name = NSString::from_str(&app_name());
    let target = target(mtm);
    let bar = NSMenu::new(mtm);

    // The app menu.
    let app_menu = NSMenu::new(mtm);
    app_menu.addItem(&item(
        mtm,
        &ns_string!("About ").stringByAppendingString(&name),
        Some(sel!(orderFrontStandardAboutPanel:)),
        None,
    ));
    app_menu.addItem(&NSMenuItem::separatorItem(mtm));
    if menus.settings() {
        let settings = item(
            mtm,
            settings_title(),
            Some(sel!(libmorphSettings:)),
            Some((",", NSEventModifierFlags::NSEventModifierFlagCommand)),
        );
        unsafe { settings.setTarget(Some(&target)) };
        app_menu.addItem(&settings);
        app_menu.addItem(&NSMenuItem::separatorItem(mtm));
    }
    let services_menu = NSMenu::new(mtm);
    let services = item(mtm, ns_string!("Services"), None, None);
    services.setSubmenu(Some(&services_menu));
    app_menu.addItem(&services);
    app_menu.addItem(&NSMenuItem::separatorItem(mtm));
    app_menu.addItem(&item(
        mtm,
        &ns_string!("Hide ").stringByAppendingString(&name),
        Some(sel!(hide:)),
        Some(("h", NSEventModifierFlags::NSEventModifierFlagCommand)),
    ));
    app_menu.addItem(&item(
        mtm,
        ns_string!("Hide Others"),
        Some(sel!(hideOtherApplications:)),
        Some((
            "h",
            NSEventModifierFlags::NSEventModifierFlagOption
                | NSEventModifierFlags::NSEventModifierFlagCommand,
        )),
    ));
    app_menu.addItem(&item(
        mtm,
        ns_string!("Show All"),
        Some(sel!(unhideAllApplications:)),
        None,
    ));
    app_menu.addItem(&NSMenuItem::separatorItem(mtm));
    app_menu.addItem(&item(
        mtm,
        &ns_string!("Quit ").stringByAppendingString(&name),
        Some(sel!(terminate:)),
        Some(("q", NSEventModifierFlags::NSEventModifierFlagCommand)),
    ));
    let app_item = NSMenuItem::new(mtm);
    app_item.setSubmenu(Some(&app_menu));
    bar.addItem(&app_item);

    if menus.edit_menu() {
        let edit = unsafe { NSMenu::initWithTitle(mtm.alloc(), ns_string!("Edit")) };
        for (tag, &(title, key, shift)) in EDIT.iter().enumerate() {
            if tag == 2 {
                edit.addItem(&NSMenuItem::separatorItem(mtm));
            }
            let mut mask = NSEventModifierFlags::NSEventModifierFlagCommand;
            if shift {
                mask |= NSEventModifierFlags::NSEventModifierFlagShift;
            }
            let entry = item(
                mtm,
                &NSString::from_str(title),
                Some(sel!(libmorphEdit:)),
                Some((&key.to_string(), mask)),
            );
            // SAFETY: setting a new item's tag on the main thread.
            unsafe { entry.setTag(tag as isize) };
            unsafe { entry.setTarget(Some(&target)) };
            edit.addItem(&entry);
        }
        bar.addItem(&submenu(mtm, &edit));
    }

    if menus.window_list() {
        let window = unsafe { NSMenu::initWithTitle(mtm.alloc(), ns_string!("Window")) };
        window.addItem(&item(
            mtm,
            ns_string!("Minimize"),
            Some(sel!(performMiniaturize:)),
            Some(("m", NSEventModifierFlags::NSEventModifierFlagCommand)),
        ));
        window.addItem(&item(
            mtm,
            ns_string!("Zoom"),
            Some(sel!(performZoom:)),
            None,
        ));
        window.addItem(&NSMenuItem::separatorItem(mtm));
        window.addItem(&item(
            mtm,
            ns_string!("Bring All to Front"),
            Some(sel!(arrangeInFront:)),
            None,
        ));
        bar.addItem(&submenu(mtm, &window));
        unsafe { app.setWindowsMenu(Some(&window)) };
        // AppKit lists the windows that open from now on; the ones already
        // open (the first, made before its menus) are added here.
        for open in app.windows() {
            // SAFETY: AppKit's own windows, on the main thread.
            unsafe {
                if open.isVisible() && !open.isExcludedFromWindowsMenu() {
                    app.addWindowsItem_title_filename(&open, &open.title(), false);
                }
            }
        }
    } else {
        unsafe { app.setWindowsMenu(None) };
    }

    unsafe { app.setServicesMenu(Some(&services_menu)) };
    app.setMainMenu(Some(&bar));
}

/// "Settings…" from macOS 13, "Preferences…" before.
fn settings_title() -> &'static NSString {
    if NSProcessInfo::processInfo()
        .operatingSystemVersion()
        .majorVersion
        >= 13
    {
        ns_string!("Settings…")
    } else {
        ns_string!("Preferences…")
    }
}

fn submenu(mtm: MainThreadMarker, menu: &NSMenu) -> Retained<NSMenuItem> {
    let entry = NSMenuItem::new(mtm);
    // SAFETY: reading and setting titles on the main thread.
    unsafe { entry.setTitle(&menu.title()) };
    entry.setSubmenu(Some(menu));
    entry
}

fn item(
    mtm: MainThreadMarker,
    title: &NSString,
    action: Option<Sel>,
    key: Option<(&str, NSEventModifierFlags)>,
) -> Retained<NSMenuItem> {
    let (equivalent, mask) = key.map_or((NSString::new(), None), |(key, mask)| {
        (NSString::from_str(key), Some(mask))
    });
    let entry = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(mtm.alloc(), title, action, &equivalent)
    };
    if let Some(mask) = mask {
        entry.setKeyEquivalentModifierMask(mask);
    }
    entry
}
