//! Frames on request, tested before any app adopts them (plan
//! `docs/design/20261213_01_FRAMES_ON_REQUEST_PLAN.md`, step 6).
//!
//! Started with `FramePacing::OnRequest` and never touched, it draws only
//! when one of its timers is due:
//!
//! - a still layout that never changes;
//! - three values that change on periods of 2.5 s, 3.1 s and 4.3 s from
//!   offsets of 0, 0.4 and 0.9 s, each asked for with `request_frame_at`;
//! - every 10 s a bar that slides across in 0.5 s, asking for the next
//!   frame from each frame it draws until it ends;
//! - every 15 s (from 15.7 s) one due frame returned `Skipped`, after a
//!   `request_frame` so the change it skipped is drawn at the next vsync;
//! - the frames drawn, skipped and coalesced in the last whole second;
//! - a 24 px frame tag whose colour is the drawn frame's number modulo
//!   512, 3 bits per channel, so a screen capture says which frame is on
//!   screen.
//!
//! Every event is one `key=value` line starting `idle t=<s>` (seconds since
//! `init` began), on stderr on the desktop and under the tag
//! `libmorph-idle` on Android (`adb logcat -s libmorph-idle -v raw`), with
//! libmorph's own `frames t=<s>` trace lines beside them.
//! `examples/android/idle_check.sh` checks a captured log.
//!
//! `cargo run --example idle 2> out/frames/<run>/idle.log`

use std::time::Duration;

use libmorph::{Frame, Instant, MorphApp, MorphContext, RenderStatus, wgpu};

/// A value that changes on a period, from an offset after `init`.
struct Timer {
    name: &'static str,
    period: f64,
    offset: f64,
    /// The value last drawn.
    shown: u64,
    /// The deadline last asked for, so each is logged once.
    asked: Option<u64>,
    /// Its colour on screen.
    color: [f32; 3],
}

impl Timer {
    const fn new(name: &'static str, period: f64, offset: f64, color: [f32; 3]) -> Self {
        Self {
            name,
            period,
            offset,
            shown: 0,
            asked: None,
            color,
        }
    }

    /// The value at `t`: how many of its deadlines have passed.
    fn value_at(&self, t: f64) -> u64 {
        if t + 1e-9 < self.offset {
            0
        } else {
            ((t - self.offset + 1e-9) / self.period).floor() as u64 + 1
        }
    }

    /// The deadline at which the value becomes `value` (from 1).
    fn deadline(&self, value: u64) -> f64 {
        self.offset + (value.saturating_sub(1)) as f64 * self.period
    }
}

/// The animation: every [`ANIM_EVERY`], [`ANIM_LENGTH`] long.
const ANIM_EVERY: f64 = 10.0;
const ANIM_LENGTH: f64 = 0.5;
/// The timed `Skipped`: every [`SKIP_EVERY`], from [`SKIP_FIRST`] (clear of
/// the timers' deadlines, so a skip never delays a timer).
const SKIP_EVERY: f64 = 15.0;
const SKIP_FIRST: f64 = 15.7;
/// The frame tag's side, in physical pixels.
const TAG: f32 = 24.0;
/// The tag's levels per channel: 3 bits, far enough apart to survive any
/// rounding between the shader and the capture.
const LEVELS: [u8; 8] = [0, 36, 73, 109, 146, 182, 219, 255];

#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    position: [f32; 2],
    color: [f32; 4],
}

const SHADER: &str = "
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs(@location(0) position: vec2<f32>, @location(1) color: vec4<f32>) -> Out {
    var out: Out;
    out.position = vec4<f32>(position, 0.0, 1.0);
    out.color = color;
    return out;
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    return in.color;
}
";

/// Rectangles in physical pixels, turned into triangles.
struct Rects {
    size: (f32, f32),
    vertices: Vec<Vertex>,
}

