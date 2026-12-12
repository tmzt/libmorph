---
title: Memory samples, logged on a timer and returned on request
date: 2026-12-12
status: Implemented
covers:
  - "`MemorySample` (`#[non_exhaustive]`): the process's memory from `/proc/self/smaps_rollup`, wgpu's allocator report and the frames drawn since the last sample"
  - "`MorphContext::memory_sample(why) -> MemorySample`: one sample, logged and returned"
  - "`MorphContext::set_memory_samples(Option<Duration>)`: samples on a timer, and at resume and suspend, logged only; off by default"
  - "The script verb `memory-sample <why>`"
sources:
  - "The owner, 2026-12-12 (Felt): the S23 \"got really slow\" during a session on Felt's ad-debug build, \"might have memory leaks, should add something to trace them\"; then \"should the memory tracing be enabled as a timer in libmorph?\", \"do we need the callback if it's already logged in logcat?\" and \"yes, draft the plan ... it can return a value that's fine\""
  - "Felt on the S23 at libmorph 0.13.4, 2026-12-12: `dumpsys meminfo` gives 338 MB total PSS, 257 MB of it graphics (GL mtrack 207 MB, EGL mtrack 50 MB); one reading, so no trend. The phone's main log buffer is at most 5 MiB, and the start of the owner's session had scrolled out of it by the time it was read."
  - "libmorph 0.13.4: `gpu::report_line(at, device)` logs `libmorph: gpu memory at <at>: …` from `wgpu::Device::generate_allocator_report` at restore, suspend and release, and through the script verb `gpu-report`; `src/memory.rs` holds `MemoryPressure`; `runner::shell::Shell::frame` calls `update` then `render`."
related:
  - "Felt docs/design/20261211_01_AD_BREAKS_PLAN.md and Felt CHANGES.md, 2026-12-12 (the first app: one call at each hex opened and each ad break, and a 60 s timer)"
  - "docs/design/20261111_03 (the allocator report's log line, decision 13), which this reuses and leaves as it is"
depends_on: []
living_sections: []
---

# Memory samples, logged on a timer and returned on request

## 1. Purpose

An app that grows slow on a phone needs to know whether its memory climbs,
and which kind: the process's own (heap, mapped files) or the GPU's. Today
libmorph logs wgpu's allocator report only at restore, suspend and
release, and nothing reads the process's memory. This plan adds a sample
of both, logged to the platform log on a timer the app turns on and
whenever the app asks, and returned to the app when it asks, so it can keep
it if it wants to. There is no callback: the log is the record, and an app
that wants a sample in its own files takes it with `memory_sample`.

## 2. What a sample holds

