# CHANGES

Addendum log (AGENTS.md Rule 0). Entries are appended, never edited.

## 2026-10-14 12:09 EDT — Camera view and capture plan

New planned work: camera-view (a live preview as a wgpu texture) and
camera-capture (one still photo) on libmorph's public surface. They replace
the `mobile-camera` passthrough. `camera-stream` (recording) is reserved
for later. libmobile's `camera` feature is renamed to `camera-capture`,
and it gains `camera-view`: the NDK camera plus a CAMERA permission
plugin. Desktop uses nokhwa; the web uses `getUserMedia`.
Plan: `docs/design/20261014_01_CAMERA_VIEW_AND_CAPTURE_PLAN.md` (Draft),
built in the nine steps of section 9, one crate per commit.

## 2026-10-14 12:31 EDT — libmorph-build crate plan

New planned work: a `crates/libmorph-build` crate re-exporting
`libmobile::gradle` with libmorph's `links` key preset, so Android apps take
libmorph-build rather than libmobile as their build-dependency. The repository
root becomes a Cargo workspace. Plan:
`docs/design/20261014_02_LIBMORPH_BUILD_CRATE_PLAN.md` (Draft, approved),
built in the three steps of section 5.

## 2026-10-14 12:58 EDT — Shell input and lifecycle plan

New planned work: touch pressure, hover, keys (`Key`, `KeyStatus`, Android
Back routed by the app's status), a second mouse finger on desktop,
`MorphContext::exit` with exactly one `on_suspend` per exit, `data_dir`, and
`MorphApp::SRGB_SURFACE`. Needs `libmobile::android::finish`. Plan:
`docs/design/20261014_03_SHELL_INPUT_AND_LIFECYCLE_PLAN.md` (Draft), built in
the nine steps of section 9.

## 2026-10-14 13:06 EDT — Shell input and lifecycle plan, step 1: departure

Plan: `docs/design/20261014_03_SHELL_INPUT_AND_LIFECYCLE_PLAN.md`.

- Section 7: `AndroidApp::activity_as_ptr()` returns a JNI global reference
  to the Java `Activity`, not an `ANativeActivity*`. libmobile's
  `jni_util` already relies on that. Passing it to
  `ndk::native_activity::NativeActivity::from_ptr` would have been
  unsound. `libmobile::android::finish(app)` keeps the planned signature
  and behaviour, but calls `Activity.finish()` through JNI. That goes
  through a new `jni_util::with_activity`, which `with_app_class` now builds
  on. libmobile `e09eba7`.

## 2026-10-14 13:12 EDT — Shell input and lifecycle plan, steps 4–6: departures

Plan: `docs/design/20261014_03_SHELL_INPUT_AND_LIFECYCLE_PLAN.md`.

- Step 4, section 3 keys: winit's synthetic key presses (`is_synthetic`,
  sent for keys already held when the window gains focus) are skipped as
  well as repeats. Otherwise a key held while switching windows would reach
  `on_key` as a new press.
- Step 5, section 4: `KeyRouting::followup` takes `&mut self` (it shares the
  slot lookup with `pressed`). It stores one status each for Back and
  Escape, not `[(Key, KeyStatus); 2]`. The behaviour is as planned.
- Step 6, Done when: the once-per-exit rule is tested on the host without a
  GPU, in place of the planned `#[ignore]` GPU test of a whole `Shell`.
  `Shell` keeps its suspended state in a `Lifecycle` with
  `suspend()`/`resume()` returning whether the hook must run. Unit tests
  cover running → suspend → resume, exit while running, exit after
  `WindowDestroyed`, and exit after a resume. A `Shell` needs a real surface,
  which macOS test threads cannot create (winit requires the main thread).

## 2026-10-14 14:59 EDT — Scripted runs and PNG capture: new plan (Draft)

Plan: `docs/design/20261014_04_SCRIPTED_RUNS_AND_PNG_CAPTURE_PLAN.md`.

- Proposes a line-based `.morph` script format, a headless desktop runner
  that renders offscreen with a fixed frame time, PNG captures through the
  `png` 0.18.1 crate with fixed encoder settings, and a `run.json`
  manifest.
- Output goes to `--morph-out <dir>` exactly, or by default to
  `out/morph/YYYYMMDD_NN_<stem>/`, following the plan naming convention.
- Behind a new `script` feature, off by default. No existing signature
  changes; `MorphError` gains a `Script` variant.
- Section 10 lists five decisions for the owner. No implementation starts
  until the plan is approved.

Also: `.gitignore` now lists `/out`. AGENTS.md (Rule 3.5) already
described `out/` as gitignored, but the file didn't list it.

## 2026-10-14 15:04 EDT — App-requested device limits: new plan (Draft)

Plan: `docs/design/20261014_05_APP_LIMITS_REQUEST_PLAN.md`. Requested by
the owner (relayed by another session) after a Galaxy S23 compute shader hit
the downlevel limit of 4 storage buffers.

- Proposes `LimitsRequest { required, preferred }` of whole
  `wgpu::Limits`, and `MorphApp::limits(base)` with a default that keeps
  today's behaviour.
- `required` is checked against the adapter and never clamped; a failure
  is a new `GpuError::Limits` naming each field. `preferred` is clamped
  to the adapter and raised to `required` with wgpu-types' own helpers.
- `GpuError` is not `#[non_exhaustive]`, so the new variant is a public
  enum change. Section 7 asks the owner how to handle it. No implementation
  starts until the plan is approved.

## 2026-10-14 15:23 EDT — Scripted runs plan, steps 1–8: departures

Plan: `docs/design/20261014_04_SCRIPTED_RUNS_AND_PNG_CAPTURE_PLAN.md`. All
small, and none changes an existing signature.

- Section 7, additions to the public API: `Script::path()` (the file a
  script was loaded from, for `run.json`), `Script::fps()`, `DEFAULT_FPS`,
  `DEFAULT_OUT_ROOT`, `OutDir::for_script(path)`, and `Clone` on
  `ScriptRun`.
- Step 6: a missing value (`--morph-script` with nothing after it, or
  `--morph-script=`) and `--morph-out` without `--morph-script` are reported
  as a new `MorphError::InvalidOption { option, reason }`. `MorphError` is
  already `#[non_exhaustive]`. A value given to a `--morph-*` flag that takes
  none (`--morph-help=yes`) is `UnknownOption`.
- `build.rs` sets `cfg(script_runner)` for the `script` feature on native
  desktop targets, in place of repeating that condition.
- Section 3, `drag`: the intermediate points are computed in `f64`, and the
  last move is exactly `<x1> <y1>`, so round operands give round points.
- Section 3, `key`: `#` can't be written directly because it starts a
  comment; `U+0023` gives it.
- Step 4 carried `#[allow(dead_code)]` on the offscreen methods until step 5
  used them.
- Section 4.2: a failed readback (device poll, map or mapped range) is
  `ScriptError::Io` rather than a panic.
- `MorphContext::new` (crate-private) takes the `Audio` handle, so scripted
  runs pass a silent one without opening the device.
- Step 5's GPU test ran on this Mac (Apple M4, Metal), not skipped. Step 7's
  evidence is in `out/scripted-runs.md` in the worktree.

## 2026-10-15 23:29 EDT — Mac trackpad fingers as touches: plan drafted

Plan: `docs/design/20261015_01_MAC_TRACKPAD_TOUCH_PLAN.md` (Draft). The
owner asked for this through the Noble's Keep session.

- On macOS, AppKit `NSTouch` fingers, read through a local event monitor
  on winit's view, become `Touch` events with ids from `1 << 32`. Step 1
  is a trial of that route.
- A session starts at two fingers and lasts until the last finger lifts.
  One finger stays the mouse, and the mouse is held off during a session.
- `--morph-trackpad <physical|fit|off>`. `physical` places the fingers
  at phone scale around the cursor, using libdevice's planned `ppi` /
  `px_per_mm`. libdevice keeps only device facts; host input stays here.
- No public type changes. Section 8 asks the owner four questions. No
  implementation starts until the plan is approved.

## 2026-10-15 23:43 EDT — Mac trackpad touch plan, steps 1–7: departures

Plan: `docs/design/20261015_01_MAC_TRACKPAD_TOUCH_PLAN.md`. All small.

- Steps 1–4 went in one commit (be32d07). The trial's logging (step 1) is
  the `log::debug!("trackpad: …")` line in the runner. The owner's check on
  hardware is still to come.
- Section 2, monitor mask: `ScrollWheel` is left out and `SmartMagnify`
  added. `touchesMatchingPhase:inView:` is documented for gesture events
  only, and an Objective-C exception from a scroll event would abort the
  process.
- Section 2, dependencies: no `raw-window-handle` entry, since winit
  re-exports it as `winit::raw_window_handle`. objc2-foundation also
  needs `NSEnumerator` (for `NSSet::to_vec`), and objc2-app-kit needs
  `block2` (for the monitor). The lockfile resolves objc2 0.5.3, the copy
  winit already uses.
- Section 10: `MorphContext::px_per_mm()` returns `f32`, not
  `Option<f32>`. libdevice b27ba72 was pinned in the same step, and its
  `ppi` is a required field.
- `MorphOptions` no longer derives `Eq`, because `WindowScale::Factor`
  holds an `f32`.

## 2026-10-15 23:52 EDT — Mac trackpad touch plan: trial result and fix

Plan: `docs/design/20261015_01_MAC_TRACKPAD_TOUCH_PLAN.md`, steps 1, 3, 5
and 7, checked by the owner on a MacBook Pro (Apple M1, macOS 14.5).

- Step 1: the local event monitor on winit's view does receive per-finger
  `NSTouch` data, so the `class_addMethod` fallback is not needed.
- Some gesture events (magnify, rotate) carry no touches. They were being
  read as every finger lifting, so a pinch ended and restarted every few
  events. Such events are now ignored, because a lift arrives as a touch
  in the `Ended` phase (a1555a6).
- The raymarch example orbits by the centroid of all touches (0a1c025),
  and zooms with a pinch (4abb56a), for step 5's check.
- The owner confirmed: a two-finger pinch keeps two ids from `Started` to
  `Ended`; one finger still clicks and hovers; raymarch's pinch zoom
  follows the fingers; the window fits on the display, and
  `--morph-window-scale 1` gives the device size.

## 2026-10-16 08:42 EDT — Audio output device and streaming sources

Plan: `docs/design/20261016_01_AUDIO_DEVICE_AND_SOURCES_PLAN.md` (Draft).

Requested by the owner for the tower defense game, whose audio is a node
graph rendered by the app. libmorph keeps owning the cpal stream and adds
streaming sources (`Audio::add_source`, `remove_source`, `format`), mixed
with the `Sound` voices. A new `audio-cpal` feature re-exports cpal and
exposes the output device, with passthroughs for cpal's host backends. The
stream is also paused in winit's `suspended`. Waiting for the owner's
approval before implementation.

## 2026-10-16 09:16 EDT — Rule 5: versions and tags

- Owner's instruction (2026-10-16): apply libcontrols' versioning rules,
  recorded here rather than in a plan. AGENTS.md gains Rule 5: the version
  commit is tagged, `VERSIONS.md` lists the public API changes of each
  version, `0.x` bumps the minor version for anything not strictly
  additive and the patch version otherwise, and incompatible bumps of a
  dependency propagate up. libmobile adopted the same rules (its
  `9b36728`, released as 0.1.1).
- libmorph and libmorph-build are versioned separately, tagged
  `v<version>` and `libmorph-build-v<version>`.
- `VERSIONS.md` starts with both crates' 0.1.0, recorded retroactively,
  and the tags `v0.1.0` (`9bf131f`) and `libmorph-build-v0.1.0`
  (`933c5be`) are added.
- The audio plan (`docs/design/20261016_01_AUDIO_DEVICE_AND_SOURCES_PLAN.md`)
  is released as libmorph 0.2.0: besides its additions, the desktop and web
  stream now pauses in winit's `suspended`, which a caller can observe
  (Rule 5.4). libmorph-build is unchanged at 0.1.0; libmobile 0.1.1 is
  compatible with 0.1.0.

## 2026-10-16 13:20 EDT — Persistent pipeline cache

Plan: `docs/design/20261016_02_PIPELINE_CACHE_PLAN.md` (Draft).

Requested by the owner for the tower defense game, which spends about
0.9 s compiling one compute pipeline on every launch on a Galaxy S23.
libmorph will request wgpu's `PIPELINE_CACHE` on Android with Vulkan,
keep the cache's data under `<data_dir>/libmorph/`, offer it as
`ctx.pipeline_cache()`, and save it after `init`, on suspend and on
exit. Waiting for the owner's approval before implementation.

## 2026-10-20 00:06 EDT — Persistent pipeline cache approved and built

Plan: `docs/design/20261016_02_PIPELINE_CACHE_PLAN.md` (In implementation).

The owner approved the plan with section 8's recommendations (no
opt-out switch, no desktop Vulkan cache, cache growth accepted). Steps 1
to 3 are built: `Gpu::new` requests `PIPELINE_CACHE` from the Android
runner, `src/pipeline_cache.rs` loads and saves the data, and
`MorphContext::pipeline_cache()` offers it. Step 4, the trial on the S23,
follows in the game. To be released as libmorph 0.2.1 (strictly additive).

## 2026-10-20 00:14 EDT — Persistent pipeline cache: the trial on the S23

Plan: `docs/design/20261016_02_PIPELINE_CACHE_PLAN.md`, step 4.

The tower defense game, on libmorph 0.2.1, builds every pipeline through
`ctx.pipeline_cache()`. On the owner's Galaxy S23 (Adreno 740, Vulkan),
unlocked: the second launch logged `pipeline cache: loaded 627724 bytes`,
and its slowest pipeline (a raymarched render pipeline, on a worker
thread) was built in 34 ms, from 1247–1309 ms without the cache. The file
is `files/libmorph/wgpu_pipeline_cache_vulkan_20803_1124403713.bin`.

## 2026-10-22 06:50 EDT — Audio capture and the audio_setup hook

Plan: `docs/design/20261022_01_AUDIO_CAPTURE_PLAN.md` (Draft).

Requested by the owner, with the instruction to implement it in a
worktree. A new `MorphApp::audio_setup` hook, called before audio is
opened, asks for a capture stream on the default input device and can
turn the output off. Captured blocks are handed to sinks
(`Audio::add_sink`) on the audio input thread, with a frame count and a
capture time, and the input stream pauses with the app. An
`audiocapture` example writes one `.au` file per second, named by
Unix milliseconds, and logs each name. Built on the `audio-capture`
branch; to be released as libmorph 0.2.2 (strictly additive).

## 2026-10-22 06:58 EDT — Audio capture: the example on Android

Plan: `docs/design/20261022_01_AUDIO_CAPTURE_PLAN.md` (In implementation),
amended for step 4.

The owner asked for the `audiocapture` example on the Galaxy S23. libmorph
had no Android example, so a cdylib crate under `examples/android/` wraps
it, with a build script in the manner of libmobile's. libmobile only puts
permissions in the manifest and cannot request one at runtime, so the
script grants `RECORD_AUDIO` with `adb`; a runtime request belongs in a
libmobile plan. Small departure in section 7: each file's Unix time is
anchored when the sink receives its first block (wall clock minus that
block's `time`), not when the sink is added, because `time` counts from
the stream's first block, which comes before the sink is added.

## 2026-10-22 07:03 EDT — Audio capture: the trial on the S23

Plan: `docs/design/20261022_01_AUDIO_CAPTURE_PLAN.md`, step 4.

`examples/android/build.sh audiocapture --install` on the owner's Galaxy
S23 Ultra (SM-S918U). The input stream opened at 48000 Hz, 2 channels
(`dumpsys audio`: source `VOICE_RECOGNITION`, client format float, not
silenced). It wrote one 1 s file a second to
`files/audiocapture/<unix ms>.au`, and each name was logged. Of 59
files pulled to `out/audiocapture/s23/`, those written while the app
was in front hold sound (peaks 0.008–0.10). Those written while it was
behind Recents are all zeros: the audio policy moved the recording to
the background (`setAppState(portId:6828, state:2)`), and Android
silences the input instead of stopping it. Not yet checked: the owner
listening to the files.

No permission prompt appeared: `build.sh` grants `RECORD_AUDIO` with
`adb shell pm grant`. The owner noted that a real request needs a Kotlin
plugin in libmobile (2026-10-22).

## 2026-10-22 07:05 EDT — Audio capture: asking for RECORD_AUDIO

Plan: `docs/design/20261022_01_AUDIO_CAPTURE_PLAN.md` (In implementation),
amended for step 5.

Agreed with the owner: on Android, libmorph asks for `RECORD_AUDIO`
when the app sets `AudioSetup::capture` and the permission is not
granted, through libmobile's new runtime permission request (libmobile
`docs/design/20261022_01_RUNTIME_PERMISSIONS_PLAN.md`, Draft). The
capture stream then opens after `init`, so a new
`MorphApp::on_capture_ready` hook says when it is ready, and sinks added
earlier are kept until then. Waits for libmobile 0.1.2.

## 2026-10-22 07:18 EDT — Audio capture: asking for RECORD_AUDIO and the spectrogram on the S23

Plan: `docs/design/20261022_01_AUDIO_CAPTURE_PLAN.md`, steps 5 and 6.

Built against libmobile's `runtime-permissions` branch through a local
patch; libmorph's `Cargo.lock` still names libmobile 0.1.1 from GitHub, so
the branch builds only with the patch until libmobile is pushed.

On the owner's Galaxy S23 Ultra, with `RECORD_AUDIO` revoked, launching
the example showed "Allow libmorph audiocapture to record audio?". A
reinstall while the dialog was up interrupted the request, which arrived
as denied: libmorph logged `audio capture: RECORD_AUDIO denied` and the
screen stayed red. On the next launch the owner allowed it (07:15:48), the
capture stream opened 266 ms later, `on_capture_ready` added the sinks,
and one file a second followed. The owner saw the spectrogram and was
satisfied ("this looks good"). The owner also decided against the
plasma view ("we don't need it").

Not yet checked: an explicit "Don't allow" in this app, the spectrogram
on the desktop, and the owner listening to the files (steps 4 and 6).

A hazard found on the way, for libmobile: when the libmobile copy changes
(here the patched one replaced the git one), its `OUT_DIR` and so the
staged Kotlin source root move, and Gradle's incremental Kotlin compile
then fails with "Unresolved reference 'WindowInsetsPlugin'" until
`gradle clean`.

## 2026-10-22 07:24 EDT — Audio capture: modes on Android

