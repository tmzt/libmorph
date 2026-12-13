//! **Frames on request** (plan `docs/design/20261213_01_FRAMES_ON_REQUEST_PLAN.md`).
//!
//! A frame is run when one is due: when the app asked for one
//! ([`MorphContext::request_frame`](crate::MorphContext::request_frame),
//! [`request_frame_at`](crate::MorphContext::request_frame_at), a
//! [`FrameRequester`]), when libmorph did for an event the app cannot know
//! about (a new surface, a resize, a resume...), or, under
//! [`FramePacing::Continuous`], after every frame. The runner turns a
//! pending request into the platform's redraw (winit's
//! `Window::request_redraw`, libmobile's `request_redraw`) and otherwise
//! waits, waking for the earliest deadline.
//!
//! A requested time is a deadline met on its vsync: each frame has a
//! *target*, when it is expected on screen, and `request_frame_at(t)` is
//! served by the first frame whose target is at or after `t`. To catch that
//! frame, the loop wakes one refresh period before `t` and asks for the
//! redraw then.

use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use web_time::Instant;

/// How frames are paced: chosen once, on the [`Launch`](crate::Launch) the
/// app is started with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FramePacing {
    /// A frame every vsync, as libmorph 0.13 drew: libmorph requests the
    /// next frame after each one. The default.
    #[default]
    Continuous,
    /// A frame only when the app or libmorph requests one.
    OnRequest,
}

/// Why a frame was asked for, for the `Skipped` log and the debug log.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FrameReason {
    /// `request_frame`.
    App,
    /// A `request_frame_at` time this frame's target reached.
    AppAt,
    /// A [`FrameRequester`], from another thread.
    Requester,
    Surface,
    Resize,
    Shown,
    Resume,
    Scale,
    Appearance,
    Insets,
    RedrawNeeded,
    Overlay,
    Restored,
    Rebuilt,
    /// [`FramePacing::Continuous`]: the frame before asked for this one.
    Continuous,
}

impl FrameReason {
    const ALL: [Self; 15] = [
        Self::App,
        Self::AppAt,
        Self::Requester,
        Self::Surface,
        Self::Resize,
        Self::Shown,
        Self::Resume,
        Self::Scale,
        Self::Appearance,
        Self::Insets,
        Self::RedrawNeeded,
        Self::Overlay,
        Self::Restored,
        Self::Rebuilt,
        Self::Continuous,
    ];

    const fn bit(self) -> u16 {
        1 << self as u16
    }

    /// The name the logs use.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::AppAt => "app-at",
            Self::Requester => "requester",
            Self::Surface => "surface",
            Self::Resize => "resize",
            Self::Shown => "shown",
            Self::Resume => "resume",
            Self::Scale => "scale",
            Self::Appearance => "appearance",
            Self::Insets => "insets",
            Self::RedrawNeeded => "redraw-needed",
            Self::Overlay => "overlay",
            Self::Restored => "restored",
            Self::Rebuilt => "rebuilt",
            Self::Continuous => "continuous",
        }
    }

    /// Whether the app asked, rather than libmorph.
    const fn by_app(self) -> bool {
        matches!(self, Self::App | Self::AppAt | Self::Requester)
    }
}

/// A set of [`FrameReason`]s.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct FrameReasons(u16);

impl FrameReasons {
    pub(crate) const fn contains(self, reason: FrameReason) -> bool {
        self.0 & reason.bit() != 0
    }

    pub(crate) const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub(crate) fn insert(&mut self, reason: FrameReason) {
        self.0 |= reason.bit();
    }

    pub(crate) fn extend(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub(crate) fn iter(self) -> impl Iterator<Item = FrameReason> {
        FrameReason::ALL
            .into_iter()
            .filter(move |reason| self.contains(*reason))
    }
}

impl std::fmt::Display for FrameReasons {
    /// Comma-separated names, or `none`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_empty() {
            return f.write_str("none");
        }
        for (i, reason) in self.iter().enumerate() {
            if i > 0 {
                f.write_str(",")?;
            }
            f.write_str(reason.name())?;
        }
        Ok(())
    }
}

