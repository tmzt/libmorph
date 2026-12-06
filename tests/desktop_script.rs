//! A desktop window in a scripted run (`script::run_with`, feature
//! `desktop`): it starts at its size in points with no emulated device,
//! `resize` changes the surface and reaches `on_resize`, and screenshots
//! come out at each size. Needs a GPU adapter; without one each test says so
//! and passes.

#![cfg(all(
    feature = "script",
    feature = "desktop",
    not(any(target_os = "android", target_arch = "wasm32"))
))]

use std::sync::Mutex;

use libmorph::script::{OutDir, Report, Script, ScriptRun};
use libmorph::{
    DesktopWindow, Frame, GpuError, Launch, MorphApp, MorphContext, MorphError, RenderStatus,
    Resize, SafeArea, Window, WindowSize, wgpu,
};

/// What the app saw: its spec at `init`, then each resize.
static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Sizes;

impl MorphApp for Sizes {
    fn init(ctx: &mut MorphContext) -> Self {
        let spec = ctx.device_spec();
        SEEN.lock().unwrap().push(format!(
            "init {} {:?} safe area none {}",
            spec.id,
            ctx.surface_size(),
            ctx.safe_area() == SafeArea::NONE
        ));
        Self
    }

    fn render(&mut self, ctx: &mut MorphContext, frame: &Frame<'_>) -> RenderStatus {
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
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLUE),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        gpu.queue.submit([encoder.finish()]);
        RenderStatus::Drawn
    }

    fn on_resize(&mut self, ctx: &mut MorphContext, size: Resize) {
        SEEN.lock().unwrap().push(format!(
            "resize {}x{} at {} surface {:?}",
            size.width,
            size.height,
            size.scale_factor,
            ctx.surface_size()
        ));
    }
}

fn run(name: &str, script: &str, window: Window) -> Option<Report> {
    let dir = std::env::temp_dir().join(format!("libmorph-{name}-{}", std::process::id()));
    let run = ScriptRun {
        spec: libmorph::libdevice::GALAXY_S24,
        out: OutDir::Exact(dir),
        overlay: true,
        fallback_adapter: false,
        args: vec![name.into()],
    };
    let script = Script::parse(script).unwrap();
    match libmorph::script::run_with::<Sizes>(&script, run, Launch::new(window)) {
        Err(MorphError::Gpu(GpuError::Adapter(error))) => {
            eprintln!("skipped: no GPU adapter ({error})");
            None
        }
        result => Some(result.unwrap()),
    }
}

fn png_size(path: &std::path::Path) -> (u32, u32) {
    let bytes = std::fs::read(path).unwrap();
    let word = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
    (word(16), word(20))
}

#[test]
fn a_desktop_run_resizes_and_shows_each_size() {
    let window = Window::Desktop(DesktopWindow::new(WindowSize::Compact));
    let script = "frames 2\nscreenshot compact\nresize 800 600\nframes 2\nscreenshot small\nresize 1440 900\nframes 2\nscreenshot large\n";
    let Some(report) = run("desktop-script", script, window) else {
        return;
    };
    let sizes: Vec<_> = report
        .screenshots
        .iter()
        .map(|shot| png_size(&shot.path))
        .collect();
    assert_eq!(sizes, [(1024, 768), (800, 600), (1440, 900)]);
    assert_eq!(
        *SEEN.lock().unwrap(),
        [
            "init desktop (1024, 768) safe area none true",
            "resize 800x600 at 1 surface (800, 600)",
            "resize 1440x900 at 1 surface (1440, 900)",
        ]
    );
    let _ = std::fs::remove_dir_all(report.dir);
}
