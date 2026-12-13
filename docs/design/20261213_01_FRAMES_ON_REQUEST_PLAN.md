---
title: Frames on request, the same on desktop, web and Android
date: 2026-12-13
status: In implementation
covers:
  - "`MorphContext::request_frame()` and `request_frame_at(Instant)`: an app asks for a frame when something changes, or for one at a known time"
  - "`MorphContext::frame_requester()`: a `FrameRequester` (Send + Clone) for asking from another thread"
  - "libmorph calls `update` and `render` (or `construct_frame`) only for a due frame, on winit (desktop and web) and on libmobile's redraws (Android), and waits otherwise"
  - "The frames libmorph schedules itself: surface created or resized, rotation, resume, window shown, scale or dark-mode change, insets or keyboard change, the desktop overlay, a restored device, a lost surface rebuilt"
  - "The per-iteration pumps (audio, camera, media, disk, memory samples) moved out of the frame, with their deadlines joining the loop's wait"
  - "`RenderStatus::Skipped` kept, and logged when returned for a due frame"
  - "The suspected cause of Felt's stale screen on the S23, and the check that tests it"
  - "A new example, `idle` (with `examples/android/idle`): staggered timers, a timed animation and a timed `Skipped`, with no input, to test the scheduling before Felt adopts it"
  - "libmorph 0.14.0, then Felt's adoption"
sources:
  - "The owner, 2026-12-13 (in Felt's session): draw only when a frame is needed, scheduled the way winit does it; only then is a surface image acquired, drawn and presented; every acquired image is presented"
  - "The owner, 2026-12-13: libmorph exposes this through its context, the same on desktop (winit), web and Android (libmobile): `request_frame()` for a change now and `request_frame_at(Instant)` for a known time (an animation step, a 2.5 s retry, a countdown); libmorph also schedules frames itself when the app can't know; an animating app requests the next frame from each frame it draws"
  - "The owner, 2026-12-13, correcting the first brief: keep `RenderStatus::Skipped`, logged (rate-limited) when returned for a due frame, with today's behaviour otherwise; no strict option and no per-driver or per-platform options, since libmorph should not know which driver or device it is on beyond screen metrics and cutouts; a strict option comes later, by amendment, only if the S23 check shows a skipped frame still breaks the screen"
  - "The owner, 2026-12-13: test the scheduling with a small low-update example before Felt adopts it, run like the other examples without being touched: several staggered timers on `request_frame_at` (for example 2.5 s, 3.1 s and 4.3 s, offset 0, 0.4 and 0.9 s), deadlines in one vsync interval drawn in one frame and none delayed by the stagger, a 0.5 s animation started by a timer every 10 s, a timed `Skipped` every 15 s, and counts of frames drawn, skipped and coalesced a second with each frame's lateness"
  - "The owner, 2026-12-13: Felt is the first adopter and removes its Android exception; its `dirty` and `animating` flags become `request_frame` calls; the desktop runner paces frames as winit does, with no emulated refresh rate"
  - "libmorph 0.13.5, src/runner/android.rs: `poll_timeout` returns `Some(Duration::ZERO)` while resumed with a surface (\"Render continuously while visible; Fifo presentation paces it\"), and `tick` calls `self.frame(app)` every iteration"
  - "libmorph 0.13.5, src/runner/winit.rs: `RedrawRequested` runs `shell.frame()` and then calls `window.request_redraw()` whenever a surface exists, so desktop and web draw continuously too; `poll_gpu` sets `ControlFlow::WaitUntil`/`Wait` from the GPU and disk deadlines (not on wasm)"
  - "libmorph 0.13.5, src/runner/shell.rs: `managed_frame` acquires the surface texture before `render` and, on `RenderStatus::Skipped`, drops it unpresented; `pump_and_update` runs the memory sampler, `audio_events`, `camera_events`, `media_events` and `disk_events` inside every frame"
  - "Felt crates/felt-shell/src/lib.rs at libmorph 0.13.5: \"On Android every frame is drawn: on the S23 (Adreno 740, Vulkan) skipped frames left the screen stale until the swapchain was rebuilt by a rotation\"; `render` skips when `!self.dirty` only off Android"
  - "Felt out/poker/log.md, 2026-12-13 (20261213_02_phone_tiles): \"The app also draws continuously on a still screen\"; the owner's battery-current reading of 0.9 A on Felt's board before this change, from the same log"
related:
  - "libmobile docs/design/20261213_01_REDRAW_AND_CONTROL_FLOW_PLAN.md (this plan depends on it: `request_redraw`, `redraw_requested`, `ControlFlow`)"
  - "docs/design/20261105_04_OWNS_AND_THE_RENDER_STATUS_PLAN.md (introduced `RenderStatus`; kept here)"
  - "docs/design/20261105_02_AN_APP_MAY_PRESENT_ITS_OWN_FRAMES_PLAN.md (`Owned::FRAME` and `construct_frame`, now called only for due frames)"
  - "docs/design/20261111_03_THE_DEVICE_MAY_BE_ABSENT_PLAN.md (the release clock and restore retry whose deadlines the loop already waits for)"
  - "libcontrols: no change. It does not depend on libmorph (its Cargo.toml has libmsdf, wgpu, bytemuck, pulldown-cmark, log) and does not use `RenderStatus`; its controls report animation to the app, which requests frames"
  - "Felt (the first adopter, steps 8 and 9, in Felt's own repository)"
depends_on:
  - "libmobile docs/design/20261213_01_REDRAW_AND_CONTROL_FLOW_PLAN.md, released as libmobile 0.5.13"
living_sections: []
---

# Frames on request, the same on desktop, web and Android

## 1. What it is

