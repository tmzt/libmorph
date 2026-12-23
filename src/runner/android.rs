//! Android: libmobile's `NativeActivity` loop drives the app. winit is not
//! involved; libmobile is the only thing that drains its Kotlin bridges
//! (insets, intents, IME text).

use libmobile::MobileEvent;
use libmobile::android::android_activity::input::{
    Axis, Button, KeyAction, KeyEvent, KeyMapChar, Keycode, MetaState, MotionAction, MotionEvent,
    ToolType,
};
use libmobile::android::{
    AndroidApp, ControlFlow, InputEvent, InputStatus, MobileApp, SurfaceTarget, Vsync,
};
use raw_window_handle::{DisplayHandle, HandleError, HasDisplayHandle};

use super::shell::{FrameStatus, Shell};
use crate::frames::FrameReason;
use crate::gpu::{self, DeviceRequest};
use crate::input::KeyRouting;
use crate::pipeline_cache::PipelineCacheStore;
use crate::{
    GpuError, Key, KeyStatus, MorphApp, MorphContext, PermissionRequest, Permissions, SafeArea,
    Touch, TouchPhase,
};

/// Run `A` until the activity is destroyed. Call it from the app's
/// `android_main`:
///
/// ```ignore
/// #[unsafe(no_mangle)]
/// fn android_main(app: libmorph::AndroidApp) {
///     libmorph::run_android::<MyApp>(app);
/// }
/// ```
///
/// This is [`run_android_with`] with [`Launch::default`](crate::Launch).
pub fn run_android<A: MorphApp>(app: AndroidApp) {
    run_android_with::<A>(app, crate::Launch::default());
}

/// Run `A` until the activity is destroyed, started as `launch` says. On
/// Android only its [`FramePacing`](crate::FramePacing) is read; its
/// window is a desktop setting.
///
/// ```ignore
/// #[unsafe(no_mangle)]
/// fn android_main(app: libmorph::AndroidApp) {
///     let launch = libmorph::Launch::default().frame_pacing(libmorph::FramePacing::OnRequest);
///     libmorph::run_android_with::<MyApp>(app, launch);
/// }
/// ```
pub fn run_android_with<A: MorphApp>(app: AndroidApp, launch: crate::Launch) {
    // A `FrameRequester`'s wake: libmobile's redraw, which wakes the loop
    // at the next vsync and runs a frame for the request.
    crate::frames::set_waker(Some(Box::new(libmobile::android::request_redraw)));
    libmobile::android::run(
        app,
        Adapter::<A> {
            frame_pacing: launch.frame_pacing,
            shell: None,
            failed: false,
            resumed: false,
            safe_area: SafeArea::NONE,
            keys: KeyRouting::default(),
            finishing: false,
            wants_capture: false,
            capture_request: None,
            intents: Vec::new(),
            #[cfg(feature = "mobile-media-request")]
            media: Vec::new(),
            reported: None,
            secondary_press: false,
            cursor: crate::Cursor::Arrow,
        },
    );
}

/// Android's display connection carries no data, so GLES can be given one
/// before any window exists.
#[derive(Debug)]
struct AndroidDisplay;

impl HasDisplayHandle for AndroidDisplay {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::android())
    }
}

struct Adapter<A> {
    /// How frames are paced, from the app's `Launch`.
    frame_pacing: crate::FramePacing,
    shell: Option<Shell<A>>,
    /// Bring-up failed; don't retry on every window.
    failed: bool,
    resumed: bool,
    /// The latest inset report, kept for a shell that does not exist yet.
    safe_area: SafeArea,
    keys: KeyRouting,
    /// `exit()` was answered with `finish`; the teardown is under way.
    finishing: bool,
    /// `audio_setup` asked for capture.
    wants_capture: bool,
    /// libmorph's own `RECORD_AUDIO` request for capture, whose answer is
    /// not passed to the app.
    capture_request: Option<PermissionRequest>,
    /// Intents that arrived before the app existed (the one that
    /// cold-started it), delivered right after `init`.
    intents: Vec<crate::Intent>,
    /// Media answers that arrived before the app existed (the process was
    /// killed while the camera was up), delivered right after `init`.
    #[cfg(feature = "mobile-media-request")]
    media: Vec<libmobile::media::MediaResponse>,
    /// The size and density `on_resize` last reported (plan 20261206_01,
    /// decision 1), so a report that changes neither is not repeated.
    reported: Option<((u32, u32), f32)>,
    /// A mouse's secondary button is down: its press was a right click,
    /// and its moves and release are not touches.
    secondary_press: bool,
    /// The pointer shape last given to Android.
    cursor: crate::Cursor,
}

