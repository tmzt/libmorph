---
title: Desktop apps in libmorph, with standard window sizes and a basic menu on macOS, behind a feature
date: 2026-12-05
status: Implemented
covers:
  - "A feature, `desktop`, under which an app opens a real desktop window
    instead of the emulated phone: resizable, at a standard size the app
    chooses, with a minimum size, its title and no emulated device,
    overlay, safe area or trackpad touches"
  - "Window sizes: named presets and the app's own, the window's size and
    position kept between runs, and resizes reaching the app as they
    happen"
  - "A basic menu bar on macOS: the standard app, Edit and Window menus,
    plus menus the app declares, whose items reach the app as events and
    can carry key equivalents"
  - "Mouse and keyboard as a desktop app expects them: clicks, scroll
    wheel and trackpad scrolling as scroll events rather than touches,
    and the pointer's shape"
  - "macOS only in this plan: elsewhere the feature builds and the app
    runs in the emulated device as without it"
  - "Not covered: desktop windows and menus on Windows and Linux (a later
    plan); context menus; multiple windows; the Dock menu; bundling and
    signing an .app (libmorph's desktop keychain plan); Android and the
    web"
sources:
  - "The owner, 2026-12-05: \"start writing a plan to add support to libmorph for full desktop apps (standard window sizes), basic menu support on Mac, should be enabled via a feature\"; to the open questions, \"macOS only first\" and \"libmorph plans can be in its main\""
  - libmorph 0.11.0 at cccb11f, read 2026-12-05: src/config.rs (`--morph-window-scale`, `WindowScale`), src/runner/winit.rs (`create_window`, `window_size`, `emulated_safe_area`, `with_resizable(false)`), src/app.rs (the `MorphApp` constants), Cargo.toml (objc2-app-kit 0.2.2 already a macOS dependency)
related:
  - "flankr's docs/design/20261205_02_DESKTOP_LAYOUT_PLAN.md (branch main-desktop), its first user"
  - docs/design/20261205_02_DESKTOP_KEYCHAIN_PLAN.md (the .app bundle the menu's app name comes from)
  - docs/design/20261105_03_THE_APP_CONFIGURES_WHAT_LIBMORPH_MANAGES_PLAN.md (the `MorphApp` constants this adds to)
---

# Desktop apps in libmorph

## 1. Why

On the desktop, libmorph runs every app inside an emulated phone: the
window is the device's size scaled to fit, not resizable, with the
device's cutouts masked, its safe area applied and trackpad fingers made
into touches. That is right for developing a phone app, and wrong for an
app that is meant for the desktop. This plan lets an app opt in to an
ordinary window instead, with a basic menu on macOS.

## 2. Decisions

1. **A feature, `desktop`, off by default.** With it off, nothing
   changes. With it on, on macOS, the app's `MorphApp::WINDOW` constant
   chooses between the emulated device and a desktop window, so one build
   can still run emulated for testing. On Windows and Linux the feature
   builds, `WINDOW` is read as `Emulated` and a warning is logged once;
   on Android and the web it does nothing.
2. **The constant:**

   ```rust
   /// How the app's window is made on the desktop (feature `desktop`).
   const WINDOW: Window = Window::Emulated;

   pub enum Window {
       /// The emulated device, as without the feature.
       Emulated,
       /// A desktop window.
       Desktop(DesktopWindow),
   }

   pub struct DesktopWindow {
       pub size: WindowSize,
       /// The smallest size the user may make it, in logical points.
       pub min: (u32, u32),
       pub resizable: bool,
       /// Kept in the app's data directory and restored at the next run,
       /// if it still fits a display.
       pub remember_frame: bool,
   }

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
   ```

   All sizes are clamped to the display's visible area (without the menu
   bar and Dock). `--morph-window <emulated|standard|compact|large|WxH>`
   overrides the constant for one run, and `--morph-window-scale` keeps
   its meaning for `Emulated` only.
3. **In a desktop window there is no emulated device:** no overlay, the
   safe area is zero, `ctx.device()` reports the host (its display's
   size and scale), and trackpad fingers are not touches. The window's
   title is the app's name, without "(libmorph)".
4. **Resizes reach the app.** The surface is reconfigured on every
   `Resized` and `ScaleFactorChanged`, and the app gets
   `MorphApp::on_resize(ctx, size)` with the new size in logical points
   and the scale factor, before the next `update`. Live resizing draws
   every frame of the drag.
5. **Mouse and keyboard.** A left click is still delivered as a touch, so
   existing apps work. New calls are added for the desktop: `on_scroll(ctx,
   dx, dy, phase)` for the wheel and trackpad scrolling, the right button
   as `on_secondary_click`, and `ctx.set_cursor(Cursor)` with the arrow,
   hand, text beam and resize shapes. Keys keep going to `on_key`, with
   the modifiers.
6. **The menu on macOS.** winit's default menu is replaced by one libmorph
   builds with AppKit (`NSMenu`, `NSMenuItem`; objc2-app-kit is already a
   dependency, with `NSMenu` and `NSMenuItem` features added):
   - the app menu: About, Settings… (⌘,) when the app declares it,
     Hide, Hide Others, Show All, Quit (⌘Q);
   - Edit: Undo, Redo, Cut, Copy, Paste, Select All, sent to the app as
     key events with ⌘ held, so text fields that handle them keep doing
     so;
   - the app's own menus, between Edit and Window;
   - Window: Minimize (⌘M), Zoom, Bring All to Front.

   The app declares its menus with `MorphApp::menus() -> &'static
   [Menu]`:

   ```rust
   pub struct Menu { pub title: &'static str, pub items: &'static [MenuItem] }
   pub enum MenuItem {
       Action { id: &'static str, title: &'static str, key: Option<KeyEquivalent> },
       Separator,
       Submenu(Menu),
   }
   pub struct KeyEquivalent { pub key: char, pub modifiers: Modifiers }
   ```

   A chosen item reaches `MorphApp::on_menu(ctx, id)`. The app may enable,
   disable, check or retitle an item at run time with
   `ctx.menu().set_enabled(id, bool)`, `set_checked` and `set_title`.
   The app menu's title is the bundle's name when the app runs from an
   .app (libmorph's desktop keychain plan), else the binary's name.
7. **Scripts.** `--morph-script` runs a desktop window headless at its
   chosen size, and two verbs are added: `resize W H` and `menu <id>`, so
   a layout and a menu action can be tested with screenshots.
8. **Version.** Everything is additive behind a new feature, and
   `MorphApp` gains provided methods and a constant with a default, so
   the release is a patch bump under Critical Rule 5.4. `Window`,
   `WindowSize` and `MenuItem` are `#[non_exhaustive]`, so a later
   variant is additive too.

## 3. Steps

1. **The feature, the constant and the window.** Decisions 1 to 3, with
   `--morph-window`. **Done when:** the `touch` example built with
   `desktop` and `WINDOW = Desktop(Standard)` opens a 1280 × 800
   resizable window titled "touch" with no overlay, and without
   `desktop` it opens the emulated phone exactly as before.
2. **Resizing.** Decision 4, with the frame kept between runs.
   **Done when:** dragging the window's corner redraws at every size,
   `on_resize` reports each, and the window reopens where it was left.
3. **Mouse, scrolling and cursors.** Decision 5. **Done when:** a new
   `desktop` example scrolls a list with the wheel and the trackpad and
   shows the hand cursor over a button.
4. **The macOS menu.** Decision 6. **Done when:** the example's own menu
   item, chosen with the mouse and with its key equivalent, reaches
   `on_menu`; Quit and Hide work; Copy and Paste reach a text field.
5. **Scripts.** Decision 7. **Done when:** a script resizes the example's
   window and chooses a menu item, and its screenshots show both.

## Amendment — 2026-12-06 12:06 EST: approved by the owner

The owner approved this plan on 2026-12-06 ("yes and build it"). It
stays `Draft` until its first implementing commit, which sets
`In implementation` and makes it immutable. Nothing else in it changes.

## Amendment — 2026-12-06 12:20 EST: standard Mac menus through `ctx.menus()`, and the window chosen at launch

The owner, 2026-12-06: "limit the Mac menus to quit, about, and maybe
settings for now, we'll allow adding to it later"; on a script verb with
fixed menu ids, "I wouldn't do that"; "settings shouldn't be a global
bool, we should be getting away from those"; "we should be accessing the
menus via a single context entry (such as ctx.menus()) we can use
something like enable_preferences() enable_window_list() etc. what I
don't want right now is a full custom menu when we should be following
standard Mac practices"; and "should it be enable_settings then if Apple
is moving to that naming (we can keep the old name on the appropriate
versions)".

This replaces decision 2's `const WINDOW` (the `Window`, `DesktopWindow`
and `WindowSize` types stay as written), decision 6 whole, decision 7's
`menu <id>` verb, decision 8's mention of the constant and of
`MenuItem`, step 1's **Done when:**, step 4, and step 5's **Done when:**.
Wherever the earlier text says `WINDOW` or the constant, read the
`Launch` value of item 5.

1. **Always there, on macOS:** the standard app menu, titled with the
   app's name: About (the standard About panel), Hide ⌘H, Hide Others
   ⌥⌘H, Show All, Quit ⌘Q, all handled by AppKit.
2. **Turned on by the app, at any time** (for example in `init`),
   through one entry on the context, `ctx.menus()`, each with a matching
   `disable_*`:
   - `enable_settings()`: Settings… ⌘, in the app menu, titled
     "Settings…" from macOS 13 and "Preferences…" before;
   - `enable_window_list()`: the standard Window menu (Minimize ⌘M,
     Zoom, Bring All to Front and the window list);
   - `enable_edit_menu()`: the standard Edit menu (Undo, Redo, Cut,
     Copy, Paste, Select All), sent to the app as key events with ⌘ held.

   On other platforms and in the emulated window, `ctx.menus()` exists
   and its calls do nothing.
3. **Items that need the app** reach a provided method,
   `MorphApp::on_menu(ctx, item: StandardItem)`, which does nothing by
   default. `StandardItem` is `#[non_exhaustive]` and has one variant
   for now, `Settings`, so a later standard item is additive.
4. **No menus of the app's own:** no `menus()` on `MorphApp`, no
   `Menu`, `MenuItem` or `KeyEquivalent`. A later plan may add them and
   decides then how scripts reach them.
5. **The window is chosen at launch, not by a constant:**
   `libmorph::run_with::<A>(Launch { window })` takes decision 2's
   `Window`; `libmorph::run::<A>()` is `run_with` with
   `Window::Emulated`, so existing apps do not change.
   `--morph-window` overrides it for one run as before. It is an
   argument because the window exists before `init` makes the app.
   `Launch` is `#[non_exhaustive]` with a `Launch::new(window)`
   constructor.
6. **Scripts:** decision 7 keeps only `resize W H`; there is no `menu`
   verb. Step 5's **Done when:** a script resizes the example's window,
   and its screenshots show each size.
7. **Step 1's Done when:** the `touch` example started with `run_with`
   and `Window::Desktop` at `WindowSize::Standard` opens a 1280 × 800
   resizable window titled "touch" with no overlay, and with `run` it
   opens the emulated phone exactly as before.
8. **Step 4 (the macOS menu), Done when,** checked by hand on the Mac
   mini: the app menu's items work; Settings… appears only after
   `enable_settings()` and reaches `on_menu` with `Settings`, with the
   mouse and with ⌘,; the Window and Edit menus appear only when
   enabled, and Copy and Paste reach a text field.

## Amendment — 2026-12-06 12:24 EST: implementation started, and this document is now immutable

The owner, 2026-12-06: "yes, write it and start building". Implementation
starts with step 1, on the branch `desktop`, as amended at 12:20 EST.
From now on this document changes only by amendments, on the owner's
explicit instruction.

## Amendment — 2026-12-06 14:43 EST: implemented

Every step is done and its **Done when:** (as amended at 12:20 EST)
holds, checked on the Mac mini. Status is now `Implemented`.

1. **The feature and the window:** `12085a7`, departures in `b7b2df3`.
   The `touch` example with `run_with` opens a 1280 × 800 resizable
   window titled "touch" with no overlay; without `desktop`, or with
   `--morph-window emulated`, the emulated phone as before.
2. **Resizing:** `17c5934`, departures in `22a393a`. The owner dragged
   the window's corner and it redrew cleanly at every size; `on_resize`
   reported each size (logged by the example from `bbc2284`), the
   480 × 600 minimum held, and the window reopened where it was left.
3. **Mouse, scrolling and cursors:** `b165368`, departures in `8eafca1`.
   The `desktop` example scrolls with the wheel and the trackpad, and the
   owner saw the hand cursor over its button. `f787ccb` cuts the
   example's rows at the list's top, so a row scrolled partly away no
   longer reaches the button.
4. **The macOS menu:** `f9fc20f`, departures in `6887ceb`. The app
   menu's items work; Settings… appears only after `enable_settings()`
   and reaches `on_menu` with the mouse and with ⌘,; the Edit and Window
   menus appear only when enabled; Copy and Paste reach a text field.
5. **Scripts:** `bc33b1a`, departures in `25b60e7`. The example's script
   screenshots it at 1024 × 768, then resized to 800 × 600 and
   1440 × 900 (`out/desktop/20261206_01_resize_script/`), and
   `tests/desktop_script.rs` checks the sizes and `on_resize`.
