//! macOS app bundles: the desktop counterpart of [`gradle_project`]
//! (plan `20261205_02_DESKTOP_KEYCHAIN_PLAN.md`, decision 5).
//!
//! Two stages, because a build script runs before the binary is linked:
//!
//! 1. The app's build script describes the bundle with [`macos_app`] and
//!    [`MacApp::generate`], which writes everything but the executable to
//!    `target/<profile>/macos/<binary>/`: `Contents/Info.plist`, the icon
//!    as `Contents/Resources/<binary>.icns`, and the bundle's name. It does
//!    nothing when the target is not macOS.
//! 2. After `cargo build`, `libmorph-bundle <target dir> <binary>` (this
//!    crate's binary, or [`assemble`]) copies that and the executable into
//!    `target/<profile>/<Name>.app`.
//!
//! ```no_run
//! libmorph_build::macos_app("dev.example.app")
//!     .name("Example")
//!     .url_scheme("example")
//!     .icon_png("icon/icon-1024.png")
//!     .generate()
//!     .expect("macOS bundle");
//! ```
//!
//! [`gradle_project`]: crate::gradle_project
//! [`macos_app`]: crate::macos_app

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use image::imageops::{self, FilterType};
use image::{ExtendedColorType, ImageEncoder, RgbaImage};

/// The `LSMinimumSystemVersion` used when neither
/// [`MacApp::minimum_macos`] nor `MACOSX_DEPLOYMENT_TARGET` gives one: Rust's
/// own minimum for Apple silicon.
pub const DEFAULT_MINIMUM_MACOS: &str = "11.0";

/// The file in the staging directory that holds the bundle's name.
const NAME_FILE: &str = "name";

/// A macOS app bundle, described from the app's build script. Made by
/// [`macos_app`](crate::macos_app).
#[derive(Clone, Debug)]
pub struct MacApp {
    bundle_id: String,
    name: Option<String>,
    binary: Option<String>,
    minimum_macos: Option<String>,
    url_schemes: Vec<String>,
    icon: Option<PathBuf>,
}

impl MacApp {
    /// A bundle with identifier `bundle_id`, the same id as the Android
    /// application id. Apple allows letters, digits, `-` and `.`, so each
    /// `_` becomes `-`; panics on any other character, or an empty id.
    pub fn new(bundle_id: &str) -> Self {
        let bundle_id = bundle_id.replace('_', "-");
        assert!(
            !bundle_id.is_empty()
                && bundle_id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.')),
            "libmorph-build: invalid bundle id {bundle_id:?} (letters, digits, - and .)"
        );
        Self {
            bundle_id,
            name: None,
            binary: None,
            minimum_macos: None,
            url_schemes: Vec::new(),
            icon: None,
        }
    }

    /// The bundle's name: `<name>.app`, and the name Finder and the menu bar
    /// show. Defaults to the binary's name. Panics if it contains `/` or is
    /// empty.
    pub fn name(mut self, name: &str) -> Self {
        assert!(
            !name.is_empty() && !name.contains('/'),
            "libmorph-build: invalid bundle name {name:?}"
        );
        self.name = Some(name.to_owned());
        self
    }

    /// The executable the bundle runs, as cargo names it. Defaults to the
    /// package's name (`CARGO_PKG_NAME`), a package's default binary.
    pub fn binary(mut self, binary: &str) -> Self {
        assert!(
            !binary.is_empty() && !binary.contains('/'),
            "libmorph-build: invalid binary name {binary:?}"
        );
        self.binary = Some(binary.to_owned());
        self
    }

    /// The oldest macOS the app runs on (`LSMinimumSystemVersion`), such as
    /// `"12.0"`. Defaults to `MACOSX_DEPLOYMENT_TARGET` when set, else
    /// [`DEFAULT_MINIMUM_MACOS`].
    pub fn minimum_macos(mut self, version: &str) -> Self {
        self.minimum_macos = Some(version.to_owned());
        self
    }

    /// Register the app for links with this scheme (`example` for
    /// `example://…`), as libmobile's `Project::url_scheme` does on
    /// Android. Lowercase letters, digits, `+`, `-` and `.`, starting with a
    /// letter; panics otherwise. May be called more than once.
    pub fn url_scheme(mut self, scheme: &str) -> Self {
        assert!(
            valid_scheme(scheme),
            "libmorph-build: invalid URL scheme {scheme:?} (lowercase letters, digits, +, - and ., \
             starting with a letter)"
        );
        if !self.url_schemes.iter().any(|s| s == scheme) {
            self.url_schemes.push(scheme.to_owned());
        }
        self
    }