/// A mouse wheel's notch, in points (as the desktop runner's line).
const WHEEL_NOTCH: f32 = 40.0;

/// The modifiers held, from an event's meta state: Meta is `command`.
fn modifiers(meta: MetaState) -> crate::Modifiers {
    crate::Modifiers {
        shift: meta.shift_on(),
        control: meta.ctrl_on(),
        alt: meta.alt_on(),
        command: meta.meta_on(),
    }
}

/// The [`Key`] for an Android key event, if the app gets one for it. A key
/// with no named [`Key`] is a `Character` when the device's key map gives
/// it one with the modifiers held, Ctrl and Meta left out so that Ctrl+T is
/// `t` with `control`, as on the desktop.
fn key_from_android(app: &AndroidApp, event: &KeyEvent<'_>, meta: MetaState) -> Option<Key> {
    let named = match event.key_code() {
        Keycode::Back => Key::Back,
        Keycode::Escape => Key::Escape,
        Keycode::DpadUp => Key::Up,
        Keycode::DpadDown => Key::Down,
        Keycode::DpadLeft => Key::Left,
        Keycode::DpadRight => Key::Right,
        Keycode::Enter | Keycode::NumpadEnter => Key::Enter,
        Keycode::Tab => Key::Tab,
        Keycode::Del => Key::Backspace,
        Keycode::ForwardDel => Key::Delete,
        code => {
            let map = app.device_key_character_map(event.device_id()).ok()?;
            let plain = MetaState(meta.0 & !(CTRL_MASK | META_MASK));
            return match map.get(code, plain).ok()? {
                KeyMapChar::Unicode(c) if !c.is_control() => Some(Key::Character(c)),
                _ => None,
            };
        }
    };
    Some(named)
}

/// `KeyEvent.META_CTRL_MASK` and `META_META_MASK`: either key, left or
/// right.
const CTRL_MASK: u32 = 0x7000;
const META_MASK: u32 = 0x7_0000;

/// What capture needs granted at runtime.
const RECORD_AUDIO: &str = "android.permission.RECORD_AUDIO";

fn scale_factor(app: &AndroidApp) -> f32 {
    app.config().density().map_or(1.0, |dpi| dpi as f32 / 160.0)
}

impl<A: MorphApp> Adapter<A> {
    fn window_created(&mut self, app: &AndroidApp) {
        let Some(target) = SurfaceTarget::current(app) else {
            return;
        };
        let size = target.size();
        match &mut self.shell {
            Some(shell) => {
                if shell.has_surface() {
                    shell.resize(size);
                } else {
                    match shell.instance().create_surface(target) {
                        Ok(surface) => shell.attach(surface, size),
                        Err(error) => log::error!("libmorph: {}", GpuError::CreateSurface(error)),
                    }
                }
            }
            None if !self.failed => self.boot(app, target),
            None => return,
        }
        // The window may come back at another size (turned, or resized,
        // while the app was away).
        self.report_size(app, size);
    }

    /// The window's size in the context, and `on_resize` when it or the
    /// density changed since the last report. A zero size is not passed
    /// on.
    fn report_size(&mut self, app: &AndroidApp, size: (u32, u32)) {
        let Some(shell) = &mut self.shell else {
            return;
        };
        (
            shell.ctx.spec.geometry.width,
            shell.ctx.spec.geometry.height,
        ) = size;
        let scale = scale_factor(app);
        shell.ctx.scale_factor = scale;
        if size.0 == 0 || size.1 == 0 || self.reported == Some((size, scale)) {
            return;
        }
        self.reported = Some((size, scale));
        shell.resized(crate::Resize::from_physical(size, scale));
    }

