//! An app's own script verbs, in a headless run. Needs a GPU adapter;
//! without one the tests say so and pass.

#![cfg(all(
    feature = "script",
    not(any(target_os = "android", target_arch = "wasm32"))
))]

use std::sync::Mutex;

use libmorph::script::{OutDir, Script, ScriptError, ScriptReply, ScriptRun};
use libmorph::{Frame, GpuError, MorphApp, MorphContext, MorphError, RenderStatus};

/// The verbs the app was handed, with the frame count when each arrived.
static SEEN: Mutex<Vec<(String, String, u64)>> = Mutex::new(Vec::new());
static FRAMES: Mutex<u64> = Mutex::new(0);

struct Verbs;

impl MorphApp for Verbs {
    fn init(_: &mut MorphContext) -> Self {
        Self
    }

    fn update(&mut self, _: &mut MorphContext, _: std::time::Duration) {
        *FRAMES.lock().unwrap() += 1;
    }

    fn render(&mut self, _: &mut MorphContext, _: &Frame<'_>) -> RenderStatus {
        RenderStatus::Drawn
    }

    fn on_script(&mut self, _: &mut MorphContext, verb: &str, rest: &str) -> ScriptReply {
        SEEN.lock()
            .unwrap()
            .push((verb.into(), rest.into(), *FRAMES.lock().unwrap()));
        match verb {
            "set" => ScriptReply::Ok,
            "echo" => ScriptReply::Text(rest.into()),
            "fail" => ScriptReply::Error(format!("failed: {rest}")),
            _ => ScriptReply::Unknown,
        }
    }
}

fn run(name: &str, source: &str) -> Option<Result<(), ScriptError>> {
    let dir = std::env::temp_dir().join(format!("libmorph-verbs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let script = Script::parse(source).unwrap();
    let mut spec = libmorph::libdevice::GALAXY_S24;
    (spec.geometry.width, spec.geometry.height) = (32, 32);
    let run = ScriptRun {
        spec,
        out: OutDir::Exact(dir.clone()),
        overlay: false,
        fallback_adapter: false,
        args: vec!["verbs".into()],
    };
    let result = match libmorph::script::run::<Verbs>(&script, run) {
        Err(MorphError::Gpu(GpuError::Adapter(error))) => {
            eprintln!("skipped: no GPU adapter ({error})");
            return None;
        }
        Err(MorphError::Script(error)) => Err(error),
        Err(other) => panic!("{other}"),
        Ok(_) => Ok(()),
    };
    let _ = std::fs::remove_dir_all(&dir);
    Some(result)
}

// One test, so the statics are not shared between runs.
#[test]
fn app_verbs_run_in_order_and_unknown_or_error_fail_the_run() {
    let json = r##"{"k": [1,  2], "t": "a # b"}"##;
    let source = format!("frames 2\nset  {json}  \nframes 1\necho hello # world\n");
    let Some(result) = run("ok", &source) else {
        return;
    };
    result.unwrap();
    assert_eq!(
        *SEEN.lock().unwrap(),
        [
            ("set".to_owned(), json.to_owned(), 2),
            ("echo".to_owned(), "hello # world".to_owned(), 3),
        ]
    );

    SEEN.lock().unwrap().clear();
    let error = run("unknown", "frames 1\nset a\nbogus 1 2\nset b\n")
        .unwrap()
        .unwrap_err();
    assert!(
        matches!(&error, ScriptError::App { line: 3, message } if message.contains("`bogus`")),
        "{error}"
    );
    assert_eq!(
        error.to_string(),
        "script line 3: unknown command `bogus` (the app does not handle it)"
    );
    let seen = SEEN.lock().unwrap();
    assert_eq!(
        seen.len(),
        2,
        "nothing runs after the failing line: {seen:?}"
    );
    drop(seen);

    let error = run("error", "frames 1\nfail the reason\n")
        .unwrap()
        .unwrap_err();
    assert_eq!(error.to_string(), "script line 2: failed: the reason");
}