    /// The app's icon, from one square PNG (1024 px recommended): the same
    /// master an Android build gives `gradle::Icon::png`. A relative path
    /// is from the crate's root. Every size of the `.icns` is made from it.
    pub fn icon_png(mut self, path: impl AsRef<Path>) -> Self {
        let path = path.as_ref();
        self.icon = Some(match env::var_os("CARGO_MANIFEST_DIR") {
            Some(root) if path.is_relative() => PathBuf::from(root).join(path),
            _ => path.to_path_buf(),
        });
        self
    }

    /// Write the bundle's `Contents` (all but the executable) to
    /// `target/<profile>/macos/<binary>/`, and return that directory. Does
    /// nothing, and returns `None`, when the target is not macOS. Run from a
    /// build script: it reads `OUT_DIR`, `CARGO_CFG_TARGET_OS` and the
    /// package's name and version.
    pub fn generate(self) -> io::Result<Option<PathBuf>> {
        if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
            return Ok(None);
        }
        let out_dir = PathBuf::from(env_var("OUT_DIR")?);
        let profile = out_dir
            .ancestors()
            .nth(3)
            .ok_or_else(|| io::Error::other(format!("unexpected OUT_DIR {}", out_dir.display())))?;
        let binary = match self.binary.clone() {
            Some(binary) => binary,
            None => env_var("CARGO_PKG_NAME")?,
        };
        let version = env_var("CARGO_PKG_VERSION")?;
        let minimum = self
            .minimum_macos
            .clone()
            .or_else(|| env::var("MACOSX_DEPLOYMENT_TARGET").ok())
            .unwrap_or_else(|| DEFAULT_MINIMUM_MACOS.to_owned());
        self.write_staging(profile, &binary, &version, &minimum)
            .map(Some)
    }

    /// The staging directory for `binary` under `profile`, written.
    fn write_staging(
        &self,
        profile: &Path,
        binary: &str,
        version: &str,
        minimum: &str,
    ) -> io::Result<PathBuf> {
        let staging = staging_dir(profile, binary);
        if staging.exists() {
            fs::remove_dir_all(&staging)?;
        }
        let resources = staging.join("Contents/Resources");
        fs::create_dir_all(&resources)?;
        let name = self.name.clone().unwrap_or_else(|| binary.to_owned());
        let icon = match &self.icon {
            Some(path) => {
                let png = fs::read(path).map_err(|e| {
                    io::Error::new(e.kind(), format!("icon {}: {e}", path.display()))
                })?;
                fs::write(resources.join(format!("{binary}.icns")), icns(&png)?)?;
                Some(binary)
            }
            None => None,
        };
        let plist = info_plist(&Plist {
            bundle_id: &self.bundle_id,
            name: &name,
            executable: binary,
            version: &bundle_version(version),
            minimum,
            url_schemes: &self.url_schemes,
            icon,
        });
        fs::write(staging.join("Contents/Info.plist"), plist)?;
        fs::write(staging.join(NAME_FILE), &name)?;
        Ok(staging)
    }
}

/// Assemble `<target dir>/<Name>.app` from what [`MacApp::generate`] wrote
/// and the built executable, replacing any earlier bundle, and return its
/// path. `target_dir` is the profile's directory (`target/debug`,
/// `target/<triple>/release`). `binary` is the executable's name, looked
/// for in `target_dir` and then `target_dir/examples`, or a path to it.
/// This is what `libmorph-bundle <target dir> <binary>` runs.
pub fn assemble(target_dir: &Path, binary: &str) -> io::Result<PathBuf> {
    let (name, executable) = if binary.contains('/') {
        let path = PathBuf::from(binary);
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| io::Error::other(format!("no file name in {binary}")))?
            .to_owned();
        (name, path)
    } else {
        let found = [
            target_dir.join(binary),
            target_dir.join("examples").join(binary),
        ]
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!(
                    "no executable {binary} in {} or its examples/: build it first",
                    target_dir.display()
                ),
            )
        })?;
        (binary.to_owned(), found)
    };
    let staging = staging_dir(target_dir, &name);
    let bundle_name = fs::read_to_string(staging.join(NAME_FILE)).map_err(|e| {
        io::Error::new(
            e.kind(),
            format!(
                "no bundle description in {}: does the build script call \
                 libmorph_build::macos_app(..).generate() for {name}? ({e})",
                staging.display()
            ),
        )
    })?;
    let app = target_dir.join(format!("{bundle_name}.app"));
    if app.exists() {
        fs::remove_dir_all(&app)?;
    }
    copy_dir(&staging.join("Contents"), &app.join("Contents"))?;
    let macos = app.join("Contents/MacOS");
    fs::create_dir_all(&macos)?;
    fs::copy(&executable, macos.join(&name))?;
    Ok(app)
}