    /// First window: instance, surface, device, then the app.
    fn boot(&mut self, app: &AndroidApp, target: SurfaceTarget) {
        let size = target.size();
        let boot = async {
            let instance = gpu::instance(Some(Box::new(AndroidDisplay))).await;
            let surface = instance
                .create_surface(target)
                .map_err(GpuError::CreateSurface)?;
            let request = DeviceRequest {
                force_fallback_adapter: false,
                pipeline_cache: true,
            };
            let gpu = gpu::bring_up(
                instance,
                Some(&surface),
                request,
                A::limits,
                A::features,
                A::MEMORY_HINTS,
            )
            .await?;
            Ok::<_, GpuError>((gpu, surface))
        };
        let (gpu, surface) = match pollster::block_on(boot) {
            Ok(boot) => boot,
            Err(error) => {
                log::error!("libmorph: {error}");
                self.failed = true;
                return;
            }
        };
        let mut spec = libdevice::DEFAULT_DEVICE;
        (spec.geometry.width, spec.geometry.height) = size;
        // Capture without the permission would fail to open: open the rest
        // of audio now, and capture once the user allows it.
        let mut setup = super::audio_setup::<A>();
        self.wants_capture = setup.capture;
        let ask = setup.capture && !libmobile::android::permission_granted(app, RECORD_AUDIO);
        setup.capture &= !ask;
        let mut ctx = MorphContext::new(gpu, spec, Vec::new(), crate::Audio::open(setup));
        ctx.frames.set_pacing(self.frame_pacing);
        ctx.frames
            .set_period(Some(libmobile::android::vsync_period()));
        ctx.safe_area = self.safe_area;
        ctx.scale_factor = scale_factor(app);
        ctx.data_dir = crate::storage::ensure(libmobile::android::dirs::files_dir());
        ctx.cache_dir = crate::storage::ensure(libmobile::android::dirs::cache_dir());
        ctx.android = Some(app.clone());
        ctx.build_info = libmobile::android::build_info().map(Into::into);
        #[cfg(feature = "secure-store")]
        {
            ctx.secure_store = Some(crate::SecureStore::android());
            let namespace =
                crate::secure_store::app_namespace(A::KEY_NAMESPACE, A::SECURE_STORE_ID);
            ctx.key_store = crate::Vault::named(&namespace).ok();
        }
        ctx.pipeline_cache = match (&ctx.device, ctx.data_dir.as_deref()) {
            (Some(opened), Some(dir)) => {
                PipelineCacheStore::open(&opened.gpu.device, &opened.adapter.get_info(), dir)
            }
            _ => None,
        };
        match Shell::start(ctx, surface, size) {
            Ok(mut shell) => {
                for intent in std::mem::take(&mut self.intents) {
                    shell.intent(&intent);
                }
                #[cfg(feature = "mobile-media-request")]
                for response in std::mem::take(&mut self.media) {
                    shell.media_response(response);
                }
                self.shell = Some(shell);
                if ask {
                    self.capture_request =
                        Some(libmobile::android::request_permissions(app, &[RECORD_AUDIO]).into());
                }
            }
            Err(error) => {
                log::error!("libmorph: {error}");
                self.failed = true;
            }
        }
    }

    /// An answer to a permission request: libmorph's own for capture, or
    /// the app's. Either way, a grant of `RECORD_AUDIO` opens capture if the
    /// app asked for it and it is still closed.
    fn permissions(&mut self, answer: Permissions) {
        let Some(shell) = &mut self.shell else {
            log::warn!("libmorph: a permission answer before the app exists");
            return;
        };
        if self.capture_request == Some(answer.request) {
            self.capture_request = None;
            if !answer.granted(RECORD_AUDIO) {
                log::warn!("libmorph: audio capture: RECORD_AUDIO denied");
            }
        } else {
            shell.app.on_permissions(&mut shell.ctx, &answer);
        }
        if !(self.wants_capture
            && answer.granted(RECORD_AUDIO)
            && shell.ctx.audio.capture_format().is_none())
        {
            return;
        }
        if shell.ctx.audio.open_capture() {
            if !self.resumed {
                shell.ctx.audio.pause();
            }
            shell.app.on_capture_ready(&mut shell.ctx);
        }
    }

