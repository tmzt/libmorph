//! Build-script helpers for libmorph apps.
//!
//! An Android app lists this as its only build-dependency and generates its
//! Gradle project from `build.rs`:
//!
//! ```no_run
//! libmorph_build::gradle_project("com.example.app")
//!     .label("Example")
//!     .generate()
//!     .expect("gradle project");
//! ```
//!
//! An icon is declared from one PNG, and the launcher, round, adaptive and
//! monochrome resources are generated from it:
//!
//! ```no_run
//! use libmorph_build::gradle::Icon;
//!
//! libmorph_build::gradle_project("com.example.app")
//!     .icon(Icon::png("icon/icon-1024.png").background_color([0x10, 0x14, 0x1c]))
//!     .generate()
//!     .expect("gradle project");
//! ```
//!
//! The manifest options are `gradle::Project`'s: among them
//! `permission`, `url_scheme`, `foreground_service`,
//! `request_ignore_battery_optimizations`, and `all_files_access`, which
//! declares `MANAGE_EXTERNAL_STORAGE` for libmorph's
//! `ctx.all_files_access()` (feature `mobile-all-files-access`):
//!
//! ```no_run
//! libmorph_build::gradle_project("com.example.files")
//!     .all_files_access()
//!     .generate()
//!     .expect("gradle project");
//! ```
//!
//! The app's own `MobileActivityPlugin` objects are registered with
//! `gradle::Project::plugin` (libmobile 0.5.5): Kotlin sources found from
//! the crate root, dispatched after libmobile's plugins, with their natives
//! in the app's cdylib:
//!
//! ```no_run
//! use libmorph_build::gradle::AppPlugin;
//!
//! libmorph_build::gradle_project("dev.tmzt.shottoss")
//!     .plugin(AppPlugin::new("dev.tmzt.shottoss.media.MediaStorePlugin").sources("android/java"))
//!     .generate()
//!     .expect("gradle project");
//! ```
//!
//! A plugin that ships in a crate of its own and describes itself in a
//! `libmobile-plugin.toml` (libmobile 0.5.12, its `plugin-files` feature,
//! which this crate turns on) is registered by where it is, with
//! `Project::plugin_root`; see `gradle::plugin_file`:
//!
//! ```ignore
//! libmorph_build::gradle_project("dev.tmzt.felt.poker")
//!     .plugin_root(adsim::build::root(), None)
//!     .generate()
//!     .expect("gradle project");
//! ```
//!
//! libmorph's own build script republishes libmobile's Gradle handoff under
//! libmorph's `links` key, which Cargo exposes to the app's build script
//! because the app depends on libmorph directly.
//!
//! On macOS the same build script describes an app bundle with
//! [`macos_app`], and the `libmorph-bundle` binary makes the `.app` once
//! cargo has built the executable (see [`macos`]):
//!
//! ```no_run
//! libmorph_build::macos_app("com.example.app")
//!     .name("Example")
//!     .generate()
//!     .expect("macOS bundle");
//! ```

pub use libmobile::gradle;

pub mod macos;

/// libmorph's `links` key.
pub const LINKS: &str = "libmorph";

/// A Gradle project that reads libmorph's forwarded metadata.
pub fn gradle_project(application_id: &str) -> gradle::Project {
    gradle::Project::new(application_id).env_prefix(LINKS)
}

/// A macOS app bundle with identifier `bundle_id`, the desktop counterpart
/// of [`gradle_project`]; see [`macos`].
pub fn macos_app(bundle_id: &str) -> macos::MacApp {
    macos::MacApp::new(bundle_id)
}

#[cfg(test)]
mod tests {
    use super::LINKS;

    #[test]
    fn links_matches_libmorph_manifest() {
        let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml");
        let text = std::fs::read_to_string(manifest).expect("libmorph's Cargo.toml");
        let links = text
            .lines()
            .find_map(|line| {
                let value = line
                    .trim()
                    .strip_prefix("links")?
                    .trim()
                    .strip_prefix('=')?;
                Some(value.trim().trim_matches('"').to_owned())
            })
            .expect("libmorph declares `links`");
        assert_eq!(links, LINKS);
    }
}