/// The log target of the machine-readable trace lines.
pub(crate) const TRACE_TARGET: &str = "libmorph::frames";

/// The window of the `Skipped` line and the debug line.
pub(crate) const LOG_WINDOW: Duration = Duration::from_secs(5);

/// The two rate-limited lines about frames (plan 20261213_01, step 5): a
/// due frame the app skipped (decision 6), one line per [`LOG_WINDOW`] with
/// a count and the reasons it was due; and, at debug level, the frames
/// drawn per window while any are, silent while idle.
#[derive(Debug, Default)]
pub(crate) struct FrameLog {
    skipped: Window,
    drawn: Window,
}

/// One window's count and the reasons seen in it.
#[derive(Debug, Default)]
struct Window {
    since: Option<Instant>,
    count: u32,
    reasons: FrameReasons,
}

impl Window {
    fn add(&mut self, now: Instant, reasons: FrameReasons) {
        self.since.get_or_insert(now);
        self.count += 1;
        self.reasons.extend(reasons);
    }

    fn deadline(&self) -> Option<Instant> {
        self.since.map(|since| since + LOG_WINDOW)
    }

    /// The count and reasons, and the window closed, if it has run its
    /// length by `now` (or whatever its length, with `force`).
    fn close(&mut self, now: Instant, force: bool) -> Option<(u32, FrameReasons)> {
        let due = self.deadline().is_some_and(|deadline| now >= deadline);
        if self.count == 0 || !(due || force) {
            return None;
        }
        let closed = (self.count, self.reasons);
        *self = Self::default();
        Some(closed)
    }
}

impl FrameLog {
    /// A due frame was drawn.
    pub(crate) fn drawn(&mut self, now: Instant, reasons: FrameReasons) {
        self.flush(now);
        self.drawn.add(now, reasons);
    }

    /// The app returned `Skipped` for a due frame.
    pub(crate) fn skipped(&mut self, now: Instant, reasons: FrameReasons) {
        self.flush(now);
        self.skipped.add(now, reasons);
    }

    /// When the open windows end, for the loop's wait, so a line is logged
    /// on time even if no frame follows. The debug window only when debug
    /// lines are on.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        let drawn = if log::log_enabled!(target: "libmorph", log::Level::Debug) {
            self.drawn.deadline()
        } else {
            None
        };
        [self.skipped.deadline(), drawn].into_iter().flatten().min()
    }

    /// Log and close the windows that have run their length.
    pub(crate) fn flush(&mut self, now: Instant) {
        for line in self.lines(now, false) {
            Self::log(&line);
        }
    }

    /// Log whatever is counted: the end of the run.
    pub(crate) fn finish(&mut self, now: Instant) {
        for line in self.lines(now, true) {
            Self::log(&line);
        }
    }

    fn log(line: &Line) {
        match line {
            Line::Skipped(text) => log::info!("{text}"),
            Line::Drawn(text) => log::debug!("{text}"),
        }
    }

    /// The lines due at `now` (all of them, with `force`).
    fn lines(&mut self, now: Instant, force: bool) -> Vec<Line> {
        let mut lines = Vec::new();
        if let Some((count, reasons)) = self.skipped.close(now, force) {
            let frames = if count == 1 { "frame" } else { "frames" };
            lines.push(Line::Skipped(format!(
                "libmorph: render skipped {count} due {frames} in {} s (last due: {}); \
                 a skipped frame's image is dropped unpresented",
                LOG_WINDOW.as_secs(),
                reasons.to_string().replace(',', ", ")
            )));
        }
        if let Some((count, reasons)) = self.drawn.close(now, force) {
            lines.push(Line::Drawn(format!(
                "libmorph: {} s: {count} frames ({})",
                LOG_WINDOW.as_secs(),
                reasons.to_string().replace(',', ", ")
            )));
        }
        lines
    }
}

/// A line [`FrameLog`] logs.
#[derive(Debug, PartialEq, Eq)]
enum Line {
    Skipped(String),
    Drawn(String),
}

/// The refresh period assumed where the platform gives none, for `dt`'s cap.
pub(crate) const DEFAULT_PERIOD: Duration = Duration::from_nanos(16_666_667);

