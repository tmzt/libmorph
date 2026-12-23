# VERSIONS

Each change of a crate version in this workspace and the public API changes
it carries (AGENTS.md, Rule 5). Internal changes are not listed, and there
is no entry without a version change. Entries are appended, oldest first,
and never edited.

## libmorph 0.1.0 — 2026-10-14 (`9bf131f`, tag `v0.1.0`)

Initial release, and every change up to `8f19048`. Recorded retroactively
on 2026-10-16; the tag was added on 2026-10-16.

## libmorph-build 0.1.0 — 2026-10-14 (`933c5be`, tag `libmorph-build-v0.1.0`)

Initial release. Recorded retroactively on 2026-10-16; the tag was added on
2026-10-16.

## libmorph 0.2.0 — 2026-10-16 (tag `v0.2.0`)

Audio output device and streaming sources
(`docs/design/20261016_01_AUDIO_DEVICE_AND_SOURCES_PLAN.md`). The commit is
the one tagged `v0.2.0`: the entry is written in that commit, which cannot
name its own hash.

- **Breaking:** on desktop and the web, the audio stream (voices and
  sources) pauses in winit's `suspended` and plays again in `resumed`, as
  it already did on Android.
- Added `Audio::add_source(Source) -> SourceId`, `remove_source`,
  `format() -> Option<OutputFormat>` and `set_master_volume`, with the
  types `Source` (`Box<dyn FnMut(&mut [f32]) + Send>`), `SourceId` and
  `OutputFormat { sample_rate, channels }`. Without `audio`, they exist and
  do nothing.
- Added the `audio-cpal` feature: `libmorph::cpal`, and
  `Audio::device() -> Option<&impl DeviceTrait>`, `stream_config()` and
  `sample_format()`.
- `stop_all` stops voices only; sources keep running.
- On Android, cpal now comes from libmobile 0.1.1 (`libmobile/cpal`); the
  libmobile version is compatible with 0.1.0.

## libmorph 0.2.1 — 2026-10-20 (tag v0.2.1)

Strictly additive (Rule 5.4), plan
`docs/design/20261016_02_PIPELINE_CACHE_PLAN.md`:

- Added `MorphContext::pipeline_cache() -> Option<&wgpu::PipelineCache>`:
  on Android with Vulkan, a cache kept in `<data_dir>/libmorph/`, loaded
  before `init` and saved after `init`, on suspend and on exit; `None`
  elsewhere. On Android the device is now requested with
  `Features::PIPELINE_CACHE` where the adapter offers it.

## libmorph 0.3.0 — 2026-10-22 (tag v0.3.0)

Audio capture (`docs/design/20261022_01_AUDIO_CAPTURE_PLAN.md`) and runtime
permissions for apps (`docs/design/20261022_02_APP_PERMISSIONS_PLAN.md`).
libmorph's own changes are additive; the minor bump comes from libmobile
(Rule 5.5).

- **Breaking:** on Android, libmobile 0.1.1 → 0.2.0 (libmorph re-exports
  its `AndroidApp` and cpal). Its `cpal` feature, which libmorph's `audio`
  turns on, now needs Android 9 (API 28).
- Added `MorphApp::audio_setup(&mut AudioSetup)` (no `self`, before audio
  opens), with `AudioSetup { output, capture, capture_mode }`
  (`#[non_exhaustive]`; defaults: output on, capture off, `Default` mode).
  With `output: false` no output stream opens.
- Added capture: `Audio::add_sink(Sink) -> SinkId`, `remove_sink`,
  `capture_format() -> Option<CaptureFormat>`, `capture_mode()` and
  `set_capture_mode(CaptureMode)`, with the types `Sink`
  (`Box<dyn FnMut(&Captured) + Send>`), `SinkId`, `Captured { samples,
  frame, time }`, `CaptureFormat { sample_rate, channels }` and
  `CaptureMode` (`#[non_exhaustive]`: `Default`, `Generic`, `Camcorder`,
  `VoiceRecognition`, `VoiceCommunication`, `Unprocessed`,
  `VoicePerformance`; Android input presets, ignored elsewhere). Without
  `audio`, they exist and do nothing. Capture pauses with the app.
- Added `MorphApp::on_capture_ready`, called once after `init` when capture
  has opened. On Android, with `capture` set, libmorph asks for
  `RECORD_AUDIO` itself if it is not granted, and opens capture once the
  user allows it.
- Added under `audio-cpal`: `Audio::capture_device()`,
  `capture_stream_config()` and `capture_sample_format()`; `None` on
  Android, where capture goes through libmobile's `CaptureStream`.
- Added runtime permissions: `MorphContext::request_permissions(&[&str]) ->
  Option<PermissionRequest>`, `permission_granted` and
  `should_show_rationale`, the hook `MorphApp::on_permissions(&Permissions)`,
  and the types `PermissionRequest` and `Permissions { request, permissions }`
  (`#[non_exhaustive]`, `granted()`). Off Android there are none: `None`,
  `true` and `false`.

## libmorph-build 0.2.0 — 2026-10-22 (tag libmorph-build-v0.2.0)

No changes of its own; the minor bump comes from its dependency (Rule 5.5).

- **Breaking:** libmobile 0.1.1 → 0.2.0, whose `gradle` module
  libmorph-build re-exports. `gradle_project` and `LINKS` are unchanged.
  Generated projects now carry libmobile's `bridge.PermissionPlugin`.

## libmorph 0.3.1 — 2026-10-22 (tag v0.3.1)

The secure store (`docs/design/20261022_03_SECURE_STORE_PLAN.md`) and the
key store (`docs/design/20261022_06_KEY_STORE_PLAN.md`). All additions.

- **Feature `secure-store`** (off by default):
  - `MorphContext::secure_store() -> Option<&SecureStore>`: `get`,
    `put`, `put_with`, `delete` and `protection()`, with `PutOptions`,
    `Protection`, `SecureStoreError`, `MAX_NAME_LEN` and
    `MAX_VALUE_LEN`.
  - `MorphContext::key_store() -> Option<&Vault>`, and `libmorph::key_store`,
    which is libmobile's engine on Android and libdevice's elsewhere. At the
    root: `SecretKey`, `SealToken`, `Vault`, `KeyStoreError`,
    `FLAG_DEVICE_UNLOCK_REQUIRED` and `FLAG_APP_UNLOCK_REQUIRED`.
  - It turns on libdevice's `secure-store`.
- **Feature `mobile-secure-store-no-strongbox`:** the passthrough to
  libmobile's `secure-store-no-strongbox`.
- `MorphApp::SECURE_STORE_ID`, a defaulted associated const: the
  namespace `libmorph.<id>`.
- The `script` feature also turns on libdevice's `test-vault`, so
  scripted runs get memory stores.
- **Dependencies:** libmobile 0.2.0 → 0.2.1 and libdevice 0.1.0 → 0.1.1,
  both compatible.

## libmorph-build 0.2.1 — 2026-10-22 (tag libmorph-build-v0.2.1)

No changes of its own.

- libmobile 0.2.0 → 0.2.1 (compatible), whose `gradle` module it
  re-exports, unchanged. Generated projects now carry libmobile's core
  `store.SecureStorePlugin` and `GeneratedPlugins.SECURE_STORE_STRONGBOX`.