Plan: `docs/design/20261022_01_AUDIO_CAPTURE_PLAN.md` (In implementation),
amended for step 7.

Agreed with the owner: `AudioSetup::capture_mode` and
`Audio::set_capture_mode` choose Android's AAudio input preset (generic,
camcorder, voice recognition, voice communication, unprocessed, voice
performance). cpal cannot set one, so on Android libmorph opens the
capture stream itself through the NDK's AAudio, which libmobile already
links; output stays on cpal. A first step towards the owner's eventual
full-duplex speech-to-text and text-to-speech, which is not in this plan.

## 2026-10-22 07:32 EDT — Audio capture: modes on the S23

Plan: `docs/design/20261022_01_AUDIO_CAPTURE_PLAN.md`, step 7.

Built against libmobile's `runtime-permissions` branch, whose `cpal`
feature also enables `ndk/api-level-28`: ndk 0.9 gates input presets
behind it (libmobile `CHANGES.md`).

On the owner's Galaxy S23 Ultra, a tap cycled the example through every
mode. Each was granted as asked, and `Default` was granted as
`VoiceRecognition`. `dumpsys audio` showed the matching source each
time: `MIC` (Generic), `CAMCORDER`, `VOICE_RECOGNITION`,
`VOICE_COMMUNICATION`, `UNPROCESSED` and `VOICE_PERFORMANCE`. Files
kept arriving across every switch, named `<unix ms>_<mode>.au`. In a
quiet room, one file per mode measured from -66.6 dBFS RMS (Unprocessed)
to -45.1 dBFS (Camcorder). The files were taken seconds apart, so this
only suggests the processing differs.

Departure from the amendment's wording: the example cycles through the
modes it asked for, not the granted ones; otherwise `Default`, granted as
`VoiceRecognition`, skipped `Generic` and `Camcorder`. The first
reinstall in this trial showed the permission dialog again, as an earlier
grant had not survived it. After "While using the app", it survived
`adb install -r`.

## 2026-10-22 07:53 EDT — Runtime permissions for apps

Plan: `docs/design/20261022_02_APP_PERMISSIONS_PLAN.md` (Draft).

On the owner's instruction, to be implemented now. Apps can ask for any
runtime permission through `MorphContext` and get the answer in a new
`on_permissions` hook. The Android runner matches answers to requests by
the ids libmobile now returns, so libmorph's own `RECORD_AUDIO` request
for capture can no longer take an app's answer. Depends on the amended
libmobile permissions plan. To be released with audio capture as 0.2.2.

## 2026-10-22 08:15 EDT — Audio capture: Android through libmobile

Plan: `docs/design/20261022_01_AUDIO_CAPTURE_PLAN.md` (In implementation),
amended for step 8.

libmorph's Android capture had opened AAudio streams itself. On the owner's
direction that code moved to libmobile as `android::CaptureStream`
(libmobile `docs/design/20261022_02_AUDIO_CAPTURE_PLAN.md`), and libmorph
now wraps it. Nothing changes for apps. On the owner's S23, libmobile's
own `audiocapture` example asked for the microphone, recorded at 48 kHz
stereo once allowed, and switched to `Generic` and `Camcorder` on taps.

## 2026-10-22 08:16 EDT — Audio capture through libmobile on the S23

Plan: `docs/design/20261022_01_AUDIO_CAPTURE_PLAN.md`, step 8.

With capture opened through libmobile's `CaptureStream`, the example on the
owner's Galaxy S23 Ultra cycled through every mode on taps. Each was
granted as asked, and `dumpsys audio` showed the matching source: `MIC`,
`CAMCORDER`, `VOICE_RECOGNITION`, `VOICE_COMMUNICATION`, `UNPROCESSED`,
`VOICE_PERFORMANCE`. 24 files were written across the switches.
`src/audio.rs` has no `ndk::audio` and no `unsafe`.

## 2026-10-22 08:28 EDT — Released: libmorph 0.3.0 and libmorph-build 0.2.0

Plans: `docs/design/20261022_01_AUDIO_CAPTURE_PLAN.md` and
`docs/design/20261022_02_APP_PERMISSIONS_PLAN.md` (both In implementation).

The owner asked for the work to be merged with proper versioning. The plans
and earlier entries said 0.2.2, but libmobile was released as 0.2.0, not
0.1.2: its `cpal` feature now needs Android 9. By Rule 5.5 that makes
libmorph 0.3.0 (tag `v0.3.0`) and libmorph-build 0.2.0 (tag
`libmorph-build-v0.2.0`), both resolving libmobile `d7ab0c1` (tag
`v0.2.0`) from GitHub. libmorph's own changes are additive.

Left open in the plans, so neither is Implemented yet: on the S23, an
explicit "Don't allow" twice (the Settings message), and the owner
listening to the files; on the desktop, the spectrogram with a live
microphone.

## 2026-10-22 08:30 EDT — Platform layering: libmobile first

Owner's rule (2026-10-22), recorded here rather than in a plan: Android
platform features are built in libmobile first, with an example there, and
libmorph wraps them. It follows the move of libmorph's AAudio capture code
into libmobile's `CaptureStream`. AGENTS.md gains "Platform Layering
(libmobile first)", and the README's Android section explains it.

## 2026-10-22 18:19 EDT — Secure store (proposed)

Plan: `docs/design/20261022_03_SECURE_STORE_PLAN.md` (Draft), with
libmobile's `docs/design/20261022_03_SECURE_STORE_PLAN.md`, which comes
first. Requested by the handlr session with the owner's approval, for the
companion app's Noise key and server record. Proposed only. Nothing is
implemented until the owner approves, and the desktop backend is an
open question there.

## 2026-10-22 19:04 EDT — Opaque keys in the secure store (proposed)

Plan: `docs/design/20261022_04_OPAQUE_KEYS_PLAN.md` (Draft), which builds
on `20261022_03_SECURE_STORE_PLAN.md`. The owner asked for keys that can
be generated and validated without being read: the key logic stays in
an adapter (a black box such as handlr's Noise adapter) that is passed to
the store. The store is generic over the adapter's private type `K` and
public type `P`, and seals `K` under names the blob API refuses. A
token only libmorph can make keeps sealing in the store's hands.
libmobile is unchanged.

## 2026-10-22 19:08 EDT — Secure store: the desktop backends move to libdevice

Plans: `docs/design/20261022_03_SECURE_STORE_PLAN.md` (In implementation)
and `docs/design/20261022_04_OPAQUE_KEYS_PLAN.md` (Draft, amendment "a key
store of its own").

This departs from the secure-store plan, section 3. Its macOS Keychain
and memory backends, built on libmorph's unpushed `secure-store` branch,
move to libdevice behind a `secure-store` feature, with the same API as
libmobile's store. libmorph's `SecureStore` then wraps libdevice on the
desktop as it wraps libmobile on Android. The owner agreed (2026-10-22)
that both crates need wrapped implementations with the same API.
libmorph's public API for the store does not change. The work is a step
of the opaque keys plan.

## 2026-10-22 19:55 EDT — Key store for keying material (proposed); opaque keys plan superseded

Plan: `docs/design/20261022_05_KEY_STORE_PLAN.md` (Draft), superseding
`20261022_04_OPAQUE_KEYS_PLAN.md`, libmobile's key store plan and the key
half of libdevice's plan. Based on the owner's engine sketch and the review
of it:
- one engine file, identical in libmobile and libdevice, over a per-platform
  `Vault`;
- `with_key` lends the key for one call, without holding the lock;
- the flags are enforced by the platform, and the app-unlock flag is
  refused until it exists;
- libmorph re-exports the platform's engine instead of bridging.

handlr's Noise adapter does its static DH inside `with_key`, so snow never
holds the private key.

## 2026-10-22 20:31 EDT — Key store plan consolidated; implementation next

Plan: `docs/design/20261022_06_KEY_STORE_PLAN.md` (Draft), superseding
`20261022_05_KEY_STORE_PLAN.md`. It is one document drafted from plan 05
and its amendments, reviewed, and adjusted:
- `Public` keeps its bounds;
- the engine and memory vault build on every host;
- the concurrent-migration test is runnable.

The owner said it is ready to build. The Android blob store moves to the
Application context with it, because the two stores share
`SecureStorePlugin`.

## 2026-10-22 20:36 EDT — Secure store: Android without an app clone

Plans: `docs/design/20261022_03_SECURE_STORE_PLAN.md` (In implementation),
and `docs/design/20261022_06_KEY_STORE_PLAN.md`, step 2.

A departure from the secure-store plan, which had the Android backend hold
an `AndroidApp` clone. libmobile's blob store now uses the Application
from `ndk-context` and takes no app, so libmorph's backend holds nothing.
On the S23 Ultra, the Android `securestore` example reports
`AndroidStrongBox` and counts launch 3 after the earlier two.

## 2026-10-22 20:52 EDT — Secure store: desktop backends from libdevice

Plans: `docs/design/20261022_03_SECURE_STORE_PLAN.md` (In implementation),
and `docs/design/20261022_06_KEY_STORE_PLAN.md`, step 7.

As recorded earlier (the desktop backends move to libdevice), libmorph's
`SecureStore` now wraps libdevice's `secure_store` for the macOS
Keychain and the scripted runs' memory store. libmorph no longer depends
on `security-framework`.

The key store is in: `libmorph::key_store` and `ctx.key_store()`. On the
owner's S23 Ultra, the Android `securestore` example generated key
`device` in namespace `libmorph.securestore`, and loaded the same
fingerprint after a force-stop.

## 2026-10-22 21:09 EDT — The key store checked on macOS

Plan: `docs/design/20261022_06_KEY_STORE_PLAN.md`, step 7.

The owner ran the `securestore` example twice from a Terminal on the Mac
mini (Apple M4):
- run 1: `key device: f26e6d8ecc648479 (generated)`, `kept in
  MacKeychain`, `launch 1`, and the `unlocked-only` blob written and
  read;
- run 2: the same fingerprint `(loaded)` and `launch 2`.

So with this, libmorph's key store and secure store keep their values
across relaunches on both the S23 Ultra and macOS. The first run also
logged a cpal "buffer underrun or overrun" from the audio output at
startup, which is unrelated to the store.

## 2026-10-22 21:13 EDT — Released libmorph 0.3.1 and libmorph-build 0.2.1

Plans: `docs/design/20261022_03_SECURE_STORE_PLAN.md` and
`docs/design/20261022_06_KEY_STORE_PLAN.md` (both Implemented).

On the owner's word, the `secure-store` branches were merged and released
in order:
1. libmobile 0.2.1 (`b3bf43e`, tag `v0.2.1`);
2. libdevice 0.1.1 (`b46963b`, tag `v0.1.1`), its first release under the
   critical rules;
3. libmorph 0.3.1 (tag `v0.3.1`) and libmorph-build 0.2.1 (tag
   `libmorph-build-v0.2.1`).

`Cargo.lock` was resolved against the pushed crates with the local patch
moved aside. Next, the handlr session gets the revision to pin.

## 2026-10-22 23:01 EDT — Opening the app from a URL scheme (proposed)

Plan: `docs/design/20261022_07_URL_SCHEMES_PLAN.md` (Draft). Requested by
the handlr session with the owner's approval, for `handlr://…/pair#…`
pairing links scanned or tapped on the phone.
- libmobile gains `Project::url_scheme` for the manifest's intent
  filters, and stops logging intents in full: it currently logs the whole
  URL, which would leak the pairing secret.
- libmorph gains `MorphApp::on_open_url` over libmobile's existing intent
  bridge.
- macOS needs an app bundle and is deferred.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-22 23:30 EDT — Opening the app from a URL scheme (approved)

Plan: `docs/design/20261022_07_URL_SCHEMES_PLAN.md` (Draft, approved).
The owner approved it with its libmobile part, which is now libmobile's
`docs/design/20261022_05_URL_SCHEMES_PLAN.md`. No Cargo feature. The
launch mode question waits for the S23 check; macOS stays open.

## 2026-10-22 23:30 EDT — URL schemes: implemented in libmobile, wrapped here

Plan: `docs/design/20261022_07_URL_SCHEMES_PLAN.md`. On the owner's
instruction, an amendment records that the schemes and the log redaction
are implemented in libmobile (its `docs/design/20261022_05_URL_SCHEMES_PLAN.md`),
and libmorph only wraps them with `on_open_url`, the `open` script
command and the `urlopen` example.

## 2026-10-23 01:24 EDT — Foreground service and system events (proposed)

Plan: `docs/design/20261023_01_FOREGROUND_SERVICE_PLAN.md` (Draft).
Requested by the handlr session on the owner's instruction: the companion
app's link to the daemon closes about 7 seconds after the app is
backgrounded, because of the cached-app freezer.
- libmobile would generate a foreground service from the app's build
  script, with Rust control from any thread, and add a runtime-agnostic
  stream of system events that keeps working while the UI is paused.
- libmorph wraps both.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-23 18:04 EDT — URL schemes: `#` on an `open` line

Plan: `docs/design/20261022_07_URL_SCHEMES_PLAN.md`, step 4 (`319e16c`).
A small departure needed to make the step work. In scripts, `#` to the
end of a line is a comment, which would cut a URL's fragment, and
pairing links carry their secret there. On a line whose first word is
`open`, `#` is part of the URL, and the line has no comment. Other
lines are unchanged.

## 2026-10-23 18:10 EDT — URL schemes on the S23 (libmorph)

Plan: `docs/design/20261022_07_URL_SCHEMES_PLAN.md`, step 5
(`228d2df`, `801ae00`), on the owner's S23 Ultra with the `urlopen`
example:
- `am start -a android.intent.action.VIEW -d 'libmorph-urlopen://a/b#secret'`
  cold-started it (`LaunchState: COLD`). The app logged `waiting for a
  link` from `init` and then, once, `opened with
  libmorph-urlopen://a/b<redacted>`;
- a link sent while the app was in front, and one sent after Home, were
  each logged once (`is_new=true`), with one activity in one task
  (`t5017`);
- `secret` appeared in logcat only in adbd's and the system's records of
  the command, never from the app.

Waiting on the owner: scanning a QR code of a `libmorph-urlopen://` URL
with the Samsung camera.

## 2026-10-23 18:13 EDT — URL schemes: the camera check passed on the owner's word

Plan: `docs/design/20261022_07_URL_SCHEMES_PLAN.md`, step 5. Scanning a
QR code of `libmorph-urlopen://camera-scan/qr#secret` with the camera
app (Google Lens) on the S23 started no intent. The owner: "it should work
if the scheme is registered. let's just pass as is, I'll test it with
handlr". Step 5 is passed as is; the camera check moves to handlr.

## 2026-10-23 18:14 EDT — Released libmorph 0.3.2 and libmorph-build 0.2.2

Plan: `docs/design/20261022_07_URL_SCHEMES_PLAN.md` (Implemented). On
the owner's word ("build next release"): libmorph 0.3.2 (`1b3d7d8`, tag
`v0.3.2`) with `on_open_url` and `open <url>`, and libmorph-build
0.2.2 (tag `libmorph-build-v0.2.2`), both taking libmobile 0.2.2.
`Cargo.lock` was resolved with the local patch moved aside.

## 2026-10-23 18:18 EDT — Foreground service approved, built in libmobile first

Plan: `docs/design/20261023_01_FOREGROUND_SERVICE_PLAN.md` (Draft,
approved). The owner approved it with libmobile's
`docs/design/20261023_01_FOREGROUND_SERVICE_PLAN.md`, which now carries
the service, its Termux-style notification controls and the system
events. libmorph only wraps them, after libmobile 0.2.3. No background
microphone: Android stops input when the app is hidden.

## 2026-10-23 21:59 EDT — Opening a link in another app (proposed)

Plan: `docs/design/20261023_02_OPEN_LINK_PLAN.md` (Draft). Requested by the handlr
session for repowiki links in its agent view: an outbound call that opens
an http or https URL in the browser. libmobile builds it for Android,
libdevice for the Mac, and libmorph wraps both as
`MorphContext::open_link`.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-23 22:02 EDT — Plans approved

The owner approved, on 2026-10-23 ("approve plans"), with the
recommended answers:
- `docs/design/20261023_02_OPEN_LINK_PLAN.md`: `MorphContext::open_link`,
  after libmobile's and libdevice's releases.

## 2026-10-23 23:30 EDT — App storage directories (proposed)

Plan: `docs/design/20261023_03_APP_STORAGE_PLAN.md` (Draft). On the owner's request, relayed by the
handlr session: "libmorph should provide a persistent storage location on
all platforms, with mkdir_all". libmobile gives Android's files and cache
directories, libdevice the desktop paths by app id, and libmorph creates
them before `init` as `MorphContext::storage_dir()` and `cache_dir()`.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-23 23:30 EDT — App storage: `data_dir()` itself becomes cross-platform

Plan: `docs/design/20261023_03_APP_STORAGE_PLAN.md` (Draft). The owner's
correction, relayed by the handlr session: `data_dir()` was meant to be
cross-platform. An amendment drops `storage_dir()`; `data_dir()` keeps
its signature and is `Some` on every host with a filesystem, created
before `init`. The release becomes libmorph 0.4.0.

## 2026-10-23 23:32 EDT — App storage approved

The owner approved the app storage plans in libmobile, libdevice and
libmorph ("approved plan and start"): `data_dir()` on every host with a
filesystem, `Option` kept for the web, a new `MorphApp::APP_ID`, and a
new `cache_dir()`. libmobile and libdevice are built first.

## 2026-10-24 12:17 EDT — Memory pressure (approved)

Plan: `docs/design/20261024_01_MEMORY_PRESSURE_PLAN.md` (Draft, approved). Requested by handlr on the
owner's instruction, and approved by the owner ("approve them, the new
hook in stages"): libmorph's `on_low_memory` first, over libmobile's
existing `MobileEvent::LowMemory`; then libmobile's
`MobileEvent::TrimMemory(TrimLevel)` and libmorph's `on_trim_memory`.

## 2026-10-24 12:27 EDT — Foreground service wrapper: `MorphApp::on_service` approved; implementation starts

Plan: `docs/design/20261023_01_FOREGROUND_SERVICE_PLAN.md`, section 5 and
step 5, as replaced by its amendment "approved; implemented in libmobile,
wrapped here", over libmobile 0.2.3 (its plans
`20261023_01_FOREGROUND_SERVICE_PLAN.md` and
`20261023_02_BATTERY_EXEMPTION_PLAN.md`).

