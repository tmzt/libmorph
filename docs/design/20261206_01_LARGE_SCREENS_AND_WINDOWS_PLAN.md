---
title: Large Android screens, keyboards and mice, and several desktop windows
date: 2026-12-06
status: Implemented
covers:
  - "Android tablets and other large windows (split screen, pop-up
    windows, DeX): `on_resize` on Android, as a desktop window has it"
  - "A hardware keyboard and a mouse or touchpad on Android, delivered as
    on the desktop: keys with modifiers, scrolling, hover, the right
    button and the pointer's shape"
  - "Arrow, Return and Tab keys on every host, for apps used from a
    keyboard"
  - "Several windows for one app on the desktop (macOS in this plan),
    each with its own surface, size and input, opened and closed by the
    app"
  - "Not covered: several windows or several instances on Android, which
    an app does not get (the owner, 2026-12-06); several windows on
    Windows and Linux, which follow the desktop window there (a later
    plan); tabs, which an app draws itself; macOS's own window tabs,
    which this plan turns off"
sources:
  - "The owner, 2026-12-06: \"plan for desktop-layout on large tablets (such as tab-s9) and multiple navigation contexts in windows, or tab-based UI when desktop-layout is enabled (could be two features, tabs within one window or navigation roots in multiple windows)\"; then \"it won't use multiple windows or multiple instances on android, tab-based UI on large tablet and combined tab-based and multi-window on desktop OSs\""
  - libmorph 0.12.0 at 8f073b4, read 2026-12-06: src/runner/android.rs (`resized` resizes the surface but does not call `on_resize`; `key` maps only Back and Escape; `touches` maps every pointer to a touch), src/input.rs (`Key`, `#[non_exhaustive]`: `Character`, `Escape`, `Back`), src/runner/winit.rs (one `Window`, one `Shell`), src/runner/shell.rs (`Shell { ctx, app, … }`)
  - libmobile, read 2026-12-06: src/codegen.rs (the activity is `singleTop`, with `configChanges` covering size and density), Cargo.toml (android-activity 0.6, `native-activity`)
related:
  - docs/design/20261205_01_DESKTOP_APPS_PLAN.md (Implemented; the desktop window, `on_resize`, `on_scroll`, `on_hover`, `on_secondary_click`, `Cursor`, `Modifiers`, which this extends)
  - "An app's tablet layout with tabs, and windows on the desktop, its first user"
---

# Large Android screens, keyboards and mice, and several desktop windows

## 1. Why

An app laid out for a wide desktop window can use the same layout on a
large tablet, such as a Galaxy Tab S9, and in Android's split screen,
pop-up windows and DeX. Today libmorph's Android runner resizes the
surface without telling the app. It also knows no keys but Back and
Escape, and treats a mouse as a finger. On the desktop, an app that
shows several things at once in tabs also wants to give a tab its own
window, and libmorph opens only one.

## 2. Decisions

1. **`on_resize` on Android.** When Android resizes the window (turning
   the device, split screen, a pop-up window, DeX, a fold), the runner
   resizes the surface as now and also places the context and calls
   `on_resize` with `Resize::from_physical(size, density)`, as the
   desktop runner does. A zero size is not passed on. It is called once
   more on `ConfigChanged` when the density changed and the size did
   not.
2. **More keys, on every host.** `Key` (already `#[non_exhaustive]`)
   gains `Up`, `Down`, `Left`, `Right`, `Enter`, `Tab`, `Backspace` and
   `Delete`.
   - **On the desktop**, these reach `on_key` outside a text field,
     where today they are dropped. In a text field they keep doing what
     they do now.
   - **On Android**, a hardware keyboard's keys reach `on_key` as on
     the desktop: these keys, and `Character` for a key with a
     character, with `ctx.modifiers()` set from the event's meta state
     (Shift, Ctrl, Alt, and Meta as `command`). The IME's text input is
     unchanged.
   - **`Modifiers::shortcut()`** is true when the host's shortcut
     modifier is held: ⌘ on macOS, Ctrl elsewhere. Apps use it for
     their own shortcuts.
   - **Answers:** `KeyStatus::Unhandled` hands a key back to Android, as
     Back does now.
3. **A mouse or touchpad on Android.** The runner tells the tools apart
   by `MotionEvent`'s tool type and buttons:
   - `ACTION_SCROLL` (`AXIS_VSCROLL`, `AXIS_HSCROLL`) calls `on_scroll`,
     at 40 points a notch, times the density.
   - `ACTION_HOVER_MOVE` calls `on_hover`.
   - A press of the secondary button calls `on_secondary_click` and is
     not a touch.
   - A primary-button mouse press stays a touch, as on the desktop.
   - `ctx.set_cursor` sets the pointer's shape through a new libmobile
     call, `set_pointer_icon(kind)`. It sets `PointerIcon.TYPE_ARROW`,
     `TYPE_HAND`, `TYPE_TEXT`, `TYPE_HORIZONTAL_DOUBLE_ARROW` or
     `TYPE_VERTICAL_DOUBLE_ARROW` on the activity's content view. This
     is a libmobile minor release, which libmorph takes.
   - These need no feature: they arrive only when such a device is
     used.
