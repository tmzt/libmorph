---
title: A surface reconfigured only when it must be and never fatally, and device features an app can ask for
date: 2026-12-22
status: Implemented
covers:
  - "`Shell::resize` leaves the surface alone when the size it is given is the size it has"
  - "Every surface configure libmorph makes runs inside a validation error scope on native targets: a failure is logged and the configure retried before the next frame, instead of panicking"
  - "`MorphApp::features` and `FeaturesRequest`: the device features an app requires and those it prefers, like `MorphApp::limits`; `GpuError::Features` when a required one is missing"
  - "libmorph 0.15.0: the configure's observable behaviour changes, so under Rule 5.4 the release is not strictly additive"
sources:
  - "The owner, 2026-12-22 (in libfelt's session): \"it needs to not crash and we need timing queries\", and \"yes\" to this plan as proposed there"
  - "libfelt out/device/log.md, 2026-12-22: on the Pixel 10 Pro (PowerVR D-Series DXT-48-1536, Vulkan, driver 25.3) libfelt-demo, drawing every frame, panicked about 350 ms after start in `Surface::configure` with wgpu-core 30.0.2's `GpuWaitTimeout` (\"Failed to wait for GPU to come idle before reconfiguring the Surface\"), on libmorph 0.14.0 and 0.13.5 alike; a frame that waited for its own submission before returning passed 8 runs of 8"
  - "wgpu-core 30.0.2, src/device/resource.rs, `configure_surface`: waits for the device, then reports `GpuWaitTimeout` if the wait succeeded but the queue is not empty"
  - "libmorph 0.14.0, src/runner/shell.rs `resize`: sets the size and calls `surface.configure` whatever the size was; the Pixel's insets change at start sends a resize of the same 1080 × 2410"
  - "libmorph 0.14.0, src/gpu.rs `open`: the device is asked for `PIPELINE_CACHE` at most, so an app cannot have `TIMESTAMP_QUERY`"