In `src/memory.rs`, re-exported at the crate root:

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct MemorySample {
    /// What the sample was taken for: the app's `why`, or "timer",
    /// "resume", "suspend".
    pub why: String,
    /// From /proc/self/smaps_rollup; None where there is none (macOS,
    /// Windows) or it could not be read.
    pub process: Option<ProcessMemory>,
    /// From wgpu's allocator report; None with no device, or on a backend
    /// that keeps none (Metal, GL).
    pub gpu: Option<GpuMemory>,
    /// Frames drawn (render returned Drawn or Skipped alike: frames the
    /// runner asked for) since the previous sample of any kind.
    pub frames: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ProcessMemory {
    pub rss_kb: u64,
    pub pss_kb: u64,
    pub pss_anon_kb: u64,
    pub pss_file_kb: u64,
    pub swap_pss_kb: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct GpuMemory {
    pub allocated_bytes: u64,
    pub reserved_bytes: u64,
}
```

`ProcessMemory` is parsed from the lines `Rss:`, `Pss:`, `Pss_Anon:`,
`Pss_File:` and `SwapPss:` (values in kB). A missing line reads as 0; a
file with no `Pss:` line gives `None`. The file is read once per sample on
the thread that takes it (the main thread); on the S23 that is a few
milliseconds, once a minute at most on the timer.

GPU memory drawn by the driver outside wgpu's allocator (Android's "GL
mtrack" and "EGL mtrack", the swapchain's images) is in neither number;
the plan does not try to read it.

## 3. The log line

Every sample, of any kind, is logged once at info level:

```
libmorph: memory at <why>: pss 338007 kB (anon 120412, file 30144, swap 0), rss 440252 kB; gpu 14807296 bytes allocated, 201326592 reserved; 3612 frames
```

with `process n/a` or `gpu n/a` for a part that is `None`. The existing
`libmorph: gpu memory at …` lines stay as they are.

## 4. The API

On `MorphContext`:

```rust
/// Takes one sample now, logs it (section 3) and returns it.
pub fn memory_sample(&mut self, why: &str) -> MemorySample;

/// Samples every `every` while the app runs, and once at each resume and
/// suspend, logging each; `None` (the default) turns this off. The first
/// timed sample comes `every` after the call.
pub fn set_memory_samples(&mut self, every: Option<Duration>);

/// The interval set with `set_memory_samples`.
pub fn memory_samples(&self) -> Option<Duration>;
```

Timed, resume and suspend samples are logged only. The timer is checked
in `Shell::frame` before `update`, against the runner's clock, so it does
not run while the app is suspended and does not wake a paused app. Every
sample, of any kind, resets the frame count.

The script verb `memory-sample <why>` takes a sample, as `gpu-report`
does for the allocator report.

## 5. Not in this plan

- A callback for timed samples (the owner, 2026-12-12: the log is enough;
  an app that keeps samples asks for them).
- Writing samples to a file. An app writes the returned value where it
  wants.
- The driver's own GPU memory (section 2), and macOS's or Windows's
  process memory (`task_info`, `GetProcessMemoryInfo`), which can be added
  later as more `Option` fields without a break, since the structs are
  `#[non_exhaustive]`.

## 6. Steps

1. **The sample.** `MemorySample`, `ProcessMemory`, `GpuMemory`, the
   smaps_rollup parser and the log line in `src/memory.rs`, and the
   re-exports.
   **Done when:** unit tests parse a recorded S23 smaps_rollup into the
   right numbers, a text with no `Pss:` line into `None`, and format the
   log line for each mix of `None` parts; on macOS a sample's `process` is
   `None`.
2. **The context and the timer.** `memory_sample`, `set_memory_samples`,
   `memory_samples`; the frame count and the timer in `Shell::frame`; the
   resume and suspend samples; the script verb `memory-sample`.
   **Done when:** a test with a fake clock sees a timed sample at 60 s and
   120 s and none while suspended, one sample at resume and one at suspend
   with the interval set and none with it off, and the frame count reset
   by an on-demand sample between two timed ones; a scripted run of an
   example logs `libmorph: memory at …` for `memory-sample start`.
3. **On the S23.** An app with a 60 s interval (Felt) runs for 10 minutes
   with a pause and resume.
   **Done when:** logcat shows a sample each minute, one at the pause and
   one at the resume, none while paused, and the sample's pss is within 5%
   of `dumpsys meminfo`'s TOTAL PSS taken in the same minute.
4. **Release.** libmorph 0.13.5: additive (new items, a new verb), so a
   patch bump under Rule 5.4, with its VERSIONS.md entry and tag.
   **Done when:** the tag `v0.13.5` is on the release commit.

## Amendment — 2026-12-12 16:18 EST: approved; implementation started

The owner approved the plan on 2026-12-12 ("approve, implement it and
release 0.13.5"). Implementation has started, and this document is now
immutable. It changes only on the owner's explicit instruction.

## Amendment — 2026-12-12 16:35 EST: implemented

Every step is done and its **Done when:** holds:
1. **The sample:** 0086f4d. Tests parse a recorded S23 smaps_rollup
   (`src/memory_s23_rollup.txt`), refuse a text with no `Pss:`, and
   format the log line for each mix of parts; on macOS `process` is
   `None`.
2. **The context and the timer:** 0086f4d. The timer test sees samples at
   60 s and 120 s, none while suspended, one at suspend and resume with an
   interval and none without, and the frame count reset by a sample in
   between; a scripted run of the touch example logged `memory at start`,
   `away` (30 frames) and `end` (10 frames).
3. **On the S23:** Felt's run of 2026-12-12, 16:24 to 16:34, logged in
   Felt's `out/poker/log.md` (20261212_22_phone_memory_samples). Its
   comparison was made with pss plus swap pss against TOTAL PSS less GL
   and EGL mtrack, as CHANGES.md's two entries for step 3 record
   (634efd6, c7646c3); within 0.4% at every pairing but one taken while
   memory moved (5.3%).
4. **Release:** 6eb0288, tag `v0.13.5`.