libmorph draws continuously on every platform. On Android the adapter's
`poll_timeout` is zero while a surface exists and `tick` runs a frame each
iteration; on desktop and web every `RedrawRequested` ends by requesting
the next. `Fifo` presentation is the only brake. A still screen costs a
frame per vsync: Felt's log notes it "draws continuously on a still
screen", and the owner read 0.9 A from the S23's battery on Felt's board.

This plan makes frames happen only when they are needed, the way winit
schedules them. The app says when something it shows has changed, with
`ctx.request_frame()`, or when it will change, with
`ctx.request_frame_at(t)`. libmorph adds the frames the app cannot know
about (a new surface, a resize, a resume, a change of insets). The loop
otherwise waits. Only for a due frame does libmorph run `update`, acquire
a surface image, call `render` and present.

## 2. The stale screen on the S23: suspected cause

Felt draws every frame on Android because, on the Galaxy S23 (Adreno 740,
Vulkan), returning `RenderStatus::Skipped` left the screen stale until a
rotation rebuilt the swapchain.

**Suspected, not proven:** the cause is acquiring a surface image and
dropping it without presenting it. `managed_frame` calls
`get_current_texture()` (Vulkan's `vkAcquireNextImageKHR`) before it asks
the app anything, and on `Skipped` drops the texture. Core Vulkan has no
way to hand an acquired image back except presenting it
(`VK_EXT_swapchain_maintenance1`'s release call is an extension); what a
driver does with images an app acquires and abandons, frame after frame,
is not something an app can rely on. On Adreno's driver the symptom fits
images that stay acquired, or a presentation queue that stops advancing,
until the swapchain is recreated, which is exactly what a rotation does.
Metal on the desktop shows nothing like it.

Under this plan a frame is only run when it is due, and a due frame is
normally drawn, so the acquire-and-drop path is no longer taken on every
idle vsync. It remains for an app that returns `Skipped` for a due frame;
that is logged (decision 6), and the S23 checks (the `idle` example in
step 6, then Felt in step 9) watch for a stale screen with an app that
does it. If that check shows a skipped
frame still breaks the screen, a strict option is proposed then, as a
later amendment.

## 3. Decisions

1. **One API on every platform.** `request_frame()` and
   `request_frame_at(t)` on `MorphContext` behave the same under the winit
   runner (desktop and web) and the Android runner (libmobile). Under
   winit a request becomes `Window::request_redraw()` and a timed one
   joins `ControlFlow::WaitUntil`; on Android, `libmobile::android::
   request_redraw()` and libmobile's `ControlFlow::WaitUntil`. Frames are
   paced by the platform: winit's redraw events on desktop and web, vsync
   (AChoreographer) on Android. The desktop runner emulates no refresh
   rate.
2. **Only a due frame runs `update` and `render`.** A frame is due when a
   request is pending (the app's or libmorph's) and the platform delivers
   its redraw, or when a `request_frame_at` time has passed (it then
   becomes a request, so it too is paced by the platform). One due frame
   serves every request made before it. With `Owned::FRAME`,
   `construct_frame` is called on the same terms.
3. **An animating app requests the next frame from each frame it draws.**
   A request made inside `update` or `render` is for the following frame.
   Nothing else keeps frames coming.
4. **libmorph requests the frames the app can't know about** (section 5):
   the surface attached or resized, the window shown, a resume, a change
   of scale, dark mode, insets or keyboard, Android's redraw-needed, the
   desktop overlay's own state, a device restored, a lost surface rebuilt.
5. **Work that is not drawing leaves the frame.** The memory sampler,
   `audio_events`, `camera_events`, `media_events` and `disk_events` run
   on every loop iteration, frame or not (`Shell::pump`), and their
   deadlines join the loop's wait. Their hooks (`on_audio`, `on_camera`,
   `on_media`, `on_disk_pressure`) may now be called between frames; an
   app whose display changes in one requests a frame there.
6. **`RenderStatus::Skipped` stays, logged.** `render` keeps its
   signature. A due frame is normally `Drawn`. When an app returns
   `Skipped` for one, libmorph keeps today's behaviour (the acquired
   image is dropped unpresented, the previous frame stays) and logs it,
   rate-limited to one line per 5 s with a count and the reasons the
   frame was due: `libmorph: render skipped 3 due frames in 5 s (last
   due: resize, app); a skipped frame's image is dropped unpresented`.
   libmorph has no per-driver or per-platform frame options.
7. **`dt` after a wait.** `update`'s `dt` is the time since the previous
   frame when that frame requested this one (directly or with
   `request_frame_at`), and `Duration::ZERO` for the first frame after a
   frame that requested nothing. An animation started by a tap therefore
   begins at zero and then advances by one frame interval at a time,
   rather than by the minutes the screen was idle. Scripted runs keep
   their fixed `dt`.
8. **Scripted runs are unchanged.** `frames <n>` runs `n` frames whether
   or not any was requested: the script is the clock, and golden images
   stay as they are. Requests made during a scripted run are counted and
   written to the run's log (`frames requested: <n>`), so a script can
   show that an idle screen asks for none.

## 4. Interfaces

### 4.1 `MorphContext`

```rust
impl MorphContext {
    /// Ask for a frame: what the app shows has changed. Paced by the
    /// platform (winit's redraw, Android's vsync); every request made
    /// before that frame is served by it. Called from `update` or
    /// `render`, it asks for the next frame, which is how an animation
    /// keeps going.
    pub fn request_frame(&mut self);

    /// Ask for a frame no sooner than `at`: an animation's next step, a
    /// retry in 2.5 s, a countdown's next second. The earliest pending
    /// time wins; when it passes it becomes a `request_frame`. A time
    /// already passed is a `request_frame` now.
    pub fn request_frame_at(&mut self, at: crate::Instant);

    /// A handle for asking for a frame from another thread (a worker
    /// finishing, a network reply). Each call of its `request_frame`
    /// wakes the loop if it is waiting.
    pub fn frame_requester(&self) -> FrameRequester;
}

/// `Send + Sync + Clone`. Dropping it does nothing.
#[derive(Clone)]
pub struct FrameRequester { /* winit: an EventLoopProxy; Android: libmobile::android::request_redraw */ }

impl FrameRequester {
    pub fn request_frame(&self);
}
```