impl Rects {
    fn new(size: (u32, u32)) -> Self {
        Self {
            size: (size.0.max(1) as f32, size.1.max(1) as f32),
            vertices: Vec::new(),
        }
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 3]) {
        let ndc = |px: f32, py: f32| [px / self.size.0 * 2.0 - 1.0, 1.0 - py / self.size.1 * 2.0];
        let color = [color[0], color[1], color[2], 1.0];
        let corners = [ndc(x, y), ndc(x + w, y), ndc(x, y + h), ndc(x + w, y + h)];
        for index in [0, 1, 2, 2, 1, 3] {
            self.vertices.push(Vertex {
                position: corners[index],
                color,
            });
        }
    }

    /// `value` as `digits` seven-segment digits of width `w` at (x, y).
    fn number(&mut self, x: f32, y: f32, w: f32, value: u64, digits: u32, color: [f32; 3]) {
        // Segments a b c d e f g, per digit.
        const SEGMENTS: [u8; 10] = [
            0b111_1110, 0b011_0000, 0b110_1101, 0b111_1001, 0b011_0011, 0b101_1011, 0b101_1111,
            0b111_0000, 0b111_1111, 0b111_1011,
        ];
        let h = 2.0 * w;
        let th = (w / 5.0).max(1.0);
        let mut rest = value % 10u64.pow(digits);
        for place in (0..digits).rev() {
            let digit = (rest % 10) as usize;
            rest /= 10;
            let dx = x + place as f32 * (w * 1.4);
            let on = SEGMENTS[digit];
            let segment = |bit: u8| on & (1 << (6 - bit)) != 0;
            if segment(0) {
                self.rect(dx, y, w, th, color);
            }
            if segment(1) {
                self.rect(dx + w - th, y, th, h / 2.0, color);
            }
            if segment(2) {
                self.rect(dx + w - th, y + h / 2.0, th, h / 2.0, color);
            }
            if segment(3) {
                self.rect(dx, y + h - th, w, th, color);
            }
            if segment(4) {
                self.rect(dx, y + h / 2.0, th, h / 2.0, color);
            }
            if segment(5) {
                self.rect(dx, y, th, h / 2.0, color);
            }
            if segment(6) {
                self.rect(dx, y + (h - th) / 2.0, w, th, color);
            }
        }
    }

    fn bytes(&self) -> Vec<u8> {
        self.vertices
            .iter()
            .flat_map(|vertex| {
                vertex
                    .position
                    .iter()
                    .chain(vertex.color.iter())
                    .flat_map(|value| value.to_ne_bytes())
            })
            .collect()
    }
}

/// Counts for one second of the run.
#[derive(Clone, Copy, Default, PartialEq)]
struct Counts {
    drawn: u32,
    skipped: u32,
    coalesced: u32,
}

/// The example's app; `examples/android/idle` runs it on Android.
pub struct Idle {
    origin: Instant,
    timers: [Timer; 3],
    /// The next animation start, and the one running (its start, frames).
    anim_next: f64,
    anim: Option<(f64, u32)>,
    anim_asked: Option<f64>,
    /// The next timed skip.
    skip_next: f64,
    skip_asked: Option<f64>,
    /// The last frame was skipped: this one draws what it skipped.
    after_skip: bool,
    /// When the app last called `request_frame`, for `due`.
    requested_at: Option<f64>,
    /// Frames run (drawn or skipped).
    frames: u64,
    second: u64,
    counts: Counts,
    last_second: Counts,
    pipeline: Option<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    layout: Option<(u32, u32, f32, f32)>,
}

impl Idle {
    fn t(&self, at: Instant) -> f64 {
        at.saturating_duration_since(self.origin).as_secs_f64()
    }

    fn at(&self, t: f64) -> Instant {
        self.origin + Duration::from_secs_f64(t.max(0.0))
    }

    fn log(&self, line: std::fmt::Arguments<'_>) {
        log::info!(target: "idle", "idle t={:.6} {line}", self.t(Instant::now()));
    }

