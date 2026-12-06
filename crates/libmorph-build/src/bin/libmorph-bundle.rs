//! `libmorph-bundle <target dir> <binary>`: make `<target dir>/<Name>.app`
//! from the executable cargo built and what the app's build script wrote
//! with `libmorph_build::macos_app` (see `libmorph_build::macos`). Prints
//! the bundle's path.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [target_dir, binary] = args.as_slice() else {
        eprintln!(
            "usage: libmorph-bundle <target dir> <binary>\n\
             \n\
             <target dir> is the profile's directory (target/debug, target/<triple>/release);\n\
             <binary> the executable's name, found there or in its examples/, or a path to it."
        );
        return ExitCode::from(2);
    };
    match libmorph_build::macos::assemble(Path::new(target_dir), binary) {
        Ok(app) => {
            println!("{}", app.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("libmorph-bundle: {error}");
            ExitCode::FAILURE
        }
    }
}