`crate::Instant` is a new re-export of `web_time::Instant`, which is
`std::time::Instant` on every target but wasm32, so desktop and Android
apps pass a `std::time::Instant` unchanged.

### 4.2 Inside libmorph (`src/frames.rs`, `pub(crate)`, host-tested)

```rust
/// Why a frame was asked for, for the Skipped log and the debug log.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FrameReason {
    App, AppAt, Requester, Surface, Resize, Shown, Resume, Scale,
    Appearance, Insets, RedrawNeeded, Overlay, Restored, Rebuilt,
}

pub(crate) struct FrameSchedule {
    reasons: u16,          // a bit per FrameReason, pending
    at: Option<Instant>,   // earliest request_frame_at
    chained: bool,         // the frame now running made a request
}

impl FrameSchedule {
    pub fn request(&mut self, why: FrameReason);
    pub fn request_at(&mut self, at: Instant);
    /// At an iteration: turn a passed `at` into a request; `true` when a
    /// request is pending and the runner must ask the platform for a
    /// redraw.
    pub fn poll(&mut self, now: Instant) -> bool;
    /// The deadline the loop must wake for: `at`, if any.
    pub fn deadline(&self) -> Option<Instant>;
    /// The platform's redraw came: the reasons it serves (cleared), or
    /// `None` when nothing is pending (a redraw libmorph did not ask for,
    /// such as a desktop expose, is still drawn, with reason `Shown`).
    pub fn begin_frame(&mut self) -> FrameReasons;
    /// After `render`: whether this frame asked for a following one, for
    /// decision 7's `dt`.
    pub fn end_frame(&mut self) -> bool;
}
```

`MorphContext` holds a `FrameSchedule`; `request_frame` is
`request(App)`, `request_frame_at` is `request_at`. `Shell` gains:

```rust
impl<A: MorphApp> Shell<A> {
    /// Every iteration: memory sampler, audio, camera, media and disk
    /// events (decision 5). Was the first half of `pump_and_update`.
    pub fn pump(&mut self, now: Instant);
    /// The earliest of the GPU release clock and restore retry, the disk
    /// timer, the audio recovery's next attempt and stall check, the
    /// memory sampler's next sample and the schedule's `at`.
    pub fn next_deadline(&self, hidden: bool) -> Option<Instant>;
    /// The platform's redraw: `update` and `render` (or
    /// `construct_frame`) and present, as `frame` does today.
    pub fn frame(&mut self) -> FrameStatus;
}
```

`Audio` gains `pub(crate) fn next_deadline(&self) -> Option<Instant>`:
the earliest due recovery attempt (`RETRY_DELAYS`) or stall check
(`seen_at + STALL`) of an open stream; a cpal error callback, which sets
`lost` today, also wakes the loop through the runner's waker.

### 4.3 What does not change

- `MorphApp::render(&mut self, ctx, frame) -> RenderStatus` and
  `RenderStatus { Drawn, Skipped }`, with the docs changed: `render` is
  called only for a due frame; `Skipped` is logged (decision 6).
- `MorphApp::update`, called once per due frame before `render`.
- `MorphApp::construct_frame`, called once per due frame; its docs drop
  "Presenting every iteration lets `Fifo` pace the loop".
- `Frame`, `AcquiredFrame`, `acquire_frame`, `present_frame`.

## 5. The frames libmorph schedules itself

Found in libmorph 0.13.5's code; each becomes `schedule.request(<reason>)`
at the place named.

| Where (0.13.5) | Event | Reason |
| --- | --- | --- |
| `Shell::attach`, `attach_offscreen` | a surface attached (first window, a new window after `WindowCreated`, a resume, a lost surface rebuilt, a restore) | `Surface` |
| `Shell::resize` | the surface resized (window resized, rotation, split screen, DeX, a fold, minimise and back) | `Resize` |
| `Shell::poll_gpu`, the `Pending::Surface` restore | a released device restored and its surface attached | `Restored` |
| android.rs `MobileEvent::Resume` | the activity resumed | `Resume` |
| android.rs `MobileEvent::RedrawNeeded` (today unhandled, `_ => {}`) | Android asks for the window to be redrawn | `RedrawNeeded` |
| android.rs `MobileEvent::ConfigChanged` | density, night mode (dark mode), orientation, locale | `Scale` when the density changed, else `Appearance` |
| android.rs `MobileEvent::Insets` | safe area or keyboard inset changed | `Insets` |
| android.rs `frame`, after `FrameStatus::Lost` | the lost surface rebuilt | `Rebuilt` |
| winit.rs `WindowEvent::Resized`, `ScaleFactorChanged` | resized, or a new scale factor | `Resize`, `Scale` |
| winit.rs `WindowEvent::ThemeChanged` (today unhandled) | the system's light or dark appearance | `Appearance` |
| winit.rs `occluded(false)` for a `Keep` app (a releasing app attaches a surface, which requests already) | the window shown again | `Shown` |
| winit.rs `RedrawRequested`, after `FrameStatus::Lost` | the lost surface rebuilt | `Rebuilt` |
| winit.rs `ready` (`window.request_redraw()` today) | the first frame after `init` | `Surface` (through `attach`) |
| winit/windows.rs `activate`, `open` (`window.request_redraw()` today) | another desktop window opened or made active | `Shown` |
| winit.rs pad and overlay handling (`drain_pad`, `cancel_pad`, the emulated buttons) | the desktop overlay's pressed state changed | `Overlay` |