- **The new hook, approved.** The owner approved, on 2026-10-24
  ("approve them, the new hook in stages"), a new defaulted hook
  `MorphApp::on_service(&mut self, ctx: &mut MorphContext, event:
  &ServiceEvent)`. It delivers libmobile's `MobileEvent::Service` on the
  main loop (Exit, the app's buttons, wake-lock changes, `Started`,
  `Stopped`, `Failed` and the rest), after `init` and whether or not the
  app is suspended. Android with `mobile-foreground-service` only.
- **Names, as the plans give them.** `libmorph::service` (`start`,
  `update`, `update_text`, `stop`, `is_running`, `set_wake_lock`,
  `wake_lock_held`, `ServiceOptions`, `ServiceType`, `Controls`,
  `ControlLabels`, `NotificationContent`, `NotificationAction`,
  `LockScreenVisibility`, `ServiceError`, `ServiceEvent`, `MAX_ACTIONS`),
  `libmorph::battery` (the name libmobile's battery plan gives the
  wrapper; its calls, `BatteryState`, `Page`, `BatteryError`) and
  `libmorph::system_events` (`subscribe`, `Events`, `current`,
  `SystemState`, `SystemEvent`, `NetworkInfo`, `Transport`, and
  `subscribe_tokio` under `tokio`). All are libmorph's own types, the
  same with or without features, with libmobile's `new` constructors.
- **Off Android:** `service::start` is `ServiceError::Unsupported` and the
  other service calls do nothing (`Ok`, `false`); every battery call is
  `BatteryError::Unsupported`. On Android without
  `mobile-foreground-service`, `start` is `NotDeclared` (the build cannot
  have declared the service), and the battery calls without
  `mobile-battery` are `Unsupported`.
- **The desktop stream** reports `Visible(true)` and `Visible(false)` from
  winit's `resumed` and `suspended`: the plan's `Foreground`, which the
  review amendment renamed `Visible`. Nothing else, as section 5 says.

## 2026-10-24 12:32 EDT — Foreground service: the example's host comes from a link

Plan: `docs/design/20261023_01_FOREGROUND_SERVICE_PLAN.md`, step 5 (the
`background` example "as in step 3", whose host is an intent extra,
`--es host <ip:port>`). libmorph gives an app no intent extras, only
`on_open_url` for links with its schemes, and adding an extras API is
outside this plan. So the Android example declares the scheme
`libmorph-background` and takes the host from
`am start -a android.intent.action.VIEW -d libmorph-background://<ip:port>`;
on the desktop it is the first argument. No public API changes.

## 2026-10-24 12:44 EDT — Foreground service wrapper: checked on the S23

Plan: `docs/design/20261023_01_FOREGROUND_SERVICE_PLAN.md`, step 5. The
`background` example (`0a667ca`) on the owner's Galaxy S23 Ultra
(Android 16, `BP2A.250605.031.A3.S918USQS7EZCI`), unlocked, on
cellular with Tailscale, so the host was the Mac's tailnet address
(`nc -lk 7999` on the Mac; its LAN address was not reachable from the
phone). The owner was using the phone at the same time (Termux in front).

- **Passed: start, notification, events.** `init` asked for
  `POST_NOTIFICATIONS` (answered Allow on the phone), then
  `background: start: Ok(())`, `libmobile: service Started`,
  `background: on_service Started` (the new hook) and
  `system event Service(Started)`. The first subscription logged
  `SystemState { visible: Some(true), focused: Some(true), ..,
  device_idle: Some(false), battery_exemption: Some(false) }` and
  `Network(Some(NetworkInfo { validated: true, metered: true, transport:
  Vpn }))`; `Visible` and `Focused` followed each switch.
  `battery Ok(BatteryState { ignoring_optimizations: false,
  background_restricted: false, manufacturer: "samsung" })`.
  `dumpsys notification --noredact`: `flags=ONGOING_EVENT|ONLY_ALERT_ONCE|NO_CLEAR|FOREGROUND_SERVICE`,
  `actions={ [0] "Exit", [1] "Acquire wake lock", [2] "Ping" }`,
  `android.text=String (8 lines sent to 100.103.47.86:7999)`.