/// The runner's way to wake its loop from another thread: winit's proxy,
/// libmobile's `request_redraw`. One per process, since there is one loop.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) type Waker = Box<dyn Fn() + Send + Sync>;
/// On the web there is one thread, and winit's proxy is not `Send` there.
#[cfg(target_arch = "wasm32")]
pub(crate) type Waker = Box<dyn Fn()>;

#[cfg(not(target_arch = "wasm32"))]
static WAKER: Mutex<Option<Waker>> = Mutex::new(None);

#[cfg(target_arch = "wasm32")]
thread_local! {
    static WAKER: std::cell::RefCell<Option<Waker>> = const { std::cell::RefCell::new(None) };
}

/// Set (or clear) the loop's waker; the runner calls it before `init`.
pub(crate) fn set_waker(waker: Option<Waker>) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        *WAKER.lock().unwrap_or_else(|e| e.into_inner()) = waker;
    }
    #[cfg(target_arch = "wasm32")]
    WAKER.with(|slot| *slot.borrow_mut() = waker);
}

/// Wake the loop if it is waiting, from any thread: a cpal error
/// callback, a [`FrameRequester`]. Nothing without a runner (scripted
/// runs, tests).
pub(crate) fn wake_loop() {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(waker) = &*WAKER.lock().unwrap_or_else(|e| e.into_inner()) {
        waker();
    }
    #[cfg(target_arch = "wasm32")]
    WAKER.with(|slot| {
        if let Some(waker) = &*slot.borrow() {
            waker();
        }
    });
}

/// A handle for asking for a frame from another thread: a worker
/// finishing, a network reply. From
/// [`MorphContext::frame_requester`](crate::MorphContext::frame_requester).
///
/// `Send + Sync + Clone`. Dropping it does nothing.
#[derive(Clone, Debug)]
pub struct FrameRequester {
    shared: Arc<Shared>,
}

impl FrameRequester {
    /// Ask for a frame, as [`MorphContext::request_frame`](crate::MorphContext::request_frame)
    /// does on the main thread; wakes the loop if it is waiting.
    pub fn request_frame(&self) {
        self.shared.requested.store(true, Ordering::SeqCst);
        wake_loop();
    }
}

/// What a [`FrameRequester`] shares with its schedule.
#[derive(Debug, Default)]
struct Shared {
    requested: AtomicBool,
}

/// The pending requests and the frame's timing, held by the context.
#[derive(Debug)]
pub(crate) struct FrameSchedule {
    pacing: FramePacing,
    /// Pending, a bit per [`FrameReason`].
    reasons: FrameReasons,
    /// The earliest pending `request_frame_at`.
    at: Option<Instant>,
    /// The runner asked the platform for a redraw for what is pending; its
    /// redraw wakes the loop, so `at` is not a deadline meanwhile.
    asked: bool,
    /// The surface had no image to give (a hidden window): nothing is
    /// asked for until this time, or until an event requests a frame.
    held: Option<Instant>,
    /// The target before the running frame's, put back if it is aborted.
    prev_target: Option<Instant>,
    /// A frame is running (between `begin_frame` and `end_frame`).
    in_frame: bool,
    /// The frame now running asked for the next one.
    chained: bool,
    /// The last frame asked for the next one: its `dt` is not capped.
    last_chained: bool,
    /// The display's refresh period, where the platform gives one.
    period: Option<Duration>,
    /// The running (or last) frame's target, and its `dt`.
    target: Option<Instant>,
    dt: Duration,
    shared: Arc<Shared>,
    /// Requests the app made (`request_frame`, `request_frame_at`, a
    /// requester), for a scripted run's log.
    app_requests: Arc<AtomicU64>,
    /// When libmorph called `init`: `t=0` of the trace lines.
    origin: Instant,
}

impl Default for FrameSchedule {
    fn default() -> Self {
        Self::new(FramePacing::default())
    }
}

