//! Memory pressure: Android's trim levels, as libmorph's own type, and
//! the three grades of what an app should drop (plan `20261119_03`).

/// How hard Android is asking the app to trim memory (`onTrimMemory`).
/// Levels are ordered, so `level >= TrimLevel::Background` means "free
/// everything you can".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum TrimLevel {
    /// `TRIM_MEMORY_RUNNING_MODERATE`: running, the device is getting low.
    RunningModerate,
    /// `TRIM_MEMORY_RUNNING_LOW`.
    RunningLow,
    /// `TRIM_MEMORY_RUNNING_CRITICAL`.
    RunningCritical,
    /// `TRIM_MEMORY_UI_HIDDEN`: the app's UI is no longer visible.
    UiHidden,
    /// `TRIM_MEMORY_BACKGROUND`: in the background, on the list of
    /// processes to kill.
    Background,
    /// `TRIM_MEMORY_MODERATE`.
    Moderate,
    /// `TRIM_MEMORY_COMPLETE`: among the first to be killed.
    Complete,
}

impl TrimLevel {
    /// The script command's name for the level (`trim-memory <name>`).
    pub(crate) fn from_script(word: &str) -> Option<Self> {
        Some(match word {
            "running-moderate" => Self::RunningModerate,
            "running-low" => Self::RunningLow,
            "running-critical" => Self::RunningCritical,
            "ui-hidden" => Self::UiHidden,
            "background" => Self::Background,
            "moderate" => Self::Moderate,
            "complete" => Self::Complete,
            _ => return None,
        })
    }
}

/// What an app should drop, in increasing order. Graded from Android's
/// trim levels, whose own order is not the order of what they ask:
/// [`TrimLevel::RunningCritical`] sorts below [`TrimLevel::UiHidden`] but
/// asks for more. libmorph frees nothing for the app at any grade; what
/// each grade drops is the app's decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum MemoryPressure {
    /// The UI is hidden, or the device is getting low while running: keep
    /// what is near; drop what is far.
    UiHidden,
    /// In the background, or running low: keep only what is close to the
    /// current view.
    Background,
    /// Low memory, a critical running level or `Complete`: keep only what
    /// is on screen, so the process is not killed.
    Low,
}

impl MemoryPressure {
    /// [`on_low_memory`](crate::MorphApp::on_low_memory)'s grade.
    pub const LOW_MEMORY: Self = Self::Low;

    /// The grade for a trim level; `None` for a level libmorph adds later.
    ///
    /// | `TrimLevel` | `MemoryPressure` |
    /// |---|---|
    /// | `RunningModerate`, `UiHidden` | `UiHidden` |
    /// | `RunningLow`, `Background`, `Moderate` | `Background` |
    /// | `RunningCritical`, `Complete` | `Low` |
    #[must_use]
    pub const fn from_trim(level: TrimLevel) -> Option<Self> {
        // `TrimLevel` is `#[non_exhaustive]` only outside this crate: the
        // match is exhaustive here, so a new level fails to compile until
        // it is graded, and the `Option` keeps that grading free to say
        // `None`.
        Some(match level {
            TrimLevel::RunningModerate | TrimLevel::UiHidden => Self::UiHidden,
            TrimLevel::RunningLow | TrimLevel::Background | TrimLevel::Moderate => Self::Background,
            TrimLevel::RunningCritical | TrimLevel::Complete => Self::Low,
        })
    }
}

/// libmobile's level as libmorph's; `None` for a level libmobile adds
/// later, which is logged and not passed on.
#[cfg(feature = "mobile")]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn from_mobile(level: libmobile::TrimLevel) -> Option<TrimLevel> {
    use libmobile::TrimLevel as M;
    Some(match level {
        M::RunningModerate => TrimLevel::RunningModerate,
        M::RunningLow => TrimLevel::RunningLow,
        M::RunningCritical => TrimLevel::RunningCritical,
        M::UiHidden => TrimLevel::UiHidden,
        M::Background => TrimLevel::Background,
        M::Moderate => TrimLevel::Moderate,
        M::Complete => TrimLevel::Complete,
        _ => return None,
    })
}