- **Passed: a 3-minute background run.** In the background from
  12:39:45 (`on_suspend`, `Visible(false)`), lines 1 to 8 arrived at
  the Mac 30 s apart (`line 1 at 1792859965` … `line 8 at 1792860176`),
  the process alive throughout. The screen stayed on (the owner's), so
  the screen-off and 10-minute part of step 5's **Done when** is not
  checked.
- **Seen: a swipe from Recents.** The first run was swiped away at
  12:35:12: `main loop exit`, then `libmobile: service Stopped` and
  `system event Service(Stopped)`, and the process was gone, as the
  default `stopWithTask="true"` intends. `on_service` did not hear
  `Stopped`, since the main loop had already ended.
- **Not checked: Ping, Exit and the wake-lock button.** The owner was
  using the phone, so no taps were sent to the notification shade; the
  buttons are listed above, and these checks need the owner's hands.

The example was force-stopped afterwards; `POST_NOTIFICATIONS` stays
granted to it, as answered on the phone.

## 2026-10-24 12:50 EDT — Open link: the web cuts the opener after `window.open`

Plan: `docs/design/20261023_02_OPEN_LINK_PLAN.md`, step 1 (section 1's
web bullet: `window.open(url, "_blank", "noopener")`, a blocked pop-up,
`None`, being `Platform("blocked")`). With `noopener` in the
features string, `window.open` returns null even when the tab opens, so
every call would read as blocked. libmorph calls
`window.open(url, "_blank")` and sets the returned window's `opener`
to null, which cuts the opener as `noopener` does and keeps `None`
meaning blocked. The check before it is the same as on every host.

Also: the commit implementing step 1 (`1e32d90`) left out the
`Cargo.lock` lines for libdevice's `open-link` dependencies, which
`8734d4b` adds; nothing between them ran with the lock missing them.

## 2026-10-24 12:59 EDT — Open link: checked on the Mac, the S23 and in a scripted run

Plan: `docs/design/20261023_02_OPEN_LINK_PLAN.md`, step 2, with the
`urlopen` example (`3acaed1`).

- **Scripted run: passed.** `cargo run --example urlopen --features script
  -- --morph-script examples/scripts/urlopen.morph`: the final `tap` logged
  `libmorph: script: open link https://example.com/` and
  `urlopen: open_link https://example.com/: Ok`, and no browser opened.
  `tests/open_link.rs` checks the same with a query and fragment
  (`Ok`, nothing opened) and `javascript:` and `file:` links
  (`BadUrl`).
- **Mac: passed.** No synthetic click reaches the window (posted
  `CGEvent`s are dropped without Accessibility access), so the example's
  `--open-link` called `ctx.open_link` from `init` in a real window:
  `urlopen: open_link https://example.com/: Ok` at 12:52:18, and the
  system log shows the default browser taking it at the same moment:
  `Safari[40729] Navigation: Open URL from AppleEvent`,
  `Going to URL from external application` (12:52:18.131).
- **S23: passed.** `adb shell input tap 540 1500` in the example:
  `urlopen: open_link https://example.com/: Ok`, and Chrome came to the
  front with `Intent { act=android.intent.action.VIEW
  dat=https://example.com/ … cmp=com.android.chrome/org.chromium.chrome.browser.ChromeTabbedActivity }`.
  Back closed the tab, and the example was force-stopped.
- **Agreement:** `cargo test --features mobile --lib link` on macOS runs
  `libmobile_and_libdevice_agree` (libmobile's, libdevice's and libmorph's
  `check_link` on 10 good and 30 bad links): passed. Without `mobile`,
  `libdevice_agrees` runs on every macOS build.

## 2026-10-24 13:03 EDT — App storage: checked on the Mac, the S23 and in scripted runs

Plan: `docs/design/20261023_03_APP_STORAGE_PLAN.md`, step 2, with the
`background` example (`27a9d3d`), which counts its launches in
`data_dir()/launches` (`APP_ID = "dev.highbay.libmorph.example.background"`).
The plan names `securestore` or a new `storage` example; the counter
went into `background` instead, which already had an Android crate.

- **Mac: passed.** Two runs of `target/debug/examples/background`, each
  stopped after start: `background: launch 1 (/Users/tmeade/Library/Application Support/dev.highbay.libmorph.example.background)`,
  then `background: launch 2 (…)`, and `launches` held `2`;
  `cache_dir Some("/Users/tmeade/Library/Caches/dev.highbay.libmorph.example.background")`.
  Neither directory existed before the first run. Both were removed after
  the check. The same runs logged `start: Err(Unsupported)`,
  `battery Err(Unsupported)` and `SystemState { visible: Some(true), .. }`
  (the desktop stream, from winit's `resumed`), which item 1 needed.
- **S23: passed.** Launched, then `am force-stop`, twice:
  `background: launch 1 (/data/user/0/dev.highbay.libmorph.example.background/files)`
  and `background: launch 2 (…)`; `run-as … cat files/launches` gave
  `1` then `2`; `cache_dir Some("/data/user/0/dev.highbay.libmorph.example.background/cache")`.
  The pipeline cache's `files/libmorph/` is where it was.
- **Scripted runs: passed.** `tests/storage.rs` runs the same script
  twice into one `OutDir::Exact`: both times `init` saw `Some(<out>/storage)`
  and `Some(<out>/cache)`, existing and empty, though the first run left a
  file in each.

## 2026-10-24 13:03 EDT — The device's vendor, make and model (proposed)

Plan: `docs/design/20261024_02_DEVICE_INFO_PLAN.md` (Draft). On the owner's request,
relayed by the handlr session: "does not expose private identifiers just
vendor, make and model". libmobile reads `Build.MANUFACTURER`, `BRAND`
and `MODEL` only; libmorph wraps them as `MorphContext::hardware()`.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-24 13:06 EDT — Memory pressure, stage 1: checked; `am send-trim-memory` does not reach `on_low_memory`

Plan: `docs/design/20261024_01_MEMORY_PRESSURE_PLAN.md`, step 1 (`a72a3b4`),
with the `background` example logging `on_low_memory` (`2c690ed`).

- **Scripted runs: passed.** `tests/low_memory.rs`:
  `init, low memory, frame, suspend, low memory, resume, low memory,
  suspend` for `low-memory` before a frame, while suspended and after
  the resume.
- **S23: `on_low_memory` did not fire, as the plan allowed ("if
  android-activity forwards it; whichever happens is recorded").** With
  the example in front (pid 19855), `am send-trim-memory <pkg>
  RUNNING_CRITICAL` was accepted and the process logged
  `HWUI CacheManager::trimMemory(15)`, but no `background: on_low_memory`:
  Android sends trim levels to `onTrimMemory`, and android-activity's
  `LowMemory` comes only from `NativeActivity`'s `onLowMemory`.
  `COMPLETE` was refused, in front and after Home alike ("Unable to set
  a background trim level on a foreground process"), since the running
  foreground service keeps the process foreground; `RUNNING_CRITICAL`
  after Home was refused as "higher than current level". So trim reports
  reach the app only with stage 2 (libmobile's `onTrimMemory`). The
  example was force-stopped afterwards.

## 2026-10-24 13:07 EDT — libmorph 0.4.0 planned

On the owner's word (2026-10-24: "approve, plan a 0.4.0 with what we've
planned"), with the device info plan approved:
- in 0.4.0: the foreground service wrapper (`libmorph::service`,
  `battery`, `system_events`, `on_service`), `open_link`,
  `data_dir()` on every host with `cache_dir()` and `APP_ID`, memory
  pressure stages 1 and 2 (`on_low_memory`, `on_trim_memory`), and
  `brand_info()`;
- libmobile 0.2.4 first, with `build_info()` and
  `MobileEvent::TrimMemory`;
- minor, not patch, because `data_dir()` is `Some` on the desktop now.

On the S23, `on_low_memory` did not fire: android-activity's `LowMemory`
comes only from `onLowMemory`, and `am send-trim-memory` refused
`COMPLETE` for a process with a foreground service. Stage 2 is what
delivers memory pressure there.

## 2026-10-24 13:08 EDT — Device info: `build_info`, not `brand_info`

Plan: `docs/design/20261024_02_DEVICE_INFO_PLAN.md`. The owner's decision:
libmorph's method is `build_info()`, like libmobile's, returning its own
`BuildInfo { vendor, make, model }`. This replaces `brand_info()` in the
0.4.0 plan above.

## 2026-10-24 13:13 EDT — Released libmorph 0.4.0 and libmorph-build 0.2.3

On the owner's word (2026-10-24), released now rather than with
everything in "libmorph 0.4.0 planned" above, so `open_link` and the
foreground service reach handlr sooner: libmorph 0.4.0 (`586ef89`, tag
`v0.4.0`) and libmorph-build 0.2.3 (tag `libmorph-build-v0.2.3`), taking
libmobile 0.2.3 and libdevice 0.1.2. Open link and app storage are
Implemented. The foreground service (its device checks) and memory
pressure (stage 2) stay In implementation. `build_info()` and
`on_trim_memory` follow in 0.4.1, after libmobile 0.2.4.

## 2026-10-24 13:39 EDT — build_info and trim levels on the S23

Plans: `docs/design/20261024_02_DEVICE_INFO_PLAN.md` (step 1, `c88fde5`,
`03b6ff7`) and `docs/design/20261024_01_MEMORY_PRESSURE_PLAN.md` (step 3,
`c88fde5`, with `urlopen` logging trims in this entry's preceding
commit), on the owner's S23 Ultra with libmobile 0.2.4:
- the `background` example logged `build info Some(BuildInfo { vendor:
  "samsung", make: "samsung", model: "SM-S918U" })`, matching libmobile's
  check;
- with its foreground service running, `RUNNING_CRITICAL` reached
  `on_trim_memory RunningCritical`, but `am send-trim-memory` refused
  `HIDDEN`, `BACKGROUND` and `COMPLETE` ("Unable to set a background
  trim level on a foreground process"), and Home sent the app no
  `UiHidden`: a process with a foreground service is not trimmed as a
  background one;
- the `urlopen` example, with no service, logged `RunningLow` (sent while
  in front), `UiHidden` (sent by the system on Home), then `Background`,
  `Moderate` and `Complete` (sent while hidden). `am` names the
  UI-hidden level `HIDDEN`.

Both examples were force-stopped afterwards.

## 2026-10-24 13:40 EDT — Released libmorph 0.4.1 and libmorph-build 0.2.4

On the owner's word ("Yes, go ahead with all three"): libmorph 0.4.1
(`890496a`, tag `v0.4.1`) with `build_info()` and `on_trim_memory`, and
libmorph-build 0.2.4 (tag `libmorph-build-v0.2.4`), taking libmobile 0.2.4.
The device info and memory pressure plans are Implemented.

## 2026-10-24 13:51 EDT — App icons (proposed)

Plan: `docs/design/20261024_03_APP_ICON_PLAN.md` (Draft). On the owner's
request, relayed by the handlr session: icons from PNGs, made into Android
resources automatically, with vector sources and desktop use later.
libmobile generates the resources and manifest attributes behind a
host-only `icons` feature; libmorph-build turns it on.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-24 13:55 EDT — App icons approved

Plan: `docs/design/20261024_03_APP_ICON_PLAN.md` (Draft, approved). The
owner approved the icon plans in libmobile and libmorph, with the
recommended answers. PNG describes the bitmap sources; the generated
files are whatever each platform takes.

## 2026-10-24 14:13 EDT — Alert notifications and taps (proposed)

Plan: `docs/design/20261024_04_NOTIFICATIONS_PLAN.md` (Draft). Requested by
the handlr session with the owner's "yes", and the owner's "updating the
ongoing notification should be supported": alert notifications on the
app's own channels, a tag naming what was tapped, and updating the ongoing
notification from any thread while suspended, as a checked guarantee.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-24 14:16 EDT — Notifications approved

Plan: `docs/design/20261024_04_NOTIFICATIONS_PLAN.md` (Draft, approved).
The owner approved the notification plans in libmobile and libmorph
("approve both"), with the recommended answers.

## 2026-10-24 14:32 EDT — Released libmorph 0.4.2 and libmorph-build 0.2.5

On the owner's word ("add this to 0.4.2 if that's the next build, don't
hold up the current work"): libmorph-build 0.2.5 (tag
`libmorph-build-v0.2.5`) with app icons, and libmorph 0.4.2 (`a28e9bb`, tag
`v0.4.2`), both taking libmobile 0.2.5. The icon plan is Implemented here;
the launcher check on the S23 is libmobile's step 2.

## 2026-10-24 15:34 EDT — The system's dark mode (proposed)

Plan: `docs/design/20261024_05_DARK_MODE_PLAN.md` (Draft). Requested by the handlr session with the
owner's "yes", for its Appearance setting's System option: libmobile reads
Android's night mode, and libmorph offers `dark_mode()` and
`on_dark_mode` on every host, with winit's theme on the desktop and the
web.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-24 15:38 EDT — Dark mode approved; 0.2.6 and 0.4.3 planned

Plan: `docs/design/20261024_05_DARK_MODE_PLAN.md` (Draft, approved), with the system bars. On the
owner's word ("approve, yes"), the notification and dark mode plans are
built together and released as libmobile 0.2.6 and libmorph 0.4.3.

## 2026-10-24 16:15 EDT — Text input (proposed)

Plan: `docs/design/20261024_06_TEXT_INPUT_PLAN.md` (Draft). Requested by the handlr session with the
owner's "yes": the soft keyboard with options, the action key and
dismissal (libmobile), paste on the desktop (libdevice), and one text
input API and hook in libmorph on every host.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-24 16:18 EDT — Text input approved

Plan: `docs/design/20261024_06_TEXT_INPUT_PLAN.md` (Draft, approved). The owner approved the text
input plans ("yes"), with the recommended answers. Released after the
notification and dark mode work.

## 2026-10-25 17:22 EDT — Text input step 1: start_text_input, stop_text_input, on_text_input, keyboard_inset

Plan: [Text input and the soft keyboard](docs/design/20261024_06_TEXT_INPUT_PLAN.md) (`In implementation`).

- `MorphContext::start_text_input(value, &TextInputOptions)` and `stop_text_input()`
  manage text editing; on Android `libmobile::android::set_text_input` shows or
  hides the soft keyboard, and `keyboard_inset()` returns the IME height.
- `MorphApp::on_text_input(&mut self, ctx, &TextInputEvent)` delivers `Changed(String)`,
  `Action(TextAction)`, and `Dismissed`.
- Android receives `MobileEvent::TextChanged(text)` and forwards it to `on_text_input`.
- Desktop handles typing, backspace, and escape while text input is active.

## 2026-10-28 13:19 EDT — Camera capture and QR scanning (proposed)

Plan: `docs/design/20261028_01_CAMERA_CAPTURE_AND_QR_PLAN.md` (Draft),
the companion of libmobile's plan of the same name and date. Requested by
the owner through the flankr session: single-frame capture, a QR mode
with auto zoom, exposure for codes on screens and pinch zoom, a feature
per part, and the CAMERA permission asked for only when the app uses the
camera. The Hold camera view plan is not changed.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-28 13:43 EDT — Media request on every host (proposed)

Plan: `docs/design/20261028_02_MEDIA_REQUEST_PLAN.md` (Draft), the
companion of libmobile's plan of the same name and date. Requested by the
owner through the flankr session: "im thinking of media-request as open
the media selector which has a camera option", then "you can plan the
media request in a new plan, we'll need it soon anyway".

Proposed only; nothing is implemented until the owner approves.

## 2026-10-28 16:56 EDT — camera capture and QR plan, steps 1-3 and the viewfinder: departures

Plan: docs/design/20261028_01_CAMERA_CAPTURE_AND_QR_PLAN.md. Built on the
branch `wt-camera-api` against libmobile 0.3.1 and merged as libmorph 0.5.0
(tag `v0.5.0`) once libmobile 0.3.1 was published; `Cargo.lock` resolved
against GitHub. libmorph-build 0.3.0 follows (Rule 5.5).

1. `preview()` returns a `PreviewFrame` (I420 planes shared with
   libmobile's) rather than a Gray8/Rgba8 `Frame` (the amendment's point 3).
2. `CameraError::Unsupported` carries a reason, as libmobile's does.
3. The plan's steps 1-3 and the viewfinder are one commit; the example
   (step 4) and the AGENTS.md/README updates (step 5) are not done.
4. The scripted camera emulates suspend and resume.
5. `open_app_settings` answers `NotVisible` on Android before the activity
   is known.
6. The generated manifest's CAMERA (only with a camera feature) is not yet
   checked in an APK; the Android example crates were not rebuilt.

## 2026-10-28 23:43 EDT — The clipboard's text on every host (approved)

Plan: `docs/design/20261028_03_CLIPBOARD_PLAN.md` (Draft), the companion
of libmobile's plan of the same name and date. Requested through the
flankr session for its bottom bar plan's Paste text:
`MorphContext::clipboard_text` and `clipboard_has_text`, libmobile's
`clipboard` on Android (`mobile-clipboard`), libdevice's on macOS, `None`
elsewhere. Approved by the owner ("plan those in appropriate repos with
subagent, then impl"). For libmorph 0.5.1.

## 2026-10-28 23:52 EDT — clipboard plan, steps 1 and 2: departures

Plan: docs/design/20261028_03_CLIPBOARD_PLAN.md. Built on the branch
`wt-clipboard` against libmobile's `wt-clipboard` worktree (0.3.2) and the
local libdevice checkout (`31cc51a`, its clipboard step 1), through the
gitignored `.cargo/config.toml`.

1. Steps 1 and 2 are built together (0.5.1, the AGENTS.md lines, the
   `VERSIONS.md` entry), on the owner's approval to plan and implement.
2. The README has no API list, so it gains only the plan's row; the API
   is described in AGENTS.md's Core API.
3. `Cargo.lock` must be resolved against GitHub once libmobile 0.3.2 and
   libdevice's clipboard are pushed; the Mac hand check (a copied line
   comes back) is still open.

## 2026-10-29 02:22 EDT — media request plan, steps 1-4 and 6 and its release: departures

Plan: docs/design/20261028_02_MEDIA_REQUEST_PLAN.md (approved 2026-10-29
01:53 EDT). Built as libmorph 0.5.2 (tag `v0.5.2`) on libmobile 0.3.4, on
the branch `wt-next`. Not yet run in a browser or on a phone.

1. Steps 1 to 4 are built together with the release, in one commit; step 6
   (AGENTS.md, and the README's row) is in its own commits. Step 3's browser
   checks (Chrome on a desktop and the S23) and step 5 (the Android example
   and its S23 checks) are open. Step 2's "a generated manifest has the
   provider only with it" rests on libmobile's codegen tests; no libmorph
   APK was built.
2. `cargo clippy -p libmorph --all-targets` does not build for
   `aarch64-linux-android` or `wasm32-unknown-unknown` before this change
   either (`src/config.rs`'s tests and the desktop examples); those two
   targets are checked with `--lib`, with no warnings.
3. `MediaError::Unsupported` is a unit variant, as the plan says, not
   `Unsupported(&'static str)` as the camera's. On Android a call before the
   activity is known answers `Failed("the app is not running yet")`.
4. Android: libmobile's ids are mapped to libmorph's in a table on the
   context; an answer to an id not in the table (another process or run)
   has `request: None`. Answers are delivered to `on_media` as libmobile
   gives them, also while suspended; elsewhere before the next frame's
   `update`, and in scripted runs right after the command.
5. The web: the web-sys feature `Navigator` is also turned on (for
   `maxTouchPoints`). An empty `change` (no files) answers
   `Failed("no_item")`; a file that cannot be read is
   `Unreadable("array_buffer")`.
6. Scripted runs: one request waits at a time; another while it waits is
   `Busy`. An answer given with no request waiting serves the next one.
   `Delivery::File` gets copies in `<cache_dir>/libmorph-media/<id>-<n>.<ext>`.
   The runner reads the files (a missing one is a script I/O error, as for
   `camera-frame`); the log has counts and byte totals.
7. `MediaRequestId::id()` is added, as libmobile's.
8. The README's changes (the plan's row and a `mobile-media-request` row in
   its features table) are in the implementing commit, as Rule 4.3 asks for
   the row; only AGENTS.md is in step 6's own commit.

## 2026-10-29 17:31 EDT — Writing text to the clipboard on every host (proposed)

Plan: `docs/design/20261029_01_CLIPBOARD_WRITE_PLAN.md` (Draft), the
companion of libmobile's and libdevice's plans of the same name and date.
Requested through the RoundTwo session for Copy buttons on its mock
interview results; the owner chose to plan "one in libmorph for
ctx.set_clipboard_text (Android and macOS), each under its own rules and
version. Then move RoundTwo's libmorph pin and add the buttons."
`MorphContext::set_clipboard_text(&str) -> Result<ClipboardWrite,
ClipboardError>` (`SystemNotice` on Android 13 and later, else `Silent`)
and `clipboard_can_write()`: libmobile's write on Android through
`mobile-clipboard`, libdevice's on macOS, logged only in scripted runs,
`Unsupported` elsewhere. The read plan (`20261028_03`) is frozen and not
edited. For libmorph 0.5.3, on libmobile 0.3.5 and libdevice 0.1.3;
RoundTwo is the first user.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-29 18:00 EDT — Writing text to the clipboard: built, Mac check, departures

Plan: `docs/design/20261029_01_CLIPBOARD_WRITE_PLAN.md` (In implementation),
approved by the owner on 2026-10-29. Steps 1 to 3 are done and released as
libmorph 0.5.3 (tag `v0.5.3`) on libmobile 0.3.5 and libdevice 0.1.3,
resolved from git with no local patch active.

Mac check (step 2), on an Apple M4:

- `cargo run --example clipcopy -- --copy` logged
  `clipcopy: set_clipboard_text: Ok(Silent)`, and
  `test "$(pbpaste)" = libmorph-clipboard-check-29Q` exited 0.
- With a sentinel text put on the pasteboard first, the scripted run
  `cargo run --example clipcopy --features script -- --morph-script
  examples/scripts/clipcopy.morph` logged
  `libmorph: script: clipboard written` and `Ok(Silent)`, and `pbpaste`
  still gave the sentinel afterwards. Evidence: `out/scripted-runs.md`,
  `out/morph/20261029_01_clipcopy/`.
- The pasteboard held an empty text before the check and was restored to
  it afterwards.

Departures (small, Rule 1.7):

- Step 2: the plan's Mac check is "a click". The check was run from an
  agent with no way to click a window, so `examples/clipcopy.rs` also
  takes `--copy`, which copies once at start and closes the window, as
  `examples/urlopen.rs` takes `--open-link`. A tap still copies as
  planned; the call and its answer are the same.
- Step 1's test "on hosts other than macOS without the feature,
  `Unsupported` and `clipboard_can_write() == false`" cannot build a
  `MorphContext` (it needs a GPU), so the unit test checks the no-write
  platform module's `CAN_WRITE` constant (`false`) and its
  `unsupported()` answer, which its `write` returns. The test is compiled
  only on such hosts (Linux, the web, Android without
  `mobile-clipboard`), not on the Mac.
- The `[[example]]` entry for `clipcopy` in `Cargo.toml` went into step
  2's commit, not step 1's, so each step's commit holds its own files.

Step 4 (RoundTwo, the first user) is RoundTwo's own work; the plan stays
In implementation until its Done when holds.

## 2026-10-29 19:07 EDT — Audio streams that recover after a resume or a lost device (proposed)

Plan: `docs/design/20261029_02_AUDIO_STREAM_RECOVERY_PLAN.md` (Draft).
Reported from RoundTwo on the S23 (Android 16) on libmorph 0.5.3: after
the app came back to the front, `Audio::resume` logged `audio capture
resume failed: InvalidState` (libmobile's `CaptureStream::start` on a
stream AAudio would no longer start) and kept the dead stream, so no
capture block reached the sinks until the app was restarted. The owner:
"yes, plan the libmorph fix and add the mic check" (the mic check is
RoundTwo's). On a failed start, a reported loss or a 1 s stall, capture
and output are reopened with the same mode, format, sinks and mixer
(Android capture through libmobile's existing `set_preset`, so no
libmobile change), four attempts, then `Failed`; a new
`MorphApp::on_audio` with `AudioEvent`, `capture_state()`,
`output_state()` and `restart()` tell the app; `on_capture_ready`
stays once per run. Checked by unit tests of the state machine and an
adb-only script on the S23. For libmorph 0.5.4 (additive), on libmobile
0.3.5 unchanged; RoundTwo is the first user.

Proposed only; nothing is implemented until the owner approves.

## 2026-10-29 21:13 EDT — Audio streams that recover: built and released as 0.5.4, checks, departures

Plan: `docs/design/20261029_02_AUDIO_STREAM_RECOVERY_PLAN.md` (In
implementation), approved by the owner on 2026-10-29 with the plan's
defaults for its open questions (no libmobile change; `device()` and
`capture_device()` stay the first device; fixed thresholds; no
`audio-fail` script command). Steps 1 to 4 and 6 are done and released
as libmorph 0.5.4 (tag `v0.5.4`) on libmobile 0.3.5 and cpal 0.18.2,
resolved from git with no local patch active. Gates: fmt, clippy (Mac
`--all-targets`, also with `audio-cpal,script`; Android `aarch64-linux-android`
with `mobile`; wasm32 with `web`; without `audio`) and `cargo test -p
libmorph` (also with `script,audio-cpal,secure-store`), all clean.

Checks:

- Step 1: the nine named recovery tests pass, with a tenth for the web
  departure below.
- Step 5 baseline on the S23 (0.5.3 code, `out/audiocapture/20261029_01_capture_resume/`):
  none of the three ways out reproduced `audio capture resume failed:
  InvalidState` in eight valid cycles (all had samples on return). The
  remaining cycles are void: the phone's screen timed out and locked
  during the run, and nothing here may unlock it.
- Step 5 on 0.5.4: not run. The phone stayed locked for 90 minutes
  after the baseline, so the script was not run on this build; the
  APK is built. Step 3's and step 4's S23 parts and step 5's Done when
  are open until `examples/android/capture_resume.sh 20` exits 0 on an
  unlocked phone.
- Mac (step 4): this Mac mini has no input device, so `audiocapture`
  records nothing, as before; its screen was locked, so no frames (and no
  state lines) were drawn. `tone` opened its output with no error, loss or
  reopen line.

Departures (small, Rule 1.7):

- Step 1's commit also adds section 2's three public types and their
  re-export, which the state machine reports in.
- Step 2 adds the callback counters for every stream (planned in steps 3
  and 4), since a watched stream without its counter would read as
  stalled.
- The lost flag is an `AtomicU8` (device not available, or stream
  invalidated) rather than an `AtomicBool`, so `Interrupted` carries
  which; no callback locks or allocates.
- Section 5's `RefCell<cpal::Stream>` is `RefCell<Option<cpal::Stream>>`,
  since a reopen that fails leaves no stream; a start on it is a loss.
- `restart` also answers false while the app is paused (the next resume
  tries again), since a capture stream reopened while paused would not be
  started and would read as a failed attempt.
- A start that works from `Failed` on resume is `Recovering` until its
  first block, then `Restored { attempts: 0 }`, so the app hears that the
  failure ended.
- The web's output has no stall check (`Recovery::without_stall`): the
  browser runs no output callback before the page's first user gesture,
  which would otherwise have ended in `Failed`. Reported losses still
  count.
- `examples/audiocapture.rs` now also opens the (silent) output, so
  `output_state` reads `Running` as step 4's Done when expects; the S23
  script keeps the screen on while plugged in (`svc power stayon true`,
  restored at exit) and stops on a lock screen (exit 3), and also takes
  `--no-build` and `--label`.

Step 7 (RoundTwo, the first user) is RoundTwo's own work; the plan stays
In implementation until steps 5 and 7 hold.

## 2026-11-03 17:47 EST — Text input on Android: the keyboard's options, action key and dismissal; 0.6.0 and libmorph-build 0.4.0

Plan `docs/design/20261024_06_TEXT_INPUT_PLAN.md` (In implementation),
step 1's Android path, on the owner's word of 2026-11-03 for flankr's
terminal view, whose keyboard key only hid the keyboard. It needed
libmobile's half (libmobile plan 20261024_06, released there as 0.4.0).

- `428d944`: `start_text_input` calls libmobile's `set_text_input_with`
  with the options mapped field by field (`text_input::to_mobile`);
  `MobileEvent::TextAction` is `TextInputEvent::Action` (an action
  libmobile adds later is logged and dropped) and
  `MobileEvent::TextInputDismissed` is `TextInputEvent::Dismissed`.
  libmobile moves to 0.4.0 in `Cargo.lock`.
- `befe374`: libmorph 0.6.0 (Rule 5.5 for libmobile 0.4.0, and the
  behaviour below). `c497b82`: libmorph-build 0.4.0, the same move.

Departures, small ones needed to make the plan work:
- **`TextInputOptions::default()`'s `autocorrect` is now `true`.** The
  plan makes libmorph's options "as in libmobile's plan", whose default
  is `true`; the struct derived `Default`, which gave `false`, and a test
  asserted it. It did nothing until now, so nothing changes for an app
  that never read it; an app on the default keeps Android's suggestions,
  as before this release.
- **On Android, `Dismissed` leaves editing active.** The plan does not say;
  libmobile's field keeps its text and focus after a dismissal, so
  `text_input_active()` stays `true` and `start_text_input` shows the
  keyboard again. On the desktop, Escape still stops editing first.
- **The action key leaves the keyboard up** (libmobile's choice): the app
  stops editing if it wants it closed.

Checks, passed, run from outside the checkout so that the local
`.cargo/config.toml` patches to `../libmobile` and `../libdevice` are not
used and the lock's libmobile (`0b2929c`) is: `cargo fmt -p libmorph --
--check`; `cargo clippy -p libmorph --all-targets` on the host with no
features and with `mobile`, and `cargo clippy -p libmorph --target
aarch64-linux-android --features mobile` (the lib; `--all-targets` there
fails in `config.rs`'s tests before this work too): no warnings;
`cargo test -p libmorph`: 145 lib tests, 150 with `mobile` (two new
mapping tests run only with it), all pass; libmorph-build: fmt, clippy
and its 3 tests.

Open: the S23 part of step 1's **Done when** (the keyboard's text, Send
and Back in an example's field), which flankr's terminal view also
shows. libmobile `0b2929c` must be on libmobile's pushed main before
this lock builds anywhere else.

## 2026-11-04 00:20 EST — An intent's own extras, delivered whole (proposed)

Plan `docs/design/20261104_01_INTENT_EXTRAS_PLAN.md`, asked for by
sigilweaver.

libmobile has carried the whole intent since 0.2.2: `IntentData` holds the
action, the data URI, every extra as a key and a stringified value, and
`is_new` for one that reached an already-running instance, with an
`extra(key)` accessor and a docstring whose own example is
`am start -n <pkg>/<activity> --es cmd refresh`.

**This runner keeps one field of it.** `runner/android.rs` matches a `VIEW`
action, takes `intent.data` and drops everything else, so an intent with no
data never arrives, an action other than `VIEW` never arrives, and no extra
can reach an app through libmorph at all. There is no way round it from
outside: libmobile's intent module is push-only, and `run_android` owns the
loop.

So `MorphApp::on_intent` takes libmorph's own `Intent` - the same four
fields, kept here because the scripted runner builds one on a desktop where
libmobile is not compiled in - and a `VIEW` intent with a URI calls
`on_intent` first and then `on_open_url`, unchanged. Intents that arrive
while the app is suspended wait for the resume, which is what
`Lifecycle::urls` already does for links. A script verb
`intent <key>=<value>` delivers the same thing headlessly.

Strictly additive, so 0.6.1 under Rule 5.4. libmobile needs no change: every
field is in 0.3.5.

**What asks for it.** sigilweaver sends a scene to the S23. `args()` is
empty on Android, so the channels are a deep link and an intent; the scene
is about 10 KB of Markdown, which in a link is base64 inside a path that
`am start -d` parses twice and the app then picks back out of its own URL.
As `--es scene_b64 <payload>` it is a key and a value.

## 2026-11-04 00:28 EST — An intent's own extras: built and released as 0.6.1, its checks and departures

Plan `docs/design/20261104_01_INTENT_EXTRAS_PLAN.md`, now `Implemented`.
`85758e0` the type, the hook and the forwarding; `6d8353e` the script verb;
`1d7104a` AGENTS.md; `b1ffcbb` the release, tagged `v0.6.1`.

**One departure, and the Android target's own clippy found it.**
`Lifecycle::open_url` and `Shell::open_url` were reachable on Android, and
once whole intents are forwarded nothing there calls either - a link arrives
inside its intent and `deliver_intent` fans it out. Both are narrowed to the
script runner's cfg. Two "method is never used" warnings, on a target whose
code the host build never compiles: *the cross-compile is not a formality
when the change is to the platform runner.*

**The fan-out lives in the shell rather than in the Android arm**, which was
not in the plan's first shape. Keeping it there means the buffered case is
buffered once: a deep link arriving while the app is suspended waits as one
intent and delivers `on_intent` then `on_open_url`, where two queues would
have delivered every link and then every intent, in neither event's order.
One place decides what a link is, so the two hooks cannot come to disagree.

**Checks** at `b1ffcbb`, with the uncommitted `.cargo/config.toml` patching
libdevice and libmobile to the siblings (libmobile at `0b2929c`, the
revision the lock pins): `cargo fmt -p libmorph -- --check` clean;
`cargo clippy -p libmorph --all-targets` and again with `script`, no
warnings; `cargo clippy -p libmorph --target aarch64-linux-android
--features mobile`, no warnings; `cargo test -p libmorph --features script`,
159 lib tests and every integration test, `tests/intent.rs` among them.

**Not checked on a device.** No intent has gone to a phone through this yet;
sigilweaver's scene-by-extra work is what will send one, and that reading
belongs in its log. libmobile needed no change, as the plan said: every
field was in 0.3.5.

## 2026-11-05 12:04 EST — a plan for an app that outlives a slow frame

`docs/design/20261105_01_THE_APP_RUNS_OFF_THE_LOOP_THREAD_PLAN.md`,
Draft.

`libmobile::android::run` polls, pumps input and calls `tick` in one
iteration, and `tick` is where a `MorphApp` both simulates and draws.
So no input is consumed while a frame is drawn - and Android does not
watch frame times, it watches whether an app takes its input. A slow
frame is therefore not reported as slowness but as an ANR, and the
process goes.

A game on libmorph is hitting this on an Adreno 740. It also hides its
own cause: that app's frame log prints at frames 1, 2 and then every
60, and it dies before the sixtieth, so the number that would say how
slow the frame is never appears.

The plan moves the **app** to its own thread rather than splitting the
draw out of `MorphApp`. Splitting the trait is the better long-run
shape and is a breaking change to every app on libmorph; moving the app
leaves the trait alone, confines the change to `Adapter`, and needs
nothing from libmobile, which already calls `tick`.

The owner gave the synchronisation: an atomic stop signal checked
between CPU passes, not between frames - a frame is the thing that takes
seconds, so a stop checked at the top of one bounds the wait by exactly
the interval that is the problem.

## 2026-11-05 13:18 EST — a plan for an app that presents its own frames

`docs/design/20261105_02_AN_APP_MAY_PRESENT_ITS_OWN_FRAMES_PLAN.md`,
Draft.

The owner: "I was wondering why libmorph had drawing code, my thinking
was it handed back the wgpu device and left it at that. We probably
built it for the simple demos like the plasma one, never intending it
to be used for a game like this."

`Shell::frame` acquires, calls `update` and `render`, and presents. For
a demo that is the feature; for a game it is a wall, and the app cannot
choose when to submit, how deep to let the queue get, or whether to skip
a frame. The same boundary is why nothing in the live path ever called
`Device::poll` - only the scripted runner did - and why an app could not
have done it itself.

`MorphApp::drawing()` returning `Drawing::Own` stops libmorph acquiring
and presenting; it keeps the device, the window, every event and every
JNI call. `Managed` is the default and takes the same path it does now.

Deliberately smaller than `20261105_01` and independent of it: an app
that drives its own frame can thread and pace it however it likes
without libmorph growing a routing layer first.

## 2026-11-05 14:19 EST — a plan for configuring what libmorph manages, superseding 20261105_02

`docs/design/20261105_03_THE_APP_CONFIGURES_WHAT_LIBMORPH_MANAGES_PLAN.md`,
Draft. `20261105_02_AN_APP_MAY_PRESENT_ITS_OWN_FRAMES_PLAN.md` is
Superseded by it before implementation, with an amendment saying what
moved where; its README row is updated in the same commit (Rule 4.3).
`20261105_01` stays Draft and is not touched.

The owner's question was why libmorph had drawing code at all when it
was meant to hand back the wgpu device and leave the frame to the app.
`Shell::frame` acquires, `draw` pumps audio, camera and media events and
calls `update` and `render`, and `frame` presents - libmorph owns all of
it, which is right for the plasma demo and wrong for a game, which cannot
choose when to submit, how deep to let the queue get, or whether to skip
a frame. The same boundary is why nothing in the live path at `e60bf90`
called `Device::poll` and why an app could not have: it never held the
texture.

The plan: a first callback `MorphApp::configure` runs before anything
opens and returns a `MorphAppConfig`, per-subsystem preferences with
`None` meaning no opinion. Its one subsystem here is drawing:
`DrawingConfig { format, present_mode, max_frame_latency, mode }`, where
`mode` is `Managed` (today's path) or `ConstructFrame` (the app acquires
through `ctx.acquire()` and presents through `ctx.present(frame)` from a
new `construct_frame` hook; `render` stays required and is not called).
Configuration and ownership are two axes, so ownership is a field of the
config, not its shape - an earlier draft that put the surface fields
inside the variant is recorded as rejected. The ordering rule does the
rest: a managed subsystem is opened, pumped and called; an owned one is
none of those; no precedence rules, no conflict panics, no detecting an
overridden default method, which stable Rust cannot do.

Reviewing the concept changed four things. The subsystems register is a
struct of named bools computed once from the config, not a bitset: it is
read on one thread, there are four subsystems, and the gate goes inside
each subsystem's own entry point rather than at its callers; it has one
field, `drawing`, because a field nothing can set cannot be tested, and
audio adds its own when its plan gives it a source. `max_frame_latency`
is added to `DrawingConfig`: it is wgpu's `desired_maximum_frame_latency`,
applies under both modes, and is exactly "how deep to let the queue
get". The config structs are exhaustive with `pub` fields so an app can
write them with `..Default::default()`, which `#[non_exhaustive]` forbids
from another crate; each later field is a minor bump under Rule 5.4, and
that is the strongest reason this is 0.7.0 and not 1.0. And
`ctx.acquire`/`ctx.present` hand out one frame rather than the surface,
so a `ConstructFrame` app runs under the scripted runner's offscreen
target unchanged - the game's desktop captures depend on that.

Also stated: a frame acquired in `construct_frame` is presented or dropped
before it returns (libmorph reconfigures and Android takes the window
back between iterations); pacing is the app's and the loop's rate is the
host's; the desktop overlay is not drawn under `ConstructFrame`; `limits`
is called unconditionally because the GPU is managed in a sense no flag
expresses; `audio_setup` is unchanged and audio is out of scope; the
pumps leave `draw` for `Shell::iterate`, which is the one observable
change (they now run on an iteration whose acquire fails) and the one
thing that trips Rule 5.4 - without it the rule would say 0.6.2, and
0.7.0 is chosen anyway and said so. libdevice and libmobile are pinned by
tag (`v0.1.3`, `v0.4.0`, in all three manifest entries) as step 1,
because Rule 5.5 needs a dependency move to be a commit; the lock moves
each back one to three docs-only commits and no code.

Not justified by a slow frame: the game's 266 ms on an Adreno 740 is
steady, and what froze it was a blocking readback of its own.

## 2026-11-05 14:33 EST — the register in plan 20261105_03 is a bitset, at the owner's instruction

The entry above says the subsystems register is "a struct of named
bools computed once from the config, not a bitset". The owner, asked:
"the bitset is internal to libmorph, not the API". An amendment to
`docs/design/20261105_03_THE_APP_CONFIGURES_WHAT_LIBMORPH_MANAGES_PLAN.md`
replaces section 2.4's form with a `pub(crate) struct Managed(u8)` indexed
by a `pub(crate) enum Subsystem`, and records why: the mis-bitting
argument for named fields protects callers who cannot see a type's
definition, and a `pub(crate)` type read in one crate on one thread has
none; a bitset gives one call shape at every gate
(`managed.has(Subsystem::X)`); and it is the same shape as
`20261105_01`'s routing bitset, which stays atomic and cross-thread where
this one is a plain `u8`. Kept from the entry above: the register is
computed once after `configure`; the gate lives inside each subsystem's
own entry point; and only `Drawing` is declared, because only drawing
has a source for the owned value in this plan. Status stays Draft.

## 2026-11-05 16:38 EST — a plan for OWNS and a render status, superseding 20261105_03

Plan `docs/design/20261105_04_OWNS_AND_THE_RENDER_STATUS_PLAN.md`
(Draft), which supersedes
`docs/design/20261105_03_THE_APP_CONFIGURES_WHAT_LIBMORPH_MANAGES_PLAN.md`
before any of it was implemented. Worked out with the owner in
discussion through 2026-11-05.

**Two changes, released as one break.** An associated const,
`MorphApp::OWNS`, of a hand-rolled `Owned` flags type, by which an app
declares the subsystems it takes from libmorph. And a `RenderStatus`
return from `render`, by which a managed app says whether the frame
needs presenting at all.

`Owned::FRAME` is the only flag built. It turns off libmorph's acquire,
draw and present in favour of `construct_frame`, `ctx.acquire_frame`
and `ctx.present_frame`, and it is the ceiling an app can own: the surface comes
from the window libmobile's poll loop owns, so the device and surface
cannot be the app's without it reimplementing libmorph. `AUDIO`,
`CAMERA` and `MEDIA` are named as the next flags and not built; adding
a flag is strictly additive.

**Why a const rather than the config 20261105_03 proposed.** A const has
no position in the call sequence, so nothing is computed, stored or read
back through a register - the whole of that plan's section 2.4
disappears - and because the app type is monomorphized the branch folds
at compile time, leaving a managed app compiled to the path it has
today. The cost is that ownership is compile-time only.

**Why `wgpu_config` rather than mirrored fields.** 20261105_03 carried
`format`, `present_mode` and `max_frame_latency` as fields of its own,
which would have made libmorph track `wgpu::SurfaceConfiguration` and
bump for its changes. Instead one hook takes and returns wgpu's own
struct, in the shape `limits` already uses: here is the baseline, hand
back what you want. It is called at every attach when `FRAME` is owned;
a managed app's surface knob stays `SRGB_SURFACE`, which already covered
the case the field was cited for.

**Why `render` changes in the same release.** Adding `OWNS` while
`render` stayed required would leave every owning app writing a dead
method. Giving it a default is what removes that, and the default needs
the return to be safe: without one it must either present an untouched
surface texture or burn a clear pass every frame. With it, a missing
`render` presents nothing and logs once, which is the only signal there
is - Rust cannot ask whether a method was overridden, so a missed
override cannot be a build error. A lint callable from `build.rs` is the
intended answer and is out of scope.

**Not justified by a slow frame.** The RPG game's Android build renders
an interior scene at 266 ms on an Adreno 740, steady, and what froze it
was a blocking readback of its own. The boundary was in the wrong place
for anything larger than a demo before that was measured.

0.7.0 under Rule 5.4: `render`'s signature breaks. Not 1.0, because the
trait's applet shape - 22 defaulted methods, and no way for Rust to
catch a misspelled override - is provisional and the plan says so.

## 2026-11-05 17:16 EST — step 1 pins five declarations in two crates, not three

Departure from plan `docs/design/20261105_04_OWNS_AND_THE_RENDER_STATUS_PLAN.md`,
step 1, under Rule 1.7.

The step says the git dependencies carry no tag or rev "in three
places". There are five, and they are not all in one crate:

1. `Cargo.toml`, `[dependencies] libdevice`;
2. `Cargo.toml`, `[dependencies] libmobile` (optional);
3. `Cargo.toml`, `[build-dependencies] libmobile` (optional, the host
   copy for `libmobile::gradle::forward_metadata`);
4. `Cargo.toml`, the `cfg(target_os = "macos")` `libdevice` entry that
   adds `open-link` and `clipboard`;
5. `crates/libmorph-build/Cargo.toml`, `libmobile` with `icons`.

All five are pinned, and in one commit, which is a departure from Rule
3.1 as well: a partial pin puts two `libmobile` sources in the graph -
one at the default branch, one at the tag - and because libmobile
declares `links = "libmobile"` Cargo refuses the graph outright
("Only one package in the dependency graph may specify the same links
value"). So no intermediate commit resolves, and none could pass Rule
3.4's checks. The two manifests move together for that reason only.

The pins are libdevice `tag = "v0.1.3"` and libmobile
`tag = "v0.4.0"`, the tags the lock already pointed past, so no code
changes: `git diff --stat v0.1.3..948f9247` in libdevice is
`CHANGES.md`, `README.md` and one design document, and
`git diff --stat v0.4.0..0b2929c1` in libmobile is `CHANGES.md`.

## 2026-11-05 17:27 EST — step 2's const operator, and step 3's count of render impls

Two departures from plan
`docs/design/20261105_04_OWNS_AND_THE_RENDER_STATUS_PLAN.md`, under
Rule 1.7.

**Step 2: `Owned::FRAME | Owned::FRAME` is not usable in a `const`.**
The step's **Done when** asks for it, and the plan's sketch marks the
`BitOr` impl "const-compatible". It cannot be: a trait impl is not
`const` on stable Rust, so the operator in a `const` is E0015,
"cannot call non-const operator in constants ... note: impl defined
here, but it is not `const`". `Owned::union` is a `const fn` and is
the const path - `const OWNS: Owned = Owned::FRAME.union(Owned::X);` -
and the operator is for everywhere else. Both are in the public API as
the plan writes them and both are tested; only the **Done when**'s
claim about the operator does not hold. With one flag built, nothing
needs to compose yet.

**Step 3: sixteen render impls draw, not seventeen.** The repo has 25
`MorphApp::render` impls. Sixteen draw and return `Drawn`: the eight
examples, the five in `tests/camera.rs`, the two in `tests/media.rs`
and the one in `tests/script.rs`. Eight under `tests/` draw nothing
and now say `RenderStatus::Skipped` explicitly, as the step requires,
so the default's log stays a signal:
`tests/clipboard.rs` (two), `tests/intent.rs`,
`tests/low_memory.rs`, `tests/open_link.rs`, `tests/open_url.rs`,
`tests/secure_store.rs` and `tests/storage.rs`.

The 25th is the `Never` stub in `src/runner/winit.rs`'s own test
module, which the step's seventeen must be counting. Its `init` is
`unreachable!`, so the app is never built and its `render` is never
reached; it is `unreachable!` too rather than claiming a status it
cannot have. Nothing was deleted.

Also recorded: step 3 needed a line in the README's quick start, whose
example carried the old signature. It is in its own commit under Rule
3.1.

## 2026-11-05 17:57 EST — plan 20261105_04 step 2: Owned::of replaces union and BitOr

Departure from `docs/design/20261105_04_OWNS_AND_THE_RENDER_STATUS_PLAN.md`,
which is frozen. Its section 2 declares `union` and
`impl core::ops::BitOr for Owned`, the latter with the comment
"const-compatible, so `FRAME | X` works in a const", and its step 2's
**Done when:** requires `Owned::FRAME | Owned::FRAME` to be usable in a
`const`. Both are wrong: a trait impl cannot be `const` on stable Rust,
so `|` fails in a `const` with E0015, "cannot call non-const operator in
constants". That was established while implementing step 2 and recorded
in the addendum of 2026-11-05 17:27 EST, which kept `union` and left
`BitOr` usable only outside a `const`.

This is a public-interface departure, so it went to the owner first
under Rule 1.7 rather than being decided here. Agreed with the owner,
2026-11-05: **`Owned::of(&[..])` replaces both.**

The reason it is a removal and not an addition: `MorphApp::OWNS` is a
`const`, and it is the only place an `Owned` value is ever built -
ownership is a compile-time property by design, so no runtime
composition exists. A `BitOr` therefore cannot be reached anywhere it
would be useful, and its only effect is that the first thing a reader
tries fails with a compiler error about the constness of trait impls. A
trap with no use case is worse than an absence.

`Owned`'s surface is now three `const fn`s and one way to do each thing:
`empty()`, the `FRAME` constant, `of(&[..])` and `contains()`. `union`
goes with the operator, being subsumed by `of`.

`of` is a `while` loop over the slice, which `const fn` allows on
stable. Its test composes a real `const` with a duplicate and an
`empty()` in the slice, so the folding is asserted rather than assumed,
and `of(&[])` is checked to be the empty set. The `VERSIONS.md` entry
for 0.7.0 records the set as shipped, and states the absent `BitOr` and
why, because an absence that looks like an oversight invites someone to
add it back.

Checks before the commit: `cargo fmt -p libmorph -- --check` clean;
`cargo clippy -p libmorph --all-targets` 0 warnings, and 0 with
`--features script`, both on a forced rebuild; `cargo test -p libmorph`
156 passed - one fewer than before, the operator's own test having gone
with the operator - and 166 with `--features script`, every suite ok.

## 2026-11-05 18:06 EST — a `simulate` verb for the script runner, starting with rotation

New work, at the owner's instruction: **"add simulate verb to simulate
user actions like rotate"**. Not part of plan 20261105_04, which is
frozen; this is its own small item and gets no design document.

It exists because 20261105_04's step 5 left one **Done when:**
unverified - an app that owns the frame "survives a rotation and a
backgrounding". Backgrounding was verified headlessly through the
script's `suspend`/`resume`; rotation had no verb and so could only have
been checked on a device, which the plan's implementation deliberately
did not touch.

**The verb.** `simulate <action>`, grouped rather than a flat `rotate`,
so the device and user actions worth simulating later - a fold, a theme,
a locale - do not each add a top-level verb. `Command::Simulate` carries
a `Simulation` enum, `#[non_exhaustive]`, whose only value for now is
`Rotate`. Every existing verb is in some sense a simulation, so the
grouping is a line drawn for what comes next rather than a description
of what is already there; that is worth saying plainly.

**What rotation does, and why it is two paths.** On Android a rotation
reaches libmorph as `WindowResized`, and `Adapter::resized` answers it
with `Shell::resize` at the swapped size plus a swap of the geometry the
app reads back from `ctx.spec`. `ConfigChanged` only updates the scale
factor. That is the common path, taken when the activity handles the
orientation change itself. When it does not, the window is destroyed and
recreated instead, which is `detach` then `attach`.

`simulate rotate` serves both without a second verb: it swaps the
geometry and the surface size, then calls `resize`. While the app is
attached that replaces the target at the new size - the `WindowResized`
path. While it is suspended `resize` has no target and does nothing, so
the swap stands alone and the next `resume` attaches rotated - the
destroyed-and-recreated path. So `simulate rotate` is the first, and
`suspend` / `simulate rotate` / `resume` is the second.

**A latent bug it fixes.** `Shell::resize` returns early unless the
target is a `Target::Surface`, so it has always been a no-op in a
scripted run: a script could not resize at all. Rotation cannot work
without that, so `resize` now also handles `Target::Offscreen`, by
replacing the texture at the new size - which is what a rotation does to
an offscreen target, and is the same thing `attach_offscreen` already
does from `ctx.surface_size`.

**Version.** Strictly additive, so a patch bump to 0.7.1 under Rule 5.4:
a new variant on `Command`, which is `#[non_exhaustive]` and so may gain
one, a new public `Simulation` enum, a new script verb, and a `resize`
that does something where it previously did nothing on a target only the
script runner has.

## 2026-11-05 18:07 EST — the `simulate` verb is deferred: it wants a simulated surface first

Deferred before any code was written, at the owner's instruction:
**"it needs a fake surface implemented, that could be a subagent plan
but i dont want to slow the work down any further"**. This replaces the
plan of the 18:06 EST addendum above; nothing of it was implemented.

The owner is right about why. A scripted run's target is
`Target::Offscreen`, a plain texture, not a `wgpu::Surface`. So
`simulate rotate` against it would have verified the app-visible half -
`ctx.spec.geometry` and `ctx.surface_size` swapping, the app reading the
new size, captures coming out rotated - and none of the half that
actually breaks:

- `Gpu::configure` and `surface.configure` at the swapped size;
- `wgpu_config` called again at attach with the rotated configuration,
  which is plan 20261105_04 step 4's other unverified **Done when:**;
- format re-selection against the kept `previous`, which is what keeps
  an app's pipelines valid across the turn;
- a swapchain image held across the reconfigure, which is what the
  plan's one rule is about and what an offscreen texture cannot have.

So the verb would have reported a rotation as survivable while testing
almost none of the risk. That is worse than the honest gap of an
unverified **Done when:**, which at least says so.

**What it wants instead**, and it is plan-sized rather than a verb: a
third `Target` that simulates a swapchain - a small ring of textures
with real acquire and present semantics, and a way for a script to
inject `Suboptimal`, `Outdated` and `Lost`. That would make the whole of
`AcquireError`, the one rule, the suboptimal reconfigure path and
rotation itself deterministically testable with no device and no
display, which is worth far more than rotation alone. It belongs in its
own dated plan.

**Not done, and still true:** `Shell::resize` returns early unless the
target is a `Target::Surface`, so it is a no-op in a scripted run and a
script cannot resize. That is a real latent gap, recorded here rather
than fixed, because the simulated-surface plan is where it belongs.

## 2026-11-05 18:13 EST — the geometry verb, built; the simulated surface still deferred

Built, at the owner's instruction: **"we'll need it to test owned frame,
so just do the geometry part now, we'll add to libdevice as we continue
to test"**. This supersedes the deferral of the 18:07 EST addendum for
the small half of it; the simulated surface named there is still
deferred and still wants its own plan.

**What changed from the 18:06 EST plan.** It is not `simulate rotate`.
The owner: *"this rotation is just swapping wh?"* - and reading
`Adapter::resized` answered it: Android hands libmorph a size on
`WindowResized` and libmorph assigns it, to the target and to
`ctx.spec.geometry`. It never computes a swap. So the verb supplies that
size - `geometry <width> <height>` - which is the input a device gives
rather than a model of it. Two reasons the model would have been wrong:
a turned window is not the old one reversed, because the navigation bar
and a display cutout sit on different edges; and insets do not arrive
with the resize at all, but on their own `MobileEvent::Insets`. A single
`rotate` verb would have conflated two independent inputs into one
swap. Rotation is now a script line, not a verb.

Flat `geometry`, not under a `simulate` namespace, because every
existing verb is flat and this one sets a value as `fps <n>` does.

**Accepted while suspended**, where `resize` has no target and the swap
stands alone, so the next `resume` attaches at the new size. That is the
window-destroyed-and-recreated path; while attached it is the
`WindowResized` path. One verb reaches both.

**The latent bug, fixed.** `Shell::resize` returned early unless the
target was a `Target::Surface`, so it had always been a no-op in a
scripted run - a script could not resize. It now replaces the offscreen
texture at the new size. The fix is load-bearing rather than incidental:
with the branch disabled the new test fails inside wgpu, copying from a
texture whose size no longer matches. That was checked by disabling it,
not assumed.

**What the test does not reach**, recorded in its own header so nobody
reads more into it: a scripted run's target has no swapchain, so
`surface.configure` at the new size, `wgpu_config` at the following
attach, the format kept across the change, and a frame held over it are
all still unverified. Plan 20261105_04 step 4's `wgpu_config`-at-attach
**Done when:** and step 5's rotation **Done when:** therefore remain
open; `geometry` closes the app-visible half of the latter only.

**Version.** Strictly additive: a patch bump to 0.7.1 under Rule 5.4. A
new variant on `Command`, which is `#[non_exhaustive]`; a new verb; and
a `resize` that does something where it previously did nothing, on a
target only the script runner has.

## 2026-11-05 18:52 EST — AGENTS.md cut back to the rules; its documentation moved to the README

Belongs to no plan: a documentation change at the owner's instruction,
"remove it, AGENTS gets a small intro paragraph and then critical rules
matching ~/src/rules, docs in README". "It" was `### Core API`, stale after
0.7.0 and 0.7.1 - `render` returns a `RenderStatus`, `OWNS` and
`wgpu_config` exist, and the hook list did not say so - but the instruction
is general, and the fix is not to refresh the section. AGENTS.md is not
where documentation lives, so a section there goes stale behind the code
with nothing to catch it.

Two commits, in this order, because Rule 3.1 gives AGENTS.md a commit of
its own.

1. `README.md` first, so nothing user-facing is lost before it is deleted.
   Each section of AGENTS.md was checked against the README: the
   architecture table, platform layering, wgpu ownership, the Gradle
   handoff, the CLI overrides and the known limitations were already
   covered, and `### Core API` is covered by `## Usage`, the two
   subsections added in `ad0a07c` and the rustdoc. Four things were not
   covered and are now in the README: the **lifecycle** per host (the
   section with no README equivalent at all), **device limits**,
   **desktop input and emulation**, and seven **features** the table had
   no row for. The hook list now names every hook and sends the reader to
   the rustdoc, in place of the per-hook reference.
2. `AGENTS.md` second: a two-sentence intro, the canonical rules copied
   byte for byte from `~/src/rules` (checked with `diff`), a `---`, and
   `# This project: libmorph` carrying the layout, the six workspace
   members by path and package, the Rule 3.4 commands with the
   `--features script` runs, Rule 5's two crates and their tags, and the
   conventions that are instructions to whoever edits the code. 456 lines
   to 388, of which 266 are the rules.

The rules in the file were a fork, including a Rule 4 titled "DECISION
STATUS IN THE README" rather than the canonical Rule 4. It was replaced
wholesale rather than reconciled: the rules' own "Where these rules live"
says a derived copy is never edited in place, and where one differs from
the canonical copy the canonical copy is right. The parts of the fork that
really were about this project are now in the project section, where the
canonical rules put them.

The libdevice and libmobile API listings were dropped without a
replacement. They were a transcription of two other crates' public APIs,
the thing most certain to go stale here, and the ground-truth convention
that survives in the project section points at `~/src/libdevice` and
`~/src/libmobile` instead.

No code changed, so Rule 3.4's trio does not apply.

## 2026-11-11 17:12 EST — plan 20261111_03: the device may be absent, approved and started

The owner approved `docs/design/20261111_03_THE_DEVICE_MAY_BE_ABSENT_PLAN.md`
("approve and build"). It is built in its six steps, in order, each step's
`libmorph` changes in their own commit:

1. the allocator report and the `gpu-report` script verb;
2. the context's layout: `Gpu`, `ctx.gpu()`, `Option` from `device()`,
   `queue()` and `adapter_info()`, `GPU_IN_BACKGROUND`, `MEMORY_HINTS`,
   `GpuEvent` and `on_gpu`, with the examples and tests moved to the
   idiom; the Android example crates follow in their own commits;
3. intents and links delivered on arrival, also while suspended;
4. the release and the restore in the shell and the script runner;
5. the Android and desktop runners, with desktop occlusion;
6. the S23 measurement, then 0.8.0 with its `VERSIONS.md` entry and tag.

The plan goes to `In implementation` in the step 1 commit. The work is in
a worktree, `.claude/worktrees/gpu-release` (branch `wt-gpu-release`), so
the main checkout, which one dependent builds through a local `[patch]`,
does not carry step 2 before it is merged.

## 2026-11-11 17:32 EST — plan 20261111_03, steps 1 to 5 built; departures, and what is still open

Steps 1 to 5 are committed on `wt-gpu-release`: the allocator report
(`4ae0572`), the layout and the accessors (`591584d`), intents and links on
arrival (`f9aa904`), and the release, the restore and the runners
(`8f3e28a`). Every commit passed `cargo fmt --check`, clippy and the tests
with and without `--features script`, and the Android example crates pass
clippy for `aarch64-linux-android`. The scripted tests ran on the Mac
mini's Metal adapter; none was skipped.

Departures, each small and needed to make the plan work (Rule 1.7):

1. **`init` returns `Self`, so decision 2's early return does not fit
   it.** The plan's idiom is written for callbacks that return `()` or a
   `RenderStatus`. The examples that build GPU state in `init`
   (`raymarch`, `hifps`, `audiocapture`, `background`) keep it in an
   `Option` built with `ctx.gpu().map(..)`, which is also the shape a
   releasing app needs for `on_gpu`. No `expect` is used. The owner is
   asked whether the README should show this as the idiom for `init`.
2. **The `Viewfinder` builds its pipeline on the first upload with a
   device** when it was made without one, so `Viewfinder::new` keeps its
   signature (decision 3 named only `upload` and `update`).
3. **Steps 4 and 5 share one commit** (`8f3e28a`): without the runners'
   calls, the shell's release clock is dead code in a default build, which
   clippy reports.
4. **A failed restore is covered by a unit test of its schedule**
   (`a_failed_restore_is_retried_every_two_seconds`), not by a scripted
   test: a scripted run has no way to make a device request fail. The
   retry path itself is the same code as the first restore.
5. **The pipeline cache's save, drop and reopen** is checked in the
   scripted test only as far as Metal allows: there is no cache on Metal,
   so the test checks that `pipeline_cache()` is `None` while released.
   The reopen runs on Vulkan with a data directory, which is Android; it is
   checked in the S23 log in step 6.
6. **The desktop loop no longer asks for a redraw while it has no
   surface**, so a hidden window of a releasing app waits instead of
   spinning. A `Keep` app has no surface only after winit's `suspended`,
   which the desktop does not send.

Open:

- **Step 5's macOS check is not done.** The Mac mini's session is locked,
  so every window is occluded from the moment it opens and no
  `Occluded` change ever arrives: hiding and showing the example's app
  through System Events produced no window event at all (checked with a
  temporary log of every window event, removed before the commit).
  The check needs an unlocked session. A consequence worth knowing: a
  releasing app started behind a locked screen keeps its device until its
  window has been shown once.
- **Step 6** waits for the owner: the background example is built and
  installed on the S23, but running it takes the phone's foreground.

## 2026-11-12 21:31 EST — plan 20261111_03 step 6: the S23 measurement

For [The device may be absent](docs/design/20261111_03_THE_DEVICE_MAY_BE_ABSENT_PLAN.md),
step 6. The `background` example (`Release { after: 10 s }`, a 64 MiB
ballast texture) on the Galaxy S23 Ultra (Adreno 740, Vulkan), launched,
sent HOME, measured, and relaunched. Evidence:
`out/gpu-release/20261112_01_s23_release/`, logged in `out/gpu-release/LOG.md`.

| `dumpsys meminfo` | Graphics | GL mtrack | EGL mtrack | TOTAL PSS |
|---|---|---|---|---|
| Foreground, 6 s after launch | 251,896 kB | 202,216 kB | 49,680 kB | 311,733 kB |
| 4 s after HOME, not yet released | 202,216 kB | 202,216 kB | 0 | 266,930 kB |
| 16 s after HOME, released | 384 kB | 384 kB | 0 | 64,575 kB |
| Relaunched, restored | 251,896 kB | 202,216 kB | 49,680 kB | 316,527 kB |

The surface (EGL, 49.7 MB) goes at suspend, as before; the device's
202 MB stays for `after` and then goes. `on_gpu(Release)` came 10.0 s
after HOME (21:27:31.116 to 21:27:41.116), with the allocator at 524,608
bytes allocated and 201,326,592 reserved at release (67,899,392 allocated
at suspend). On relaunch the log reads "GPU restored", "pipeline cache:
loaded 96 bytes" (saved at release and reopened; 96 bytes, since the
example builds no pipelines), `on_gpu Restored`, the restore report
(67,899,648 bytes allocated), then `on_resume`, in decision 10's order,
and the screen shows the example's clear colour again.

Step 6 is done. Still open: step 5's macOS minimise check, which needs an
unlocked session, so the plan stays `In implementation`.

## 2026-11-16 12:38 EST — Camera QR release: libmobile 0.5.0

Plan: `docs/design/20261028_01_CAMERA_CAPTURE_AND_QR_PLAN.md`. At the
owner's instruction, libmorph now resolves libmobile's runtime and build
dependencies, and `libmorph-build`'s Gradle re-export dependency, to
libmobile `v0.5.0` at revision `a7407e0`. The release keeps libmorph's
camera protocol and event API unchanged while consuming libmobile's private
terminal horizontal-gap normalization.

The package releases are libmorph 0.9.0 (`8875a81`, tag `v0.9.0`) and
libmorph-build 0.5.0 (`b0e5183`, tag `libmorph-build-v0.5.0`).

## 2026-11-16 13:51 EST — Camera QR release: opt-in terminal line spacing

Plan: `docs/design/20261028_01_CAMERA_CAPTURE_AND_QR_PLAN.md`. The QR
options now add `terminal_qr_compatibility`; the companion enables it for
pairing codes rendered by a terminal. The standard short-gap repair remains
the default for other callers. libmorph and `libmorph-build` consume
libmobile 0.5.1; the camera protocol and event API remain unchanged.

## 2026-11-16 15:20 EST — Follow the camera QR feature build fix

libmorph now consumes libmobile 0.5.2, which restores the camera QR feature's
contrast threshold constant. The camera protocol and event API remain
unchanged.

## 2026-11-19 18:18 EST — All files access and media scans, planned

Plan: [All files access, the shared storage root and media scans on every host](docs/design/20261119_01_ALL_FILES_ACCESS_PLAN.md) (Draft).

Planned new work, requested by ShotToss (`dev.tmzt.shottoss`) on the owner's instruction that generic JNI such as access checks belongs in libmobile and libmorph: four `MorphContext` methods over libmobile's plan of the same date, two passthrough features and a script verb, for libmorph 0.9.3 and libmorph-build 0.5.3. No code until the owner approves both plans.

## 2026-11-19 18:25 EST — Disk pressure and memory pressure grades, planned

Plans: [Disk space and disk pressure, told to the app when it changes](docs/design/20261119_02_DISK_PRESSURE_PLAN.md) and [Memory pressure in grades, shared from flankr](docs/design/20261119_03_MEMORY_PRESSURE_GRADES_PLAN.md) (both Draft).

Planned new work, requested by ShotToss (`dev.tmzt.shottoss`) after the owner said disk and memory pressure might be valuable as libmorph/libmobile plans: a `disk` module with an `on_disk_pressure` hook over libmobile's `disk-space` and libdevice's (to be planned) `disk::space`; and `MemoryPressure` grades lifted from flankr's companion with an `on_memory_pressure` hook. No code until the owner approves them.

## 2026-11-19 20:11 EST — plan 20261119_03, step 1 built; departures

Plan: [Memory pressure in grades, shared from flankr](docs/design/20261119_03_MEMORY_PRESSURE_GRADES_PLAN.md).
The owner approved it, with the all-files access and disk pressure
plans, on 2026-11-19 ("approve and build"). Step 1 is `41ca38c` (the
type, the hook, the context's value, the runners, the test and the
`urlopen` example's log) and `05572e5` (the README line).

Checks, run from outside the checkout so that the local
`.cargo/config.toml` patches are not used and the lock's libmobile
(`75fb7d9`) and libdevice (`v0.1.3`) are: `cargo fmt -p libmorph --
--check`; `cargo clippy -p libmorph --all-targets` with default features
and with `--features script`, and `cargo clippy -p libmorph --target
aarch64-linux-android --features mobile`: no warnings; `cargo test -p
libmorph` (162 lib tests) and `cargo test -p libmorph --features script`
(172 lib tests and every integration test, `tests/memory_pressure.rs`
run on the Mac's Metal adapter, not skipped) pass. On the S23 the
`urlopen` example logged `on_memory_pressure(UiHidden)` when it went to
the background, then `UiHidden` and `Background` for `am
send-trim-memory` `HIDDEN` and `BACKGROUND` (`out/memory-pressure/LOG.md`).

Departures, each small (Rule 1.7):

1. **Step 1's script has a `suspend` before its `resume`.** The script
   runner accepts `resume` only while suspended. A suspension changes no
   grade, so the hook's `Low`, `UiHidden`, `Low` and the context's
   `Low`, `Low`, `None` (in `on_resume`), `Low` are as planned.
2. **The S23 app went to the background behind the keyguard.** The phone
   was locked, so the activity was started behind it and Android sent
   `UI_HIDDEN` at once, rather than on Home.
3. **No `AGENTS.md` Core API line.** Section 5 names one, but that
   section moved to the README (`2cc85df`); the README line is the only
   one.
4. **The version.** This plan is released first, so it takes libmorph
   0.9.3, which the all-files access plan's section 5 had named for
   itself; that plan's release becomes 0.9.4, and disk pressure's 0.9.5
   (as its section 7 foresaw). Recorded again when that plan starts.

## 2026-11-19 21:38 EST — plan 20261119_01, steps 1 and 2 built; the pin exception and departures

Plan: [All files access, the shared storage root and media scans on every host](docs/design/20261119_01_ALL_FILES_ACCESS_PLAN.md).
Approved by the owner on 2026-11-19 ("approve and build"). libmobile
0.5.3 (`cbcbbeb`) is on GitHub. `fabd0b7` moves the pin, `1f05471`
is step 1 (the module, the four methods, the features, the verb, the
tests), `4addbc8` step 2 (libmorph-build), `c39aa6f` the README.

**An exception to Rule 3.1, agreed by the owner** ("one commit, record
the exception"): `fabd0b7` moves libmobile's pin in libmorph (its
dependency and build-dependency lines) and in libmorph-build in one
commit, with `Cargo.lock` and nothing else. libmobile declares
`links = "libmobile"` and cargo refuses two revisions of it in one
workspace ("Only one package in the dependency graph may specify the
same links value", checked with `cargo metadata`), so a commit moving
one crate's pin alone does not resolve. The same holds for every later
libmobile move.

Checks, run from outside the checkout so the local `.cargo/config.toml`
patches are not used, at each commit: `cargo fmt -- --check`; `cargo
clippy -p libmorph --all-targets` with default features and `--features
script`; `cargo clippy -p libmorph --target aarch64-linux-android` with
`mobile` and with `mobile,mobile-all-files-access,mobile-media-scan`
(each feature alone also, before the GitHub release, against the
release's own tree): no warnings; `cargo test -p libmorph` and
`--features script` (216 tests) pass; libmorph-build's fmt, clippy and
tests pass, with the new manifest test.

Departures, each small (Rule 1.7):

1. **The version.** Section 5 names libmorph 0.9.3, which the memory
   grades plan took first; this release is libmorph **0.9.4**.
   libmorph-build is 0.5.3 as planned.
2. **libmorph-build has no README.** Step 2's line naming
   `all_files_access` is in its crate docs.
3. **Step 2's "test build script"** is an integration test that sets the
   variables cargo gives an Android build script and runs `generate()`.
4. **`MAX_SCAN_PATHS`** (1 024, libmobile's) is a public constant of
   `shared_storage`, so `BadPaths`' limit is named.
5. **The desktop's fixed answers** are tested on the platform functions
   in a unit test: a non-scripted desktop run needs a window.

Open: step 3's S23 check through ShotToss's access card, so the plan stays
`In implementation`.

## 2026-11-19 21:42 EST — plan 20261119_02, steps 1 to 3 built; departures

Plan: [Disk space and disk pressure, told to the app when it changes](docs/design/20261119_02_DISK_PRESSURE_PLAN.md),
with its amendment of today (`5d1bad0`: no reading is `Unknown`; the
hook hears automatic readings only). `45cfe08` moves libmobile to 0.5.4
(`8a2d39b`) in libmorph and libmorph-build in one commit, under the
Rule 3.1 exception recorded in plan 20261119_01's addendum, for the same
reason (`links = "libmobile"`). `d182a09` is steps 1 to 3 with libdevice
0.1.4, `1f76ac5` the `diskwatch` Android crate, `58c616e` its
`build.sh` entry, `2b52527` the README.

Checks, from outside the checkout, before each commit: `cargo fmt --
--check`; `cargo clippy -p libmorph --all-targets` with default
features and `--features script`; `--target aarch64-linux-android` with
`mobile`, `mobile,mobile-disk-space` and every new feature together;
the diskwatch crate on the host and for Android: no warnings (`--target
wasm32-unknown-unknown --features web` shows only the two dead-code
warnings in `shell.rs`'s GPU retry, `RETRY` and `Retry::failed`, not
from this work); `cargo test -p libmorph` and `--features script` (234
tests) pass.

Evidence, `out/disk-pressure/LOG.md`: on the S23, one `Critical` hook
after `init` with a raised threshold, `check_disk_now` returning
`Critical` without a hook, and `Unknown` told once 30 s after the last
reading once the app left the front; on the Mac, the starting grade's
total equal to `df -k`'s and one check per 15 s.

Departures, each small (Rule 1.7):

1. **libmorph-build follows to libmobile 0.5.4** (as 0.5.4), though
   section 5 says it does not change: the `links` key allows one
   libmobile in the workspace.
2. **The starting grade** comes from a `statvfs` read on the loop thread
   right after `init` on every host (as the amendment states), not from
   libmobile's first post.
3. **Without `DISK_WATCH`**, `check_disk_now` reads the data
   directory's volume and grades it with the default thresholds,
   changing nothing; the plan is silent there.
4. **The desktop timer stops while the window is hidden for every app**,
   not only for one whose occlusion is a suspension (a `Release` app),
   so step 3's "none while minimised" holds for all.
5. **libdevice's `disk-space`** is on a new desktop dependency line
   (`not(android or wasm32)`) as well as macOS's, so Linux reads too.
6. **Additions:** `DiskVolume` is `#[non_exhaustive]`;
   `DiskWatch::MIN_INTERVAL`/`MAX_INTERVAL` name the clamp; `Default`
   for `DiskWatch`, `DiskThresholds` and `DiskVolume`; `disk-space`
   rejects free space larger than the total.
7. **The example** for steps 2 and 3 is a new `diskwatch`, on the
   desktop and as an Android crate, whose critical threshold is raised
   at build time with `DISKWATCH_CRITICAL_GIB`.

Open: step 3's "none while minimised" on the Mac (someone must minimise
the window), and on the S23 the timer's readings while resumed for longer
than one interval. The plan stays `In implementation`.

## 2026-11-19 22:33 EST — plan 20261119_02: four grades and capped thresholds, at the owner's word

Plan: [Disk space and disk pressure, told to the app when it changes](docs/design/20261119_02_DISK_PRESSURE_PLAN.md)
(`In implementation`). A departure that changes behaviour and an
interface, directed by the owner on 2026-11-19 through the ShotToss
coordinator (verbatim): "the disk pressure should translate to the amount
of caching we allow, not enabling/disabling cache … we probably also need
ExtremelyLow and Critical, this device has a lot of storage mostly full".
Built in `4ae75ba`, with the README in `74cddd8`. It replaces, in the
plan's section 2 and its amendments:

- **`DiskPressure`** is `{ Unknown, None, Low, ExtremelyLow, Critical }`,
  still ordered, `ExtremelyLow` between `Low` and `Critical`.
- **`DiskThresholds::DEFAULT`**: `Low` under max(2 GiB, min(5 % of total,
  16 GiB)), `ExtremelyLow` under max(1 GiB, min(2 %, 4 GiB)),
  `Critical` under 512 MiB (was: `Low` under max(1 GiB, 5 %),
  `Critical` under 256 MiB). The caps keep a large, mostly full volume
  from being `Low` for ever: the S23's 495 GB data volume with 7.8 GB
  free is `Low` (it was `Low` under any free space below 24.8 GB), 3 GB
  is `ExtremelyLow`, 400 MB `Critical`; on a 16 GiB volume the floors
  apply.
- **`DiskThresholds`** gains `low_max`, `extremely_low_min`,
  `extremely_low_fraction_permille` and `extremely_low_max`,
  `extremely_low_threshold`, and const setters `with_low`,
  `with_extremely_low`, `with_critical` and `with_hysteresis`. `new`
  keeps its four arguments and takes the rest from `DEFAULT`.
- **Hysteresis**, 256 MiB, applies at each boundary: a falling volume
  leaves a grade only at its threshold plus 256 MiB, and may step down
  several grades in one reading.
- **The grade's documentation** says it is advisory, for scaling how much
  an app caches, not for turning caching on or off.

Checks: `cargo fmt -- --check`; clippy for libmorph with default features
and `--features script`, for `aarch64-linux-android` with `mobile` and
with every new feature, and for the diskwatch crate on the host and
Android: no warnings; `cargo test -p libmorph` and `--features script`
(237 tests) pass, with the grade's new tests (the caps on the 495 GB
volume, the floors on 16 GiB, each rise and each fall's hysteresis, the
setters) and the scripted run crossing all four grades.

**The version.** Rule 5.4 makes this not strictly additive (fields
added to the exhaustive `DiskThresholds`, and the default thresholds a
caller observes changed), so the release is libmorph **0.10.0**, not the
patch first asked for.

## 2026-11-20 01:56 EST — libmobile 0.5.5: app plugins through libmorph-build; libmorph 0.10.1 and libmorph-build 0.5.5

libmobile's plan `docs/design/20261120_01_APP_PLUGINS_PLAN.md` (there,
step 5), on the owner's instruction of 2026-11-20 to add app plugin
registration to libmobile and let libmorph pick it up. No plan of
libmorph's own: libmorph wraps nothing new, and libmorph-build re-exports
`libmobile::gradle`, so `gradle_project(id).plugin(AppPlugin::new(..))`
is libmobile's API.

- `c759cee` moves libmobile's pin in libmorph and libmorph-build to
  0.5.5 (`fb5aaab`) in one commit, under the Rule 3.1 exception
  recorded on 2026-11-19 21:38 EST (`links = "libmobile"`). Cargo.lock
  was regenerated without any patch (`cargo update -p libmobile` from
  outside the checkout); cargo's resolver also moved two `windows-sys`
  references from 0.52.0 to 0.61.2, Windows-only and already in the lock.
- `9adef0d`: libmorph-build's crate docs name `Project::plugin` with a
  `no_run` example, and `tests/app_plugin.rs` runs `generate()`
  through the re-export with an app plugin and checks the list, the app
  module's source root and the manifest.
- `253ad2b` libmorph-build 0.5.5 (tag `libmorph-build-v0.5.5`) and
  `e260e59` libmorph 0.10.1 (tag `v0.10.1`): patches, since libmobile's
  bump is a patch (Rule 5.5 does not apply).

Checks, run from outside the checkout so the local `.cargo/config.toml`
patches are not used: `cargo fmt --all -- --check`; `cargo clippy -p
libmorph --all-targets` with default features and `--features script`;
`cargo clippy -p libmorph --target aarch64-linux-android` with every
`mobile-*` feature; `cargo clippy -p libmorph-build --all-targets`: no
warnings. `cargo test -p libmorph` (185 lib tests; 195 with `--features
script`, run against the same libmobile tree through a `--config`
patch before the push) and `cargo test -p libmorph-build` (with the new
test and doctest) pass.

## 2026-11-21 22:35 EST — App verbs in scripts and golden comparison

Plan: `docs/design/20261121_01_APP_VERBS_AND_GOLDEN_COMPARE_PLAN.md` (Draft;
the first implementing commit sets it `In implementation`). New work: a
defaulted `MorphApp::on_script` hook with `Command::Custom`, and
`screenshot <name> compare <golden.png>`. It is requested for a consumer's
scripted tests; libmorph stays ignorant of it. A live socket mode and a
public `capture_rgb` were considered and dropped by the owner before any
code. Released as 0.11.0 (Rule 5.4: `Script::parse` accepts verbs it used to
reject).

## 2026-11-21 22:38 EST — App verbs and golden compare: departures

Plan: `docs/design/20261121_01_APP_VERBS_AND_GOLDEN_COMPARE_PLAN.md`, step 2:
no example script was added; the tests (`tests/script_compare.rs`) are the
worked example, since a golden needs an app that draws something known.
Step 1: the plan's status change and amendment missed the code commit and
followed it in `2092b1d` and `bbf1f74`.

## 2026-12-05 20:12 EST — Desktop keychain: libkeychain's vaults, and macOS app bundles

Plan: `docs/design/20261205_02_DESKTOP_KEYCHAIN_PLAN.md`, as amended at
18:40 EST, approved by the owner. libmorph moves to libdevice 0.1.5 and
libmobile 0.5.6 together (both on libkeychain 0.1.1), and a `key-vault`
feature gives apps libkeychain's `KeyVault` and `BlobStore` over
libmorph's key store and secure store. Then a macOS `.app` bundle from
libmorph-build (`macos_app`, `libmorph-bundle`) and `scripts/macos.sh`
to build, sign ad hoc and open it. Work is on the branch `keychain`.

## 2026-12-05 20:21 EST — Desktop keychain, step 1: libkeychain's vaults; departures

Plan: `docs/design/20261205_02_DESKTOP_KEYCHAIN_PLAN.md`, step 1 as
amended at 18:40 EST. Small departures and notes:

- libmobile's pin in libmorph and libmorph-build moves to 0.5.6
  (`a8d8af9`) in one commit, with libdevice 0.1.5, under the Rule 3.1
  exception recorded on 2026-11-19 21:38 EST (`links = "libmobile"`).
  Cargo.lock was regenerated from outside the checkout, so the main
  checkout's `.cargo/config.toml` patches were not used; cargo's resolver
  also moved three `windows-sys` references from 0.61.2 to 0.52.0,
  Windows-only and both already in the lock.
- `ctx.blob_store()` returns libmorph's own `SecureStore`, which
  implements libkeychain's `BlobStore`, rather than a libkeychain type:
  libkeychain has no blob store over another store, and the clone is the
  same blobs as `ctx.secure_store()`. Its trait methods map
  `SecureStoreError` to `VaultError` (`InvalidName`, `DeviceLocked`,
  `Corrupt`, `Platform` one for one, others as `Platform` with their text).
- `ctx.key_vault::<K>()` returns `Option<EngineVault<K, Vault>>`, an
  owned vault over a clone of `ctx.key_store()`'s `Vault`, generating
  with no flags; an app wanting flags uses `EngineVault::with_flags`.
- The test of the amendment's item 3 is `tests/key_vault.rs`, a scripted
  run over libdevice's memory vault and store (features `script` and
  `key-vault`). The clean-clone check: `cargo generate-lockfile` in a copy
  of the tree with an empty `CARGO_HOME`, `GIT_CONFIG_GLOBAL=/dev/null`,
  `GIT_CONFIG_NOSYSTEM=1`, `GIT_TERMINAL_PROMPT=0` and no SSH agent or
  GitHub token resolves libdevice, libmobile and libkeychain from GitHub.

## 2026-12-05 20:28 EST — Desktop keychain, step 3: the macOS bundle; departures

Plan: `docs/design/20261205_02_DESKTOP_KEYCHAIN_PLAN.md`, step 3
(decision 5). Small departures and notes:

- The `securestore` example is bundled from a new package,
  `examples/macos/securestore` (`libmorph-example-securestore-macos`),
  whose binary is `examples/securestore.rs` itself and whose build script
  calls `macos_app`. libmorph's own examples share libmorph's `build.rs`,
  which every app depending on libmorph runs, so the bundle cannot be
  described there. The binary keeps the name `securestore`, so the bundle
  uses the same Keychain service (`libmorph.securestore`) and data
  directory as `cargo run --example securestore`.
- The bundling is public as `libmorph_build::macos::assemble`, which the
  `libmorph-bundle` binary runs; a binary can only call its crate's public
  API.
- The build script stages the bundle in `target/<profile>/macos/<binary>/`
  (`Contents/Info.plist`, `Contents/Resources/<binary>.icns`, and a `name`
  file); `libmorph-bundle` copies it and the executable into
  `target/<profile>/<Name>.app`, replacing any earlier bundle.
- The icon is given as a PNG path (`MacApp::icon_png`), the same master an
  Android build gives `gradle::Icon::png`, rather than a `gradle::Icon`,
  whose fields are libmobile's own. It is used as drawn, with no Android
  mask or background, in ten PNG entries from 16 to 1024 px. The
  `securestore` example has no icon, as on Android.
- Apple's bundle ids do not allow `_`, so `macos_app` turns each `_` of an
  Android application id into `-`. `LSMinimumSystemVersion` defaults to
  `MACOSX_DEPLOYMENT_TARGET`, else 11.0.

## 2026-12-05 20:31 EST — Desktop keychain, step 4: scripts/macos.sh; departures

Plan: `docs/design/20261205_02_DESKTOP_KEYCHAIN_PLAN.md`, step 4
(decision 6). Small departures and notes:

- The package and binary are `PACKAGE` and `BINARY` at the top of the
  script (the `securestore` example's); an app copies the script and sets
  them, as flankr set `APP_ID` in its copy of `android.sh`.
- `libmorph-bundle` is built from this workspace by default; an app's copy
  points `LIBMORPH_BUNDLE` at one installed with `cargo install --git
  https://github.com/tmzt/libmorph --tag libmorph-build-v<version>
  libmorph-build`.
- cargo runs with `--manifest-path` from the caller's directory, not
  after a `cd`, so a `.cargo/config.toml` applies only when the script is
  run from inside the tree. The bundle's directory follows
  `cargo metadata`'s target directory and a `--target` among the extra
  cargo args.
- After signing, `codesign --verify --strict` checks the bundle. With
  `--open`, `open --stdout/--stderr` sends the app's log to
  `target/<profile>/<binary>.log`, since an app opened from Finder has no
  terminal.
- libmorph-build is not changed by this step.

## 2026-12-06 12:26 EST — Desktop apps, step 1: the desktop window; departures

Plan: `docs/design/20261205_01_DESKTOP_APPS_PLAN.md`, step 1 (decisions 1
to 3, as amended at 12:20 EST). Small departures and notes:

- The runner's own `config::Launch` (the parsed command line, internal)
  is renamed `config::Startup`, so the public `Launch` of the amendment
  can take the name.
- Two constructors beside the plan's types: `Launch::new(window)` (the
  amendment's) with `Launch::default()` as the emulated device, and
  `DesktopWindow::new(size)`, resizable, at least 480 × 600 and keeping
  its frame. `DesktopWindow`'s fields stay public as written.
- `--morph-window` is parsed only with the feature; without it, it is an
  unknown option as before. The help text lists it either way, marked as
  the feature's.
- The display's visible area is `NSScreen.mainScreen.visibleFrame` less a
  28-point title bar, so the window's content fits.
- In a desktop window `ctx.device_spec()` is the host: id `desktop`,
  name `Desktop`, the window's size in pixels, the window's scale as its
  pixel ratio, and no insets, cutouts or corners.
- `remember_frame` is accepted and not yet read; it is step 2's.
- Checked on the Mac mini: `cargo run --example touch --features desktop`
  opens a window titled "touch" with 1280 × 800 points of content that
  resizes (to 900 × 700 through System Events); with `--morph-window
  emulated`, and without the feature, the S24 opens at 424 × 918 and does
  not resize.

## 2026-12-06 12:29 EST — Desktop apps, step 2: resizing and the kept frame; departures

Plan: `docs/design/20261205_01_DESKTOP_APPS_PLAN.md`, step 2 (decision 4,
and decision 2's `remember_frame`). Small departures and notes:

- Correction: the step 1 entry above is headed 12:26 EST; the system
  clock read 12:25 EST when it was written.
- The size reaches the app as `Resize { width, height, scale_factor }`
  (logical points, `#[non_exhaustive]`, with `Resize::from_physical`),
  through `MorphApp::on_resize(ctx, size)`. It is called in every winit
  window, emulated or not, and also once when the window first appears;
  a minimised window's zero size is not passed on. Unlike the input
  hooks it may come with the device released.
- The frame is the window's content: its top-left corner (winit's
  `inner_position`, which is also where `with_position` puts a new
  window's content) and its size, in points, in
  `<data dir>/libmorph-window-frame` as `x y width height`. It is
  written when the app quits or its window closes, not on every move.
  It is used only if, with its title bar, it lies wholly on one display
  and is at least the window's minimum; otherwise the app's size is
  used and the frame is logged as not used.
- Checked on the Mac mini with the `touch` example: the app heard
  1280 × 800, 1000 × 700, and 480 × 600 when 300 × 300 was asked (the
  minimum), and reopened at the same place and size after ⌘Q; a frame
  set off every display was not used. Drawing during a mouse drag of the
  corner was not checked here: System Events resizes in one step.

## 2026-12-06 12:32 EST — Desktop apps, step 3: scrolling, the right button and cursors; departures

Plan: `docs/design/20261205_01_DESKTOP_APPS_PLAN.md`, step 3 (decision 5).
Small departures and notes:

- `on_scroll(ctx, dx, dy, phase)` takes the existing `TouchPhase` as its
  phase rather than a new type: a trackpad gesture runs `Started`,
  `Moved`, `Ended`, its momentum follows as `Moved`, and a wheel's notch
  is `Moved`. `dx` and `dy` are physical pixels, positive when the
  content should move right and down (winit's sign); a wheel that counts
  lines gives 40 points a line.
- `on_secondary_click(ctx, x, y)` comes on the right button's press, at
  the cursor's last position.
- Both come only in a desktop window. In the emulated device trackpad
  fingers stay touches and the right button stays unused, as before.
- `ctx.set_cursor(Cursor)` is on every target and kept in the context,
  with `ctx.cursor()` to read it back; the winit runner shows it after
  each event when it changed, in any winit window. `Cursor` is
  `#[non_exhaustive]`: `Arrow` (the default), `Hand`, `Text`,
  `ResizeHorizontal`, `ResizeVertical`.
- The new example is `examples/desktop.rs` (`required-features =
  ["desktop"]`), a Compact window.
- Checked on the Mac mini with synthetic events (CGEvent): three wheel
  notches of 3 lines moved the list 120 points each, 120 pixels moved it
  120, 2 lines back moved it 80; moving onto the button set `Hand` and
  off it `Arrow`; a right click and a left click on the button reached
  the app. The cursor's shape on screen was not seen here: this
  session's screen captures show only the desktop picture.

## 2026-12-06 12:38 EST — Desktop apps, step 4: the standard macOS menus; departures

Plan: `docs/design/20261205_01_DESKTOP_APPS_PLAN.md`, step 4 (decision 6
as amended at 12:20 EST), and decision 5's modifiers. Small departures
and notes:

- The app menu also has Services, as winit's default menu and every
  standard Mac app do. A desktop window's event loop is built with
  winit's default menu off, and libmorph installs its own after each
  event in which `ctx.menus()` changed (and once at the start). The
  emulated window keeps winit's default menu.
- `Menus` has getters (`settings()`, `window_list()`, `edit_menu()`)
  beside the amendment's `enable_*` and `disable_*`. `ctx.menus()`,
  `Menus`, `StandardItem` and `on_menu` are on every target, as
  `on_scroll` is; outside a desktop window on macOS they do nothing.
- Item titles use the app's name from `NSRunningApplication`: the
  bundle's name when run from an .app, else the process's. The desktop
  window's title uses the same name.
- Settings and the Edit items go to a small Objective-C target
  (`LibmorphMenuTarget`) that queues them; the runner delivers them after
  the event in which they were chosen. With the Edit menu on, ⌘Z, ⇧⌘Z,
  ⌘X, ⌘C, ⌘V and ⌘A are its key equivalents and take the same path.
- Decision 5 says keys reach `on_key` "with the modifiers". `on_key`'s
  signature is not changed, which would break every app: the modifiers
  are read with a new `ctx.modifiers()` (`Modifiers { shift, control,
  alt, command }`, `#[non_exhaustive]`), kept from winit's
  `ModifiersChanged` in every winit window.
- While text input is active, a key with ⌘ held no longer types its
  letter: ⌘V appends the clipboard's text, ⌘C copies the whole text, ⌘X
  copies and clears it, and other ⌘ keys do nothing. Before this, ⌘V
  typed a "v". Outside text input, an Edit item reaches `on_key` as its
  letter with `ctx.modifiers().command` set (and `shift` for Redo).
- Checked on the Mac mini through System Events with the `desktop`
  example: the menu bar was desktop, Edit, Window; Settings… reached
  `on_menu` by click and by ⌘,; Edit › Copy reached `on_key` as `c`
  with command; in the text field Edit › Paste and ⌘V appended the
  clipboard, Edit › Copy copied the text and ⌘X cut it; ⇧⌘Z reached
  `on_key` as `z` with command and shift; ⌘M minimised; Quit from the
  menu and ⌘Q quit. The `touch` example, which turns nothing on, had only
  the app menu without Settings, and About opened the About panel.
  Plain keystrokes sent right after a scripted menu click were sometimes
  lost; with a click or key in the window first they all arrived, so
  this was taken to be System Events' clicks, not the app.

## 2026-12-06 12:42 EST — Desktop apps, step 5: scripts; departures

Plan: `docs/design/20261205_01_DESKTOP_APPS_PLAN.md`, step 5 (decision 7
as amended at 12:20 EST). Small departures and notes:

- Correction to the step 4 entry: the change that keeps ⌘ keys from
  typing in text input now applies in a desktop window only. In the
  emulated window, with or without the feature, text input behaves as
  before (⌘V still types a "v").
- `ScriptRun` is unchanged, since tests and apps build it as a struct
  literal and a new field would break them. Instead
  `script::run_with(script, run, launch)` (features `script` and
  `desktop`) runs in `launch.window`, as `run_with` does for a window,
  and `--morph-script` in an app started with `run_with` (or given
  `--morph-window`) runs in the app's choice.
- A scripted desktop run is at one pixel a point, with the host's spec
  as in a window (id `desktop`), no overlay and no safe area. A
  `Fraction` size is of 1280 × 800, as there is no display.
- `resize W H` is in points at the run's pixel ratio; in an emulated run
  that is the device's ratio. Like `geometry`, it is accepted while
  suspended. It also calls `on_resize`, which `geometry` does not.
- Checked: `tests/desktop_script.rs` runs a Compact desktop window
  through `resize 800 600` and `resize 1440 900`; the app starts with
  spec `desktop` at 1024 × 768 and no safe area, hears both resizes, and
  the screenshots are 1024 × 768, 800 × 600 and 1440 × 900. The
  `desktop` example's script, `examples/scripts/desktop.morph`, gave the
  same three sizes (`out/desktop/20261206_01_resize_script/` in the main
  checkout).

## 2026-12-06 16:06 EST — Large screens and windows, steps 1 to 4; departures

Plan: `docs/design/20261206_01_LARGE_SCREENS_AND_WINDOWS_PLAN.md`.

Steps 1 to 4 are built. Steps 1 to 3 were checked on a Galaxy Tab S9+
(`out/large-screens/LOG.md`). Step 4 still waits for its check on the
Mac mini. Small departures, each needed to make the plan work:

- **Step 1:** Android also calls `on_resize` once its first window is
  made, so an app learns its size the same way on every start.
- **Step 2:** the script key names gain `up`, `down`, `left`, `right`,
  `enter`, `tab`, `backspace` and `delete`, so scripts can press the new
  keys. `KeyRouting` now keeps an answer for every key, not a fixed list,
  since `Key` grew.
- **Step 2:** libmobile 0.5.8 makes its hidden text field focusable only
  while text input is active. Before, Android moved focus to it at the
  first hardware key, and letters went into it instead of reaching the
  app. libmorph and libmorph-build move to 0.5.8 together;
  libmorph-build takes a release of its own with libmorph 0.13.0.
- **Step 3:** the `desktop` example scrolls its list by dragging, since a
  tablet without a mouse has no wheel. It also builds for Android, as the
  new package `examples/android/desktop`.
- **Step 4:** `DesktopWindow` gains a public field `at`, which a struct
  literal must now name. The 0.13.0 entry marks it **Breaking**.
- **Step 4:** another window's frame does not run `update`; only the
  frames of the focused window (else the main one) do, so `update` runs
  once a frame however many windows are open.

## 2026-12-06 17:52 EST — Desktop keychain, steps 6 and 7: departures

Plan: `docs/design/20261205_02_DESKTOP_KEYCHAIN_PLAN.md` (the 15:05, 17:39
and 17:42 EST amendments).

- **Step 6, the key's partition list.** After importing the identity,
  `scripts/macos.sh` also runs `security set-key-partition-list -S
  apple-tool:,apple:,codesign: -s -l <name>`, which asks for the login
  password in the terminal. Without it, codesign failed with
  `errSecInternalComponent` once the Keychain had relocked.
- **Step 6, where signing runs.** codesign could use the identity only
  from the owner's own shell. Commands run by an agent got
  `errSecInternalComponent`, even with the Keychain unlocked and outside
  the sandbox. An agent builds and bundles; the owner runs the signing.
- **Step 6, checked so far** with the identity `flankr development`, not
  `libmorph development`: the securestore example signs
  (`Authority=flankr development`). Making `libmorph development`,
  `--regenerate-signing-key`, and a rebuild without a Keychain dialog are
  still to check.
- **Step 7.** Checked: the securestore example, with `KEY_NAMESPACE` set,
  keeps `counter` and `device` under
  `dev.highbay.libmorph.example.securestore` and `….keys`, with no
  "libmorph" in any service or account.

## 2026-12-07 23:29 EST — Pausing capture (plan 20261207_01_CAPTURE_PAUSE_PLAN)

New planned work: `Audio::pause_capture`, `resume_capture` and `capture_paused`, and `AudioState::Released`, on libmobile 0.5.9's `CaptureStream::release`; asked for by the owner, so an app can release the microphone while its voice is off.

## 2026-12-07 23:57 EST — Capture pause, step 2: departures (plan 20261207_01_CAPTURE_PAUSE_PLAN)

- **libmobile 0.5.11, not 0.5.9.** The plan names libmobile 0.5.9. That
  number was already taken by libmobile's QR reader on libtextcode 0.1.0,
  on a branch merged later. The capture release came out as 0.5.10, and
  0.5.11 carries both, so libmorph pins 0.5.11 (`7ba2b9a`) in both
  `libmobile` lines.
- **The space bar in the example.** Step 2 names a two-finger tap. A
  desktop with a mouse can't make one, so the example also takes the
  space bar to pause or resume capture, for the Mac check.
- **A one-finger tap cycles the mode as it ends,** no longer as it
  starts. Otherwise the first finger of a two-finger tap would also change
  the mode.

## 2026-12-12 14:55 EST — libmobile 0.5.12 and plugin files through libmorph-build

Plan: libmobile's docs/design/20261212_01_PLUGIN_FILES_PLAN.md, its
follow-up "libmorph-build turns `plugin-files` on in a patch release",
asked for by the owner. libmorph and libmorph-build move from libmobile
0.5.11 to 0.5.12 (compatible) together, so an app can build with both;
libmorph-build enables libmobile's `plugin-files`, so
`libmorph_build::gradle::Project::plugin_root` and
`gradle::plugin_file` are available through its re-export. Patch
releases: libmorph 0.13.4, libmorph-build 0.5.10.

## 2026-12-12 16:04 EST — memory samples (draft plan)

Plan: docs/design/20261212_01_MEMORY_SAMPLES_PLAN.md, drafted at the
owner's request after Felt slowed the S23. `MorphContext::memory_sample`
and `set_memory_samples` will log the process's memory and wgpu's
allocator report, on a timer and on request; no code until the owner
approves the plan.

## 2026-12-12 16:18 EST — memory samples: step 3's comparison corrected

Plan docs/design/20261212_01_MEMORY_SAMPLES_PLAN.md, step 3. Its **Done
when:** compares a sample's pss with `dumpsys meminfo`'s TOTAL PSS within
5%. That cannot hold: TOTAL PSS includes the driver's graphics memory (GL
and EGL mtrack), which section 2 says is in neither of a sample's numbers.
On the S23 Felt's smaps_rollup gave Pss 83,392 kB while `dumpsys meminfo`
gave TOTAL PSS 338,007 kB with GL mtrack 207,492 kB and EGL mtrack 49,680
kB, leaving 80,835 kB. The check is made against TOTAL PSS less those two
lines, within 5%; the rest of step 3 stands.

## 2026-12-12 16:35 EST — memory samples: step 3 compares pss with swap

Plan docs/design/20261212_01_MEMORY_SAMPLES_PLAN.md, step 3, after the
entry "step 3's comparison corrected". `dumpsys meminfo`'s TOTAL PSS
counts swapped-out memory as well; on the S23, after a pause Android had
swapped about 24 MB of Felt out, and a sample's pss alone was 25% below
TOTAL PSS less GL and EGL mtrack, while pss plus swap pss was within 0.3%.
The check is made with a sample's pss plus swap pss. Run logged in Felt's
out/poker/log.md (20261212_22_phone_memory_samples): step 3 holds.

## 2026-12-13 01:05 EST — Frames on request (plan 20261213_01_FRAMES_ON_REQUEST_PLAN)

New planned work: `MorphContext::request_frame()`, `request_frame_at(Instant)` and `frame_requester()`, with `update` and `render` run only for a due frame on desktop, web and Android (over libmobile's redraw plan, 20261213_01_REDRAW_AND_CONTROL_FLOW_PLAN, released as 0.5.13), the frames an app cannot know about scheduled by libmorph, the pumps moved out of the frame, and `RenderStatus::Skipped` kept and logged for a due frame; a timed `idle` example with a log checker tests it before Felt adopts it. Asked for by the owner, so a still screen stops drawing. Draft, awaiting approval; a behaviour change, so 0.14.0.

## 2026-12-13 05:11 EST — Frames on request: departures in steps 1 to 6

Plan docs/design/20261213_01_FRAMES_ON_REQUEST_PLAN.md, small departures
needed to make it work (Rule 1.7), by step:

- **Step 1.** libmorph-build has to move to libmobile 0.5.13 too: libmobile
  declares `links = "libmobile"`, so two versions cannot be in one graph.
  Both manifests moved in one commit and libmorph-build 0.5.11 was
  released (tag `libmorph-build-v0.5.11`), although the plan left
  libmorph-build untouched. The step 1 adapter used `ControlFlow::Poll`
  while visible, as before. The Android clippy check is run with `--lib`:
  `--all-targets` for aarch64-linux-android already failed before this
  plan (config.rs tests and examples/touch.rs's env_logger).
- **Step 2.** `Launch` and `FramePacing` are available without the
  `desktop` feature and `run_with` is no longer gated on it, so Android
  and the web can be given a `Launch`; `Launch::new` and `.window()`
  stay desktop-only, and `Launch` keeps `Copy` and `PartialEq`. An
  internal `FrameReason::Continuous` names the frames `Continuous` pacing
  asks for. `Overlay` is never requested: the overlay has no changing
  state. A frame for a requested time does not chain `dt` (capped at one
  period). Scripted runs pump inside the frame, so the goldens are
  unchanged, and the memory sampler counts frames rather than loop
  iterations. The shell's pump test uses a media answer, since scripted
  audio is silent. The script runner prints `libmorph: frames requested:
  N`.
- **Step 3.** No example was changed to `OnRequest`: under the amendment
  of 01:21 every example but `idle` stays `Continuous`, so step 3's
  **Done when** (with `touch`) needs a local, uncommitted change to
  `touch`; the commands are in out/frames/LOG.md. The Mac's screen was
  locked throughout, so no window check was run.
- **Step 4.** The frame target on Android is now plus one period
  (`vsync_period`), not the Choreographer's frame time: std's `Instant`
  cannot be made from CLOCK_MONOTONIC nanoseconds without a
  `clock_gettime` call, which libmorph does not make outside libmobile. A
  libmobile `Vsync` instant would fix it. The APKs were not built (disk:
  about 1.4 GB free); every Android example crate passes clippy for
  aarch64-linux-android. The plan's `scripts/android.sh` is
  `examples/android/build.sh` in libmorph.
- **Step 5.** The Skipped line is logged at `info`. The README's "Frames
  on request" section is written in the release commit (amendment of
  01:18), not here.
- **Step 6.** A frame whose surface gives no image while hidden
  (`Occluded`, or no surface) is held for 250 ms unless an event requests
  one first; a timeout, outdated or lost surface still retries at once.
  Without it a locked Mac's hidden window ran 109,863 skipped redraws in
  5 s; with it, 19. The `idle` log adds keys the plan did not list
  (`target=`, `anim=`, `after_skip=` on `frame`, `second=` on `summary`)
  and two events (`ev=start`, `ev=layout` with the tag's pixel), and its
  `ev=screencap` lines name a file and are matched by log order, not by
  `t`. The checker reads raw captures with `od` and `wc` besides bash and
  awk. The 120 s Mac and S23 runs, the APK and the battery reading are
  still to do; their commands are in out/frames/LOG.md.

## 2026-12-13 12:03 EST — Owner's approval: the 250 ms hold for a hidden window (frames on request plan, step 6)

The owner approved keeping the departure recorded in the addendum above:
a hidden or occluded surface holds its frame for 250 ms unless an event
asks for one, under both `FramePacing` modes. It replaces a busy loop
of about 22,000 redraws a second on a locked Mac. It is listed as
Changed in VERSIONS.md's 0.14.0 entry.

## 2026-12-22 21:17 EST — a surface reconfigured only when it must be, and device features

Plan: `docs/design/20261222_01_SURFACE_RECONFIGURE_AND_DEVICE_FEATURES_PLAN.md` (new). A same-size resize leaves the surface alone; every surface configure runs in a validation error scope on native targets and is retried before the next frame if wgpu rejects it; `MorphApp::features` and `FeaturesRequest` let an app require or prefer device features. Released as 0.15.0. Asked for by the owner after libfelt-demo panicked on the Pixel 10 Pro and could not ask for `TIMESTAMP_QUERY`.

## 2026-12-22 21:22 EST — surface reconfigure and device features plan, step 1: departures

Plan: `docs/design/20261222_01_SURFACE_RECONFIGURE_AND_DEVICE_FEATURES_PLAN.md`, step 1. A configure needs a real surface, which neither the unit tests nor a scripted run have (its target is offscreen), and the decision before acquiring is three lines inline in `managed_frame` and `acquire_frame`, not a helper. So step 1 adds no unit test, and its check is the device one: libfelt-demo on libmorph at this commit, drawing every frame without waiting on its submissions, started 8 times of 8 on the Pixel 10 Pro with no panic and no configure rejected. The initial configure in `Opened::configure` is guarded too, but logs only: it has no context to set `configure_pending` on.