impl FrameSchedule {
    pub(crate) fn new(pacing: FramePacing) -> Self {
        Self {
            pacing,
            reasons: FrameReasons::default(),
            at: None,
            asked: false,
            held: None,
            prev_target: None,
            in_frame: false,
            chained: false,
            last_chained: false,
            period: None,
            target: None,
            dt: Duration::ZERO,
            shared: Arc::default(),
            app_requests: Arc::default(),
            origin: Instant::now(),
        }
    }

    /// `t=0` of the trace lines: libmorph is about to call `init`.
    pub(crate) fn set_origin(&mut self, origin: Instant) {
        self.origin = origin;
    }

    /// Seconds since `init`, for the trace lines.
    pub(crate) fn t(&self, now: Instant) -> f64 {
        now.saturating_duration_since(self.origin).as_secs_f64()
    }

    /// One trace line under the `libmorph::frames` target, in the key=value
    /// form of the `idle` example's log: `frames t=<s> ev=<what> <rest>`.
    pub(crate) fn trace(&self, event: std::fmt::Arguments<'_>) {
        if log::log_enabled!(target: TRACE_TARGET, log::Level::Trace) {
            log::trace!(
                target: TRACE_TARGET,
                "frames t={:.6} {event}",
                self.t(Instant::now())
            );
        }
    }

    pub(crate) fn set_pacing(&mut self, pacing: FramePacing) {
        self.pacing = pacing;
    }

    /// The display's refresh period, where the platform reports one.
    pub(crate) fn set_period(&mut self, period: Option<Duration>) {
        self.period = period.filter(|period| !period.is_zero());
    }

    /// The display's refresh period, where the platform reports one.
    #[cfg_attr(target_os = "android", allow(dead_code))] // The winit runner's.
    pub(crate) fn period(&self) -> Option<Duration> {
        self.period
    }

    /// Ask for a frame. Made while a frame runs, it is for the next one.
    pub(crate) fn request(&mut self, why: FrameReason) {
        self.reasons.insert(why);
        self.held = None;
        if why.by_app() {
            self.app_requests.fetch_add(1, Ordering::Relaxed);
        } else if why != FrameReason::Continuous {
            self.trace(format_args!("ev=schedule reason={}", why.name()));
        }
        if self.in_frame {
            self.chained = true;
        }
    }

    /// Ask for the first frame whose target is at or after `at`. The
    /// earliest pending time wins.
    pub(crate) fn request_at(&mut self, at: Instant) {
        self.app_requests.fetch_add(1, Ordering::Relaxed);
        self.at = Some(self.at.map_or(at, |pending| pending.min(at)));
    }

    pub(crate) fn requester(&self) -> FrameRequester {
        FrameRequester {
            shared: self.shared.clone(),
        }
    }

    #[cfg_attr(not(script_runner), allow(dead_code))] // Scripted runs log it.
    /// The requests the app has made in this run.
    pub(crate) fn app_requests(&self) -> u64 {
        self.app_requests.load(Ordering::Relaxed)
    }

    /// A requester's request becomes a pending one.
    fn take_requester(&mut self) {
        if self.shared.requested.swap(false, Ordering::SeqCst) {
            self.request(FrameReason::Requester);
        }
    }

    /// The pending `at` is within reach of a frame asked for at `now`: one
    /// refresh period before it, or at it where the period is unknown.
    fn at_due(&self, now: Instant) -> bool {
        self.at.is_some_and(|at| {
            let wake = self
                .period
                .map_or(at, |period| at.checked_sub(period).unwrap_or(at));
            now >= wake
        })
    }

    /// At an iteration: `true` when a request is pending (or a requested
    /// time is within one period) and the runner must ask the platform
    /// for a redraw. Asking again while one is outstanding is harmless.
    pub(crate) fn poll(&mut self, now: Instant) -> bool {
        self.take_requester();
        if self.held.is_some_and(|until| now < until) {
            self.asked = false;
            return false;
        }
        self.held = None;
        let wanted = !self.reasons.is_empty() || self.at_due(now);
        self.asked = wanted;
        wanted
    }

