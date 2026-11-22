//! `screenshot <name> compare <golden.png>` in a headless run: identical,
//! one changed pixel, a size mismatch and a missing golden, none of which
//! fails the run. Needs a GPU adapter; without one the test says so and
//! passes.

#![cfg(all(
    feature = "script",
    not(any(target_os = "android", target_arch = "wasm32"))
))]

use libmorph::script::{OutDir, Script, ScriptRun};
use libmorph::{Frame, GpuError, MorphApp, MorphContext, MorphError, RenderStatus, wgpu};

/// Clears to blue (0, 0, 255).
struct Blue;

impl MorphApp for Blue {
    fn init(_: &mut MorphContext) -> Self {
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
}

/// A 32-bit RGBA PNG of one colour, with the pixel at (0, 0) replaced.
fn golden(path: &std::path::Path, (w, h): (u32, u32), first: [u8; 4]) {
    let mut rgba: Vec<u8> = [0, 0, 255, 255].repeat((w * h) as usize);
    rgba[..4].copy_from_slice(&first);
    let mut encoder = png::Encoder::new(std::fs::File::create(path).unwrap(), w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&rgba)
        .unwrap();
}

#[test]
fn compare_reports_and_never_fails() {
    let dir = std::env::temp_dir().join(format!("libmorph-compare-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let blue = [0, 0, 255, 255];
    golden(&dir.join("same.png"), (32, 32), blue);
    // R, G and B of one pixel differ: 3 of 4096 bytes.
    golden(&dir.join("pixel.png"), (32, 32), [255, 255, 0, 255]);
    golden(&dir.join("small.png"), (16, 8), blue);
    let g = |name: &str| dir.join(name).display().to_string();
    let source = format!(
        "frames 1\nscreenshot same compare {}\nscreenshot pixel compare {}\n\
         screenshot small compare {}\nscreenshot missing compare {}\nscreenshot plain\n",
        g("same.png"),
        g("pixel.png"),
        g("small.png"),
        g("absent.png"),
    );
    let script = Script::parse(&source).unwrap();
    let mut spec = libmorph::libdevice::GALAXY_S24;
    (spec.geometry.width, spec.geometry.height) = (32, 32);
    let out = dir.join("run");
    let run = ScriptRun {
        spec,
        out: OutDir::Exact(out.clone()),
        overlay: false,
        fallback_adapter: false,
        args: vec!["compare".into()],
    };
    let report = match libmorph::script::run::<Blue>(&script, run) {
        Err(MorphError::Gpu(GpuError::Adapter(error))) => {
            eprintln!("skipped: no GPU adapter ({error})");
            return;
        }
        result => result.unwrap(),
    };
    assert_eq!(report.screenshots.len(), 5, "no comparison failed the run");
    let json = std::fs::read_to_string(out.join("run.json")).unwrap();
    let entries: Vec<&str> = json.lines().filter(|l| l.contains("\"file\"")).collect();
    let same = g("same.png");
    assert!(
        entries[0].contains(&format!(
            "\"compare\": {{ \"golden\": \"{same}\", \"match_percent\": 100.0000, \"matching_bytes\": 4096, \"total_bytes\": 4096 }}"
        )),
        "{json}"
    );
    assert!(
        entries[1].contains(
            "\"match_percent\": 99.9268, \"matching_bytes\": 4093, \"total_bytes\": 4096 }"
        ),
        "{json}"
    );
    assert!(
        entries[2]
            .contains("\"match_percent\": 0.0000, \"size\": [32, 32], \"golden_size\": [16, 8] }"),
        "{json}"
    );
    assert!(
        entries[3].contains("\"error\": ") && entries[3].contains("absent.png"),
        "{json}"
    );
    assert!(!entries[4].contains("compare"), "{json}");
    let _ = std::fs::remove_dir_all(&dir);
}