/// One memory sample (plan `20261212_01_MEMORY_SAMPLES_PLAN.md`): the
/// process's memory, wgpu's allocator report and the frames since the
/// last sample. Taken with
/// [`MorphContext::memory_sample`](crate::MorphContext::memory_sample),
/// or on the timer set with
/// [`MorphContext::set_memory_samples`](crate::MorphContext::set_memory_samples).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MemorySample {
    /// What the sample was taken for: the app's `why`, or `timer`,
    /// `resume`, `suspend`.
    pub why: String,
    /// From `/proc/self/smaps_rollup`; `None` where there is none (macOS,
    /// Windows, the web) or it could not be read.
    pub process: Option<ProcessMemory>,
    /// From wgpu's allocator report; `None` with no device, or on a
    /// backend that keeps none (Metal, GL). Memory the driver allocates
    /// itself (Android's GL and EGL "mtrack", the swapchain's images) is
    /// not in it.
    pub gpu: Option<GpuMemory>,
    /// Frames the runner asked for since the previous sample of any kind.
    pub frames: u64,
}

/// The process's memory, in kB, from `/proc/self/smaps_rollup`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ProcessMemory {
    pub rss_kb: u64,
    pub pss_kb: u64,
    pub pss_anon_kb: u64,
    pub pss_file_kb: u64,
    pub swap_pss_kb: u64,
}

/// What wgpu's allocator has allocated and reserved, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct GpuMemory {
    pub allocated_bytes: u64,
    pub reserved_bytes: u64,
}

impl ProcessMemory {
    /// Parses smaps_rollup's text: `Rss:`, `Pss:`, `Pss_Anon:`,
    /// `Pss_File:` and `SwapPss:`, in kB. A missing line reads as 0; a
    /// text with no `Pss:` line is `None`.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let mut m = ProcessMemory::default();
        let mut pss = false;
        for line in text.lines() {
            let Some((key, rest)) = line.split_once(':') else {
                continue;
            };
            let Some(kb) = rest.split_whitespace().next().and_then(|v| v.parse().ok()) else {
                continue;
            };
            match key {
                "Rss" => m.rss_kb = kb,
                "Pss" => {
                    m.pss_kb = kb;
                    pss = true;
                }
                "Pss_Anon" => m.pss_anon_kb = kb,
                "Pss_File" => m.pss_file_kb = kb,
                "SwapPss" => m.swap_pss_kb = kb,
                _ => {}
            }
        }
        pss.then_some(m)
    }

    /// This process's memory, where the platform has smaps_rollup.
    pub(crate) fn read() -> Option<Self> {
        if cfg!(any(target_os = "linux", target_os = "android")) {
            Self::parse(&std::fs::read_to_string("/proc/self/smaps_rollup").ok()?)
        } else {
            None
        }
    }
}

impl GpuMemory {
    pub(crate) fn from_device(device: Option<&wgpu::Device>) -> Option<Self> {
        device?.generate_allocator_report().map(|r| GpuMemory {
            allocated_bytes: r.total_allocated_bytes,
            reserved_bytes: r.total_reserved_bytes,
        })
    }
}

impl MemorySample {
    /// The sample's log line (plan section 3).
    pub(crate) fn log_line(&self) -> String {
        let process = match &self.process {
            Some(p) => format!(
                "pss {} kB (anon {}, file {}, swap {}), rss {} kB",
                p.pss_kb, p.pss_anon_kb, p.pss_file_kb, p.swap_pss_kb, p.rss_kb
            ),
            None => "process n/a".to_owned(),
        };
        let gpu = match &self.gpu {
            Some(g) => format!(
                "gpu {} bytes allocated, {} reserved",
                g.allocated_bytes, g.reserved_bytes
            ),
            None => "gpu n/a".to_owned(),
        };
        format!(
            "libmorph: memory at {}: {process}; {gpu}; {} frames",
            self.why, self.frames
        )
    }
}

/// The timer and frame count behind memory samples, kept by the context
/// and driven by the runner: `tick` once per loop iteration, `frame` once
/// per frame run, `suspend` and `resume` with the app's own.
#[derive(Debug, Default)]
pub(crate) struct Sampler {
    pub(crate) every: Option<std::time::Duration>,
    next: Option<web_time::Instant>,
    frames: u64,
    suspended: bool,
}

impl Sampler {
    /// A new interval; the first timed sample comes one interval after
    /// the next tick.
    pub(crate) fn set(&mut self, every: Option<std::time::Duration>) {
        self.every = every;
        self.next = None;
    }

    /// One frame was run.
    pub(crate) fn frame(&mut self) {
        self.frames += 1;
    }