    /// Ask for every deadline still to come: the schedule keeps the
    /// earliest, so each frame asks for them all again.
    fn request_deadlines(&mut self, ctx: &mut MorphContext, now: f64) {
        let mut lines = Vec::new();
        for index in 0..self.timers.len() {
            let timer = &self.timers[index];
            let next = timer.value_at(now) + 1;
            let at = timer.deadline(next);
            ctx.request_frame_at(self.at(at));
            if self.timers[index].asked != Some(next) {
                self.timers[index].asked = Some(next);
                lines.push(format!(
                    "ev=request kind=at at={at:.6} timer={}",
                    self.timers[index].name
                ));
            }
        }
        if self.anim.is_none() {
            ctx.request_frame_at(self.at(self.anim_next));
            if self.anim_asked != Some(self.anim_next) {
                self.anim_asked = Some(self.anim_next);
                lines.push(format!(
                    "ev=request kind=at at={:.6} timer=anim",
                    self.anim_next
                ));
            }
        }
        ctx.request_frame_at(self.at(self.skip_next));
        if self.skip_asked != Some(self.skip_next) {
            self.skip_asked = Some(self.skip_next);
            lines.push(format!(
                "ev=request kind=at at={:.6} timer=skip",
                self.skip_next
            ));
        }
        for line in lines {
            self.log(format_args!("{line}"));
        }
    }

    fn request_now(&mut self, ctx: &mut MorphContext, why: &str) {
        ctx.request_frame();
        let now = self.t(Instant::now());
        self.requested_at = Some(now);
        self.log(format_args!("ev=request kind=now timer={why}"));
    }

    /// The counts of a finished second, logged and kept for the screen.
    fn roll_second(&mut self, second: u64) {
        if second == self.second {
            return;
        }
        if self.counts != Counts::default() {
            let counts = self.counts;
            self.log(format_args!(
                "ev=summary second={} drawn={} skipped={} coalesced={}",
                self.second, counts.drawn, counts.skipped, counts.coalesced
            ));
        }
        self.last_second = if second == self.second + 1 {
            self.counts
        } else {
            Counts::default()
        };
        self.counts = Counts::default();
        self.second = second;
    }

    fn pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        if self.pipeline.as_ref().is_some_and(|(f, _)| *f == format) {
            return;
        }
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("idle"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("idle"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        self.pipeline = Some((format, pipeline));
    }

    /// The whole picture for this frame.
    fn scene(&mut self, ctx: &MorphContext, size: (u32, u32), tag: u64, anim: f64) -> Rects {
        let mut rects = Rects::new(size);
        let safe = ctx.safe_area();
        let (w, h) = (size.0 as f32, size.1 as f32);
        let usable = (w - safe.left - safe.right).min(h - safe.top - safe.bottom);
        let u = (usable / 24.0).max(4.0);
        let (x0, y0) = (safe.left + u, safe.top + u);
        if self.layout != Some((size.0, size.1, x0, y0)) {
            self.layout = Some((size.0, size.1, x0, y0));
            self.log(format_args!(
                "ev=layout size={}x{} tag_x={} tag_y={}",
                size.0,
                size.1,
                (x0 + TAG / 2.0).round(),
                (y0 + TAG / 2.0).round()
            ));
        }
        // The frame tag.
        let level = |bits: u64| f32::from(LEVELS[(bits & 7) as usize]) / 255.0;
        rects.rect(
            x0,
            y0,
            TAG,
            TAG,
            [level(tag >> 6), level(tag >> 3), level(tag)],
        );
        // The still layout: a border and two boxes that never change.
        let grey = [0.25, 0.25, 0.3];
        rects.rect(x0, y0 + 2.0 * u, 20.0 * u, u / 4.0, grey);
        rects.rect(
            x0 + 15.0 * u,
            y0 + 3.0 * u,
            5.0 * u,
            3.0 * u,
            [0.2, 0.3, 0.4],
        );
        rects.rect(
            x0 + 15.0 * u,
            y0 + 7.0 * u,
            5.0 * u,
            3.0 * u,
            [0.4, 0.3, 0.2],
        );
        // The three timers.
        for (row, timer) in self.timers.iter().enumerate() {
            let y = y0 + 3.0 * u + row as f32 * 3.0 * u;
            rects.rect(x0, y, u, 2.0 * u, timer.color);
            rects.number(x0 + 2.0 * u, y, u, timer.shown, 3, timer.color);
        }
        // The animation's track and bar.
        let track_y = y0 + 12.5 * u;
        rects.rect(x0, track_y, 20.0 * u, u / 4.0, grey);
        let bar_x = x0 + (anim.clamp(0.0, 1.0) as f32) * 18.0 * u;
        rects.rect(bar_x, track_y - u, 2.0 * u, 2.25 * u, [0.9, 0.9, 0.9]);
        // The last whole second's counts: drawn, skipped, coalesced.
        let counts = self.last_second;
        let yellow = [0.9, 0.8, 0.2];
        let y = y0 + 15.0 * u;
        rects.number(x0, y, u, u64::from(counts.drawn), 3, yellow);
        rects.number(x0 + 7.0 * u, y, u, u64::from(counts.skipped), 3, yellow);
        rects.number(x0 + 14.0 * u, y, u, u64::from(counts.coalesced), 3, yellow);
        rects
    }
}

impl MorphApp for Idle {
    // The tag's bytes reach the screen as written.
    const SRGB_SURFACE: bool = false;