    /// Android resized the window: turning the device, split screen, a
    /// pop-up window, DeX or a fold. The surface follows, and the app
    /// hears the new size (plan 20261206_01, decision 1).
    fn resized(&mut self, app: &AndroidApp) {
        let Some(target) = SurfaceTarget::current(app) else {
            return;
        };
        let size = target.size();
        if let Some(shell) = &mut self.shell {
            shell.resize(size);
        }
        self.report_size(app, size);
    }

    /// A key reaches the app on its first press: Back, Escape, and a
    /// hardware keyboard's arrows, Return, Tab, Backspace, Delete and
    /// character keys (plan 20261206_01, decision 2), with
    /// `ctx.modifiers()` from the event. The app's answer decides whether
    /// Android acts on the key (see [`KeyRouting`]). Other keys produce no
    /// [`Key`] and stay unhandled.
    fn key(&mut self, app: &AndroidApp, event: &KeyEvent<'_>) -> InputStatus {
        let meta = event.meta_state();
        if let Some(shell) = &mut self.shell {
            shell.ctx.modifiers = modifiers(meta);
        }
        let Some(key) = key_from_android(app, event, meta) else {
            return InputStatus::Unhandled;
        };
        let status = match event.action() {
            KeyAction::Down if event.repeat_count() == 0 => {
                let status = self
                    .shell
                    .as_mut()
                    .map_or(KeyStatus::Unhandled, |shell| shell.key(key));
                self.keys.pressed(key, status)
            }
            _ => self.keys.followup(key),
        };
        match status {
            KeyStatus::Handled => InputStatus::Handled,
            KeyStatus::Unhandled => InputStatus::Unhandled,
        }
    }

    /// A mouse or touchpad's own events (plan 20261206_01, decision 3):
    /// the wheel scrolls, hovering moves, and the secondary button is a
    /// right click, not a touch. `true` when the event was one of them.
    fn mouse(&mut self, app: &AndroidApp, motion: &MotionEvent<'_>) -> bool {
        let Some(shell) = &mut self.shell else {
            return false;
        };
        let Some(pointer) = motion.pointers().next() else {
            return false;
        };
        let (x, y) = (pointer.x(), pointer.y());
        let mouse = matches!(pointer.tool_type(), ToolType::Mouse);
        match motion.action() {
            MotionAction::Scroll => {
                let notch = WHEEL_NOTCH * scale_factor(app);
                let dx = -pointer.axis_value(Axis::Hscroll) * notch;
                let dy = pointer.axis_value(Axis::Vscroll) * notch;
                shell.scroll(dx, dy, TouchPhase::Moved);
                true
            }
            MotionAction::HoverEnter | MotionAction::HoverMove => {
                shell.hover(x, y);
                true
            }
            MotionAction::HoverExit => true,
            MotionAction::ButtonPress if motion.action_button() == Button::Secondary => {
                self.secondary_press = true;
                shell.secondary_click(x, y);
                true
            }
            MotionAction::ButtonRelease => true,
            // The press's own down, moves and up: already a right click.
            MotionAction::Down if mouse && motion.button_state().secondary() => {
                self.secondary_press = true;
                true
            }
            MotionAction::Move if self.secondary_press => true,
            MotionAction::Up | MotionAction::Cancel if self.secondary_press => {
                self.secondary_press = false;
                true
            }
            _ => false,
        }
    }

    fn touches(&mut self, motion: &MotionEvent<'_>) {
        if let Some(shell) = &mut self.shell {
            shell.ctx.modifiers = modifiers(motion.meta_state());
        }
        let Some(shell) = &mut self.shell else {
            return;
        };
        let changed = motion.pointer_index();
        let phase = match motion.action() {
            MotionAction::Down | MotionAction::PointerDown => TouchPhase::Started,
            MotionAction::Up | MotionAction::PointerUp => TouchPhase::Ended,
            MotionAction::Move => TouchPhase::Moved,
            MotionAction::Cancel => TouchPhase::Cancelled,
            _ => return,
        };
        // Down/up concern one pointer; move and cancel every pointer.
        let only_changed = matches!(phase, TouchPhase::Started | TouchPhase::Ended);
        for (index, pointer) in motion.pointers().enumerate() {
            if !only_changed || index == changed {
                shell.touch(Touch {
                    id: pointer.pointer_id() as u64,
                    phase,
                    x: pointer.x(),
                    y: pointer.y(),
                    pressure: Some(pointer.pressure()),
                });
            }
        }
    }