    /// When the next timed sample is due, for the loop's wait: `None`
    /// while off, suspended, or before the first tick starts the timer.
    pub(crate) fn next_deadline(&self) -> Option<web_time::Instant> {
        if self.every.is_none() || self.suspended {
            return None;
        }
        self.next
    }

    /// One loop iteration at `now`: whether a timed sample is due.
    pub(crate) fn tick(&mut self, now: web_time::Instant) -> bool {
        let Some(every) = self.every else {
            return false;
        };
        if self.suspended {
            return false;
        }
        match self.next {
            Some(at) if now < at => false,
            Some(_) => {
                self.next = Some(now + every);
                true
            }
            None => {
                self.next = Some(now + every);
                false
            }
        }
    }

    /// The app is suspended: whether to take a `suspend` sample. The timer
    /// stops until the resume.
    pub(crate) fn suspend(&mut self) -> bool {
        self.suspended = true;
        self.next = None;
        self.every.is_some()
    }

    /// The app is resumed: whether to take a `resume` sample. The timer
    /// starts again one interval later.
    pub(crate) fn resume(&mut self) -> bool {
        self.suspended = false;
        self.next = None;
        self.every.is_some()
    }

    /// The frames since the last sample, and the count starts again.
    pub(crate) fn take_frames(&mut self) -> u64 {
        std::mem::take(&mut self.frames)
    }
}

#[cfg(test)]
mod tests {
    use super::{GpuMemory, MemorySample, ProcessMemory, Sampler};
    use super::{MemoryPressure, TrimLevel};
    use std::time::Duration;

    /// Felt's process on a Galaxy S23, 2026-12-12.
    const S23_ROLLUP: &str = include_str!("memory_s23_rollup.txt");

    #[test]
    fn an_s23_rollup_parses() {
        let m = ProcessMemory::parse(S23_ROLLUP).unwrap();
        assert_eq!(
            m,
            ProcessMemory {
                rss_kb: 185_864,
                pss_kb: 83_391,
                pss_anon_kb: 38_271,
                pss_file_kb: 30_548,
                swap_pss_kb: 61,
            }
        );
        assert_eq!(ProcessMemory::parse("Rss: 10 kB\nSwap: 0 kB\n"), None);
        let only_pss = ProcessMemory::parse("Pss:  7 kB\n").unwrap();
        assert_eq!((only_pss.pss_kb, only_pss.rss_kb), (7, 0));
    }

    #[test]
    fn each_mix_of_parts_has_its_log_line() {
        let process = Some(ProcessMemory {
            rss_kb: 5,
            pss_kb: 4,
            pss_anon_kb: 3,
            pss_file_kb: 2,
            swap_pss_kb: 1,
        });
        let gpu = Some(GpuMemory {
            allocated_bytes: 10,
            reserved_bytes: 20,
        });
        let line = |process, gpu| {
            MemorySample {
                why: "hex".into(),
                process,
                gpu,
                frames: 9,
            }
            .log_line()
        };
        assert_eq!(
            line(process, gpu),
            "libmorph: memory at hex: pss 4 kB (anon 3, file 2, swap 1), rss 5 kB; gpu 10 bytes allocated, 20 reserved; 9 frames"
        );
        assert_eq!(
            line(None, gpu),
            "libmorph: memory at hex: process n/a; gpu 10 bytes allocated, 20 reserved; 9 frames"
        );
        assert_eq!(
            line(process, None),
            "libmorph: memory at hex: pss 4 kB (anon 3, file 2, swap 1), rss 5 kB; gpu n/a; 9 frames"
        );
        assert_eq!(
            line(None, None),
            "libmorph: memory at hex: process n/a; gpu n/a; 9 frames"
        );
    }

    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    #[test]
    fn no_process_memory_without_smaps_rollup() {
        assert_eq!(ProcessMemory::read(), None);
    }

    #[cfg(any(target_os = "linux", target_os = "android"))]
    #[test]
    fn this_process_has_memory() {
        assert!(ProcessMemory::read().unwrap().pss_kb > 0);
    }