## libmorph 0.3.2 — 2026-10-23 (tag v0.3.2)

URL schemes (`docs/design/20261022_07_URL_SCHEMES_PLAN.md`). All
additions.

- `MorphApp::on_open_url(&mut self, ctx, url: &str)`, with a default
  body: a link with a scheme the app's build script declared
  (`gradle_project(id).url_scheme("myapp")`). On Android, VIEW intents
  with data, after `init` (a link that started the app waits for it), in
  order; while suspended, after `on_resume`.
- `script::Command::Open(String)` and the script command `open <url>`
  (`Command` is `#[non_exhaustive]`). On an `open` line, `#` belongs to
  the URL.
- **Dependencies:** libmobile 0.2.1 → 0.2.2 (compatible).

## libmorph-build 0.2.2 — 2026-10-23 (tag libmorph-build-v0.2.2)

No changes of its own.

- libmobile 0.2.1 → 0.2.2 (compatible), whose `gradle` module it
  re-exports: `Project::url_scheme`, so
  `gradle_project(id).url_scheme("myapp")` works in app build scripts,
  and `codegen::url_scheme_filters`.

## libmorph 0.4.0 — 2026-10-24 (tag v0.4.0)

The foreground service (`docs/design/20261023_01_FOREGROUND_SERVICE_PLAN.md`),
opening links (`docs/design/20261023_02_OPEN_LINK_PLAN.md`), app storage
(`docs/design/20261023_03_APP_STORAGE_PLAN.md`) and memory pressure, stage 1
(`docs/design/20261024_01_MEMORY_PRESSURE_PLAN.md`).

- **Breaking:** `MorphContext::data_dir()` is now `Some` on every host with
  a filesystem: the per-app directory from libdevice on the desktop
  (`~/Library/Application Support/<APP_ID>` on macOS), the run's
  `storage/` in scripted runs, and Android's files directory as before.
  It is created before `init`, and is `None` only on the web or if it
  could not be created. The signature is unchanged.