    /// The deadline the loop must wake for: one period before the pending
    /// `at` (at it where the period is unknown), unless a redraw has been
    /// asked for already, which wakes the loop by itself.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        if let Some(until) = self.held {
            return Some(until);
        }
        if self.asked {
            return None;
        }
        let at = self.at?;
        Some(
            self.period
                .and_then(|period| at.checked_sub(period))
                .unwrap_or(at),
        )
    }

    /// The platform's redraw came, for a frame expected on screen at
    /// `target`: the reasons it serves (cleared). A pending `at` is served
    /// only if `target` is at or after it. A redraw nothing asked for (a
    /// desktop expose) is still drawn, with reason `Shown`.
    pub(crate) fn begin_frame(&mut self, target: Instant) -> FrameReasons {
        self.take_requester();
        let mut served = std::mem::take(&mut self.reasons);
        if self.at.is_some_and(|at| target >= at) {
            self.at = None;
            served.insert(FrameReason::AppAt);
        }
        if served.is_empty() {
            served.insert(FrameReason::Shown);
        }
        let step = self.target.map_or(Duration::ZERO, |last| {
            target.saturating_duration_since(last)
        });
        self.dt = if self.last_chained {
            step
        } else {
            step.min(self.period.unwrap_or(DEFAULT_PERIOD))
        };
        self.prev_target = self.target.replace(target);
        self.asked = false;
        self.in_frame = true;
        self.chained = false;
        served
    }

    /// The frame did not reach the app (no surface image to draw into):
    /// what it would have served is pending again, asked for at once, or,
    /// with `hold` (the surface is hidden), not before that time unless an
    /// event requests a frame first, so a hidden window does not spin.
    pub(crate) fn abort_frame(&mut self, served: FrameReasons, hold: Option<Instant>) {
        self.target = self.prev_target;
        self.held = hold;
        let mut served = served;
        if served.contains(FrameReason::AppAt) {
            // The time it served has passed: a plain request now.
            served = FrameReasons(served.0 & !FrameReason::AppAt.bit());
            served.insert(FrameReason::App);
        }
        self.reasons.extend(served);
        self.in_frame = false;
    }

    /// After `render`: under `Continuous`, the next frame is requested.
    /// Returns whether this frame asked for a following one, for `dt`.
    pub(crate) fn end_frame(&mut self) -> bool {
        if self.pacing == FramePacing::Continuous {
            self.request(FrameReason::Continuous);
        }
        self.in_frame = false;
        self.last_chained = self.chained;
        self.chained
    }

    /// The next frame's `dt` is capped, as after an idle wait: the app was
    /// away (a suspension), whatever the last frame asked.
    pub(crate) fn break_chain(&mut self) {
        self.last_chained = false;
    }

    /// The running (or last) frame's target; `None` before the first.
    pub(crate) fn target(&self) -> Option<Instant> {
        self.target
    }

    /// The running frame's `dt`: the time between this frame's target and
    /// the last one's, capped at one period when the last frame did not
    /// ask for this one.
    pub(crate) fn dt(&self) -> Duration {
        self.dt
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn requests_coalesce_into_one_frame() {
        let t0 = Instant::now();
        let mut s = FrameSchedule::new(FramePacing::OnRequest);
        assert!(!s.poll(t0), "nothing pending");
        s.request(FrameReason::App);
        s.request(FrameReason::Resize);
        s.request(FrameReason::App);
        assert!(s.poll(t0));
        let served = s.begin_frame(t0 + ms(16));
        assert!(served.contains(FrameReason::App) && served.contains(FrameReason::Resize));
        assert_eq!(served.to_string(), "app,resize");
        assert!(!s.end_frame(), "the frame asked for nothing");
        assert!(!s.poll(t0 + ms(20)), "one frame served them all");
    }

    #[test]
    fn a_requested_time_becomes_a_request_only_within_reach() {
        let t0 = Instant::now();
        let mut s = FrameSchedule::new(FramePacing::OnRequest);
        s.request_at(t0 + ms(100));
        assert!(!s.poll(t0 + ms(50)));
        assert_eq!(s.deadline(), Some(t0 + ms(100)), "no period: wake at it");
        assert!(!s.poll(t0 + ms(99)));
        assert!(s.poll(t0 + ms(100)));
        assert_eq!(s.deadline(), None, "the redraw asked for wakes the loop");
        let served = s.begin_frame(t0 + ms(101));
        assert_eq!(served.to_string(), "app-at");
        s.end_frame();
        assert!(!s.poll(t0 + ms(200)));
    }

    #[test]
    fn a_wake_is_scheduled_one_period_early() {
        let t0 = Instant::now();
        let mut s = FrameSchedule::new(FramePacing::OnRequest);
        s.set_period(Some(ms(8)));
        s.request_at(t0 + ms(100));
        assert_eq!(s.deadline(), Some(t0 + ms(92)));
        assert!(!s.poll(t0 + ms(91)));
        assert!(s.poll(t0 + ms(92)), "asked for one period early");
    }

    #[test]
    fn a_deadline_is_served_by_the_first_frame_whose_target_reaches_it() {
        let t0 = Instant::now();
        let mut s = FrameSchedule::new(FramePacing::OnRequest);
        s.set_period(Some(ms(8)));
        s.request_at(t0 + ms(100));
        // A frame for another reason, shown before the deadline: not served.
        s.request(FrameReason::Insets);
        let served = s.begin_frame(t0 + ms(96));
        assert_eq!(served.to_string(), "insets");
        s.end_frame();
        assert!(s.poll(t0 + ms(96)), "still pending, within a period");
        let served = s.begin_frame(t0 + ms(104));
        assert!(served.contains(FrameReason::AppAt));
        s.end_frame();
        assert_eq!(s.deadline(), None);
    }

    #[test]
    fn the_earliest_time_wins() {
        let t0 = Instant::now();
        let mut s = FrameSchedule::new(FramePacing::OnRequest);
        s.request_at(t0 + ms(300));
        s.request_at(t0 + ms(100));
        s.request_at(t0 + ms(200));
        assert_eq!(s.deadline(), Some(t0 + ms(100)));
    }

    #[test]
    fn end_frame_reports_a_chained_request() {
        let t0 = Instant::now();
        let mut s = FrameSchedule::new(FramePacing::OnRequest);
        s.request(FrameReason::App);
        s.begin_frame(t0);
        s.request(FrameReason::App);
        assert!(s.end_frame(), "asked for the next frame from this one");
        assert!(s.poll(t0));
        s.begin_frame(t0 + ms(16));
        assert!(!s.end_frame());
    }

    #[test]
    fn dt_is_between_targets_and_capped_after_a_wait() {
        let t0 = Instant::now();
        let mut s = FrameSchedule::new(FramePacing::OnRequest);
        s.set_period(Some(ms(8)));
        s.request(FrameReason::Surface);
        s.begin_frame(t0);
        assert_eq!(s.dt(), Duration::ZERO, "the first frame");
        s.request(FrameReason::App);
        s.end_frame();
        s.begin_frame(t0 + ms(8));
        assert_eq!(s.dt(), ms(8), "a chained frame: the step between targets");
        s.end_frame();
        // An idle wait of 5 s, then a tap.
        s.request(FrameReason::App);
        s.begin_frame(t0 + ms(5008));
        assert_eq!(s.dt(), ms(8), "after a wait: capped at one period");
        s.end_frame();
        // Without a known period the cap is 60 Hz's.
        let mut s = FrameSchedule::new(FramePacing::OnRequest);
        s.begin_frame(t0);
        s.end_frame();
        s.begin_frame(t0 + ms(1000));
        assert_eq!(s.dt(), DEFAULT_PERIOD);
    }

    #[test]
    fn continuous_requests_the_next_frame_from_each() {
        let t0 = Instant::now();
        let mut s = FrameSchedule::new(FramePacing::Continuous);
        s.request(FrameReason::Surface);
        s.begin_frame(t0);
        assert!(s.end_frame(), "continuous chains every frame");
        assert!(s.poll(t0));
        let served = s.begin_frame(t0 + ms(30));
        assert_eq!(served.to_string(), "continuous");
        assert_eq!(s.dt(), ms(30), "not capped: the frame before asked");
        s.end_frame();
        // A suspension breaks the chain: the next step is capped.
        s.break_chain();
        s.begin_frame(t0 + ms(60_000));
        assert_eq!(s.dt(), DEFAULT_PERIOD);
    }

    #[test]
    fn an_aborted_frame_leaves_its_reasons_pending() {
        let t0 = Instant::now();
        let mut s = FrameSchedule::new(FramePacing::OnRequest);
        s.request_at(t0);
        s.request(FrameReason::Resize);
        let served = s.begin_frame(t0);
        s.abort_frame(served, None);
        assert!(s.poll(t0));
        assert_eq!(s.begin_frame(t0).to_string(), "app,resize");
    }

    /// A hidden window's surface gives no image: the frame waits for the
    /// hold to pass, or for an event's request, rather than spinning.
    #[test]
    fn a_frame_with_no_image_is_held() {
        let t0 = Instant::now();
        let mut s = FrameSchedule::new(FramePacing::Continuous);
        s.request(FrameReason::Surface);
        let served = s.begin_frame(t0);
        s.abort_frame(served, Some(t0 + ms(250)));
        assert!(!s.poll(t0 + ms(10)), "held");
        assert_eq!(s.deadline(), Some(t0 + ms(250)));
        assert!(s.poll(t0 + ms(250)), "tried again after the hold");
        let served = s.begin_frame(t0 + ms(250));
        s.abort_frame(served, Some(t0 + ms(500)));
        s.request(FrameReason::Shown);
        assert!(s.poll(t0 + ms(260)), "an event ends the hold");
        assert_eq!(s.target(), None, "no frame ran");
    }

    /// Decision 6: several skips within 5 s are one line, with the count
    /// and the reasons; a skip in a later window is another.
    #[test]
    fn skipped_frames_are_one_line_per_window() {
        let t0 = Instant::now();
        let mut log = FrameLog::default();
        let mut resize = FrameReasons::default();
        resize.insert(FrameReason::Resize);
        let mut app = FrameReasons::default();
        app.insert(FrameReason::App);
        log.skipped(t0, resize);
        log.skipped(t0 + ms(1000), app);
        log.skipped(t0 + ms(4900), app);
        assert!(log.lines(t0 + ms(4999), false).is_empty(), "within 5 s");
        assert_eq!(log.deadline(), Some(t0 + ms(5000)));
        let lines = log.lines(t0 + ms(5000), false);
        assert_eq!(
            lines,
            [Line::Skipped(
                "libmorph: render skipped 3 due frames in 5 s (last due: app, resize); \
                 a skipped frame's image is dropped unpresented"
                    .into()
            )]
        );
        assert!(log.lines(t0 + ms(9000), true).is_empty(), "nothing since");
        log.skipped(t0 + ms(12_000), app);
        assert_eq!(log.lines(t0 + ms(12_001), true).len(), 1, "the run's end");
    }

    #[test]
    fn the_debug_line_counts_frames_and_is_silent_while_idle() {
        let t0 = Instant::now();
        let mut log = FrameLog::default();
        let mut reasons = FrameReasons::default();
        reasons.insert(FrameReason::Continuous);
        for i in 0..300 {
            log.drawn(t0 + ms(i * 16), reasons);
        }
        assert_eq!(
            log.lines(t0 + ms(5000), false),
            [Line::Drawn("libmorph: 5 s: 300 frames (continuous)".into())]
        );
        assert!(log.lines(t0 + ms(60_000), false).is_empty(), "idle: silent");
    }

    #[test]
    fn a_redraw_nobody_asked_for_is_shown() {
        let mut s = FrameSchedule::new(FramePacing::OnRequest);
        assert_eq!(s.begin_frame(Instant::now()).to_string(), "shown");
    }

    #[test]
    fn a_requester_asks_from_another_thread() {
        let t0 = Instant::now();
        let mut s = FrameSchedule::new(FramePacing::OnRequest);
        let requester = s.requester();
        std::thread::spawn(move || requester.request_frame())
            .join()
            .unwrap();
        assert!(s.poll(t0));
        assert_eq!(s.begin_frame(t0).to_string(), "requester");
        assert_eq!(s.app_requests(), 1);
    }
}