    /// The app asked to exit: finish the activity, once. The normal teardown
    /// follows (`WindowDestroyed` suspends the app, `Destroy` shuts down).
    /// The app's pointer shape, given to Android when it changes.
    fn apply_cursor(&mut self, app: &AndroidApp) {
        let Some(shell) = &self.shell else {
            return;
        };
        let cursor = shell.ctx.cursor();
        if cursor != self.cursor {
            self.cursor = cursor;
            libmobile::android::pointer::set_pointer_icon(app, cursor.pointer_icon());
        }
    }

    fn check_exit(&mut self, app: &AndroidApp) {
        if !self.finishing && self.shell.as_ref().is_some_and(Shell::exit_requested) {
            self.finishing = true;
            libmobile::android::finish(app);
        }
    }

    /// Render a frame while resumed, for the vsync libmobile delivered,
    /// replacing a lost surface.
    fn frame(&mut self, app: &AndroidApp, vsync: Vsync) {
        let Some(shell) = &mut self.shell else {
            return;
        };
        if !self.resumed {
            return;
        }
        let (target, period) = vsync_target(vsync);
        shell.ctx.frames.set_period(Some(period));
        if shell.frame(target) != FrameStatus::Lost {
            return;
        }
        if let Some(target) = SurfaceTarget::current(app) {
            let size = target.size();
            match shell.instance().create_surface(target) {
                Ok(surface) => {
                    shell.attach(surface, size);
                    shell.ctx.frames.request(FrameReason::Rebuilt);
                }
                Err(error) => log::error!("libmorph: {}", GpuError::CreateSurface(error)),
            }
        }
    }

    /// Turn pending frame requests into libmobile's redraw (plan
    /// 20261213_01, step 4): only while resumed with a surface and a
    /// device. What stays pending is asked for when they come back.
    fn schedule_frames(&mut self) {
        let Some(shell) = &mut self.shell else {
            return;
        };
        if self.resumed
            && shell.has_surface()
            && shell.has_device()
            && shell.ctx.frames.poll(web_time::Instant::now())
        {
            libmobile::android::request_redraw();
        }
    }

    /// A `libmorph::frames` trace line for an activity event.
    fn trace_lifecycle(&self, what: &str) {
        if let Some(shell) = &self.shell {
            shell
                .ctx
                .frames
                .trace(format_args!("ev=lifecycle what={what}"));
        }
    }

    /// Ask for a frame for an event libmorph handles itself.
    fn request(&mut self, why: FrameReason) {
        if let Some(shell) = &mut self.shell {
            shell.ctx.frames.request(why);
        }
    }
}

/// When a frame for `vsync` is expected on screen, and the display's
/// refresh period. libmobile gives the vsync's time in nanoseconds of
/// `CLOCK_MONOTONIC`, which a `std::time::Instant` cannot be built from, so
/// the frame's time is taken as now: the redraw runs just after the vsync
/// callback, and the target is one period after it.
fn vsync_target(vsync: Vsync) -> (web_time::Instant, std::time::Duration) {
    let period = u64::try_from(vsync.period_nanos)
        .ok()
        .filter(|nanos| *nanos > 0)
        .map_or(
            crate::frames::DEFAULT_PERIOD,
            std::time::Duration::from_nanos,
        );
    (web_time::Instant::now() + period, period)
}