- `MorphContext::cache_dir()`, created before `init` the same way.
- `MorphApp::APP_ID`, a defaulted const: the directory name on the
  desktop (default: the executable's stem).
- `MorphContext::open_link(url)` and `OpenLinkError`: http and https
  links, through libmobile on Android, libdevice's `NSWorkspace` on macOS,
  a new tab on the web; logged and not opened in scripted runs.
- `libmorph::service`: `start`, `update`, `update_text`, `stop`,
  `is_running`, `set_wake_lock`, `wake_lock_held`, with `ServiceOptions`,
  `NotificationContent`, `NotificationAction` (each with `new`),
  `LockScreenVisibility`, `Controls`, `ControlLabels`, `ServiceType`,
  `ServiceEvent`, `ServiceError` and `MAX_ACTIONS`. `Unsupported` off
  Android.
- `MorphApp::on_service(&mut self, ctx, &ServiceEvent)`, defaulted.
- `libmorph::battery`: `state`, `is_ignoring_optimizations`,
  `request_ignore_optimizations`, `open_settings`, `open_app_details`,
  `open_vendor_battery`, with `BatteryState`, `Page` and `BatteryError`.
- `libmorph::system_events`: `subscribe`, `current`, `Events`,
  `SystemEvent`, `SystemState`, `NetworkInfo`, `Transport`; and
  `subscribe_tokio` under the feature `tokio`. Off Android, only
  `Visible` from the window's lifecycle.
- `MorphApp::on_low_memory(&mut self, ctx)`, defaulted, and the script
  command `low-memory`.
- **Features:** `mobile-foreground-service`, `mobile-system-events`,
  `mobile-battery` and `tokio` (adds `tokio` 1 with `sync` only).
- **Dependencies:** libmobile 0.2.2 → 0.2.3 and libdevice 0.1.1 → 0.1.2,
  both compatible; on macOS libdevice's `open-link` is always on.

## libmorph-build 0.2.3 — 2026-10-24 (tag libmorph-build-v0.2.3)

No changes of its own.

- libmobile 0.2.2 → 0.2.3 (compatible), whose `gradle` module it
  re-exports: `Project::foreground_service`,
  `foreground_service_keeps_running` and
  `request_ignore_battery_optimizations`, and `gradle::ServiceType`.

## libmorph 0.4.1 — 2026-10-24 (tag v0.4.1)

The device's build info (`docs/design/20261024_02_DEVICE_INFO_PLAN.md`)
and memory pressure, stage 2
(`docs/design/20261024_01_MEMORY_PRESSURE_PLAN.md`). All additions.

- `MorphContext::build_info() -> Option<&BuildInfo>` and
  `BuildInfo { vendor, make, model }` (`#[non_exhaustive]`): Android's
  `Build.MANUFACTURER`, `BRAND` and `MODEL`; `None` on the desktop, the
  web and in scripted runs.
- `MorphApp::on_trim_memory(&mut self, ctx, TrimLevel)`, defaulted, and
  `TrimLevel` (`RunningModerate`, `RunningLow`, `RunningCritical`,
  `UiHidden`, `Background`, `Moderate`, `Complete`; ordered,
  `#[non_exhaustive]`).
- `script::Command::TrimMemory(TrimLevel)` and the script command
  `trim-memory <level>`.
- **Dependencies:** libmobile 0.2.3 → 0.2.4 (compatible).

## libmorph-build 0.2.4 — 2026-10-24 (tag libmorph-build-v0.2.4)

No changes of its own.

- libmobile 0.2.3 → 0.2.4 (compatible), whose `gradle` module it
  re-exports, unchanged. Generated projects now carry libmobile's core
  `bridge.BuildInfoPlugin` and `bridge.TrimMemoryPlugin`.

## libmorph 0.4.2 — 2026-10-24 (tag v0.4.2)

No public API changes of its own; released with libmorph-build 0.2.5's app
icons (`docs/design/20261024_03_APP_ICON_PLAN.md`).

- **Dependencies:** libmobile 0.2.4 → 0.2.5 (compatible).

## libmorph-build 0.2.5 — 2026-10-24 (tag libmorph-build-v0.2.5)

App icons (`docs/design/20261024_03_APP_ICON_PLAN.md`). All additions.

- libmobile 0.2.4 → 0.2.5 (compatible), now with its `icons` feature:
  `gradle::Icon` (`png`, `pngs`, `background_color`, `background_png`,
  `monochrome_png`, `full_bleed`) and `Project::icon`, through the
  existing `gradle` re-export, so `gradle_project(id).icon(..)` generates
  the Android launcher, round, adaptive and monochrome icons. It adds
  `image` 0.25 (PNG only) to app build scripts.

## libmorph 0.5.0 — 2026-10-28 (tag v0.5.0)

The camera (docs/design/20261028_01_CAMERA_CAPTURE_AND_QR_PLAN.md and its
amendment of 2026-10-28 14:46 EDT).

- **Breaking: libmobile 0.2.6 → 0.3.1.**
- **Breaking: feature `mobile-camera` is now libmobile's in-process camera**
  (`libmobile/camera`); the system camera app hand-off it used to enable is
  `mobile-camera-intent` (`libmobile/camera-intent`).
- Features `mobile-camera-capture` (`libmobile/camera-capture`) and
  `mobile-camera-qr` (`libmobile/camera-qr`).
- `libmorph::camera`: `Camera` (`capture_frame`, `cancel_capture`, `start_qr`,
  `start_preview`, `stop`, `preview`, `zoom_range`, `zoom`, `set_zoom`,
  `zoom_by`), `Facing`, `ScanId`, `CaptureId`, `CameraError`, `CameraEvent`,
  `ZoomSource`, `PreviewOptions`, `PreviewFrame`, `CaptureOptions`,
  `FrameFormat`, `Resolution`, `Frame`, `QrOptions`, `QrMode`,
  `ScreenExposure`, `QrCode`, `CAPTURE_TIMEOUT`; the wgpu `Viewfinder`,
  `ViewfinderOptions`, `Fit`. On every host; `Unsupported` off Android.
- `MorphContext::camera`, `MorphContext::open_app_settings`.
- `MorphApp::on_camera` (default body).
- `script::Command::{CameraQr, CameraFrame, CameraDeny}` (`camera-qr`,
  `camera-frame`, `camera-deny`, `camera-deny-forever`).

## libmorph-build 0.3.0 — 2026-10-28 (tag libmorph-build-v0.3.0)

- **Breaking: libmobile 0.2.6 → 0.3.1** (Rule 5.5): `libmorph_build::gradle`
  re-exports `libmobile::gradle`, and libmobile's 0.3 renamed its `camera`
  feature (`camera-intent` is the system camera app hand-off; `camera` is the
  in-process camera). No other change.

## libmorph 0.5.1 — 2026-10-28 (tag v0.5.1)

The clipboard's text (`docs/design/20261028_03_CLIPBOARD_PLAN.md`). Additive.

- libmobile 0.3.1 → 0.3.2 (compatible).
- `MorphContext::clipboard_text() -> Option<String>` and
  `MorphContext::clipboard_has_text() -> bool`, on every host: libmobile's
  `clipboard` on Android, libdevice's `clipboard::read_text` on macOS,
  `None` and `false` on other desktops, the web and in scripted runs.
- Feature `mobile-clipboard` (`libmobile/clipboard`).
- On macOS, libdevice's `clipboard` feature is turned on (no new crates).

## libmorph 0.5.2 — 2026-10-29 (tag v0.5.2)

Asking the user for a photo, a video or a file
(`docs/design/20261028_02_MEDIA_REQUEST_PLAN.md`). Additive.

- libmobile 0.3.2 → 0.3.4 (compatible).
- `MorphContext::media_request(&MediaRequest) -> MediaRequestId` and
  `MorphApp::on_media(&mut self, &mut MorphContext, &MediaResponse)` (a
  default body), on every host: libmobile's `media-request` on Android,
  a file input on the web, `MediaError::Unsupported` on the desktop and
  Android without the feature; script commands `media`, `media-camera`,
  `media-cancel`, `media-deny` and `media-deny-forever`.
- Module `libmorph::media`: `MediaRequestId` (`id()`); `MediaKind`,
  `CameraEntry`, `CameraPermission`, `Picker`, `Delivery`, `MediaData`
  (`#[non_exhaustive]` enums, as libmobile's); `MediaSource` (`Picked`,
  `Camera`); `MediaRequest` (`#[non_exhaustive]`, `Default`), `MediaItem`,
  `MediaReply`, `MediaResponse` (`#[non_exhaustive]`); `MediaError`
  (`#[non_exhaustive]`: libmobile's variants and `Unsupported`), with
  `Display` and `Error`; `MEDIA_MAX_BYTES`, `MEDIA_MAX_ITEMS`.
- Feature `mobile-media-request` (`libmobile/media-request`).
- The web build turns on the web-sys features `Blob`, `Event`, `File`,
  `FileList`, `HtmlInputElement` and `Navigator` (no new crates).

## libmorph 0.5.3 — 2026-10-29 (tag v0.5.3)

Writing text to the clipboard
(`docs/design/20261029_01_CLIPBOARD_WRITE_PLAN.md`). Additive.

- libmobile 0.3.4 → 0.3.5 and libdevice 0.1.2 → 0.1.3 (compatible).
- `MorphContext::set_clipboard_text(&self, &str) -> Result<ClipboardWrite,
  ClipboardError>` and `MorphContext::clipboard_can_write(&self) -> bool`,
  on every host: libmobile's `clipboard::write_text` on Android under
  `mobile-clipboard`, libdevice's `clipboard::write_text` on macOS, a log
  line only in scripted runs, `ClipboardError::Unsupported` on other
  desktops, the web and Android without the feature.
- `libmorph::ClipboardWrite` (`#[non_exhaustive]`: `SystemNotice`,
  `Silent`) and `libmorph::ClipboardError` (`#[non_exhaustive]`:
  `Unsupported`, `Platform(String)`), with `Display` and `Error`.
- Feature `mobile-clipboard` now also gives the write (no new feature).

## libmorph 0.5.4 — 2026-10-29 (tag v0.5.4)

Audio streams that recover after a resume or a lost device
(`docs/design/20261029_02_AUDIO_STREAM_RECOVERY_PLAN.md`). Additive; no
dependency moves (libmobile 0.3.5, cpal 0.18.2).

- Fixed: a capture or output stream whose start fails on resume (Android's
  `InvalidState`), that cpal reports lost (`DeviceNotAvailable`,
  `StreamInvalidated`), or that delivers nothing for 1000 ms while it
  should run (not the web's output) is reopened with the same format,
  sinks, voices and sources: four attempts at 0, 250, 1000 and 3000 ms,
  then `Failed`. `on_capture_ready` is still called once per run, and
  `capture_format()` and `format()` never change.
- `MorphApp::on_audio(&mut self, &mut MorphContext, &AudioEvent)` (a
  default body), on the main thread before `update`, oldest first.
- `libmorph::AudioEvent` (`#[non_exhaustive]`: `Interrupted { stream,
  reason }`, `Restored { stream, attempts }`, `Failed { stream, reason }`),
  `libmorph::AudioStream` (`#[non_exhaustive]`: `Output`, `Capture`) and
  `libmorph::AudioState` (`#[non_exhaustive]`: `Closed`, `Running`,
  `Paused`, `Recovering`, `Failed`).
- `Audio::output_state(&self) -> AudioState`,
  `Audio::capture_state(&self) -> AudioState` and
  `Audio::restart(&self, AudioStream) -> bool`, on every host and in the
  stub without `audio` (`Closed`, `false`).
- `Audio::device()` and `capture_device()` (`audio-cpal`) are documented
  as the device first opened, which a reopen does not change.

## libmorph 0.6.0 — 2026-11-03 (tag v0.6.0)

The soft keyboard's options, action key and dismissal on Android
(`docs/design/20261024_06_TEXT_INPUT_PLAN.md`, step 1's Android path).

- **Breaking: libmobile 0.3.5 → 0.4.0** (Rule 5.5).
- **Breaking** (behaviour): on Android, `MorphContext::start_text_input`
  now applies its `TextInputOptions` (lines, keyboard type, action key,
  autocorrect) through libmobile's `set_text_input_with`, and the
  keyboard's action key, or Enter on one line, is
  `TextInputEvent::Action` with the keyboard left up; Done no longer
  closes it. The keyboard closed by the user or the system is
  `TextInputEvent::Dismissed`; editing stays active, so
  `start_text_input` shows it again.
- **Breaking:** `TextInputOptions::default()` has `autocorrect: true`, as
  the plan's defaults (libmobile's) say; it was `false`, and unused.

## libmorph-build 0.4.0 — 2026-11-03 (tag libmorph-build-v0.4.0)

- **Breaking: libmobile 0.3.1 → 0.4.0** (Rule 5.5): `libmorph_build::gradle`
  re-exports `libmobile::gradle`. Its Gradle and manifest output is
  unchanged; the Kotlin libmobile stages has the keyboard's new options.
  No other change.


## libmorph 0.6.1 — 2026-11-04 (tag v0.6.1)

An intent's own extras, delivered whole
(`docs/design/20261104_01_INTENT_EXTRAS_PLAN.md`, steps 1 and 2). Strictly
additive: no signature, type or observable behaviour of an existing item
changes, and an app that uses only `on_open_url` sees exactly what it saw.

- Added `libmorph::Intent` (`intent::Intent`): `action: Option<String>`,
  `data: Option<String>`, `extras: Vec<(String, String)>` and `is_new: bool`,
  with `extra(&self, key: &str) -> Option<&str>`. `Clone`, `Debug`,
  `Default`, `PartialEq`, `Eq`. libmorph's own type, field for field
  libmobile's `IntentData`, because a scripted run builds one on a desktop
  where libmobile is not compiled in.
- Added `libmorph::intent`, the module it lives in.
- Added `MorphApp::on_intent(&mut self, ctx, intent: &Intent)`, with a
  default empty body. Every Android intent, whole, after `init` and in
  order; one that arrives while suspended comes after `on_resume`. A `VIEW`
  intent carrying a URI calls `on_intent` and then `on_open_url`.
- Added the script command `intent <key>=<value> [<key>=<value> ...]`
  (`script::Command::Intent`), which delivers extras with no action, no data
  and `is_new: true`.
- Android: the runner forwarded only a `VIEW` intent's `data` and dropped
  every other intent and every extra. It now forwards each intent whole.
  `on_open_url` is called for the same intents as before.

## libmorph 0.7.0 — 2026-11-05 (tag v0.7.0)

An app declares the subsystems it takes, and `render` says whether to
present (`docs/design/20261105_04_OWNS_AND_THE_RENDER_STATUS_PLAN.md`).
Minor under Rule 5.4: `render`'s signature changes. Everything else is
additive and would have been a patch on its own; both parts ship in one
break deliberately, because adding `OWNS` while `render` stayed required
would leave every owning app writing a dead method.

- **Breaking:** `MorphApp::render` returns `RenderStatus` instead of `()`.
  Every impl changes: `-> RenderStatus`, with `RenderStatus::Drawn` at the
  end of a body that draws. It is a hard error at every impl, not a
  warning.
- **Breaking** (a required method becomes defaulted): `MorphApp::render`
  has a default body. It draws nothing, returns `RenderStatus::Skipped`
  and logs once, naming both ways out. An app that owns the frame writes
  no `render` at all; a managed app that has none now compiles, and the
  log is the only signal, because Rust cannot ask whether a method was
  overridden.
- **Breaking** (observable behaviour): a frame whose `render` returns
  `RenderStatus::Skipped` is not presented. The surface texture is dropped
  unpresented, the previous frame stays on screen, and the desktop overlay
  is not drawn either, since it goes over the app's own frame. `update`
  still runs. On the offscreen target of a scripted run a skipped frame
  leaves the texture's prior contents, so both targets report alike.
- Added `libmorph::RenderStatus`: `Drawn` and `Skipped`. `Clone`, `Copy`,
  `Debug`, `Eq`, `Hash`, `PartialEq`; not `#[must_use]`, as `KeyStatus` is
  not. Exhaustive.
- Added `libmorph::Owned`, a hand-rolled flags type over a `u32`, so no
  foreign type enters this crate's public API: `Owned::FRAME`,
  `Owned::empty()`, `Owned::of(&[..])` and `contains`, all `const fn`.
  There is deliberately no `BitOr`: `MorphApp::OWNS` is a `const` and is
  the only place an `Owned` is built, and a trait impl cannot be `const`
  on stable Rust, so `|` would fail with E0015 at every site that
  matters. `Clone`, `Copy`, `Debug`, `Default`, `Eq`, `Hash`,
  `PartialEq`.
- Added `MorphApp::OWNS: Owned`, defaulting to `Owned::empty()`. A set bit
  means libmorph does not drive that subsystem. `Owned::FRAME` is the only
  flag: the device, queue and surface cannot be the app's, because the
  surface comes from the window the platform's loop owns. Adding a flag
  later is strictly additive.
- Added `MorphApp::construct_frame(&mut self, ctx)`, with a default body
  that logs once. Called once per iteration when `OWNS` contains
  `Owned::FRAME`, after `update`, in place of libmorph's acquire,
  `render`, desktop overlay and present. A frame acquired in it is
  presented or dropped before it returns.
- Added `MorphContext::acquire_frame(&mut self) -> Result<AcquiredFrame,
  AcquireError>` and `MorphContext::present_frame(&mut self,
  AcquiredFrame)`. At most one frame per `construct_frame`; not acquiring
  is how an app skips an iteration. `present_frame` reconfigures a
  suboptimal surface afterwards, as the managed path does, and does not
  poll the device: pacing is the app's.
- Added `libmorph::AcquiredFrame`: `view: wgpu::TextureView`, `format`,
  `size: (u32, u32)` and `suboptimal: bool`, plus a private source. It
  owns its texture, because the app presents or drops it, where `Frame`
  lends a view libmorph presents itself.
- Added `libmorph::AcquireError`, `#[non_exhaustive]`: `NotOwned`,
  `NoSurface`, `NotReady`, `Outdated`, `Lost`, `Held`, `Validation`. It
  implements `Display` and `std::error::Error`.
- Added `MorphApp::wgpu_config(default: wgpu::SurfaceConfiguration, caps:
  &wgpu::SurfaceCapabilities) -> wgpu::SurfaceConfiguration`, an
  associated function with a default that returns `default`. Called at
  every attach when `OWNS` contains `Owned::FRAME` - the first window, and
  again after a rotation, a resume or a lost surface - and libmorph
  overrides `width` and `height` after it returns. By value in and out,
  as `limits` is. Not called for a managed frame, whose surface knob stays
  `SRGB_SURFACE`, and not called offscreen, where there is no surface.
- Added the `ownframe` example and `examples/scripts/ownframe.morph`: an
  app with `const OWNS: Owned = Owned::FRAME;` that presents a cleared
  frame, skips every fourth by not acquiring, and asks for the lowest
  latency the surface offers.
- libdevice and libmobile are now pinned by tag, `v0.1.3` and `v0.4.0`.
  Both are the versions already in use and every commit between each tag
  and the revision the lock held is documentation only, so no code
  changes and Rule 5.5 does not apply.

## libmorph 0.7.1 — 2026-11-05 (tag v0.7.1)

Strictly additive under Rule 5.4.

- Added the script verb `geometry <width> <height>`: the window reports a
  new size, in physical pixels, as it does when the device turns. It
  reaches the target and `ctx.device_spec().geometry`, which is what
  Android's `WindowResized` does. Accepted while suspended, where it sets
  the size the next `resume` attaches at. A turned window is not the old
  one reversed - the navigation bar and a display cutout sit on different
  edges - and the insets arrive on their own event, so the verb supplies
  the size rather than asking for a rotation.
- Added `libmorph::script::Command::Geometry { width, height }`. `Command`
  is `#[non_exhaustive]`, so a new variant is additive.
- `Shell::resize` now resizes a scripted run's offscreen target by
  replacing its texture, where it previously returned early unless the
  target was a surface and so did nothing. No public signature changes;
  a script can now resize, which it could not before.

Not covered, and unchanged: a scripted run has no swapchain, so the
surface's own reconfiguration, `MorphApp::wgpu_config` at the following
attach, the format kept across a change, and a frame held over one are
not reachable from a script. That wants a target that simulates a
swapchain.

## libmorph 0.8.0 — 2026-11-12 (tag v0.8.0)

A minor bump under Rule 5.4: two accessors' types and the timing of two
callbacks change. An app may now give its GPU back while it is off screen
(plan 20261111_03, The device may be absent).

- **Breaking:** `MorphContext::device()`, `queue()` and `adapter_info()`
  return `Option<&wgpu::Device>`, `Option<&wgpu::Queue>` and
  `Option<wgpu::AdapterInfo>`. They are `None` only while the device is
  released, which only an app with `GpuInBackground::Release` can reach;
  for any other app they are always `Some`. The change an app makes, once
  at the top of a callback that does GPU work:

  ```rust
  let Some(gpu) = ctx.gpu() else { return };
  ```

  (`RenderStatus::Skipped` from `render`, which in fact always has a
  device). `init` returns the app, so it uses `ctx.gpu()` in a `match` or
  keeps its GPU objects in an `Option`. `ctx.limits()` is unchanged and
  always answers; `ctx.pipeline_cache()` is also `None` while released.
- **Breaking:** `on_intent` and `on_open_url` are called when the intent
  or link arrives, also while the app is suspended, in arrival order,
  instead of after the next `on_resume`. An intent before `init` still
  waits for `init`.
- Added `libmorph::Gpu { device, queue }` (`Clone`) and
  `MorphContext::gpu() -> Option<Gpu>`.
- Added `GpuInBackground` (`Keep`, `Release { after }`;
  `#[non_exhaustive]`) and `MorphApp::GPU_IN_BACKGROUND`, default `Keep`,
  which keeps 0.7's behaviour. With `Release { after }` the device is
  released after `after` without a surface, or at once without one under
  a `TrimLevel::Background` or higher trim or low memory, and restored
  with the limits first granted at the next surface. On the desktop a
  hidden or minimised window is a suspension for a releasing app.
- Added `GpuEvent` (`Release`, `Restored`; `#[non_exhaustive]`) and
  `MorphApp::on_gpu(&mut self, ctx, &GpuEvent)`, default empty, called
  only for a releasing app, always with a device: `Release` before the
  device goes, `Restored` after a restore and before `on_resume`.
- Added `MorphApp::MEMORY_HINTS: wgpu::MemoryHints`, default
  `Performance`, used for every device request.
- Added the script verb `gpu-report` and `script::Command::GpuReport`
  (`Command` is `#[non_exhaustive]`). libmorph logs the allocator report
  at each suspend, release and restore, and `frames` is accepted while a
  script is suspended, where it passes time without drawing.
- `Viewfinder::upload` returns `false` and draws nothing without a device.

## libmorph 0.9.0 — 2026-11-16 (tag v0.9.0)

No libmorph camera protocol or event API changes.

- **Breaking:** libmobile 0.4.0 → 0.5.0 (revision `a7407e0`) (Rule 5.5).
  The camera QR implementation's private terminal-gap normalization is
  consumed through the existing `mobile-camera-qr` passthrough.


## libmorph-build 0.5.0 — 2026-11-16 (tag libmorph-build-v0.5.0)

- **Breaking:** libmobile 0.4.0 → 0.5.0 (revision `a7407e0`) (Rule 5.5).
  The `libmorph_build::gradle` re-export follows the compatible release;
  its public API is unchanged.

## libmorph 0.9.1 — 2026-11-16 (tag `v0.9.1`)

`QrOptions::terminal_qr_compatibility` is an additive setting for opting into
wider terminal QR line-spacing repair. Its default is `false`; the existing
short-gap repair remains the default.

- libmobile 0.5.0 → 0.5.1 (revision `f95f39d`) with the additive QR option.


## libmorph-build 0.5.1 — 2026-11-16 (tag `libmorph-build-v0.5.1`)

- libmobile 0.5.0 → 0.5.1 (revision `f95f39d`); the
  `libmorph_build::gradle` re-export follows the compatible release and its
  public API is unchanged.

## libmorph 0.9.2 — 2026-11-16 (tag `v0.9.2`)

- libmobile 0.5.1 → 0.5.2 (revision `75fb7d9`); the QR API and runtime
  behavior are unchanged.

## libmorph-build 0.5.2 — 2026-11-16 (tag `libmorph-build-v0.5.2`)

- libmobile 0.5.1 → 0.5.2 (revision `75fb7d9`); the
  `libmorph_build::gradle` re-export follows the compatible release and its
  public API is unchanged.

## libmorph 0.9.3 — 2026-11-19 (tag `v0.9.3`)

Memory pressure in grades (plan `20261119_03`). Additive:

- `MemoryPressure` (`UiHidden`, `Background`, `Low`; ordered,
  `#[non_exhaustive]`), with `MemoryPressure::from_trim(TrimLevel)` and
  `MemoryPressure::LOW_MEMORY`.
- `MorphApp::on_memory_pressure(ctx, pressure)`, defaulted: called right
  after each `on_trim_memory` and `on_low_memory`, also from the
  `trim-memory` and `low-memory` script verbs.
- `MorphContext::memory_pressure()`: the highest grade since the last
  resume, cleared before `on_resume`.

## libmorph 0.9.4 — 2026-11-19 (tag `v0.9.4`)

All files access, the shared storage root and media scans (plan
`20261119_01`). Additive:

- `libmorph::shared_storage`: `AllFilesAccess` (`Granted`, `Missing`,
  `NotRequired`) and `SharedStorageError`, both `#[non_exhaustive]` and
  re-exported at the root, and `MAX_SCAN_PATHS`.
- `MorphContext::all_files_access`, `open_all_files_access_settings`,
  `external_storage_dir` and `scan_media`, on every host.
- Features `mobile-all-files-access` and `mobile-media-scan`.
- The script verb `all-files-access granted|missing|not-required`.
- libmobile 0.5.2 → 0.5.3 (revision `cbcbbeb`), semver-compatible.

## libmorph-build 0.5.3 — 2026-11-19 (tag `libmorph-build-v0.5.3`)

- libmobile 0.5.2 → 0.5.3 (revision `cbcbbeb`): the `libmorph_build::gradle`
  re-export gains `Project::all_files_access()`, which declares
  `MANAGE_EXTERNAL_STORAGE` (additive).

## libmorph 0.9.5 — 2026-11-19 (tag `v0.9.5`)

Disk space and disk pressure (plan `20261119_02`, as amended). Additive:

- `libmorph::disk`: `DiskSpace`, `DiskPressure` (`Unknown`, `None`, `Low`,
  `Critical`; ordered), `DiskPressureReport` (its `space` `None` when
  `Unknown`) and `DiskError`, all `#[non_exhaustive]`; `DiskThresholds`
  (`DEFAULT`, `new`, `low_threshold`, `grade`), `DiskWatch` (`DEFAULT`,
  `interval_clamped`, `MIN_INTERVAL`, `MAX_INTERVAL`) and `DiskVolume`.
- `MorphApp::DISK_WATCH` (default `None`) and `MorphApp::on_disk_pressure`,
  defaulted: the starting grade after `init`, then each change of an
  automatic reading; `Unknown` when there is no current reading.
- `MorphContext::disk_space`, `disk_pressure` and `check_disk_now` (which
  returns its grade and never calls the hook).
- Feature `mobile-disk-space`; the script verb `disk-space <free> <total>`
  and `disk-space unreadable`.
- libmobile 0.5.3 → 0.5.4 (revision `8a2d39b`) and libdevice 0.1.3 →
  0.1.4 (tag `v0.1.4`), both semver-compatible.

## libmorph-build 0.5.4 — 2026-11-19 (tag `libmorph-build-v0.5.4`)

- libmobile 0.5.3 → 0.5.4 (revision `8a2d39b`), moved with libmorph's pin
  (libmobile's `links` key allows one copy in the workspace); the
  `libmorph_build::gradle` re-export follows the compatible release and its
  public API is unchanged.

## libmorph 0.10.0 — 2026-11-19 (tag `v0.10.0`)

Disk pressure in four grades, at the owner's word (plan `20261119_02`,
CHANGES.md of the same date). Not strictly additive:

- `DiskPressure::ExtremelyLow`, between `Low` and `Critical` (the enum is
  `#[non_exhaustive]`).
- **Breaking:** `DiskThresholds`, an exhaustive struct, gains `low_max`,
  `extremely_low_min`, `extremely_low_fraction_permille` and
  `extremely_low_max`; a struct literal without `..` no longer compiles.
- **Breaking:** `DiskThresholds::DEFAULT` changes: `Low` under max(2 GiB,
  min(5 %, 16 GiB)), `ExtremelyLow` under max(1 GiB, min(2 %, 4 GiB)),
  `Critical` under 512 MiB (was max(1 GiB, 5 %) and 256 MiB); a volume
  leaves each grade 256 MiB above its threshold.
- `DiskThresholds::extremely_low_threshold`, and the const setters
  `with_low`, `with_extremely_low`, `with_critical` and `with_hysteresis`;
  `new` takes the fields it does not name from `DEFAULT`.

## libmorph-build 0.5.5 — 2026-11-20 (tag `libmorph-build-v0.5.5`)

- libmobile 0.5.4 → 0.5.5 (revision `fb5aaab`), moved with libmorph's pin;
  semver-compatible and additive. Through the `libmorph_build::gradle`
  re-export: `gradle::AppPlugin` and `gradle::Project::plugin`, so
  `gradle_project(id).plugin(AppPlugin::new(..))` registers the app's own
  `MobileActivityPlugin` objects (libmobile's plan `20261120_01`).

## libmorph 0.10.1 — 2026-11-20 (tag `v0.10.1`)

- libmobile 0.5.4 → 0.5.5 (revision `fb5aaab`), semver-compatible and
  additive: app plugin registration (`gradle::AppPlugin`,
  `Project::plugin`), Kotlin only on Android. libmorph's own API is
  unchanged.

## libmorph 0.11.0 — 2026-11-21 (tag `v0.11.0`)

A minor bump under Rule 5.4 for a change a caller can observe; everything
else is additive.

- **Breaking**: `Script::parse` accepts a line whose first word is not a
  built-in command, as an app verb (`Command::Custom`); it used to reject
  it as `unknown command`. A misspelt built-in is now an error when the run
  reaches it, not when the script is parsed.
- Added: `MorphApp::on_script(ctx, verb, rest) -> ScriptReply`, defaulted to
  `ScriptReply::Unknown`; `script::ScriptReply` (`Ok`, `Text`, `Unknown`,
  `Error`; `#[non_exhaustive]`, also at the crate root);
  `Command::Custom { verb, rest }` and `Command::ScreenshotCompare { name,
  golden }` (`Command` is `#[non_exhaustive]`); `ScriptError::App { line,
  message }` (an `Unknown` or `Error` reply fails a batch run).
- Added: the script command `screenshot <name> compare <golden.png>`, which
  adds a `compare` object to that screenshot's entry in `run.json`
  (`match_percent`, the percentage of decoded RGBA bytes matching, never a
  failure).

## libmorph-build 0.5.6 — 2026-12-05 (tag `libmorph-build-v0.5.6`)

- libmobile 0.5.5 → 0.5.6 (revision `a8d8af9`), moved with libmorph's pin
  (libmobile's `links` key allows one copy in the workspace);
  semver-compatible. libmobile's key store now builds on libkeychain 0.1.1,
  which libmorph-build does not use; the `libmorph_build::gradle` re-export
  and this crate's public API are unchanged.

## libmorph 0.11.1 — 2026-12-05 (tag `v0.11.1`)

libdevice and libmobile on libkeychain 0.1.1, and libkeychain's key-vault
traits over libmorph's stores (plan
`docs/design/20261205_02_DESKTOP_KEYCHAIN_PLAN.md`, step 1). Additive.

- libdevice 0.1.4 → 0.1.5 (tag `v0.1.5`) and libmobile 0.5.5 → 0.5.6
  (revision `a8d8af9`), together, both semver-compatible: through the
  `key_store` re-export, `SecretKey`, `SealToken`, `KeyStoreError`, the
  flags and `MAX_NAME_LEN` are now libkeychain's (`libkeychain::engine`),
  with the same items and signatures, and `Vault` implements
  `libkeychain::engine::Backend`. Stored keys and blobs read unchanged.
- Added: the feature `key-vault` (enables `secure-store`), with the
  dependency libkeychain 0.1.1 (git, tag `v0.1.1`, the copy libdevice and
  libmobile pin):
  - the module `key_vault`, re-exporting libkeychain's `KeyVault`,
    `BlobStore`, `NoiseKey`, `VaultError`, `with_key`, `check_name`,
    `MAX_NAME_LEN`, `NoiseSecret` and `MemoryVault` (`libkeychain::vault`)
    and `NoiseKind`, `X25519`, `EngineVault` and `vault_error`
    (`libkeychain::adapter`);
  - `MorphContext::key_vault::<K: NoiseKind>() ->
    Option<EngineVault<K, Vault>>`: X25519 keys of the app's kind in the
    same vault as `key_store()`, so a key made through either reads
    through the other;
  - `MorphContext::blob_store() -> Option<SecureStore>`, and
    `SecureStore` implements `key_vault::BlobStore` (`InvalidName`,
    `DeviceLocked`, `Corrupt` and `Platform` one for one, other errors as
    `Platform` with their text).

## libmorph-build 0.5.7 — 2026-12-06 (tag `libmorph-build-v0.5.7`)

macOS app bundles (plan `docs/design/20261205_02_DESKTOP_KEYCHAIN_PLAN.md`,
step 3). Additive.

- Added: `macos_app(bundle_id) -> macos::MacApp`, the desktop counterpart
  of `gradle_project`, and the module `macos`: `MacApp` (`new`, `name`,
  `binary`, `minimum_macos`, `url_scheme`, `icon_png`, `generate`), which
  from the app's build script writes the bundle's `Info.plist`, `.icns`
  and name to `target/<profile>/macos/<binary>/` on a macOS target and
  does nothing elsewhere; `assemble(target_dir, binary)`, which makes
  `target/<profile>/<Name>.app` from that and the built executable; and
  `DEFAULT_MINIMUM_MACOS` (`"11.0"`).
- Added: the binary `libmorph-bundle <target dir> <binary>`, which runs
  `macos::assemble` and prints the bundle's path.
- The dependency `image` 0.25 (PNG only), the version libmobile's `icons`
  already builds.

## libmorph 0.12.0 — 2026-12-06 (tag `v0.12.0`)

Desktop apps (plan `docs/design/20261205_01_DESKTOP_APPS_PLAN.md`).
Not strictly additive, so a minor bump:

- Changed: `resize` is now a built-in script verb, so a script's
  `resize` line no longer reaches `MorphApp::on_script`. An app with its
  own `resize` verb must rename it.
- Added: the feature `desktop`, and under it:
  - `run_with::<A>(Launch)` (not on Android), which starts the app in the
    window the `Launch` chooses; `Launch` (`#[non_exhaustive]`, `new`,
    `Default`, the field `window`); `Window` (`#[non_exhaustive]`:
    `Emulated`, `Desktop(DesktopWindow)`); `DesktopWindow` (`new(size)`,
    the fields `size`, `min`, `resizable` and `remember_frame`); and
    `WindowSize` (`#[non_exhaustive]`: `Standard`, `Compact`, `Large`,
    `Logical(w, h)`, `Fraction(f)`). On macOS a desktop window is a
    resizable window of that size with the app's name as its title and
    its frame kept between runs; elsewhere it falls back to the emulated
    device.
  - `script::run_with::<A>(script, run, launch)`: a scripted run in a
    desktop window, at its size in points with no emulated device.
  - The command-line option `--morph-window <kind>`.
- Added: `Resize` (`#[non_exhaustive]`: `width`, `height`,
  `scale_factor`; `from_physical`) and the provided `MorphApp` methods
  `on_resize`, `on_scroll(dx, dy, phase)`, `on_secondary_click(x, y)` and
  `on_menu(StandardItem)`.
- Added: `Cursor` (`#[non_exhaustive]`: `Arrow`, `Hand`, `Text`,
  `ResizeHorizontal`, `ResizeVertical`), with
  `MorphContext::set_cursor` and `MorphContext::cursor`.
- Added: `Menus` (`enable_`/`disable_` `settings`, `window_list` and
  `edit_menu`, and a getter for each), `MorphContext::menus()`, and
  `StandardItem` (`#[non_exhaustive]`: `Settings`). On macOS a desktop
  window has the standard app menu, with Settings… (Preferences… before
  macOS 13), the Edit menu and the Window menu when enabled.
- Added: `Modifiers` (`#[non_exhaustive]`: `shift`, `control`, `alt`,
  `command`) and `MorphContext::modifiers()`.
- Added: the script verb `resize <width> <height>`.

## libmorph-build 0.5.8 — 2026-12-06 (tag `libmorph-build-v0.5.8`)

libmobile 0.5.6 to 0.5.8 (compatible), with libmorph 0.13.0. A patch bump.

- Changed: `gradle` (re-exported from libmobile) comes from libmobile
  0.5.8. An app's APK now carries libmobile's pointer icon plugin, and
  its hidden text field takes focus only while text input is active, so
  a hardware keyboard's keys reach the app.

## libmorph 0.13.0 — 2026-12-06 (tag `v0.13.0`)

Large Android screens, keyboards and mice, and several desktop windows
(plan `docs/design/20261206_01_LARGE_SCREENS_AND_WINDOWS_PLAN.md`). Not
strictly additive, so a minor bump:

- **Breaking:** `DesktopWindow` has a new public field `at:
  Option<SavedFrame>`, so a struct literal of it must name the field.
  `DesktopWindow::new` sets it to `None`, and `DesktopWindow::at(frame)`
  sets it.
- Changed: on Android, `MorphApp::on_resize` is called when the window
  is made and whenever its size or scale changes (turning the device,
  split screen, pop-up windows), as it is on the desktop.
- Changed: on Android, a hardware keyboard's keys reach `on_key` with
  `ctx.modifiers()` set, and a mouse or touchpad's wheel, hover and
  right button reach `on_scroll`, `on_hover` and `on_secondary_click`
  rather than `on_touch`. `ctx.set_cursor` sets the pointer's shape.
- Changed: the dependency libmobile 0.5.6 to 0.5.8 (compatible).
- Added: `Key` (`#[non_exhaustive]`) gains `Up`, `Down`, `Left`,
  `Right`, `Enter`, `Tab`, `Backspace` and `Delete`, on every host, and
  the script key names `up`, `down`, `left`, `right`, `enter`, `tab`,
  `backspace` and `delete`.
- Added: `Modifiers::shortcut()`: command on macOS, control elsewhere.
- Added, under the feature `desktop`: several windows for one app on
  macOS. `WindowId` (`MAIN` for the first), `MorphContext::open_window
  (DesktopWindow) -> Option<WindowId>` (`None` where an app has one
  window, as on Android), `close_window`, `set_window_title`,
  `windows()`, `window()` (the window an event or frame is for),
  `focused_window()` and `window_frame(id)`, and the provided method
  `MorphApp::on_window_closed`. `SavedFrame` is public
  (`#[non_exhaustive]`, `new(x, y, width, height)`). macOS adds no tabs
  of its own, and the Window menu lists every window.

## libmorph 0.13.1 — 2026-12-06 (tag `v0.13.1`)

The app's own name for its stored items (plan
`docs/design/20261205_02_DESKTOP_KEYCHAIN_PLAN.md`, step 7). Additive, so a
patch bump:

- Added: `MorphApp::KEY_NAMESPACE`, a provided constant, empty by default.
  When set, it is the namespace of the secure store and key store in
  place of `libmorph.<SECURE_STORE_ID>`: on macOS the Keychain services
  `<KEY_NAMESPACE>` and `<KEY_NAMESPACE>.keys`, on Android the key store's
  vault. Characters outside `[A-Za-z0-9._-]` become `_`. Items stored
  under the default are not moved: setting it starts the stores empty.

## libmorph 0.13.2 — 2026-12-06 (tag `v0.13.2`)

A fix, released as a patch:

- Fixed: on the desktop, the space bar reaches `MorphApp::on_key` as
  `Key::Character(' ')`. Before, it was dropped outside a text field.

## libmorph 0.13.3 — 2026-12-08 (tag `v0.13.3`)

Capture released while an app doesn't want it (plan
`docs/design/20261207_01_CAPTURE_PAUSE_PLAN.md`, step 2). Additive, so a
patch bump:

- Added: `Audio::pause_capture()` closes the capture stream, releasing the
  microphone (on Android, Android stops listing the app as recording), and
  `Audio::resume_capture()` opens it again with the same format, mode and
  sinks. `Audio::capture_paused()` says which. Without capture, all three
  do nothing.
- Added: `AudioState::Released`, which `capture_state` returns while
  capture is paused. The app's own suspend and resume, and stream
  recovery, leave a paused capture closed.
- libmobile moves from 0.5.8 to 0.5.11, a semver-compatible patch.

## libmorph-build 0.5.9 — 2026-12-08 (tag `libmorph-build-v0.5.9`)

libmobile 0.5.8 to 0.5.11 (compatible), with libmorph 0.13.3, so an app
can build with both. A patch bump.

- Changed: `gradle` (re-exported from libmobile) comes from libmobile
  0.5.11. Its public API is unchanged.

## libmorph 0.13.4 — 2026-12-12 (tag `v0.13.4`)

libmobile 0.5.11 to 0.5.12 (compatible), with libmorph-build 0.5.10, so
an app can build with both. No public API changes. A patch bump.

## libmorph-build 0.5.10 — 2026-12-12 (tag `libmorph-build-v0.5.10`)

libmobile 0.5.11 to 0.5.12 (compatible), with libmorph 0.13.4, and
libmobile's `plugin-files` feature turned on. Additive, so a patch bump:

- Added: `gradle::Project::plugin_root(path, group)` and
  `gradle::plugin_file` (re-exported from libmobile 0.5.12): an app plugin
  described by its own `libmobile-plugin.toml`, registered by where it is.

## libmorph 0.13.5 — 2026-12-12 (tag `v0.13.5`)

Memory samples (plan `docs/design/20261212_01_MEMORY_SAMPLES_PLAN.md`).
Additive, so a patch bump:

- Added: `MemorySample` (`#[non_exhaustive]`: `why`, `process`, `gpu`,
  `frames`), `ProcessMemory` (`#[non_exhaustive]`: `rss_kb`, `pss_kb`,
  `pss_anon_kb`, `pss_file_kb`, `swap_pss_kb`, from
  `/proc/self/smaps_rollup` on Android and Linux) and `GpuMemory`
  (`#[non_exhaustive]`: `allocated_bytes`, `reserved_bytes`, from wgpu's
  allocator report).
- Added: `MorphContext::memory_sample(why) -> MemorySample`, which logs
  `libmorph: memory at <why>: …` and returns the sample;
  `MorphContext::set_memory_samples(Option<Duration>)`, which logs a
  sample on that interval while the app runs and one at each resume and
  suspend, off by default; and `MorphContext::memory_samples()`.
- Added: the script verb `memory-sample <why>` (`script::Command::MemorySample`,
  a new variant of the `#[non_exhaustive]` `Command`).

## libmorph-build 0.5.11 — 2026-12-13 (tag `libmorph-build-v0.5.11`)

libmobile 0.5.12 to 0.5.13 (compatible), with libmorph 0.14.0, so an app
can build with both: libmobile declares `links = "libmobile"`, so the two
crates must name the same libmobile. No public API changes. A patch bump.

## libmorph 0.14.0 — 2026-12-13 (tag `v0.14.0`)

Frames on request (plan `docs/design/20261213_01_FRAMES_ON_REQUEST_PLAN.md`).

**Breaking: the frame loop is rescheduled.** Apps that draw every frame
keep doing so unchanged: the default pacing, `FramePacing::Continuous`,
asks for a frame every vsync as 0.13 did. What a caller can still observe
changing, even under the default:

- the subsystem hooks (`on_audio`, `on_camera`, `on_media`,
  `on_disk_pressure`, memory samples) run when their events arrive,
  between frames as well, rather than only just before `update`;
- `update`'s `dt` is the time between frame targets (when each frame is
  expected on screen), capped at one refresh period after a wait, rather
  than the time between loop iterations;
- `RenderStatus::Skipped` from a due frame is logged, at most one line
  every 5 s;
- libmorph draws frames of its own for events it did not redraw for
  before: Android's RedrawNeeded, and changes of scale and theme;
- `Launch`'s `window` field is no longer public; build it with
  `Launch::new(window)` or `Launch::default().window(window)`.

To draw only when something changes, opt in with
`Launch::default().frame_pacing(FramePacing::OnRequest)` (on Android,
`run_android_with(app, launch)`), then call `ctx.request_frame()` where
state changes and from each animating frame, `ctx.request_frame_at(t)` for
timers, and compute what to show from `ctx.frame_target()`.

- **Breaking** (behaviour): `dt` is measured between frame targets, capped
  at one period after a wait.
- **Breaking** (behaviour): the subsystem hooks may run between frames.
- **Breaking** (behaviour): libmorph schedules frames for RedrawNeeded,
  scale and theme changes.
- **Breaking**: `Launch`'s `window` field is crate-private.
- Changed: `RenderStatus::Skipped` for a due frame is logged at `info`
  (`libmorph: render skipped N due frames in 5 s`); its image is dropped
  unpresented.
- Changed: a hidden window's frame (no surface image) is tried again after
  250 ms or at the next event, rather than at once.
- Added: `FramePacing` (`Continuous`, the default, and `OnRequest`),
  `Launch::frame_pacing`, `Launch::window`, and `Launch` and `run_with`
  without the `desktop` feature (`Launch::new` and `Launch::window` stay
  desktop-only).
- Added: `MorphContext::request_frame`, `request_frame_at(Instant)`,
  `frame_requester() -> FrameRequester` (`Send`, wakes the loop) and
  `frame_target() -> Instant`; `libmorph::Instant` (web-time's, `std`'s
  off the web).
- Added: `run_android_with(app, launch)`; `run_android(app)` is
  `run_android_with(app, Launch::default())`.
- Added: frame trace lines under the log target `libmorph::frames`
  (`frames t=<s> ev=schedule|lifecycle|frame ...`, at `trace`).
- Changed: libmobile 0.5.12 to 0.5.13 (compatible).

## libmorph 0.15.0 — 2026-12-22 (tag `v0.15.0`)

A surface reconfigured only when it must be and never fatally, and device
features an app can ask for
(`docs/design/20261222_01_SURFACE_RECONFIGURE_AND_DEVICE_FEATURES_PLAN.md`).

- **Breaking** (behaviour): a resize to the size the surface already has
  no longer configures it; a frame is still requested.
- **Breaking** (behaviour): a surface configure that wgpu rejects (on
  native targets) is logged at `warn`, at most once every 5 s with a count,
  and tried again before the next frame, instead of reaching wgpu's
  default error handler, which panicked. While it keeps failing, managed
  frames are skipped and `acquire_frame` returns `AcquireError::NotReady`.
- Added: `MorphApp::features(adapter) -> FeaturesRequest`, the device
  features to require or prefer, default none; a device restored after a
  release is asked for the same set.
- Added: `FeaturesRequest { required, preferred }` and
  `FeaturesRequest::NONE`.
- Added: `GpuError::Features(wgpu::Features)`, the required features the
  adapter lacks (`GpuError` is `#[non_exhaustive]`).