fn staging_dir(profile: &Path, binary: &str) -> PathBuf {
    profile.join("macos").join(binary)
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn env_var(name: &str) -> io::Result<String> {
    env::var(name).map_err(|_| io::Error::other(format!("{name} is not set: run from build.rs")))
}

fn valid_scheme(scheme: &str) -> bool {
    let mut bytes = scheme.bytes();
    matches!(bytes.next(), Some(b'a'..=b'z'))
        && bytes.all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'+' | b'-' | b'.'))
}

/// `CFBundleVersion` and `CFBundleShortVersionString` are digits and dots:
/// the crate's version without a pre-release or build suffix.
fn bundle_version(version: &str) -> String {
    version
        .split(['-', '+'])
        .next()
        .unwrap_or(version)
        .to_owned()
}

struct Plist<'a> {
    bundle_id: &'a str,
    name: &'a str,
    executable: &'a str,
    version: &'a str,
    minimum: &'a str,
    url_schemes: &'a [String],
    icon: Option<&'a str>,
}

fn info_plist(p: &Plist) -> String {
    fn entry(out: &mut String, key: &str, value: &str) {
        out.push_str(&format!(
            "\t<key>{key}</key>\n\t<string>{}</string>\n",
            escape(value)
        ));
    }
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <!-- GENERATED by libmorph_build::macos_app. Do not edit. -->\n\
         <plist version=\"1.0\">\n<dict>\n",
    );
    entry(&mut out, "CFBundleDevelopmentRegion", "en");
    entry(&mut out, "CFBundleDisplayName", p.name);
    entry(&mut out, "CFBundleExecutable", p.executable);
    if let Some(icon) = p.icon {
        entry(&mut out, "CFBundleIconFile", icon);
    }
    entry(&mut out, "CFBundleIdentifier", p.bundle_id);
    entry(&mut out, "CFBundleInfoDictionaryVersion", "6.0");
    entry(&mut out, "CFBundleName", p.name);
    entry(&mut out, "CFBundlePackageType", "APPL");
    entry(&mut out, "CFBundleShortVersionString", p.version);
    if !p.url_schemes.is_empty() {
        out.push_str("\t<key>CFBundleURLTypes</key>\n\t<array>\n\t\t<dict>\n");
        out.push_str(&format!(
            "\t\t\t<key>CFBundleURLName</key>\n\t\t\t<string>{}</string>\n",
            escape(p.bundle_id)
        ));
        out.push_str("\t\t\t<key>CFBundleURLSchemes</key>\n\t\t\t<array>\n");
        for scheme in p.url_schemes {
            out.push_str(&format!("\t\t\t\t<string>{}</string>\n", escape(scheme)));
        }
        out.push_str("\t\t\t</array>\n\t\t</dict>\n\t</array>\n");
    }
    entry(&mut out, "CFBundleVersion", p.version);
    entry(&mut out, "LSMinimumSystemVersion", p.minimum);
    out.push_str("\t<key>NSHighResolutionCapable</key>\n\t<true/>\n");
    entry(&mut out, "NSPrincipalClass", "NSApplication");
    out.push_str("</dict>\n</plist>\n");
    out
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The `.icns` entries, each a PNG of this many pixels: 16 to 512 points
/// at 1x and 2x.
const ICNS_ENTRIES: [(&[u8; 4], u32); 10] = [
    (b"icp4", 16),
    (b"ic11", 32),
    (b"icp5", 32),
    (b"ic12", 64),
    (b"ic07", 128),
    (b"ic13", 256),
    (b"ic08", 256),
    (b"ic14", 512),
    (b"ic09", 512),
    (b"ic10", 1024),
];

/// An `.icns` of PNG entries made from one square PNG.
fn icns(png: &[u8]) -> io::Result<Vec<u8>> {
    let master = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("icon: {e}")))?
        .to_rgba8();
    if master.width() != master.height() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("icon: not square ({}x{})", master.width(), master.height()),
        ));
    }
    let mut body = Vec::new();
    for (kind, size) in ICNS_ENTRIES {
        let image = if master.width() == size {
            master.clone()
        } else {
            imageops::resize(&master, size, size, FilterType::Lanczos3)
        };
        let data = encode_png(&image)?;
        body.extend_from_slice(kind);
        body.extend_from_slice(&(data.len() as u32 + 8).to_be_bytes());
        body.extend_from_slice(&data);
    }
    let mut out = Vec::with_capacity(body.len() + 8);
    out.extend_from_slice(b"icns");
    out.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