impl<A: MorphApp> MobileApp for Adapter<A> {
    fn event(&mut self, app: &AndroidApp, event: MobileEvent) {
        match event {
            MobileEvent::WindowCreated => self.window_created(app),
            MobileEvent::WindowResized => self.resized(app),
            // Synchronous inside the poll callback: the surface must be gone
            // before Android takes the window back.
            MobileEvent::WindowDestroyed => {
                if let Some(shell) = &mut self.shell {
                    shell.detach();
                }
            }
            MobileEvent::Resume => {
                self.resumed = true;
                self.request(FrameReason::Resume);
                self.trace_lifecycle("resume");
                if let Some(shell) = &self.shell {
                    shell.ctx.audio.resume();
                }
            }
            MobileEvent::Pause => {
                self.resumed = false;
                self.trace_lifecycle("pause");
                if let Some(shell) = &self.shell {
                    shell.ctx.audio.pause();
                }
            }
            MobileEvent::Insets(insets) => {
                self.request(FrameReason::Insets);
                self.safe_area = insets.safe_area.into();
                if let Some(shell) = &mut self.shell {
                    shell.ctx.safe_area = self.safe_area;
                    shell.ctx.keyboard_inset = insets.ime_bottom;
                }
            }
            MobileEvent::TextChanged(text) => {
                if let Some(shell) = &mut self.shell {
                    shell.ctx.text_input_value = text.clone();
                    shell.text_input(crate::TextInputEvent::Changed(text));
                }
            }
            // The action key, or Enter on one line; the keyboard stays up.
            MobileEvent::TextAction(action) => {
                match crate::text_input::action_from_mobile(action) {
                    Some(action) => {
                        if let Some(shell) = &mut self.shell {
                            shell.text_input(crate::TextInputEvent::Action(action));
                        }
                    }
                    None => log::debug!("libmorph: an unknown text action: {action:?}"),
                }
            }
            // The keyboard closed; the field keeps its text, and editing
            // stays active, so `start_text_input` shows it again.
            MobileEvent::TextInputDismissed => {
                if let Some(shell) = &mut self.shell {
                    shell.text_input(crate::TextInputEvent::Dismissed);
                }
            }
            MobileEvent::Permissions(outcome) => self.permissions(outcome.into()),
            // Every intent, whole. What was here kept `data` for a `VIEW`
            // action and dropped the rest, so an intent carrying only
            // extras - `am start --es <key> <value>`, whose action is
            // `MAIN` and which has no data at all - could not reach an app.
            // `Shell::intent` calls `on_open_url` as well for one that is a
            // link, so a deep link behaves exactly as it did.
            MobileEvent::Intent(intent) => {
                let intent = crate::Intent {
                    action: intent.action,
                    data: intent.data,
                    extras: intent.extras,
                    is_new: intent.is_new,
                };
                match &mut self.shell {
                    Some(shell) => shell.intent(&intent),
                    None => self.intents.push(intent),
                }
            }
            // The foreground service, on the main loop: also while suspended.
            #[cfg(feature = "mobile-foreground-service")]
            MobileEvent::Service(event) => {
                match (
                    &mut self.shell,
                    crate::service::from_mobile_event(event.clone()),
                ) {
                    (Some(shell), Some(event)) => shell.app.on_service(&mut shell.ctx, &event),
                    (None, _) => log::warn!("libmorph: a service event before the app exists"),
                    (_, None) => log::debug!("libmorph: an unknown service event: {event:?}"),
                }
            }
            // libmobile's camera, after libmorph's ids are put back: on the
            // main loop, before input, also while suspended.
            #[cfg(feature = "mobile-camera")]
            MobileEvent::Camera(event) => match &mut self.shell {
                Some(shell) => {
                    let event = crate::camera::android_event(&mut shell.ctx.camera, event);
                    if let Some(event) = event {
                        shell.camera_event(&event);
                    }
                }
                None => log::warn!("libmorph: a camera event before the app exists"),
            },
            // libmobile's media answer: on the main loop, also while
            // suspended; one before the app exists waits for `init`.
            #[cfg(feature = "mobile-media-request")]
            MobileEvent::Media(response) => match &mut self.shell {
                Some(shell) => shell.media_response(response),
                None => self.media.push(response),
            },
            // A report before `init` is dropped: there is nothing to free.
            MobileEvent::LowMemory => match &mut self.shell {
                Some(shell) => shell.low_memory(),
                None => log::debug!("libmorph: low memory before the app exists"),
            },
            // As for low memory: a report before `init` is dropped.
            MobileEvent::TrimMemory(level) => {
                match (&mut self.shell, crate::memory::from_mobile(level)) {
                    (Some(shell), Some(level)) => shell.trim_memory(level),
                    (None, _) => log::debug!("libmorph: trim memory before the app exists"),
                    (_, None) => log::debug!("libmorph: an unknown trim level: {level:?}"),
                }
            }
            // A reading of the watched volume from libmobile's timer (on
            // resume and every interval while resumed): graded here, and
            // told only on a change. One before the app exists is dropped:
            // the watch starts after `init`.
            #[cfg(feature = "mobile-disk-space")]
            MobileEvent::DiskSpace(space) => match &mut self.shell {
                Some(shell) => shell.disk_reading(crate::disk::from_mobile(space)),
                None => log::debug!("libmorph: a disk reading before the app exists"),
            },
            // A density change with no new size still reaches `on_resize`.
            MobileEvent::ConfigChanged => {
                if let Some(shell) = &mut self.shell {
                    let scale = scale_factor(app);
                    // A new density, else night mode, orientation or locale.
                    let why = if scale == shell.ctx.scale_factor {
                        FrameReason::Appearance
                    } else {
                        FrameReason::Scale
                    };
                    shell.ctx.frames.request(why);
                    shell.ctx.scale_factor = scale;
                }
                if let Some(target) = SurfaceTarget::current(app) {
                    self.report_size(app, target.size());
                }
            }
            // The loop returns after this event: the end of the run.
            MobileEvent::Destroy => {
                if let Some(shell) = self.shell.take() {
                    shell.shutdown();
                }
            }
            // Android asks for the window to be redrawn.
            MobileEvent::RedrawNeeded => self.request(FrameReason::RedrawNeeded),
            _ => {}
        }
        self.check_exit(app);
    }

