//! Clears to a colour that follows the last touch (or mouse drag). Logs every
//! touch (with its pressure), every key, and hover at debug level
//! (`RUST_LOG=debug`). Try `--device iphone_15`.
//!
//! Scripted, without a window: `cargo run --example touch --features script --
//! --morph-script examples/scripts/touch.morph` writes screenshots to
//! `out/morph/`.
//!
//! As a desktop window on macOS: `cargo run --example touch --features
//! desktop`.

use std::time::Duration;

use libmorph::{
    Frame, Key, KeyStatus, MorphApp, MorphContext, RenderStatus, Touch, TouchPhase, wgpu,
};

struct TouchDemo {
    touch: Option<(f32, f32)>,
    elapsed: f32,
}

impl MorphApp for TouchDemo {
    fn init(ctx: &mut MorphContext) -> Self {
        let spec = ctx.device_spec();
        log::info!(
            "{} at {:?}, safe area {:?}, format {:?}, args {:?}",
            spec.name,
            ctx.surface_size(),
            ctx.safe_area(),
            ctx.surface_format(),
            ctx.args(),
        );
        Self {
            touch: None,
            elapsed: 0.0,
        }
    }

    fn update(&mut self, _ctx: &mut MorphContext, dt: Duration) {
        self.elapsed += dt.as_secs_f32();
    }

    fn render(&mut self, ctx: &mut MorphContext, frame: &Frame<'_>) -> RenderStatus {
        let (width, height) = (frame.size.0 as f64, frame.size.1 as f64);
        let pulse = 0.5 + 0.5 * f64::from(self.elapsed.sin());
        let color = match self.touch {
            Some((x, y)) => wgpu::Color {
                r: f64::from(x) / width,
                g: f64::from(y) / height,
                b: pulse,
                a: 1.0,
            },
            None => wgpu::Color {
                r: 0.1,
                g: 0.1,
                b: 0.2 + 0.3 * pulse,
                a: 1.0,
            },
        };
        let Some(gpu) = ctx.gpu() else {
            return RenderStatus::Skipped;
        };
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: frame.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(color),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        gpu.queue.submit([encoder.finish()]);
        RenderStatus::Drawn
    }

    fn on_hover(&mut self, _ctx: &mut MorphContext, x: f32, y: f32) {
        log::debug!("hover ({x}, {y})");
    }

    fn on_resize(&mut self, ctx: &mut MorphContext, size: libmorph::Resize) {
        log::info!(
            "resized to {} x {} points at {}x, surface {:?}",
            size.width,
            size.height,
            size.scale_factor,
            ctx.surface_size(),
        );
    }

    fn on_key(&mut self, _ctx: &mut MorphContext, key: Key) -> KeyStatus {
        log::info!("{key:?}");
        // Leave every key to the system: on Android, Back still closes.
        KeyStatus::Unhandled
    }

    fn on_touch(&mut self, _ctx: &mut MorphContext, touch: Touch) {
        log::info!("{touch:?}");
        self.touch = match touch.phase {
            TouchPhase::Started | TouchPhase::Moved => Some((touch.x, touch.y)),
            TouchPhase::Ended | TouchPhase::Cancelled => None,
        };
    }
}

fn main() -> Result<(), libmorph::MorphError> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    // With `desktop`, a desktop window of the standard size on macOS
    // (`--morph-window emulated` for the emulated phone); without it, the
    // emulated phone.
    #[cfg(feature = "desktop")]
    {
        use libmorph::{DesktopWindow, Launch, Window, WindowSize};
        libmorph::run_with::<TouchDemo>(Launch::new(Window::Desktop(DesktopWindow::new(
            WindowSize::Standard,
        ))))
    }
    #[cfg(not(feature = "desktop"))]
    libmorph::run::<TouchDemo>()
}