fn encode_png(image: &RgbaImage) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    image::codecs::png::PngEncoder::new(&mut data)
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(io::Error::other)?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("libmorph-build-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn square_png(size: u32) -> Vec<u8> {
        let image = RgbaImage::from_fn(size, size, |x, _| image::Rgba([x as u8, 0x80, 0x40, 0xff]));
        encode_png(&image).unwrap()
    }

    #[test]
    fn bundle_ids_and_schemes_are_checked() {
        assert_eq!(
            MacApp::new("dev.example.my_app").bundle_id,
            "dev.example.my-app"
        );
        assert!(std::panic::catch_unwind(|| MacApp::new("dev example")).is_err());
        assert!(std::panic::catch_unwind(|| MacApp::new("dev.x").url_scheme("Bad")).is_err());
        let app = MacApp::new("dev.x").url_scheme("ex").url_scheme("ex");
        assert_eq!(app.url_schemes, ["ex"]);
        assert_eq!(bundle_version("1.2.3-rc.1+abc"), "1.2.3");
    }

    #[test]
    fn info_plist_has_the_id_version_and_schemes() {
        let plist = info_plist(&Plist {
            bundle_id: "dev.example.app",
            name: "A & B",
            executable: "app",
            version: "0.3.1",
            minimum: "11.0",
            url_schemes: &["example".into()],
            icon: Some("app"),
        });
        for line in [
            "<key>CFBundleIdentifier</key>\n\t<string>dev.example.app</string>",
            "<key>CFBundleShortVersionString</key>\n\t<string>0.3.1</string>",
            "<key>CFBundleVersion</key>\n\t<string>0.3.1</string>",
            "<key>CFBundleExecutable</key>\n\t<string>app</string>",
            "<key>CFBundleIconFile</key>\n\t<string>app</string>",
            "<key>CFBundleName</key>\n\t<string>A &amp; B</string>",
            "<key>LSMinimumSystemVersion</key>\n\t<string>11.0</string>",
            "<string>example</string>",
        ] {
            assert!(plist.contains(line), "missing {line:?} in\n{plist}");
        }
        #[cfg(target_os = "macos")]
        {
            let dir = temp("plist");
            let path = dir.join("Info.plist");
            fs::write(&path, &plist).unwrap();
            let lint = std::process::Command::new("plutil")
                .arg("-lint")
                .arg(&path)
                .output()
                .unwrap();
            assert!(lint.status.success(), "{lint:?}");
            fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn icns_has_every_size_as_png() {
        let file = icns(&square_png(1024)).unwrap();
        assert_eq!(&file[..4], b"icns");
        assert_eq!(
            u32::from_be_bytes(file[4..8].try_into().unwrap()) as usize,
            file.len()
        );
        let mut at = 8;
        let mut seen = Vec::new();
        while at < file.len() {
            let kind: [u8; 4] = file[at..at + 4].try_into().unwrap();
            let len = u32::from_be_bytes(file[at + 4..at + 8].try_into().unwrap()) as usize;
            let png = &file[at + 8..at + len];
            let image = image::load_from_memory(png).unwrap();
            assert_eq!(image.width(), image.height());
            seen.push((kind, image.width()));
            at += len;
        }
        let expected: Vec<_> = ICNS_ENTRIES.iter().map(|(k, s)| (**k, *s)).collect();
        assert_eq!(seen, expected);
        assert!(icns(&encode_png(&RgbaImage::new(4, 2)).unwrap()).is_err());
    }

    #[test]
    fn staging_then_assemble_makes_the_app() {
        let profile = temp("assemble");
        let icon = profile.join("icon.png");
        fs::write(&icon, square_png(64)).unwrap();
        let app = MacApp::new("dev.example.app")
            .name("Example App")
            .url_scheme("example")
            .icon_png(&icon);
        app.write_staging(&profile, "example", "0.1.0", "11.0")
            .unwrap();

        // Not built yet.
        assert_eq!(
            assemble(&profile, "example").unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        fs::create_dir_all(profile.join("examples")).unwrap();
        fs::write(profile.join("examples/example"), b"#!/bin/sh\n").unwrap();

        let bundle = assemble(&profile, "example").unwrap();
        assert_eq!(bundle, profile.join("Example App.app"));
        let contents = bundle.join("Contents");
        assert_eq!(
            fs::read(contents.join("MacOS/example")).unwrap(),
            b"#!/bin/sh\n"
        );
        assert!(contents.join("Resources/example.icns").is_file());
        let plist = fs::read_to_string(contents.join("Info.plist")).unwrap();
        assert!(plist.contains("<string>dev.example.app</string>"));

        // Again: replaced, not merged.
        fs::write(contents.join("stale"), b"").unwrap();
        assemble(&profile, "example").unwrap();
        assert!(!contents.join("stale").exists());

        // A binary nobody described.
        fs::write(profile.join("other"), b"").unwrap();
        assert_eq!(
            assemble(&profile, "other").unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        fs::remove_dir_all(profile).unwrap();
    }
}