Three lines of today's code are **removed**: winit.rs's
`window.request_redraw()` at the end of `RedrawRequested` ("if
shell.has_surface()"), the Android adapter's `Some(Duration::ZERO)` in
`poll_timeout`, and the adapter's `self.frame(app)` in `tick`.

Events the app is told about through a hook (touches, keys, text input,
permissions, intents, menu items, `on_resize`, `on_resume`) do not
schedule a frame by themselves: the app knows, and asks. `on_resize`
comes with a `Resize` request anyway, from `Shell::resize`.

## 6. Steps

1. **Take libmobile 0.5.13, behaviour unchanged.** Move the libmobile
   dependency (both `[target]` tables) to the 0.5.13 rev. The Android
   adapter implements `control_flow` (its deadline logic as today, with
   `ControlFlow::Poll` where it returned zero) and draws in
   `redraw_requested`, calling `request_redraw()` from each frame, so it
   still draws on every vsync. libmorph-build is not touched: libmobile
   0.5.13 changes nothing in `gradle`.
   **Done when:** `cargo clippy -p libmorph --all-targets --target
   aarch64-linux-android --features mobile` and the default and `script`
   feature checks of the project's Rule 3.4 table pass with no new
   warning, and `cargo test -p libmorph` and `--features script` pass.

2. **The schedule, the context API and the pumps.** Add `src/frames.rs`
   (`FrameReason`, `FrameSchedule`), `MorphContext::request_frame`,
   `request_frame_at`, `frame_requester`, `FrameRequester` and the
   `Instant` re-export; split `pump_and_update` into `Shell::pump` and
   the frame's `update`; add `Shell::next_deadline` and
   `Audio::next_deadline`; `dt` as decision 7. Host tests for
   `FrameSchedule`: coalescing, `request_at` becoming a request when
   passed and not before, the earliest `at` winning, `end_frame`
   reporting a chained request, and `dt` zero after an unchained frame;
   a shell test with the offscreen target that `pump` delivers an audio
   event with no frame run.
   **Done when:** the Rule 3.4 commands pass, default and `script`, with
   those tests.

3. **The winit runner (desktop and web) draws on request.** On every
   iteration (`about_to_wait`) the runner calls `Shell::pump`, then
   `schedule.poll(now)`; a pending request becomes
   `window.request_redraw()`. `set_control_flow` takes
   `WaitUntil(next_deadline)` or `Wait`, now on wasm32 too (winit 0.30's
   web backend supports both). The proxy's event type becomes
   `enum UserEvent { Ready(Ready), Wake }`; `FrameRequester` and cpal's
   error callbacks send `Wake`. The section 5 entries for winit.rs and
   windows.rs are added, and the unconditional `request_redraw` at the
   end of `RedrawRequested` is removed. The examples that animate or
   react (`touch`, `desktop`, `background`, `securestore`, `urlopen`,
   `diskwatch`, `audiocapture`, `raymarch`, `clipcopy`, `tone`) request
   frames where their state changes, and the continuous ones (`hifps`,
   `ownframe`) request the next frame from each frame.
   **Done when:** on the Mac, `cargo run --example touch` with
   `RUST_LOG=libmorph=debug` logs no frames for 30 s on a still window,
   draws once per touch move and per resize, and redraws after
   minimising and restoring, covering and uncovering, and switching the
   system appearance; the web build of `touch` (feature `web`) does the
   same in a browser for the first two. Logged in `out/frames/LOG.md`.

4. **The Android runner draws on request.** The adapter calls
   `Shell::pump` in `tick`, runs `shell.frame()` only in
   `redraw_requested`, turns pending requests into
   `libmobile::android::request_redraw()` after each callback, and
   returns `ControlFlow::WaitUntil(next_deadline)` or `Wait` from
   `control_flow`. The section 5 entries for android.rs are added;
   `FrameRequester` calls `request_redraw()` directly.
   **Done when:** the Android clippy check of step 1 passes, and the
   Android examples (`examples/android/*`) build with
   `scripts/android.sh`.

5. **`Skipped` logged, and the docs.** The rate-limited line of decision
   6 in `managed_frame`; a debug line per 5 s while frames are drawn
   (`libmorph: 5 s: <n> frames (<reasons>)`), silent while idle. At
   `trace` level, under the log target `libmorph::frames`, one
   machine-readable line per scheduling event, in the key=value form of
   step 6's log: `frames t=<s> ev=schedule reason=<resize|surface|...>`
   for each request libmorph makes itself, `frames t=<s> ev=lifecycle
   what=<pause|resume|surface-created|surface-lost|...>`, and `frames
   t=<s> ev=frame reasons=<a,b> status=<drawn|skipped>` for each frame,
   where `t` is seconds (6 decimals) since libmorph called `init`. The
   docs
   of `render`, `RenderStatus`, `update`, `construct_frame`, `Frame` and
   `MorphContext::gpu` (which mentions `Skipped`) say a frame is run only
   when due and how to request one. The README's lifecycle section gains
   "Frames on request".
   **Done when:** a test app returning `Skipped` from a due frame in a
   scripted run produces exactly one log line for several skips within
   5 s, and `cargo doc -p libmorph` builds without broken links.

6. **The `idle` example: timed redraws, tested before any app adopts
   them.** A new example, `examples/idle.rs` (`[[example]] name =
   "idle"`), and its Android crate `examples/android/idle` (package
   `libmorph-example-idle-android`, a `#[path]` include of `idle.rs` as
   `examples/android/background` does, added to the workspace in its
   first commit, to AGENTS.md's package table and to
   `examples/android/build.sh`'s list in their own commits, and the
   checker below in a commit of its own). Like the
   other examples it runs without being touched; nothing in it takes
   input. It draws plainly (flat rectangles, and numbers as seven-segment
   digits built from rectangles, since libmorph has no text renderer) so
   the renderer's cost does not matter. It shows:
   - **a still layout**: a few shapes that never change;
   - **three staggered timers**: three on-screen values that change on
     periods of 2.5 s, 3.1 s and 4.3 s, starting at offsets of 0, 0.4
     and 0.9 s from launch. In each frame the app calls
     `ctx.request_frame_at(next)` for each timer's next deadline (the
     schedule keeps the earliest; the others are asked for again in the
     frame that serves it). A value is computed from the clock at the
     frame, so a frame shows every change whose deadline has passed;
   - **a timed animation**: every 10 s a bar slides across in 0.5 s,
     requesting the next frame from each frame it draws until it ends,
     then requesting nothing;
   - **a timed `Skipped`**: every 15 s the app returns
     `RenderStatus::Skipped` for one due frame (calling
     `ctx.request_frame()` first, so the change it skipped is drawn at
     the next vsync);
   - **counts**: frames drawn, skipped and coalesced (a frame serving
     more than one timer's deadline) in the last whole second, on screen.
     The on-screen counts are refreshed only in frames drawn anyway; they
     never ask for a frame of their own;
   - **a frame tag**: a 24 px square in a corner whose colour encodes the
     drawn frame's number modulo 512 (3 bits per channel, levels 0, 36,
     73, 109, 146, 182, 219, 255, far enough apart to survive sRGB
     encoding), so a screen capture says which frame is on screen.

   **The log.** Every event is one machine-readable line, so a testing
   agent can check a run from the log alone. libmorph has no structured
   log convention yet (its lines are prose, such as the memory sample's),
   so the example sets one: `key=value` pairs separated by spaces, no
   spaces inside a value, lists comma-separated. Every line starts with
   `idle t=<s>`, `t` being seconds with 6 decimals since `init` began
   (`Instant`, monotonic). On Android the crate's `android_logger` tag is
   `libmorph-idle` (`adb logcat -s libmorph-idle -v raw`); on the desktop
   the lines go to stderr. The example's logger enables libmorph's
   `libmorph::frames` lines (step 5), which carry the same `t` origin to
   within the time `init` takes to begin (well under 1 ms), and are
   captured with it. The example's events:

   | `ev=` | Keys |
   | --- | --- |
   | `request` | `kind=now\|at`, `at=<s>` (for `at`), `timer=<a\|b\|c\|anim\|skip>` |
   | `timer` | `timer=<a\|b\|c>`, `deadline=<s>`, `value=<n>` (it fired: its deadline has passed at this frame) |
   | `frame` | `n=<frame number>`, `due=<s>` (earliest deadline served, or the request's time), `actual=<s>` (start of `render`), `late_ms=<f>`, `served=<a,b,...\|none>`, `coalesced=<0\|1>`, `status=<drawn\|skipped>`, `tag=<n mod 512>` |
   | `anim` | `what=<start\|end>`, `frames=<n>` (at `end`) |
   | `skip` | `n=<frame number>` (the app returned `Skipped`) |
   | `lifecycle` | `what=<resume\|suspend\|resize>`, from `on_resume`, `on_suspend`, `on_resize` |
   | `summary` | once a second in which anything happened: `drawn=<n> skipped=<n> coalesced=<n>` |

   For example: `idle t=12.500213 ev=frame n=41 due=12.500000
   actual=12.506402 late_ms=6.40 served=a coalesced=0 status=drawn
   tag=41`.

   **The checker.** `examples/android/idle_check.sh <log> --hz <rate>
   [--screencaps <dir>]` (bash and awk, no other tools) reads a captured
   log, desktop or Android, and prints `PASS` or `FAIL` with the
   offending lines for each condition of the **Done when** below. With
   `--screencaps`, a directory of `adb exec-out screencap` raw captures
   named by their `t` (the capture loop logs each capture's `t` with
   `adb shell log -t libmorph-idle "idle t=... ev=screencap file=..."`),
   it reads the frame tag's pixel from each and checks it against the
   last `status=drawn` frame logged before that `t`, allowing one frame
   in flight. `--hz` is the display's rate (`dumpsys display` on the
   phone; the Mac's display settings).

   **The rule the stagger tests.** A timer's change is drawn in the
   frame at the first vsync at or after its deadline, never later. Two
   deadlines whose first vsync is the same (both after one vsync and at
   or before the next) are drawn in that one frame: coalesced. Since a
   change cannot be shown before its deadline, deadlines closer than one
   vsync interval that straddle a vsync are two frames, one vsync apart.
   The stagger never delays a frame: the schedule wakes for the earliest
   deadline, and each frame asks again for the rest.

   **Done when**, on the Mac and on the S23 (unplugged, thermal status
   0), `idle_check.sh` reports `PASS` for each condition on a 120 s
   untouched run's log:
   - between events, about 0 frames a second (no `ev=frame` line whose
     `served` is `none` other than those following an `ev=schedule` from
     libmorph or an animation frame; no `summary` line in seconds with no
     deadline, animation or skip);
   - every timer frame's lateness is under one vsync interval plus 4 ms:
     under 12.4 ms at the S23's 120 Hz (20.7 ms if it runs at 60 Hz),
     under 20.7 ms on a 60 Hz Mac display;
   - deadlines that share a first vsync are one frame (`coalesced`
     counted, and no second frame within that interval), and over 120 s
     the timers' frames number the deadlines less the coalesced ones;
   - each animation runs at the display's rate (about 60 frames in 0.5 s
     at 120 Hz, 30 at 60 Hz, within 10%) and then stops;
   - after every `ev=skip`, and after every libmorph `ev=schedule`, a
     `status=drawn` frame follows within one vsync interval plus 4 ms;
   - the screen is never stale, the timed `Skipped` included: on the S23,
     with `--screencaps` from captures once a second, every capture's
     frame tag matches the last drawn frame (a stale screen from the
     driver cannot show in a log, which is why the tag exists);
   - rotation and background and resume are done by hand once on the
     S23, and the checker finds, after each, the `ev=lifecycle` and
     libmorph `ev=schedule` lines followed by a drawn frame, and a
     capture taken after each whose tag matches;
   - the idle battery current on the S23
     (`/sys/class/power_supply/battery/current_now`, averaged over 60 s
     between events) is recorded, beside Felt's 0.9 A.
   Logged in `out/frames/LOG.md` with a run directory per platform
   (`out/frames/YYYYMMDD_NN_idle_mac/`, `..._idle_s23/`) holding the
   captured log, the captures and the checker's output.

7. **Release libmorph 0.14.0.** `version = "0.14.0"`, tagged `v0.14.0`,
   with its `VERSIONS.md` entry in the same commit (section 7).
   **Done when:** the tag exists on the version commit.

8. **Felt adopts it (in Felt's repository, under Felt's AGENTS.md, by
   whoever works there).** Felt moves to libmorph `v0.14.0` (Felt is an
   application: manifest and lock only). In `felt-shell`:
   - the Android exception in `render` ("On Android every frame is
     drawn...") and its `cfg!(not(target_os = "android"))` test are
     removed, and so is the `!self.dirty && frame.size == self.size`
     early `Skipped`: a due frame is drawn;
   - each `self.dirty = true` becomes `ctx.request_frame()`; where no
     `ctx` is in reach, a flag is set and drained into
     `ctx.request_frame()` at the end of the hook that set it;
   - the `animating` logic in `update` becomes: while the router, the
     modals or the module animate, and for the one frame after they stop
     (the settled state), `ctx.request_frame()`;
   - the module's timers (the 2.5 s retry, countdowns, shakes) use
     `ctx.request_frame_at`;
   - while an ad break is in frame, `request_frame()` each frame; the
     under-ad path that returns `Skipped` while the GPU is busy first
     calls `request_frame()`, so it tries again at the next vsync (and is
     logged by libmorph, decision 6); the `AD_NO_FRAME` watchdog counts
     from the last frame requested during the break, since an idle
     screen now draws none.
   Felt also adds, to its ad-debug build only, an intent extra
   `skip_every` (`am start --es skip_every <n>`) that makes `render`
   return `Skipped` for every n-th due frame, for step 9.
   **Done when:** Felt's own checks pass and its scripted goldens are
   unchanged.

9. **The S23 check with Felt (in Felt's out/poker/log.md).** Felt's ad-debug build
   on the S23, unplugged, thermal status 0:
   - **Idle.** On the board, a still screen for 60 s draws close to 0
     frames (libmorph's 5 s line absent, or at most a few frames in
     total, each with its reason logged).
   - **Never stale.** After a tap, a rotation, opening and closing the
     drawer, background and resume, and pulling the notification shade,
     the screen shows the new state every time.
   - **Skipped allowed.** The same sequence with `skip_every 3`: libmorph
     logs the skips (one line per 5 s), and the screen is never stale.
   - **Battery.** The battery current at idle on the board
     (`/sys/class/power_supply/battery/current_now`, averaged over 60 s)
     is compared with the 0.9 A measured there before this change.
   - **Animating.** During the drawer's animation and a card deal, the
     frames drawn a second are those the frame cost allows, no fewer than
     before this change (compared with 20261213_02_phone_tiles), and the
     display's rate where a frame costs under one interval.
   **Done when:** each line above holds and is logged with its logcat
   excerpt; then this plan's README row says so. If a skipped frame
   leaves the screen stale, the result is logged and a strict option is
   proposed as an amendment, by Rule 2.

## 7. Version

libmorph is at **0.13.5** (libmorph-build at 0.5.10, unaffected).

`render`'s signature and `RenderStatus` do not change, and the new
methods and types are additive. The release is still **not strictly
additive**, under Rule 5.4's "behaviour a caller can observe changing":

- `update` and `render` (or `construct_frame`) are no longer called on
  every iteration. An app that animates without requesting frames, as
  every app written for 0.13 does, stops animating after its last
  requested frame.
- `update`'s `dt` is zero for the first frame after an idle wait
  (decision 7), where it was always the time since the last iteration.
- `on_audio`, `on_camera`, `on_media` and `on_disk_pressure` may be
  called between frames rather than only just before `update`.

So it bumps the minor version: **0.14.0**. libmobile 0.5.13 is
semver-compatible with 0.5.12, so Rule 5.5 adds nothing (if the owner
makes it 0.6.0, libmorph's entry also names libmobile 0.5.12 to 0.6.0 as
**Breaking**; the bump is minor either way).

The `VERSIONS.md` entry lists: **Breaking** (behaviour) frames run only
when requested or scheduled by libmorph; **Breaking** (behaviour) `dt`
after a wait; Changed: the subsystem hooks may run between frames;
Changed: `RenderStatus::Skipped` for a due frame is logged; Added:
`MorphContext::request_frame`, `request_frame_at`, `frame_requester`,
`FrameRequester`, `Instant`; Changed: libmobile 0.5.12 to 0.5.13.

## 8. Open questions

1. **`FrameRequester`.** The owner named `request_frame` and
   `request_frame_at`. Waiting with `Wait` makes a way to ask from
   another thread necessary for any app with background work (winit's
   `EventLoopProxy` is the same thing). Is `frame_requester()` wanted in
   this plan, or should apps wake the loop some other way?
2. **`dt` after a wait (decision 7).** Zero for the first frame after an
   idle wait suits animations started by an event. The alternatives are
   the true elapsed time (winit's apps measure their own) or a cap such
   as 100 ms. Which?
3. **The audio stall check wakes the loop once a second.** With output
   open (the default), the stall check (`STALL`, 1 s) needs the loop
   awake once a second while idle, with no frame drawn. Moving the check
   into the audio callback's own thread would let an idle app sleep
   fully. Worth a later plan?
4. **The frame's reasons for the app.** `FrameReason` is internal and
   logged. Should `Frame` (or the context) tell the app why a frame is
   due, for an app that redraws only part of its scene? Adding a field to
   `Frame`, whose fields are public and not `#[non_exhaustive]`, would
   itself be breaking, so it would best go in this 0.14.0 if wanted.
5. **Several desktop windows.** On macOS with feature `desktop`, the
   runner draws into the active window. Should `request_frame` redraw
   every open window of the app, or only the active one, with a
   `request_window_frame(id)` later?
6. **`web_time::Instant` in the public API.** `request_frame_at` takes
   `libmorph::Instant`, which is `std::time::Instant` everywhere but
   wasm32, where it is web_time's type. That puts web_time in Rule 5.5's
   chain for web builds. Acceptable, or should the web use a
   `Duration`-from-now variant instead?

## Amendment — 2026-12-13 01:16 EST: the owner's answers; a requested time is a deadline met at its vsync

The owner answered section 8 and added one point ("not sure if the wait
time should be exact, if it can get closer to vsync that's better and
should be seen as a deadline"). This replaces decision 2's sentence "or
when a `request_frame_at` time has passed (it then becomes a request, so
it too is paced by the platform)", decision 7, and open questions 1 to 3.

1. **A requested time is a deadline, met on its vsync.** Turning a time
   into a request only once it has passed can make a frame up to two
   vsync intervals late: the loop wakes after `t`, then waits for the
   next vsync. Instead:
   - each frame has a **target time**: when it is expected on screen. On
     Android it is libmobile's `Vsync::frame_time` plus one
     `Vsync::period` (libmobile's plan, its amendment of this time). On
     desktop and web it is the redraw's time plus the monitor's refresh
     period where winit gives one (`refresh_rate_millihertz`), else the
     redraw's time;
   - `request_frame_at(t)` is served by the first frame whose target time
     is at or after `t`;
   - to catch that frame rather than the one after it, libmorph wakes one
     refresh period before `t` (`WaitUntil(t - period)`) and requests
     the platform's redraw then. Where the period is unknown it wakes at
     `t`;
   - `Frame` gains `target: Instant` (breaking, so in 0.14.0; open
     question 4 is answered by this field and nothing more). Apps compute
     what to show from `frame.target`, not from the wall clock, so a
     change due at `t` is on the first frame shown at or after `t`, and
     no frame is wasted showing the state just before it.
   - Lateness is measured as `target - t`. It is under one refresh
     period whenever the period is known.
2. **`dt`** is the difference between this frame's target and the
   previous frame's target, capped at one refresh period (16.7 ms where
   the period is unknown) for the first frame after an idle wait. This
   replaces decision 7's zero. An animation started by an event then
   begins with a normal frame step and never jumps.
3. **`FrameRequester`** stays in this plan (open question 1). Felt's
   timers and journal writer use it.
4. **The audio stall check** (open question 3) stays as written; moving
   it to the audio thread is a later plan.
5. Open questions 5 and 6 stay open.

Step 2's host tests add: a deadline served by the frame whose target is
the first at or after it; a wake scheduled one period early; `dt` capped
after a wait. Step 6's `idle_check.sh` measures lateness as `target -
deadline` and requires it to be at or above 0 and under one period plus
4 ms.

## Amendment — 2026-12-13 01:18 EST: the break is called out in VERSIONS.md and the README

On the owner's instruction ("if missing request means the app breaks it
not only needs to be bumped but called out in VERSIONS and README"). This
adds to section 7 and to step 7 (the release).

1. **VERSIONS.md.** The 0.14.0 entry opens, before its list, with a
   paragraph headed **Breaking: frames are drawn only on request**. It
   says, in plain words:
   - an app built for 0.13 that never calls `request_frame` or
     `request_frame_at` draws once at start and on libmorph's own events
     (resize, resume, insets…), and no longer animates or updates on its
     own;
   - how to move: call `ctx.request_frame()` wherever state changes,
     `ctx.request_frame_at(t)` for timers, and from each animating frame
     to get the next; compute what to show from `frame.target`; use
     `frame_requester()` from other threads;
   - the smallest move for an app that wants the old behaviour while it
     migrates: call `ctx.request_frame()` at the end of every `render`,
     which draws every vsync as 0.13 did;
   - the other observable changes (`dt`, hooks between frames,
     `Frame::target`).
2. **README.md.** A section "Frames on request" in the usage part (before
   the decision table, per Rule 4): what draws a frame, the two calls,
   `frame.target`, the frames libmorph schedules itself, and a short
   "Moving from 0.13" box with the same smallest move. The README's
   introduction gains one sentence that libmorph draws only when asked,
   from 0.14.
3. **Step 7's Done when** adds: the VERSIONS.md paragraph and the README
   section are in the release commit (the README section is an exception
   to Rule 3.1 for this release, as the decision table is), and every
   example in `examples/` builds and animates as before under 0.14.0.

## Amendment — 2026-12-13 01:21 EST: frames on request is set on the Launch builder; continuous stays the default

The owner's instructions: the frame mode "should be set in the builder",
and "it's breaking because the behavior changed and that's important for
a library like this, not just because of the API, but an app that
already rendered should still work". This replaces the amendment of
earlier today on calling out the break (its paragraph "frames are drawn
only on request" and its smallest-move advice), and adds to sections 3,
4 and 7 and steps 2 to 4 and 7.

1. **The mode is a `Launch` setting.**

   ```rust
   #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
   pub enum Frames {
       /// A frame every vsync, as 0.13 drew: libmorph requests the next
       /// frame after each one. The default.
       #[default]
       Continuous,
       /// A frame only when the app or libmorph requests one.
       OnRequest,
   }
   impl Launch {
       pub fn frames(self, frames: Frames) -> Self;
   }
   ```

   `Continuous` runs on the same scheduler as `OnRequest`, with
   libmorph requesting the next frame at the end of every frame, so both
   get the deadline and vsync handling of this plan.
2. **Android takes the same builder:** `run_android_with::<A>(app,
   launch)`. `run_android::<A>(app)` stays, as
   `run_android_with(app, Launch::default())`; `run` and `run_with` stay
   as they are. `Launch` honours only `frames` on Android; its `window`
   is a desktop setting.
3. **`Launch` becomes `#[non_exhaustive]`,** so later settings are
   additive. It is built with `Launch::new` and `Launch::default()`.
4. **An app that already rendered still works.** Under `Continuous` it is
   called every vsync, as under 0.13. `request_frame`, `request_frame_at`
   and `ctx.frame_target()` work in both modes and do nothing harmful
   under `Continuous`. `Frame` gains no field: the target time is
   `ctx.frame_target()`, replacing `Frame::target` in the amendment of
   this morning.
5. **0.14.0 is breaking for its behaviour, called out as such.** Even
   under `Continuous`, a caller can observe:
   - the subsystem hooks (audio, camera, media, disk, memory samples)
     running between frames rather than inside them;
   - `dt` measured between frame targets;
   - a `Skipped` frame logged;
   - libmorph's own frames for events it did not handle before
     (RedrawNeeded, scale and theme changes).

   And `Launch` can no longer be built with braces. VERSIONS.md opens the
   0.14.0 entry with a paragraph headed **Breaking: the frame loop is
   rescheduled**, listing these, saying that apps drawing every frame
   keep doing so unchanged, and showing how to opt in:
   `Launch::default().frames(Frames::OnRequest)` with `request_frame`,
   `request_frame_at` and `ctx.frame_target()`.
6. **README.md**: the "Frames on request" section describes both modes,
   that `Continuous` is the default, and how to opt in. The introduction
   gains one sentence that apps can ask libmorph to draw only when
   needed.
7. **Who opts in:** the `idle` example (step 6) and Felt (step 8) use
   `Frames::OnRequest`. Every other example stays `Continuous` and must
   run exactly as before (step 3's Done when).

## Amendment — 2026-12-13 01:23 EST: Launch's window field becomes crate-private, set with a builder method

On the owner's instruction ("yes, add that amendment"), after asking why
`Launch::window` was public. Nothing outside libmorph reads it: its only
readers are `runner/winit.rs` (`start::<A>(Some(launch.window))`) and
`script.rs` (`desktop_size(launch.window)`), and every example, Felt
included, builds `Launch` with `Launch::new`. It became public with the
desktop feature (commit 12085a7) without a reader that needed it. This
replaces item 3 of the amendment before this one (`#[non_exhaustive]`)
and adds to its item 5.

1. `Launch`'s fields are `pub(crate)`:

   ```rust
   #[derive(Clone, Debug)]
   pub struct Launch {
       pub(crate) window: Window,
       pub(crate) frames: Frames,
   }
   impl Launch {
       pub const fn new(window: Window) -> Self; // frames: Continuous
       pub fn window(self, window: Window) -> Self;
       pub fn frames(self, frames: Frames) -> Self;
   }
   impl Default for Launch { /* Window::Emulated, Frames::Continuous */ }
   ```

   No getters and no `window_mut()`: a `Launch` is set up once and handed
   to `run_with` or `run_android_with`. A getter can be added later
   without breaking anything.
2. `Launch` is not marked `#[non_exhaustive]`: with no public fields it
   cannot be built with braces, and later settings are additive.
3. VERSIONS.md's 0.14.0 paragraph lists, among its breaking changes:
   "`Launch`'s `window` field is no longer public; build it with
   `Launch::new(window)` or `Launch::default().window(window)`."
4. Step 2's host tests add: `Launch::default()` is `Window::Emulated` and
   `Frames::Continuous`; `.window()` and `.frames()` set only their own
   field.

## Amendment — 2026-12-13 01:24 EST: Frames is renamed FramePacing

On the owner's instruction ("yes"), after noting that `Frames` implies a
list or a count of frames. Throughout the two amendments before this one:

- the enum `Frames` is `FramePacing`, with the same variants
  (`Continuous`, the default, and `OnRequest`);
- the builder method `Launch::frames` is `Launch::frame_pacing`;
- `Launch`'s crate-private field `frames` is `frame_pacing`.

So an app opts in with
`Launch::default().frame_pacing(FramePacing::OnRequest)`. The VERSIONS.md
paragraph, the README section and the tests use these names.

## Amendment — 2026-12-13 04:41 EST: implementation started; the document is now immutable

The owner approved the plan ("start building the libmorph frames plan in
subagent/worktree"). Implementation starts with step 1, in this commit,
which moves libmobile to 0.5.13 (`dac9fba`, tag `v0.5.13`). The document
is now immutable: it changes only on the owner's explicit instruction,
and departures are recorded in `CHANGES.md` (Rule 1.7).