4. **Several windows on the desktop (feature `desktop`, macOS).** The
   window the app starts with is `WindowId::MAIN`. The new API:
   - `WindowId` (`Copy`, `Eq`, `Hash`, `Debug`).
   - `ctx.open_window(DesktopWindow) -> Option<WindowId>`. It opens
     another window of that size, placed 24 points down and right of the
     focused window, with the app's name as its title. It returns `None`
     where there is only one window: in the emulated device, in a
     scripted run, and on Android.
   - `ctx.close_window(WindowId)`.
   - `ctx.set_window_title(WindowId, &str)`.
   - `ctx.windows() -> &[WindowId]`, in the order they were opened.
   - `ctx.window() -> WindowId`: the window the current call is for.
   - `ctx.focused_window() -> Option<WindowId>`.
   - A new provided method, `MorphApp::on_window_closed(ctx, id)`.

   **How the runner drives them:**
   - Every hook that concerns one window runs with `ctx.window()` set to
     it: `render`, input, `on_resize`, `on_scroll`, `on_hover`,
     `on_secondary_click`, `on_key` and text input. During the call,
     `ctx.surface_size()`, `ctx.scale_factor()` and the safe area are
     that window's.
   - `update` and the other hooks run once for the app, with
     `ctx.window()` the focused window, or `MAIN` when none is focused.
   - Each window has its own wgpu surface on the one device, and redraws
     when it asks to or is resized.
   - **Closing:** when the user closes a window, the app gets
     `on_window_closed` and the window goes. Closing the last window
     quits, as now.
   - **Frames:** only `MAIN`'s frame is kept between runs, as now. An
     app that reopens other windows passes their sizes itself, and
     `ctx.window_frame(WindowId) -> Option<SavedFrame>` with
     `DesktopWindow::at(frame)` lets it put them back where they were.
     `SavedFrame` becomes public: `x`, `y`, `width` and `height` in
     points, `#[non_exhaustive]`.
   - **Menus:** the Window menu (with `enable_window_list()`) lists
     every window.
   - **No macOS window tabs:** the runner calls
     `NSWindow.setAllowsAutomaticWindowTabbing(false)` once, so macOS
     adds no tabs of its own, and an app's tabs are the only tabs.
   - **An app that never opens a window** sees no change.
5. **Versions.** Decisions 1 to 3 change behaviour an app can observe:
   `on_resize`, `on_key` and `on_scroll` now get calls on Android that
   they did not get before. So the release is libmorph 0.13.0. The rest
   is additive. libmobile's release for `set_pointer_icon` is additive,
   and libmorph takes it in the same release.

## 3. Steps

1. **`on_resize` on Android.** Decision 1. **Done when:** on the S23,
   the `touch` example logs `on_resize` when the device turns, and in
   split screen as the divider moves; on a large tablet, or the S23 in
   DeX if there is no tablet, the same in a pop-up window.
2. **Keys.** Decision 2. **Done when:**
   - on the Mac mini, the `desktop` example logs the arrows, Return,
     Tab, Backspace and Delete outside its text field;
   - on the S23 with a Bluetooth or USB keyboard, it logs them, letters
     with Ctrl and Shift, and `shortcut()` for Ctrl;
   - a key answered `Unhandled` reaches Android.
3. **The mouse on Android.** Decision 3, with libmobile's
   `set_pointer_icon`. **Done when:** on the S23 with a mouse, or a
   tablet with a keyboard cover's touchpad, the `desktop` example
   scrolls its list with the wheel or two fingers, shows the hand over
   its button, and logs a right click without a touch.
4. **Several windows.** Decision 4. **Done when:** the `desktop` example,
   with N for a new window, opens three windows on the Mac mini. Each
   draws and scrolls on its own, logs `on_resize` with its id, and
   appears in the Window menu. Closing one logs `on_window_closed`, and
   closing the last quits. ⌘` moves between them, and macOS shows no
   tab bar.
5. **The release.** libmorph 0.13.0 with its `VERSIONS.md` entry and tag
   `v0.13.0`, after checking the tag is unused. **Done when:** it is
   tagged and pushed.

## Amendment — 2026-12-06 15:35 EST: approved by the owner

The owner approved this plan on 2026-12-06 ("approve and build"). It
stays `Draft` until its first implementing commit, which sets
`In implementation` and makes it immutable. Nothing else in it changes.

## Amendment — 2026-12-06 16:06 EST: implementation started

Implementation has started: steps 1 to 4 are in the commit that adds
this amendment. The document is now immutable, and changes only on the
owner's explicit instruction. Departures needed on the way are recorded
in `CHANGES.md`.

## Amendment — 2026-12-06 16:53 EST: implemented

Every step is done and its **Done when:** holds. The plan is
`Implemented` and stays frozen. Evidence is in `out/large-screens/LOG.md`
(steps 1 to 3 on a Galaxy Tab S9+ with its keyboard cover's touchpad,
step 4 on the Mac mini).

- Step 1 (`on_resize` on Android): 5a18dd5 (libmobile 0.5.8), 83318cc.
- Step 2 (keys): 5a18dd5, 83318cc.
- Step 3 (mouse and touchpad): 83318cc, d093491 and 1ecdb5e (the example
  on Android), 93bb20b (the pointer's shape: hovers passed on to Android).
- Step 4 (several windows): 83318cc, 50b1d1f (the Window menu lists the
  first window; the example scrolls each window on its own), 4d67834.
- Step 5 (the release): 3a79080 (libmorph-build 0.5.8, tag
  `libmorph-build-v0.5.8`), 1485b8b (libmorph 0.13.0, tag `v0.13.0`),
  both pushed.
- Departures: d06ff46 (`CHANGES.md`).