    fn input(&mut self, app: &AndroidApp, event: &InputEvent<'_>) -> InputStatus {
        let status = match event {
            InputEvent::MotionEvent(motion) => {
                if let Some(shell) = &mut self.shell {
                    shell.ctx.modifiers = modifiers(motion.meta_state());
                }
                if !self.mouse(app, motion) {
                    self.touches(motion);
                }
                self.apply_cursor(app);
                // Android sets the pointer's shape from the views' icons
                // only for hover events that reach the views, after the
                // native queue: a hover answered here would keep the arrow.
                match motion.action() {
                    MotionAction::HoverEnter
                    | MotionAction::HoverMove
                    | MotionAction::HoverExit => InputStatus::Unhandled,
                    _ => InputStatus::Handled,
                }
            }
            InputEvent::KeyEvent(key) => self.key(app, key),
            _ => InputStatus::Unhandled,
        };
        self.check_exit(app);
        status
    }

    fn tick(&mut self, app: &AndroidApp) {
        // The subsystems, every iteration (plan 20261213_01, decision 5);
        // a change `check_disk_now` found in a hook outside a frame too.
        if let Some(shell) = &mut self.shell {
            shell.pump();
        }
        // A releasing app's device goes once it has been off screen for
        // `after`; a failed restore is tried again.
        if let Some(shell) = &mut self.shell {
            shell.poll_gpu();
        }
        self.schedule_frames();
        self.check_exit(app);
    }

    /// A vsync came for the redraw asked for: the frame, then the next one
    /// asked for if this one requested it (under `Continuous`, always).
    fn redraw_requested(&mut self, app: &AndroidApp, vsync: Vsync) {
        self.frame(app, vsync);
        self.schedule_frames();
        self.check_exit(app);
    }

    /// Wait for an event, a bridge report or a requested redraw, and no
    /// later than the earliest deadline: the GPU release clock and restore
    /// retry, the disk grade going stale, audio recovery, memory samples
    /// and the next requested frame time (one refresh period early).
    fn control_flow(&self) -> ControlFlow {
        match self
            .shell
            .as_ref()
            .and_then(|shell| shell.next_deadline(false))
        {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        }
    }
}