    /// Timed samples at 60 s and 120 s, none while suspended, one at each
    /// suspend and resume with an interval and none without, and the frame
    /// count reset by any sample.
    #[test]
    fn the_timer_samples_each_interval_and_not_while_suspended() {
        let t0 = web_time::Instant::now();
        let s = |secs: u64| t0 + Duration::from_secs(secs);
        let mut off = Sampler::default();
        assert!(!off.tick(s(0)) && !off.tick(s(600)));
        assert!(!off.suspend() && !off.resume(), "off: no lifecycle samples");

        // A frame run in each iteration, as before frames on request.
        let tick = |m: &mut Sampler, now| {
            m.frame();
            m.tick(now)
        };
        let mut m = Sampler::default();
        m.set(Some(Duration::from_secs(60)));
        assert_eq!(m.next_deadline(), None, "not started");
        assert!(!tick(&mut m, s(0)), "the first tick starts the timer");
        assert_eq!(m.next_deadline(), Some(s(60)));
        assert!(!tick(&mut m, s(59)));
        assert!(tick(&mut m, s(60)));
        assert_eq!(m.take_frames(), 3);
        assert!(!tick(&mut m, s(61)));
        // An on-demand sample between two timed ones resets the count.
        assert_eq!(m.take_frames(), 1);
        assert!(!tick(&mut m, s(119)));
        assert!(tick(&mut m, s(120)));
        assert_eq!(m.take_frames(), 2);

        assert!(m.suspend(), "a suspend sample");
        assert_eq!(m.next_deadline(), None, "no wake while suspended");
        assert!(
            !tick(&mut m, s(200)) && !tick(&mut m, s(400)),
            "none while suspended"
        );
        assert!(m.resume(), "a resume sample");
        assert!(!tick(&mut m, s(500)), "the timer starts again");
        assert!(!tick(&mut m, s(559)));
        assert!(tick(&mut m, s(560)));
        let _ = m.take_frames();
        // Iterations without a frame are not counted.
        assert!(!m.tick(s(561)));
        assert_eq!(m.take_frames(), 0);
    }

    #[test]
    fn each_level_has_flankrs_grade() {
        let table = [
            (TrimLevel::RunningModerate, MemoryPressure::UiHidden),
            (TrimLevel::UiHidden, MemoryPressure::UiHidden),
            (TrimLevel::RunningLow, MemoryPressure::Background),
            (TrimLevel::Background, MemoryPressure::Background),
            (TrimLevel::Moderate, MemoryPressure::Background),
            (TrimLevel::RunningCritical, MemoryPressure::Low),
            (TrimLevel::Complete, MemoryPressure::Low),
        ];
        for (level, grade) in table {
            assert_eq!(MemoryPressure::from_trim(level), Some(grade), "{level:?}");
        }
        assert_eq!(MemoryPressure::LOW_MEMORY, MemoryPressure::Low);
    }

    /// flankr's test: the running-critical level sorts below `UiHidden` as
    /// a trim level, and grades above it.
    #[test]
    fn running_critical_grades_above_ui_hidden() {
        assert!(TrimLevel::RunningCritical < TrimLevel::UiHidden);
        assert!(
            MemoryPressure::from_trim(TrimLevel::RunningCritical)
                > MemoryPressure::from_trim(TrimLevel::UiHidden)
        );
        assert!(MemoryPressure::UiHidden < MemoryPressure::Background);
        assert!(MemoryPressure::Background < MemoryPressure::Low);
    }

    #[test]
    fn levels_are_ordered_and_named() {
        let names = [
            "running-moderate",
            "running-low",
            "running-critical",
            "ui-hidden",
            "background",
            "moderate",
            "complete",
        ];
        let levels: Vec<TrimLevel> = names
            .iter()
            .map(|name| TrimLevel::from_script(name).unwrap())
            .collect();
        assert!(levels.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(TrimLevel::from_script("UI_HIDDEN"), None);
    }

    #[cfg(feature = "mobile")]
    #[test]
    fn libmobile_levels_map_one_to_one() {
        use libmobile::TrimLevel as M;
        let pairs = [
            (M::RunningModerate, TrimLevel::RunningModerate),
            (M::RunningLow, TrimLevel::RunningLow),
            (M::RunningCritical, TrimLevel::RunningCritical),
            (M::UiHidden, TrimLevel::UiHidden),
            (M::Background, TrimLevel::Background),
            (M::Moderate, TrimLevel::Moderate),
            (M::Complete, TrimLevel::Complete),
        ];
        for (mobile, ours) in pairs {
            assert_eq!(super::from_mobile(mobile), Some(ours));
        }
    }
}