    fn init(ctx: &mut MorphContext) -> Self {
        let origin = Instant::now();
        let idle = Self {
            origin,
            timers: [
                Timer::new("a", 2.5, 0.0, [0.9, 0.3, 0.3]),
                Timer::new("b", 3.1, 0.4, [0.3, 0.9, 0.3]),
                Timer::new("c", 4.3, 0.9, [0.4, 0.5, 1.0]),
            ],
            anim_next: ANIM_EVERY,
            anim: None,
            anim_asked: None,
            skip_next: SKIP_FIRST,
            skip_asked: None,
            after_skip: false,
            requested_at: None,
            frames: 0,
            second: 0,
            counts: Counts::default(),
            last_second: Counts::default(),
            pipeline: None,
            layout: None,
        };
        idle.log(format_args!(
            "ev=start format={:?} size={}x{}",
            ctx.surface_format(),
            ctx.surface_size().0,
            ctx.surface_size().1
        ));
        idle
    }

    fn render(&mut self, ctx: &mut MorphContext, frame: &Frame<'_>) -> RenderStatus {
        let actual = self.t(Instant::now());
        let target = self.t(ctx.frame_target());
        self.frames += 1;
        let n = self.frames;
        self.roll_second(target.floor() as u64);

        // The timers whose value changed by this frame's target.
        let mut served = Vec::new();
        let mut due: Option<f64> = None;
        let mut values = [0; 3];
        for (index, timer) in self.timers.iter().enumerate() {
            values[index] = timer.value_at(target);
            if values[index] != timer.shown {
                let deadline = timer.deadline(values[index]);
                served.push(timer.name);
                due = Some(due.map_or(deadline, |d: f64| d.min(deadline)));
            }
        }

        // The animation: started by its time, then a frame per vsync.
        let mut anim_frame = false;
        if self.anim.is_none() && target + 1e-9 >= self.anim_next {
            self.anim = Some((self.anim_next, 0));
            self.log(format_args!("ev=anim what=start at={:.6}", self.anim_next));
            due = Some(due.map_or(self.anim_next, |d| d.min(self.anim_next)));
        }
        let mut progress = 0.0;
        if let Some((start, frames)) = &mut self.anim {
            anim_frame = true;
            *frames += 1;
            progress = (target - *start) / ANIM_LENGTH;
        }

        // The timed skip: this due frame is not drawn.
        let skip = target + 1e-9 >= self.skip_next;
        let after_skip = std::mem::take(&mut self.after_skip);
        if due.is_none() {
            due = self.requested_at;
        }
        self.requested_at = None;
        let due = due.unwrap_or(target);
        let coalesced = u32::from(served.len() > 1);
        let served_list = if served.is_empty() {
            "none".to_owned()
        } else {
            served.join(",")
        };

        if skip {
            self.skip_next += SKIP_EVERY;
            self.after_skip = true;
            self.counts.skipped += 1;
            self.log(format_args!("ev=skip n={n}"));
            self.log(format_args!(
                "ev=frame n={n} due={due:.6} actual={actual:.6} target={target:.6} \
                 late_ms={:.2} served={served_list} coalesced={coalesced} anim={} \
                 after_skip={} status=skipped tag={}",
                (target - due) * 1000.0,
                u8::from(anim_frame),
                u8::from(after_skip),
                n % 512
            ));
            // What it skipped is drawn at the next vsync; the values stay
            // as last drawn, so that frame shows them changing.
            self.request_now(ctx, "skip");
            self.request_deadlines(ctx, target);
            return RenderStatus::Skipped;
        }

        for (index, timer) in self.timers.iter_mut().enumerate() {
            if values[index] != timer.shown {
                timer.shown = values[index];
                let deadline = timer.deadline(values[index]);
                let name = timer.name;
                let value = values[index];
                log::info!(
                    target: "idle",
                    "idle t={:.6} ev=timer timer={name} deadline={deadline:.6} value={value}",
                    actual
                );
            }
        }
        self.counts.drawn += 1;
        self.counts.coalesced += coalesced;
        self.log(format_args!(
            "ev=frame n={n} due={due:.6} actual={actual:.6} target={target:.6} \
             late_ms={:.2} served={served_list} coalesced={coalesced} anim={} \
             after_skip={} status=drawn tag={}",
            (target - due) * 1000.0,
            u8::from(anim_frame),
            u8::from(after_skip),
            n % 512
        ));

        // The animation goes on from each frame it draws, then stops.
        if let Some((start, frames)) = self.anim {
            if progress >= 1.0 {
                self.anim = None;
                self.anim_next = start + ANIM_EVERY;
                self.log(format_args!("ev=anim what=end frames={frames}"));
                progress = 0.0;
            } else {
                self.request_now(ctx, "anim");
            }
        }
        self.request_deadlines(ctx, target);

        let Some(gpu) = ctx.gpu() else {
            return RenderStatus::Skipped;
        };
        self.pipeline(&gpu.device, frame.format);
        let rects = self.scene(ctx, frame.size, n, progress);
        let bytes = rects.bytes();
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("idle"),
            size: bytes.len().max(4) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.queue.write_buffer(&buffer, 0, &bytes);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.05,
                            g: 0.05,
                            b: 0.07,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if let Some((_, pipeline)) = &self.pipeline {
                pass.set_pipeline(pipeline);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..rects.vertices.len() as u32, 0..1);
            }
        }
        gpu.queue.submit([encoder.finish()]);
        RenderStatus::Drawn
    }

    fn on_resume(&mut self, _ctx: &mut MorphContext) {
        self.log(format_args!("ev=lifecycle what=resume"));
    }

    fn on_suspend(&mut self, _ctx: &mut MorphContext) {
        self.log(format_args!("ev=lifecycle what=suspend"));
    }

    fn on_resize(&mut self, _ctx: &mut MorphContext, size: libmorph::Resize) {
        self.log(format_args!(
            "ev=lifecycle what=resize width={} height={} scale={}",
            size.width, size.height, size.scale_factor
        ));
    }
}

/// How the app is started: frames on request.
pub fn launch() -> libmorph::Launch {
    libmorph::Launch::default().frame_pacing(libmorph::FramePacing::OnRequest)
}

#[cfg(not(target_os = "android"))]
fn main() -> Result<(), libmorph::MorphError> {
    use std::io::Write;
    // The lines as they are, so a log is the example's and libmorph's
    // key=value lines; libmorph's frame trace is on.
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info,libmorph::frames=trace"),
    )
    .format(|buf, record| writeln!(buf, "{}", record.args()))
    .init();
    libmorph::run_with::<Idle>(launch())
}
