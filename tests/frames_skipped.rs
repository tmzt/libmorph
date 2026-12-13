//! A due frame the app skips is logged, one line for several skips within
//! 5 s (plan 20261213_01, decision 6 and step 5). Its own test binary, so
//! the collecting logger it installs is the only one in the process. Needs
//! a GPU adapter; without one the test says so and passes.

#![cfg(all(
    feature = "script",
    not(any(target_os = "android", target_arch = "wasm32"))
))]

use std::sync::Mutex;

use libmorph::script::{OutDir, Script, ScriptRun};
use libmorph::{Frame, GpuError, MorphApp, MorphContext, MorphError, RenderStatus};

/// Skips every frame it is given.
struct Skipper;

impl MorphApp for Skipper {
    fn init(_ctx: &mut MorphContext) -> Self {
        Self
    }

    fn render(&mut self, _ctx: &mut MorphContext, _frame: &Frame<'_>) -> RenderStatus {
        RenderStatus::Skipped
    }
}

static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Collect;

impl log::Log for Collect {
    fn enabled(&self, _metadata: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        LINES.lock().unwrap().push(record.args().to_string());
    }

    fn flush(&self) {}
}

/// Twenty frames at the script's 60 fps: a third of a second.
const SCRIPT: &str = "frames 20\n";

#[test]
fn skipped_due_frames_are_one_line_within_five_seconds() {
    log::set_logger(&Collect).expect("the only logger in this binary");
    log::set_max_level(log::LevelFilter::Info);

    let dir = std::env::temp_dir().join(format!("libmorph-frames-skipped-{}", std::process::id()));
    let mut spec = libmorph::libdevice::GALAXY_S24;
    (spec.geometry.width, spec.geometry.height) = (16, 32);
    let run = ScriptRun {
        spec,
        out: OutDir::Exact(dir.clone()),
        overlay: false,
        fallback_adapter: false,
        args: vec!["skipper".into()],
    };
    match libmorph::script::run::<Skipper>(&Script::parse(SCRIPT).unwrap(), run) {
        Err(MorphError::Gpu(GpuError::Adapter(error))) => {
            eprintln!("skipped: no GPU adapter ({error})");
            return;
        }
        result => {
            result.unwrap();
        }
    }
    let _ = std::fs::remove_dir_all(&dir);

    let lines = LINES.lock().unwrap();
    let skipped: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("render skipped"))
        .collect();
    assert_eq!(
        skipped.len(),
        1,
        "twenty skips, one line; all lines were {lines:?}"
    );
    assert!(
        skipped[0].contains("skipped 20 due frames") && skipped[0].contains("surface"),
        "the count and the reasons: {}",
        skipped[0]
    );
}