related:
  - docs/design/20261213_01_FRAMES_ON_REQUEST_PLAN.md (0.14.0, which this follows)
  - ~/src/libfelt/docs/design/20261222_01_LIBFELT_PLAN.md (libfelt-demo, its first user: section 11's GPU times)
---

# A surface reconfigured only when it must be and never fatally, and device features an app can ask for

## 1. Why

libfelt-demo draws every frame. On the Pixel 10 Pro it panicked within
half a second of starting, every time. Android sends a resize when the
window's insets settle, at the same size. libmorph reconfigures the surface
for it. Before reconfiguring, wgpu-core waits for the device, and it fails
with `GpuWaitTimeout` if work is still queued after the wait. On this
driver that happens while frames are in flight. wgpu reports the failure
as a validation error, and libmorph installs no error scope, so wgpu's
default handler panics. Felt draws on request, so its queue is empty at
that moment and it never sees the error.

libfelt's performance targets are GPU times. Measuring them needs
`TIMESTAMP_QUERY`, and libmorph never asks the device for it: `open`
requests `PIPELINE_CACHE` at most.

## 2. The resize

`Shell::resize((w, h))` compares the size, raised to at least 1 × 1, with
the configuration's `(width, height)`. If they are equal, it changes
nothing and configures nothing, and it still requests a frame for the
resize, as it does now. Otherwise it sets the size and configures as in
section 3.

## 3. A configure that cannot panic

One function makes every surface configure libmorph does:
`MorphContext::reconfigure`, `Shell::resize`, and the configure after a
suboptimal present.

```rust
// src/context.rs
/// Configures `surface` with `config` on `device`; false if wgpu reported
/// a validation error (it is logged at `warn`, rate-limited).
pub(crate) fn configure_surface(
    device: &wgpu::Device,
    surface: &wgpu::Surface<'_>,
    config: &wgpu::SurfaceConfiguration,
) -> bool
```

On native targets it pushes a `wgpu::ErrorFilter::Validation` scope,
configures, and pops the scope with `pollster::block_on`. On the web, where
a scope cannot be waited on, it configures as today and returns true.

When a configure fails, `MorphContext` sets `configure_pending`, and libmorph
requests a frame with the existing `FrameReason::Resize`. Before acquiring a
surface texture, the managed frame (`Shell::managed_frame`) and
`MorphContext::acquire_frame` both configure again while `configure_pending`
is set. If that attempt fails too, the frame is skipped, as for a `Timeout`
(`FrameStatus::Skipped`, `Outcome::Retry`; `AcquireError::NotReady` for an
owning app). The warning is logged at most once every 5 s, with a count.

## 4. Device features

```rust
// src/gpu.rs, beside LimitsRequest
/// The device features an app asks for, as `wgpu::Features`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeaturesRequest {
    /// Bring-up fails with `GpuError::Features` if the adapter lacks any.
    pub required: wgpu::Features,
    /// Granted where the adapter has them.
    pub preferred: wgpu::Features,
}

impl FeaturesRequest {
    /// Nothing: what libmorph asks for when the app doesn't say.
    pub const NONE: FeaturesRequest;
}

// src/app.rs, MorphApp
/// The device features to ask for, before `init`, given the adapter's.
/// What was granted is `ctx.device().features()`. Default: none.
fn features(adapter: wgpu::Features) -> FeaturesRequest {
    let _ = adapter;
    FeaturesRequest::NONE
}
```

- **Bring-up.** The granted set is `required | (preferred & adapter)`, plus
  `PIPELINE_CACHE` when libmorph asks for it as today. If `required` is
  not in the adapter's features, bring-up fails with the new
  `GpuError::Features(missing)`. `GpuError` is `#[non_exhaustive]`, so the
  variant is additive.
- **Reopening.** The granted set is kept beside the granted limits in
  `BringUp`, and `reopen` asks for the same set.
- **Exports.** `FeaturesRequest` is exported from the crate root with
  `LimitsRequest`.

## 5. Steps

1. **The resize and the guarded configure** (sections 2 and 3), in
   `src/context.rs` and `src/runner/shell.rs`. A unit test drives
   `configure_surface` with a configuration wgpu rejects, a width of 0 on a
   headless device's surface where one can be made. If none can be made in
   CI, it drives the decision helper that `managed_frame` uses, with a
   failing configure stubbed.
   **Done when:** the tests pass with and without the `script` feature, and
   libfelt-demo on libmorph at this commit, drawing every frame without
   waiting on its submissions, starts 8 times of 8 on the Pixel without a
   panic.
2. **Device features** (section 4). Unit tests for the granted set:
   required granted; preferred intersected; a missing required feature
   fails with `GpuError::Features` naming it.
   **Done when:** the tests pass, and libfelt-demo asking for
   `TIMESTAMP_QUERY` as preferred is granted it on the S23 and the Pixel,
   which is logged.
3. **libmorph 0.15.0.** The version, its `VERSIONS.md` entry, and the tag
   `v0.15.0`, pushed. The entry lists as added `MorphApp::features`,
   `FeaturesRequest` and `GpuError::Features`. It lists as **Breaking**
   (behaviour) that a same-size resize no longer configures the surface,
   and that a failed configure is logged and retried rather than fatal.
   Under Rule 5.4 those changes are observable, so the release is 0.15.0,
   not the 0.14.1 proposed in libfelt's session.
   **Done when:** the tag `v0.15.0` is on GitHub.

## Amendment — 2026-12-22 21:22 EST: implementation has started

The owner, 2026-12-22, in libfelt's session: "yes" to this plan. The commit that implements step 1 sets `status: In implementation`. From here this document is immutable; it changes only on the owner's explicit instruction (Rule 1.5), and departures are recorded in `CHANGES.md`.

## Amendment — 2026-12-22 21:31 EST: Implemented

Every step is done and its **Done when:** holds.

1. **The resize and the guarded configure:** 54bc767, with its departures in `CHANGES.md` (2d0e9b8): no unit test, since a configure needs a real surface. The tests pass with and without `script`. libfelt-demo built on this commit, drawing every frame without waiting on its submissions, started 8 times of 8 on the Pixel 10 Pro, with no panic and no configure rejected. Later, a 118 s round on each phone (S23 and Pixel at once) logged no panic and no rejected configure.
2. **Device features:** 3e32fe2. The three `resolve_features` tests pass, as does the rest of the suite (232 tests without `script`, 277 with it). libfelt-demo asks for `TIMESTAMP_QUERY` as preferred and logs `timestamps=true` on the S23 (Adreno 740, period 52.08 ns) and on the Pixel (PowerVR DXT-48-1536, period 26.04 ns).
3. **libmorph 0.15.0:** 6a6ec6f, tag `v0.15.0`, on GitHub.
