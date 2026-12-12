//! Scripted runs: a plain-text list of English commands that drives a
//! [`MorphApp`](crate::MorphApp) through frames, touches, keys and
//! screenshots with a fixed frame time.
//!
//! ```text
//! # Idle, drag across, release, back out.
//! frames 30
//! screenshot idle
//! drag 1 100 400 900 1800 20
//! screenshot dragged
//! key escape
//! frames 1
//! screenshot after
//! ```
//!
//! One command per line, operands separated by spaces or tabs, `#` to the end
//! of the line is a comment, except on an `open` line, where `#` belongs to
//! the URL's fragment. Coordinates are physical pixels of the surface.
//! The whole script is checked when it is parsed, before any GPU work.
//!
//! `screenshot <name> compare <golden.png>` also reports, in `run.json`, the
//! percentage of decoded RGBA bytes that match the golden image; it never
//! fails the run.
//!
//! A line whose first word is not a built-in command is the app's own verb:
//! [`Command::Custom`], delivered to
//! [`MorphApp::on_script`](crate::MorphApp::on_script) when the run reaches
//! it with the rest of the line verbatim (`#` included; there are no
//! comments on such a line). Whether the app has the verb is therefore known
//! only then: a misspelt built-in is an app verb that the app answers
//! [`ScriptReply::Unknown`] to, which fails the run naming the line.

use std::collections::HashSet;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::{Key, Touch, TouchPhase, TrimLevel};

pub use crate::out_dir::{DEFAULT_OUT_ROOT, OutDir};

/// How to run a script (`script` feature, desktop only).
#[cfg(script_runner)]
#[derive(Clone, Debug)]
pub struct ScriptRun {
    /// The emulated device: its geometry is the render size.
    pub spec: libdevice::DeviceSpec,
    pub out: OutDir,
    /// Mask the device's cutouts and corners, as in a window.
    pub overlay: bool,
    pub fallback_adapter: bool,
    /// What `ctx.args()` returns, program name first.
    pub args: Vec<String>,
}

/// What a finished run wrote.
#[cfg(script_runner)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub dir: PathBuf,
    pub screenshots: Vec<Screenshot>,
}

/// One screenshot file.
#[cfg(script_runner)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screenshot {
    pub path: PathBuf,
    /// Frames run before it, counted from 1.
    pub frame: u64,
    /// The script line of the `screenshot` command.
    pub line: u32,
    /// CRC-32 of the RGB rows, independent of PNG compression.
    pub pixels_crc32: u32,
}

/// Run `A` headless through `script`: no window or event loop, a fixed
/// frame time, silent audio. Writes the screenshots and `run.json` into
/// `run.out` and returns what it wrote. Callable from any thread, including
/// `cargo test`.
///
/// # Errors
///
/// No GPU adapter, or a failure creating the directory or writing a file.
#[cfg(script_runner)]
pub fn run<A: crate::MorphApp>(
    script: &Script,
    run: ScriptRun,
) -> Result<Report, crate::MorphError> {
    crate::runner::run_script::<A>(script, run, None)
}

/// As [`run`], in the window `launch` chooses (feature `desktop`): a
/// [`Window::Desktop`](crate::Window::Desktop) runs headless at its size in
/// points, at one pixel a point, with no emulated device, overlay or safe
/// area, as a desktop window has none. A
/// [`WindowSize::Fraction`](crate::WindowSize::Fraction) is of 1280 × 800.
///
/// # Errors
///
/// As [`run`].
#[cfg(all(script_runner, feature = "desktop"))]
pub fn run_with<A: crate::MorphApp>(
    script: &Script,
    run: ScriptRun,
    launch: crate::Launch,
) -> Result<Report, crate::MorphError> {
    crate::runner::run_script::<A>(script, run, desktop_size(launch.window))
}

/// A desktop window's size in points (and pixels) for a scripted run.
#[cfg(all(script_runner, feature = "desktop"))]
pub(crate) fn desktop_size(window: crate::Window) -> Option<(u32, u32)> {
    match window {
        crate::Window::Desktop(desktop) => {
            let (width, height) = desktop.size.logical(None);
            Some((
                width.round().max(1.0) as u32,
                height.round().max(1.0) as u32,
            ))
        }
        crate::Window::Emulated => None,
    }
}

/// An app's answer to a script line it was handed
/// ([`MorphApp::on_script`](crate::MorphApp::on_script)).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ScriptReply {
    /// Handled.
    Ok,
    /// Handled, with a line of text, which the run logs.
    Text(String),
    /// Not a verb this app has: a run error naming the line.
    Unknown,
    /// A verb of this app that failed: a run error with this text.
    Error(String),
}

/// The default frame rate.
pub const DEFAULT_FPS: u32 = 60;
const MAX_FPS: u32 = 1000;
const MAX_FRAMES: u32 = 1_000_000;
const MAX_NAME: usize = 64;

/// One script command.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Command {
    /// `fps <n>`: the fixed frame rate, before the first frame.
    Fps(u32),
    /// `frames <n>`: run `n` frames. While suspended no frame runs: the
    /// time of `n` frames at the script's `fps` passes, which is what a
    /// releasing app's
    /// [`GPU_IN_BACKGROUND`](crate::MorphApp::GPU_IN_BACKGROUND) `after`
    /// is counted in.
    Frames(u32),
    /// `touch <id> <start|move|end|cancel> <x> <y> [<pressure>]`.
    Touch(Touch),
    /// `tap <x> <y>`: touch id 0 down, one frame, up.
    Tap(f32, f32),
    /// `drag <id> <x0> <y0> <x1> <y1> <n>`: down at `from`, `n` moves along
    /// the line with a frame after each, up at `to`.
    Drag {
        id: u64,
        from: (f32, f32),
        to: (f32, f32),
        frames: u32,
    },
    /// `hover <x> <y>`.
    Hover(f32, f32),
    /// `key <escape|back|space|up|down|left|right|enter|tab|backspace|delete|character|U+XXXX>`.
    Key(Key),
    /// `screenshot [<name>]`: the last rendered frame to `<name>.png`.
    Screenshot(Option<String>),
    /// `screenshot <name> compare <golden.png>`: as `screenshot <name>`, and
    /// the capture is compared with the golden image: the percentage of
    /// decoded RGBA bytes that match (the capture has alpha 255), 0 with
    /// both sizes if the sizes differ, reported in `run.json` and never a
    /// failure. The path is relative to the script's file, without
    /// whitespace or `#`.
    ScreenshotCompare { name: String, golden: PathBuf },
    /// `geometry <width> <height>`: the window reports a new size, in
    /// physical pixels, as it does when the device turns.
    ///
    /// This is the input a device gives, not a model of it: Android hands
    /// libmorph a size (`MobileEvent::WindowResized`) and it assigns it,
    /// so a script states the size rather than asking for a rotation. A
    /// turned window is not the old one reversed - the navigation bar and
    /// a display cutout sit on different edges - and the insets arrive on
    /// their own event, so they are not this verb's business.
    ///
    /// Accepted while suspended, where it sets the size the next `resume`
    /// attaches at.
    Geometry { width: u32, height: u32 },
    /// `resize <width> <height>`: the window is resized to this many
    /// logical points, as a desktop window is by its user: the surface
    /// follows and [`MorphApp::on_resize`](crate::MorphApp::on_resize)
    /// hears the new size. Points are pixels at the run's pixel ratio (one
    /// in a desktop run, the device's otherwise). Accepted while suspended,
    /// where it sets the size the next `resume` attaches at.
    Resize { width: u32, height: u32 },
    /// `suspend`: the surface goes away.
    Suspend,
    /// `resume`: a new surface; the context's
    /// [`memory_pressure`](crate::MorphContext::memory_pressure) is
    /// cleared before `on_resume`.
    Resume,
    /// `exit`: end the run here.
    Exit,
    /// `low-memory`: the system is low on memory
    /// ([`MorphApp::on_low_memory`](crate::MorphApp::on_low_memory)), then
    /// [`on_memory_pressure`](crate::MorphApp::on_memory_pressure) with
    /// `Low`. Accepted while suspended.
    LowMemory,
    /// `trim-memory <level>`: Android asks the app to trim memory
    /// ([`MorphApp::on_trim_memory`](crate::MorphApp::on_trim_memory)), with
    /// the level as `running-moderate`, `running-low`, `running-critical`,
    /// `ui-hidden`, `background`, `moderate` or `complete`, then
    /// [`on_memory_pressure`](crate::MorphApp::on_memory_pressure) with its
    /// grade. Accepted while suspended.
    TrimMemory(TrimLevel),
    /// `gpu-report`: log the device's allocator report once, as libmorph
    /// does at each suspend (what it has allocated and reserved, or that
    /// the backend keeps none). Accepted while suspended.
    GpuReport,
    /// `memory-sample <why>`: take one memory sample and log it, as
    /// [`MorphContext::memory_sample`](crate::MorphContext::memory_sample)
    /// does. Accepted while suspended.
    MemorySample(String),
    /// `open <url>`: the app is opened with a link
    /// ([`MorphApp::on_open_url`](crate::MorphApp::on_open_url)). The URL has
    /// no whitespace, and the line has no comment. Delivered at once, also
    /// while suspended.
    Open(String),
    /// `intent <key>=<value> [<key>=<value> ...]`: an intent reaches the app
    /// ([`MorphApp::on_intent`](crate::MorphApp::on_intent)) carrying these
    /// extras, with no action and no data - the `am start --es <key>
    /// <value>` case, which is what extras are for. `is_new` is `true`: a
    /// script's intent arrives at an app that is already running. A link's
    /// own leg is `open <url>`. Delivered at once, also while suspended.
    Intent(Vec<(String, String)>),
    /// `camera-qr <text>`: the running QR scan
    /// ([`start_qr`](crate::camera::Camera::start_qr)) reads a code whose
    /// payload is the rest of the line (spaces and `#` included; no
    /// comment), version 1, in the centred square; a `Once` scan then
    /// closes. Logged by length only.
    CameraQr(String),
    /// `camera-frame <png>`: the waiting
    /// [`capture_frame`](crate::camera::Camera::capture_frame), or the next
    /// one, answers with this PNG as `Rgba8` (its luma as `Gray8`; `Jpeg`
    /// answers `Unsupported`). The path is relative to the script's file
    /// (to the working directory for a script that is not from a file).
    CameraFrame(PathBuf),
    /// `camera-deny` (`settings_only: false`) and `camera-deny-forever`
    /// (`true`): the next camera call answers
    /// [`CameraError::PermissionDenied`](crate::camera::CameraError::PermissionDenied).
    CameraDeny { settings_only: bool },
    /// `media <path> [<path> ...]` (`camera: false`) and `media-camera
    /// <path>` (`true`): the waiting
    /// [`media_request`](crate::MorphContext::media_request), or the next
    /// one, answers with these files: MIME type from the extension (`png`,
    /// `jpg`/`jpeg`, `mp4`, else none), `source` `Picked` or `Camera`, the
    /// request's `max_items` and `max_bytes` applied; `Delivery::File` gets
    /// copies in the run's cache directory. Paths are relative to the
    /// script's file and have no whitespace. Logged by count and size only.
    Media { paths: Vec<PathBuf>, camera: bool },
    /// `media-cancel`: the waiting (or next) media request answers
    /// [`MediaError::Cancelled`](crate::media::MediaError::Cancelled).
    MediaCancel,
    /// `media-deny` (`settings_only: false`) and `media-deny-forever`
    /// (`true`): the waiting (or next) media request answers
    /// [`MediaError::PermissionDenied`](crate::media::MediaError::PermissionDenied).
    MediaDeny { settings_only: bool },
    /// `all-files-access granted|missing|not-required`: what
    /// [`all_files_access`](crate::MorphContext::all_files_access) answers
    /// from now on (`not-required` before any such command). Accepted
    /// while suspended, so a script can grant it while the settings page
    /// would be showing and see it in `on_resume`.
    AllFilesAccess(crate::shared_storage::AllFilesAccess),
    /// `disk-space <free> <total>` (each a whole number with the unit `B`,
    /// `KiB`, `MiB` or `GiB`, e.g. `disk-space 900MiB 64GiB`): the scripted
    /// volume's numbers, which
    /// [`disk_space`](crate::MorphContext::disk_space) answers for any
    /// path. Graded against
    /// [`DISK_WATCH`](crate::MorphApp::DISK_WATCH)'s thresholds, and
    /// [`on_disk_pressure`](crate::MorphApp::on_disk_pressure) called if
    /// the grade changed. 64 GiB free of 128 GiB before any such command.
    /// Accepted while suspended.
    DiskSpace { free: u64, total: u64 },
    /// `disk-space unreadable`: from now on the scripted volume cannot be
    /// read ([`disk_space`](crate::MorphContext::disk_space) and
    /// [`check_disk_now`](crate::MorphContext::check_disk_now) fail), and
    /// the watched grade becomes `Unknown`. A later `disk-space <free>
    /// <total>` reads again. Accepted while suspended.
    DiskUnreadable,
    /// `<verb> <rest>`: any line whose verb is not built in, for
    /// [`MorphApp::on_script`](crate::MorphApp::on_script). The verb matches
    /// `[A-Za-z0-9][A-Za-z0-9_.:-]*`; `rest` is the text after it, trimmed
    /// and otherwise verbatim (`#`, quotes and JSON included, no comment).
    Custom { verb: String, rest: String },
}

/// Why a script could not be loaded, checked or run.
#[derive(Debug)]
#[non_exhaustive]
pub enum ScriptError {
    /// A malformed or inconsistent command. Lines count from 1.
    Parse {
        line: u32,
        message: String,
    },
    /// The app answered a script line with
    /// [`ScriptReply::Unknown`] or [`ScriptReply::Error`].
    App {
        line: u32,
        message: String,
    },
    Io(std::io::Error),
    /// Writing a PNG failed.
    Encode(Box<dyn std::error::Error + Send + Sync>),
    /// `--morph-script` in a build without the `script` feature.
    Disabled,
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse { line, message } => write!(f, "script line {line}: {message}"),
            Self::App { line, message } => write!(f, "script line {line}: {message}"),
            Self::Io(error) => write!(f, "script: {error}"),
            Self::Encode(error) => write!(f, "screenshot: {error}"),
            Self::Disabled => f.write_str("libmorph was built without the `script` feature"),
        }
    }
}

impl std::error::Error for ScriptError {}

impl From<std::io::Error> for ScriptError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

/// A parsed, checked script.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    /// Each command with its line number.
    steps: Vec<(u32, Command)>,
    /// The file it was loaded from, for the manifest.
    path: Option<PathBuf>,
}

impl Script {
    /// Parse and check a script.
    pub fn parse(source: &str) -> Result<Self, ScriptError> {
        let mut steps = Vec::new();
        for (index, text) in source.lines().enumerate() {
            let line = u32::try_from(index + 1).unwrap_or(u32::MAX);
            // On an `open` line, `#` starts the URL's fragment.
            let first = text.split_whitespace().next();
            // A `camera-qr` payload is the rest of the line, as it is.
            if first == Some("camera-qr") {
                let payload = text.trim_start()["camera-qr".len()..].trim();
                if payload.is_empty() {
                    return Err(ScriptError::Parse {
                        line,
                        message: "usage: camera-qr <text>".into(),
                    });
                }
                steps.push((line, Command::CameraQr(payload.to_owned())));
                continue;
            }
            // A verb that is not built in is the app's, and its rest is
            // verbatim. A line that starts with `#` is a comment.
            if let Some(verb) = first
                && !BUILTIN_VERBS.contains(&verb)
                && !text.trim_start().starts_with('#')
                && valid_verb(verb)
            {
                let rest = text.trim_start()[verb.len()..].trim();
                steps.push((
                    line,
                    Command::Custom {
                        verb: verb.to_owned(),
                        rest: rest.to_owned(),
                    },
                ));
                continue;
            }
            let text = if first == Some("open") {
                text
            } else {
                text.split_once('#').map_or(text, |(code, _)| code)
            };
            let words: Vec<&str> = text.split_whitespace().collect();
            if words.is_empty() {
                continue;
            }
            let command =
                parse_command(&words).map_err(|message| ScriptError::Parse { line, message })?;
            steps.push((line, command));
        }
        Self::checked(steps)
    }

    /// Read and parse a script file.
    pub fn load(path: &Path) -> Result<Self, ScriptError> {
        let mut script = Self::parse(&std::fs::read_to_string(path)?)?;
        script.path = Some(path.to_owned());
        Ok(script)
    }

    /// The same checks as [`parse`](Self::parse); lines are numbered from 1
    /// in order.
    pub fn from_commands(commands: Vec<Command>) -> Result<Self, ScriptError> {
        let steps = (1..).zip(commands).collect();
        Self::checked(steps)
    }

    fn checked(steps: Vec<(u32, Command)>) -> Result<Self, ScriptError> {
        let script = Self { steps, path: None };
        script.plan()?;
        Ok(script)
    }

    /// The file the script was loaded from, if any.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// The line of the last command; `None` for an empty script.
    #[cfg_attr(not(script_runner), allow(dead_code))]
    pub(crate) fn last_line(&self) -> Option<u32> {
        self.steps.last().map(|(line, _)| *line)
    }

    /// The fixed frame rate: the script's `fps`, else [`DEFAULT_FPS`].
    #[must_use]
    pub fn fps(&self) -> u32 {
        self.steps
            .iter()
            .find_map(|(_, command)| match command {
                Command::Fps(fps) => Some(*fps),
                _ => None,
            })
            .unwrap_or(DEFAULT_FPS)
    }

    /// The commands expanded into what the runner does, in order, each with
    /// its line. Already checked, so this cannot fail.
    #[cfg_attr(not(script_runner), allow(dead_code))]
    pub(crate) fn actions(&self) -> Vec<(u32, Action)> {
        self.plan().expect("checked when the script was built")
    }

    /// Check the commands in order and expand them.
    fn plan(&self) -> Result<Vec<(u32, Action)>, ScriptError> {
        let mut planner = Planner::default();
        for (line, command) in &self.steps {
            planner
                .step(*line, command)
                .map_err(|message| ScriptError::Parse {
                    line: *line,
                    message,
                })?;
        }
        Ok(planner.actions)
    }
}

/// What a runner does for one expanded command.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Action {
    /// Run this many frames.
    Frames(u32),
    Touch(Touch),
    Hover(f32, f32),
    Key(Key),
    /// Write the last rendered frame as `<name>.png`. `frame` counts the
    /// frames run so far, from 1.
    Screenshot {
        name: String,
        frame: u64,
        /// The golden image to compare with, as written in the script.
        compare: Option<PathBuf>,
    },
    Geometry {
        width: u32,
        height: u32,
    },
    /// In logical points.
    Resize {
        width: u32,
        height: u32,
    },
    Suspend,
    Resume,
    Exit,
    Open(String),
    Intent(Vec<(String, String)>),
    LowMemory,
    TrimMemory(TrimLevel),
    GpuReport,
    MemorySample(String),
    CameraQr(String),
    CameraFrame(PathBuf),
    CameraDeny {
        settings_only: bool,
    },
    /// An app verb, for `MorphApp::on_script`.
    App {
        verb: String,
        rest: String,
    },
    Media {
        paths: Vec<PathBuf>,
        camera: bool,
    },
    MediaCancel,
    MediaDeny {
        settings_only: bool,
    },
    AllFilesAccess(crate::shared_storage::AllFilesAccess),
    /// The scripted numbers, `None` for `disk-space unreadable`.
    DiskSpace(Option<(u64, u64)>),
}

/// The static checks of the plan, section 3, with the expansion.
#[derive(Default)]
struct Planner {
    actions: Vec<(u32, Action)>,
    frames: u64,
    down: HashSet<u64>,
    names: HashSet<String>,
    suspended: bool,
}

impl Planner {
    fn step(&mut self, line: u32, command: &Command) -> Result<(), String> {
        let running = |what: &str, suspended: bool| {
            if suspended {
                Err(format!("`{what}` while suspended"))
            } else {
                Ok(())
            }
        };
        match command {
            Command::Fps(fps) => {
                range("fps", *fps, 1, MAX_FPS)?;
                if self.frames > 0 {
                    return Err("`fps` after the first frame".into());
                }
            }
            Command::Frames(n) => {
                range("frames", *n, 1, MAX_FRAMES)?;
                if self.suspended {
                    // Time passes; no frame is run or counted.
                    self.wait(line, *n);
                } else {
                    self.frames(line, *n);
                }
            }
            Command::Touch(touch) => {
                running("touch", self.suspended)?;
                finite(&[touch.x, touch.y])?;
                if let Some(pressure) = touch.pressure
                    && !(0.0..=1.0).contains(&pressure)
                {
                    return Err(format!("pressure {pressure} is outside 0.0–1.0"));
                }
                match touch.phase {
                    TouchPhase::Started => self.press(touch.id)?,
                    TouchPhase::Moved => self.held(touch.id)?,
                    TouchPhase::Ended | TouchPhase::Cancelled => self.release(touch.id)?,
                }
                self.push(line, Action::Touch(*touch));
            }
            Command::Tap(x, y) => {
                running("tap", self.suspended)?;
                finite(&[*x, *y])?;
                self.press(0)?;
                self.down.remove(&0);
                self.push(line, Action::Touch(touch(0, TouchPhase::Started, *x, *y)));
                self.frames(line, 1);
                self.push(line, Action::Touch(touch(0, TouchPhase::Ended, *x, *y)));
            }
            &Command::Drag {
                id,
                from,
                to,
                frames,
            } => {
                running("drag", self.suspended)?;
                finite(&[from.0, from.1, to.0, to.1])?;
                range("drag frames", frames, 1, MAX_FRAMES)?;
                self.press(id)?;
                self.down.remove(&id);
                self.push(
                    line,
                    Action::Touch(touch(id, TouchPhase::Started, from.0, from.1)),
                );
                for i in 1..=frames {
                    // In f64, so the f32 points land on round values where
                    // the operands are round; the last one is `to` itself.
                    let t = f64::from(i) / f64::from(frames);
                    let lerp =
                        |a: f32, b: f32| (f64::from(a) * (1.0 - t) + f64::from(b) * t) as f32;
                    let (x, y) = if i == frames {
                        to
                    } else {
                        (lerp(from.0, to.0), lerp(from.1, to.1))
                    };
                    self.push(line, Action::Touch(touch(id, TouchPhase::Moved, x, y)));
                    self.frames(line, 1);
                }
                self.push(
                    line,
                    Action::Touch(touch(id, TouchPhase::Ended, to.0, to.1)),
                );
            }
            Command::Hover(x, y) => {
                running("hover", self.suspended)?;
                finite(&[*x, *y])?;
                self.push(line, Action::Hover(*x, *y));
            }
            Command::Key(key) => {
                running("key", self.suspended)?;
                self.push(line, Action::Key(*key));
            }
            Command::Screenshot(name) => self.screenshot(line, name.as_ref(), None)?,
            Command::ScreenshotCompare { name, golden } => {
                if golden.as_os_str().is_empty() {
                    return Err("`screenshot ... compare` takes a PNG path".into());
                }
                self.screenshot(line, Some(name), Some(golden))?;
            }
            Command::Geometry { width, height } => {
                if *width == 0 || *height == 0 {
                    return Err("`geometry` takes a width and height above zero".into());
                }
                self.push(
                    line,
                    Action::Geometry {
                        width: *width,
                        height: *height,
                    },
                );
            }
            Command::Suspend => {
                if self.suspended {
                    return Err("`suspend` while already suspended".into());
                }
                self.suspended = true;
                self.push(line, Action::Suspend);
            }
            Command::Resume => {
                if !self.suspended {
                    return Err("`resume` while running".into());
                }
                self.suspended = false;
                self.push(line, Action::Resume);
            }
            Command::Resize { width, height } => {
                if *width == 0 || *height == 0 {
                    return Err("`resize` takes a width and height above zero".into());
                }
                self.push(
                    line,
                    Action::Resize {
                        width: *width,
                        height: *height,
                    },
                );
            }
            Command::Exit => self.push(line, Action::Exit),
            Command::LowMemory => self.push(line, Action::LowMemory),
            Command::TrimMemory(level) => self.push(line, Action::TrimMemory(*level)),
            Command::GpuReport => self.push(line, Action::GpuReport),
            Command::MemorySample(why) => self.push(line, Action::MemorySample(why.clone())),
            Command::Open(url) => {
                if url.is_empty() || url.contains(char::is_whitespace) {
                    return Err("`open` takes one URL, without whitespace".into());
                }
                self.push(line, Action::Open(url.clone()));
            }
            Command::Intent(extras) => {
                if extras.is_empty() {
                    return Err("`intent` takes at least one <key>=<value>".into());
                }
                self.push(line, Action::Intent(extras.clone()));
            }
            Command::CameraQr(text) => {
                running("camera-qr", self.suspended)?;
                if text.is_empty() {
                    return Err("`camera-qr` takes the code's text".into());
                }
                self.push(line, Action::CameraQr(text.clone()));
            }
            Command::CameraFrame(path) => {
                if path.as_os_str().is_empty() {
                    return Err("`camera-frame` takes a PNG path".into());
                }
                self.push(line, Action::CameraFrame(path.clone()));
            }
            &Command::CameraDeny { settings_only } => {
                self.push(line, Action::CameraDeny { settings_only });
            }
            Command::Media { paths, camera } => {
                if paths.is_empty() || paths.iter().any(|p| p.as_os_str().is_empty()) {
                    return Err("`media` takes one or more file paths".into());
                }
                self.push(
                    line,
                    Action::Media {
                        paths: paths.clone(),
                        camera: *camera,
                    },
                );
            }
            Command::MediaCancel => self.push(line, Action::MediaCancel),
            &Command::MediaDeny { settings_only } => {
                self.push(line, Action::MediaDeny { settings_only });
            }
            &Command::AllFilesAccess(state) => self.push(line, Action::AllFilesAccess(state)),
            &Command::DiskSpace { free, total } => {
                if free > total {
                    return Err(format!(
                        "`disk-space`: {free} bytes free of {total} is more than the volume"
                    ));
                }
                self.push(line, Action::DiskSpace(Some((free, total))));
            }
            Command::DiskUnreadable => self.push(line, Action::DiskSpace(None)),
            Command::Custom { verb, rest } => {
                if BUILTIN_VERBS.contains(&verb.as_str()) {
                    return Err(format!("`{verb}` is a built-in command, not an app verb"));
                }
                if !valid_verb(verb) {
                    return Err(format!(
                        "`{verb}` is not a verb: A-Z, a-z, 0-9, `_`, `.`, `:`, `-`, starting with a letter or digit"
                    ));
                }
                self.push(
                    line,
                    Action::App {
                        verb: verb.clone(),
                        rest: rest.clone(),
                    },
                );
            }
        }
        Ok(())
    }

    fn screenshot(
        &mut self,
        line: u32,
        name: Option<&String>,
        compare: Option<&PathBuf>,
    ) -> Result<(), String> {
        if self.suspended {
            return Err("`screenshot` while suspended".into());
        }
        if self.frames == 0 {
            return Err("`screenshot` before any frame has run".into());
        }
        let name = match name {
            Some(name) => {
                check_name(name)?;
                name.clone()
            }
            None => format!("screenshot-{:06}", self.frames),
        };
        if !self.names.insert(name.clone()) {
            return Err(format!("screenshot `{name}` is already taken"));
        }
        let frame = self.frames;
        self.push(
            line,
            Action::Screenshot {
                name,
                frame,
                compare: compare.cloned(),
            },
        );
        Ok(())
    }

    fn push(&mut self, line: u32, action: Action) {
        self.actions.push((line, action));
    }

    fn frames(&mut self, line: u32, n: u32) {
        self.frames += u64::from(n);
        // Consecutive frames from one command merge into one action.
        if let Some((last, Action::Frames(count))) = self.actions.last_mut()
            && *last == line
        {
            *count += n;
            return;
        }
        self.push(line, Action::Frames(n));
    }

    /// `frames <n>` while suspended: `n` frames' time, no frames.
    fn wait(&mut self, line: u32, n: u32) {
        self.push(line, Action::Frames(n));
    }

    fn press(&mut self, id: u64) -> Result<(), String> {
        if self.down.insert(id) {
            Ok(())
        } else {
            Err(format!("touch {id} is already down"))
        }
    }

    fn held(&self, id: u64) -> Result<(), String> {
        if self.down.contains(&id) {
            Ok(())
        } else {
            Err(format!("touch {id} is not down"))
        }
    }

    fn release(&mut self, id: u64) -> Result<(), String> {
        if self.down.remove(&id) {
            Ok(())
        } else {
            Err(format!("touch {id} is not down"))
        }
    }
}

/// Every verb `parse_command` accepts; any other first word is an app verb.
const BUILTIN_VERBS: &[&str] = &[
    "fps",
    "frames",
    "touch",
    "tap",
    "drag",
    "hover",
    "key",
    "screenshot",
    "geometry",
    "resize",
    "suspend",
    "resume",
    "exit",
    "low-memory",
    "trim-memory",
    "gpu-report",
    "memory-sample",
    "open",
    "intent",
    "camera-qr",
    "camera-frame",
    "camera-deny",
    "camera-deny-forever",
    "media",
    "media-camera",
    "media-cancel",
    "media-deny",
    "media-deny-forever",
    "disk-space",
    "all-files-access",
];

fn valid_verb(verb: &str) -> bool {
    let mut bytes = verb.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_alphanumeric())
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-'))
}

fn touch(id: u64, phase: TouchPhase, x: f32, y: f32) -> Touch {
    Touch {
        id,
        phase,
        x,
        y,
        pressure: None,
    }
}

fn range(what: &str, value: u32, min: u32, max: u32) -> Result<(), String> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(format!("{what} {value} is outside {min}–{max}"))
    }
}

fn finite(values: &[f32]) -> Result<(), String> {
    match values.iter().find(|value| !value.is_finite()) {
        Some(value) => Err(format!("{value} is not a finite number")),
        None => Ok(()),
    }
}

fn check_name(name: &str) -> Result<(), String> {
    let valid = (1..=MAX_NAME).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if valid {
        Ok(())
    } else {
        Err(format!(
            "screenshot name `{name}` must be 1–{MAX_NAME} of A–Z, a–z, 0–9, `_`, `-`"
        ))
    }
}

/// One line's words into a command, without the cross-line checks.
fn parse_command(words: &[&str]) -> Result<Command, String> {
    let (&name, args) = words.split_first().expect("a non-empty line");
    let arity = |counts: &[usize], usage: &str| {
        if counts.contains(&args.len()) {
            Ok(())
        } else {
            Err(format!("usage: {usage}"))
        }
    };
    let command = match name {
        "fps" => {
            arity(&[1], "fps <n>")?;
            Command::Fps(number(args[0])?)
        }
        "frames" => {
            arity(&[1], "frames <n>")?;
            Command::Frames(number(args[0])?)
        }
        "touch" => {
            arity(
                &[4, 5],
                "touch <id> <start|move|end|cancel> <x> <y> [<pressure>]",
            )?;
            let phase = match args[1] {
                "start" => TouchPhase::Started,
                "move" => TouchPhase::Moved,
                "end" => TouchPhase::Ended,
                "cancel" => TouchPhase::Cancelled,
                other => return Err(format!("unknown touch phase `{other}`")),
            };
            Command::Touch(Touch {
                id: number(args[0])?,
                phase,
                x: coordinate(args[2])?,
                y: coordinate(args[3])?,
                pressure: args.get(4).map(|p| coordinate(p)).transpose()?,
            })
        }
        "tap" => {
            arity(&[2], "tap <x> <y>")?;
            Command::Tap(coordinate(args[0])?, coordinate(args[1])?)
        }
        "drag" => {
            arity(&[6], "drag <id> <x0> <y0> <x1> <y1> <frames>")?;
            Command::Drag {
                id: number(args[0])?,
                from: (coordinate(args[1])?, coordinate(args[2])?),
                to: (coordinate(args[3])?, coordinate(args[4])?),
                frames: number(args[5])?,
            }
        }
        "hover" => {
            arity(&[2], "hover <x> <y>")?;
            Command::Hover(coordinate(args[0])?, coordinate(args[1])?)
        }
        "key" => {
            arity(&[1], "key <escape|back|space|character|U+XXXX>")?;
            Command::Key(key(args[0])?)
        }
        "screenshot" => {
            const USAGE: &str = "screenshot [<name> [compare <golden.png>]]";
            arity(&[0, 1, 3], USAGE)?;
            if args.len() == 3 {
                if args[1] != "compare" {
                    return Err(format!("usage: {USAGE}"));
                }
                Command::ScreenshotCompare {
                    name: args[0].to_owned(),
                    golden: PathBuf::from(args[2]),
                }
            } else {
                Command::Screenshot(args.first().map(|name| (*name).to_owned()))
            }
        }
        "geometry" => {
            arity(&[2], "geometry <width> <height>")?;
            Command::Geometry {
                width: number(args[0])?,
                height: number(args[1])?,
            }
        }
        "resize" => {
            arity(&[2], "resize <width> <height>")?;
            Command::Resize {
                width: number(args[0])?,
                height: number(args[1])?,
            }
        }
        "suspend" => {
            arity(&[0], "suspend")?;
            Command::Suspend
        }
        "resume" => {
            arity(&[0], "resume")?;
            Command::Resume
        }
        "exit" => {
            arity(&[0], "exit")?;
            Command::Exit
        }
        "low-memory" => {
            arity(&[0], "low-memory")?;
            Command::LowMemory
        }
        "trim-memory" => {
            const USAGE: &str = "trim-memory <running-moderate|running-low|running-critical|ui-hidden|background|moderate|complete>";
            arity(&[1], USAGE)?;
            Command::TrimMemory(
                TrimLevel::from_script(args[0])
                    .ok_or_else(|| format!("unknown trim level `{}`; usage: {USAGE}", args[0]))?,
            )
        }
        "gpu-report" => {
            arity(&[0], "gpu-report")?;
            Command::GpuReport
        }
        "memory-sample" => {
            arity(&[1], "memory-sample <why>")?;
            Command::MemorySample(args[0].to_owned())
        }
        "open" => {
            arity(&[1], "open <url>")?;
            Command::Open(args[0].to_owned())
        }
        "intent" => {
            const USAGE: &str = "intent <key>=<value> [<key>=<value> ...]";
            if args.is_empty() {
                return Err(format!("usage: {USAGE}"));
            }
            let mut extras = Vec::with_capacity(args.len());
            for arg in args {
                let (key, value) = arg
                    .split_once('=')
                    .ok_or_else(|| format!("`{arg}` is not <key>=<value>; usage: {USAGE}"))?;
                if key.is_empty() {
                    return Err(format!("an extra with no key; usage: {USAGE}"));
                }
                extras.push((key.to_owned(), value.to_owned()));
            }
            Command::Intent(extras)
        }
        "camera-frame" => {
            arity(&[1], "camera-frame <png path>")?;
            Command::CameraFrame(PathBuf::from(args[0]))
        }
        "camera-deny" => {
            arity(&[0], "camera-deny")?;
            Command::CameraDeny {
                settings_only: false,
            }
        }
        "camera-deny-forever" => {
            arity(&[0], "camera-deny-forever")?;
            Command::CameraDeny {
                settings_only: true,
            }
        }
        "media" => {
            if args.is_empty() {
                return Err("usage: media <path> [<path> ...]".into());
            }
            Command::Media {
                paths: args.iter().map(PathBuf::from).collect(),
                camera: false,
            }
        }
        "media-camera" => {
            arity(&[1], "media-camera <path>")?;
            Command::Media {
                paths: vec![PathBuf::from(args[0])],
                camera: true,
            }
        }
        "media-cancel" => {
            arity(&[0], "media-cancel")?;
            Command::MediaCancel
        }
        "media-deny" => {
            arity(&[0], "media-deny")?;
            Command::MediaDeny {
                settings_only: false,
            }
        }
        "media-deny-forever" => {
            arity(&[0], "media-deny-forever")?;
            Command::MediaDeny {
                settings_only: true,
            }
        }
        "disk-space" => {
            const USAGE: &str =
                "disk-space <free> <total> (units B, KiB, MiB, GiB), or disk-space unreadable";
            if args == ["unreadable"] {
                return Ok(Command::DiskUnreadable);
            }
            arity(&[2], USAGE)?;
            let size = |word: &str| {
                crate::disk::parse_size(word)
                    .ok_or_else(|| format!("`{word}` is not a size; usage: {USAGE}"))
            };
            Command::DiskSpace {
                free: size(args[0])?,
                total: size(args[1])?,
            }
        }
        "all-files-access" => {
            const USAGE: &str = "all-files-access granted|missing|not-required";
            arity(&[1], USAGE)?;
            Command::AllFilesAccess(
                crate::shared_storage::AllFilesAccess::from_script(args[0]).ok_or_else(|| {
                    format!(
                        "unknown all files access state `{}`; usage: {USAGE}",
                        args[0]
                    )
                })?,
            )
        }
        other => return Err(format!("unknown command `{other}`")),
    };
    Ok(command)
}

fn number<T: std::str::FromStr>(word: &str) -> Result<T, String> {
    word.parse()
        .map_err(|_| format!("`{word}` is not a whole number in range"))
}

fn coordinate(word: &str) -> Result<f32, String> {
    match word.parse::<f32>() {
        Ok(value) if value.is_finite() => Ok(value),
        _ => Err(format!("`{word}` is not a finite number")),
    }
}

/// A single character, a key name, or `U+XXXX`. Single characters win, so
/// `key e` is the letter.
fn key(word: &str) -> Result<Key, String> {
    let mut chars = word.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return Ok(Key::Character(c));
    }
    match word.to_ascii_lowercase().as_str() {
        "escape" => return Ok(Key::Escape),
        "back" => return Ok(Key::Back),
        "space" => return Ok(Key::Character(' ')),
        "up" => return Ok(Key::Up),
        "down" => return Ok(Key::Down),
        "left" => return Ok(Key::Left),
        "right" => return Ok(Key::Right),
        "enter" => return Ok(Key::Enter),
        "tab" => return Ok(Key::Tab),
        "backspace" => return Ok(Key::Backspace),
        "delete" => return Ok(Key::Delete),
        _ => {}
    }
    if let Some(hex) = word.strip_prefix("U+").or_else(|| word.strip_prefix("u+"))
        && (1..=6).contains(&hex.len())
        && let Some(c) = u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
    {
        return Ok(Key::Character(c));
    }
    Err(format!("unknown key `{word}`"))
}

#[cfg(test)]
mod tests {
    use super::{Action, Command, DEFAULT_FPS, Script, ScriptError};
    use crate::{Key, Touch, TouchPhase, TrimLevel};

    fn actions(source: &str) -> Vec<Action> {
        Script::parse(source)
            .unwrap()
            .actions()
            .into_iter()
            .map(|(_, action)| action)
            .collect()
    }

    #[test]
    fn open_keeps_the_fragment_and_works_while_suspended() {
        assert_eq!(
            actions("open handlr://h.ts.net:7347/pair#handlr1abc\nsuspend\nopen a://b?c=d\nresume"),
            [
                Action::Open("handlr://h.ts.net:7347/pair#handlr1abc".into()),
                Action::Suspend,
                Action::Open("a://b?c=d".into()),
                Action::Resume,
            ]
        );
    }

    #[test]
    fn trim_memory_takes_a_level_and_works_while_suspended() {
        assert_eq!(
            actions("trim-memory ui-hidden\nsuspend\ntrim-memory complete"),
            [
                Action::TrimMemory(TrimLevel::UiHidden),
                Action::Suspend,
                Action::TrimMemory(TrimLevel::Complete),
            ]
        );
        for source in [
            "trim-memory",
            "trim-memory UI_HIDDEN",
            "trim-memory low now",
        ] {
            let (line, message) = rejected(source);
            assert_eq!(line, 1, "{source}");
            assert!(
                message.contains("usage: trim-memory"),
                "{source}: {message}"
            );
        }
    }

    #[test]
    fn geometry_takes_a_size_and_works_while_suspended() {
        assert_eq!(
            actions("geometry 64 128\nsuspend\ngeometry 128 64\nresume"),
            [
                Action::Geometry {
                    width: 64,
                    height: 128
                },
                Action::Suspend,
                Action::Geometry {
                    width: 128,
                    height: 64
                },
                Action::Resume,
            ],
            "a window may be resized while the app is suspended, and the \
             next resume attaches at that size"
        );
        for source in [
            "geometry",
            "geometry 64",
            "geometry 64 128 2",
            "geometry wide 128",
            "geometry -1 128",
        ] {
            let (line, message) = rejected(source);
            assert_eq!(line, 1, "{source}");
            assert!(
                message.contains("usage: geometry") || message.contains("whole number"),
                "{source}: {message}"
            );
        }
        for source in ["geometry 0 128", "geometry 64 0"] {
            let (line, message) = rejected(source);
            assert_eq!(line, 1, "{source}");
            assert!(message.contains("above zero"), "{source}: {message}");
        }
    }

    #[test]
    fn resize_takes_points_and_works_while_suspended() {
        assert_eq!(
            actions("resize 800 600\nsuspend\nresize 1440 900\nresume"),
            [
                Action::Resize {
                    width: 800,
                    height: 600
                },
                Action::Suspend,
                Action::Resize {
                    width: 1440,
                    height: 900
                },
                Action::Resume,
            ]
        );
        for source in ["resize", "resize 64", "resize 64 128 2", "resize wide 128"] {
            let (line, message) = rejected(source);
            assert_eq!(line, 1, "{source}");
            assert!(
                message.contains("usage: resize") || message.contains("whole number"),
                "{source}: {message}"
            );
        }
        for source in ["resize 0 128", "resize 64 0"] {
            let (line, message) = rejected(source);
            assert_eq!(line, 1, "{source}");
            assert!(message.contains("above zero"), "{source}: {message}");
        }
    }

    #[test]
    fn low_memory_takes_nothing_and_works_while_suspended() {
        assert_eq!(
            actions("low-memory\nsuspend\nlow-memory   # trailing comment\nresume"),
            [
                Action::LowMemory,
                Action::Suspend,
                Action::LowMemory,
                Action::Resume,
            ]
        );
        let (line, message) = rejected("low-memory now");
        assert_eq!(line, 1);
        assert!(message.contains("usage: low-memory"), "{message}");
    }

    /// While suspended, `frames` is time passing: accepted, and not counted
    /// as frames run, so a default screenshot name is unchanged by it.
    #[test]
    fn frames_while_suspended_pass_time_without_counting() {
        assert_eq!(
            actions("frames 2\nsuspend\nframes 5\nresume\nframes 1\nscreenshot"),
            [
                Action::Frames(2),
                Action::Suspend,
                Action::Frames(5),
                Action::Resume,
                Action::Frames(1),
                Action::Screenshot {
                    name: "screenshot-000003".into(),
                    frame: 3,
                    compare: None,
                },
            ]
        );
    }

    #[test]
    fn gpu_report_takes_nothing_and_works_while_suspended() {
        assert_eq!(
            actions("gpu-report\nsuspend\ngpu-report\nresume"),
            [
                Action::GpuReport,
                Action::Suspend,
                Action::GpuReport,
                Action::Resume,
            ]
        );
        let (line, message) = rejected("gpu-report now");
        assert_eq!(line, 1);
        assert!(message.contains("usage: gpu-report"), "{message}");
    }

    #[test]
    fn memory_sample_takes_a_reason() {
        assert_eq!(
            actions("memory-sample start\nsuspend\nmemory-sample away"),
            [
                Action::MemorySample("start".into()),
                Action::Suspend,
                Action::MemorySample("away".into()),
            ]
        );
        let (line, message) = rejected("memory-sample");
        assert_eq!(line, 1);
        assert!(message.contains("usage: memory-sample <why>"), "{message}");
    }

    #[test]
    fn camera_commands_parse() {
        assert_eq!(
            actions(
                "camera-qr  a b\t#c  \ncamera-frame shots/f.png # a comment\ncamera-deny\ncamera-deny-forever\n"
            ),
            [
                Action::CameraQr("a b\t#c".into()),
                Action::CameraFrame("shots/f.png".into()),
                Action::CameraDeny {
                    settings_only: false
                },
                Action::CameraDeny {
                    settings_only: true
                },
            ]
        );
        assert_eq!(
            rejected("camera-qr   \n"),
            (1, "usage: camera-qr <text>".into())
        );
        assert_eq!(
            rejected("camera-frame\n"),
            (1, "usage: camera-frame <png path>".into())
        );
        assert_eq!(
            rejected("camera-deny now\n"),
            (1, "usage: camera-deny".into())
        );
        assert_eq!(
            rejected("suspend\ncamera-qr x\n"),
            (2, "`camera-qr` while suspended".into())
        );
        // A frame and a denial may be given while suspended.
        assert_eq!(
            actions("suspend\ncamera-frame f.png\ncamera-deny\nresume\n").len(),
            4
        );
    }

    #[test]
    fn media_commands_parse() {
        assert_eq!(
            actions(
                "media a.png b/c.jpg # two\nmedia-camera shot.jpg\nmedia-cancel\nmedia-deny\nmedia-deny-forever\n"
            ),
            [
                Action::Media {
                    paths: vec!["a.png".into(), "b/c.jpg".into()],
                    camera: false
                },
                Action::Media {
                    paths: vec!["shot.jpg".into()],
                    camera: true
                },
                Action::MediaCancel,
                Action::MediaDeny {
                    settings_only: false
                },
                Action::MediaDeny {
                    settings_only: true
                },
            ]
        );
        assert_eq!(
            rejected("media\n"),
            (1, "usage: media <path> [<path> ...]".into())
        );
        assert_eq!(
            rejected("media-camera a.jpg b.jpg\n"),
            (1, "usage: media-camera <path>".into())
        );
        assert_eq!(
            rejected("frames 1\nmedia-cancel now\n"),
            (2, "usage: media-cancel".into())
        );
        assert_eq!(
            rejected("media-deny-forever x\n"),
            (1, "usage: media-deny-forever".into())
        );
        // Answers may be given while suspended.
        assert_eq!(
            actions("suspend\nmedia a.png\nmedia-cancel\nresume\n").len(),
            4
        );
    }

    #[test]
    fn disk_space_takes_two_sizes() {
        const MIB: u64 = 1 << 20;
        const GIB: u64 = 1 << 30;
        assert_eq!(
            actions(
                "disk-space 900MiB 64GiB\nsuspend\ndisk-space 7B 8KiB\ndisk-space unreadable\n"
            ),
            [
                Action::DiskSpace(Some((900 * MIB, 64 * GIB))),
                Action::Suspend,
                Action::DiskSpace(Some((7, 8 << 10))),
                Action::DiskSpace(None),
            ]
        );
        for source in [
            "disk-space",
            "disk-space 1GiB",
            "disk-space 1GiB 2GiB 3GiB",
            "disk-space 900 64GiB",
            "disk-space 1.5GiB 64GiB",
            "disk-space 1GB 64GiB",
            "disk-space unreadable now",
        ] {
            let (line, message) = rejected(source);
            assert_eq!(line, 1, "{source}");
            assert!(message.contains("usage: disk-space"), "{source}: {message}");
        }
        let (line, message) = rejected("disk-space 2GiB 1GiB");
        assert_eq!(line, 1);
        assert!(message.contains("more than the volume"), "{message}");
    }

    #[test]
    fn all_files_access_takes_one_of_three_states() {
        use crate::shared_storage::AllFilesAccess;
        assert_eq!(
            actions(
                "all-files-access missing\nsuspend\nall-files-access granted\nresume\nall-files-access not-required\n"
            ),
            [
                Action::AllFilesAccess(AllFilesAccess::Missing),
                Action::Suspend,
                Action::AllFilesAccess(AllFilesAccess::Granted),
                Action::Resume,
                Action::AllFilesAccess(AllFilesAccess::NotRequired),
            ]
        );
        for source in [
            "all-files-access",
            "all-files-access GRANTED",
            "all-files-access granted now",
            "all-files-access denied",
        ] {
            let (line, message) = rejected(source);
            assert_eq!(line, 1, "{source}");
            assert!(
                message.contains("usage: all-files-access granted|missing|not-required"),
                "{source}: {message}"
            );
        }
    }

    #[test]
    fn open_takes_one_url() {
        for source in ["open", "open a://b c", "open a://b # a comment"] {
            let (line, message) = rejected(source);
            assert_eq!(line, 1, "{source}");
            assert!(message.contains("usage: open <url>"), "{source}: {message}");
        }
        let blank = Script::from_commands(vec![Command::Open("a b".into())]);
        assert!(matches!(blank, Err(ScriptError::Parse { line: 1, .. })));
    }

    /// The line and message of a rejected script.
    fn rejected(source: &str) -> (u32, String) {
        match Script::parse(source) {
            Err(ScriptError::Parse { line, message }) => (line, message),
            other => panic!("expected a parse error, got {other:?}"),
        }
    }

    fn touch(id: u64, phase: TouchPhase, x: f32, y: f32) -> Action {
        Action::Touch(Touch {
            id,
            phase,
            x,
            y,
            pressure: None,
        })
    }

    #[test]
    fn every_command_parses() {
        let script = Script::parse(
            "# comment\n\
             fps 30\n\
             \n\
             frames 2   # trailing comment\n\
             touch 7 start 1 2 0.5\n\
             touch 7 move 3.5 4\n\
             touch 7 end 3.5 4\n\
             touch 8 start 0 0\n\
             touch 8 cancel 0 0\n\
             tap 10 20\n\
             drag 3 0 0 10 10 2\n\
             hover 5 6\n\
             key escape\n\
             screenshot\n\
             screenshot named_shot-1\n\
             suspend\n\
             resume\n\
             exit\n",
        )
        .unwrap();
        assert_eq!(script.fps(), 30);
        let lines: Vec<u32> = script.steps.iter().map(|(line, _)| *line).collect();
        assert_eq!(
            lines,
            [2, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18]
        );
        assert_eq!(
            script.steps[2].1,
            Command::Touch(Touch {
                id: 7,
                phase: TouchPhase::Started,
                x: 1.0,
                y: 2.0,
                pressure: Some(0.5),
            })
        );
        assert_eq!(
            script.steps[8].1,
            Command::Drag {
                id: 3,
                from: (0.0, 0.0),
                to: (10.0, 10.0),
                frames: 2,
            }
        );
        assert_eq!(script.steps[9].1, Command::Hover(5.0, 6.0));
        assert_eq!(script.steps[11].1, Command::Screenshot(None));
        assert_eq!(
            script.steps[12].1,
            Command::Screenshot(Some("named_shot-1".into()))
        );
        let actions: Vec<Action> = script.actions().into_iter().map(|(_, a)| a).collect();
        assert_eq!(actions.last(), Some(&Action::Exit));
        assert!(actions.contains(&Action::Screenshot {
            name: "screenshot-000005".into(),
            frame: 5,
            compare: None,
        }));
    }

    #[test]
    fn tabs_separate_and_fps_defaults() {
        let script = Script::parse("frames\t3\n").unwrap();
        assert_eq!(script.fps(), DEFAULT_FPS);
        assert_eq!(script.actions(), [(1, Action::Frames(3))]);
    }

    #[test]
    fn tap_is_down_frame_up() {
        assert_eq!(
            actions("tap 10 20"),
            [
                touch(0, TouchPhase::Started, 10.0, 20.0),
                Action::Frames(1),
                touch(0, TouchPhase::Ended, 10.0, 20.0),
            ]
        );
    }

    #[test]
    fn drag_moves_then_frames_and_ends_exactly() {
        assert_eq!(
            actions("drag 4 0 100 30 400 3\nscreenshot"),
            [
                touch(4, TouchPhase::Started, 0.0, 100.0),
                touch(4, TouchPhase::Moved, 10.0, 200.0),
                Action::Frames(1),
                touch(4, TouchPhase::Moved, 20.0, 300.0),
                Action::Frames(1),
                touch(4, TouchPhase::Moved, 30.0, 400.0),
                Action::Frames(1),
                touch(4, TouchPhase::Ended, 30.0, 400.0),
                Action::Screenshot {
                    name: "screenshot-000003".into(),
                    frame: 3,
                    compare: None,
                },
            ]
        );
        // An awkward fraction still lands exactly on `to`.
        let last_move = actions("drag 1 0.1 0.2 0.7 0.9 7")
            .into_iter()
            .rev()
            .find(|a| matches!(a, Action::Touch(t) if t.phase == TouchPhase::Moved));
        assert_eq!(last_move, Some(touch(1, TouchPhase::Moved, 0.7, 0.9)));
    }

    #[test]
    fn key_names() {
        let key = |word: &str| match &Script::parse(&format!("key {word}")).unwrap().steps[0].1 {
            Command::Key(key) => *key,
            other => panic!("{other:?}"),
        };
        assert_eq!(key("escape"), Key::Escape);
        assert_eq!(key("Escape"), Key::Escape);
        assert_eq!(key("BACK"), Key::Back);
        assert_eq!(key("space"), Key::Character(' '));
        assert_eq!(key("Up"), Key::Up);
        assert_eq!(key("down"), Key::Down);
        assert_eq!(key("left"), Key::Left);
        assert_eq!(key("right"), Key::Right);
        assert_eq!(key("enter"), Key::Enter);
        assert_eq!(key("tab"), Key::Tab);
        assert_eq!(key("backspace"), Key::Backspace);
        assert_eq!(key("delete"), Key::Delete);
        assert_eq!(key("e"), Key::Character('e'));
        assert_eq!(key("é"), Key::Character('é'));
        assert_eq!(key("U+0020"), Key::Character(' '));
        assert_eq!(key("u+1F600"), Key::Character('😀'));
        assert_eq!(key("U+0023"), Key::Character('#'));
        for bad in ["home", "U+D800", "U+110000", "U+", "ab"] {
            let (line, message) = rejected(&format!("key {bad}"));
            assert_eq!(line, 1);
            assert!(message.contains("unknown key"), "{bad}: {message}");
        }
    }

    #[test]
    fn app_verbs_keep_the_rest_of_the_line_verbatim() {
        let rest = r#"{"a": [1,  2], "b": "x # y"}  # not a comment"#;
        let source =
            format!("frames 1\n  ui.set-value  {rest}  \nframse 3\nping\n# a comment\n#frames 2\n");
        let script = Script::parse(&source).unwrap();
        assert_eq!(
            actions(&source),
            [
                Action::Frames(1),
                Action::App {
                    verb: "ui.set-value".into(),
                    rest: rest.into()
                },
                Action::App {
                    verb: "framse".into(),
                    rest: "3".into()
                },
                Action::App {
                    verb: "ping".into(),
                    rest: String::new()
                },
            ]
        );
        assert_eq!(script.last_line(), Some(4));
        assert_eq!(
            Script::from_commands(vec![Command::Custom {
                verb: "x".into(),
                rest: "a #b".into()
            }])
            .unwrap()
            .actions(),
            [(
                1,
                Action::App {
                    verb: "x".into(),
                    rest: "a #b".into()
                }
            )]
        );
    }

    #[test]
    fn screenshot_compare_parses_and_plans() {
        let a = actions("frames 1\nscreenshot s compare gold/s.png\nscreenshot t");
        assert_eq!(
            a[1],
            Action::Screenshot {
                name: "s".into(),
                frame: 1,
                compare: Some("gold/s.png".into())
            }
        );
        assert!(matches!(&a[2], Action::Screenshot { compare: None, .. }));
        for (source, expected) in [
            ("frames 1\nscreenshot s compare", "usage: screenshot"),
            ("frames 1\nscreenshot s cmp g.png", "usage: screenshot"),
            (
                "frames 1\nscreenshot s compare g.png x",
                "usage: screenshot",
            ),
            ("screenshot s compare g.png", "before any frame"),
            (
                "frames 1\nscreenshot s\nscreenshot s compare g.png",
                "already taken",
            ),
        ] {
            let (_, message) = rejected(source);
            assert!(message.contains(expected), "{source}: {message}");
        }
    }

    #[test]
    fn built_in_verbs_never_become_app_verbs() {
        for verb in super::BUILTIN_VERBS {
            // A built-in with no operands is a usage error or a command,
            // never an app verb.
            let parsed = Script::parse(verb);
            assert!(
                !matches!(parsed, Ok(ref s) if s.steps.iter().any(|(_, c)| matches!(c, Command::Custom { .. }))),
                "{verb}"
            );
            if let Err(ScriptError::Parse { message, .. }) = parsed {
                assert!(!message.contains("unknown command"), "{verb}: {message}");
            }
        }
        for (command, expected) in [
            (
                Command::Custom {
                    verb: "frames".into(),
                    rest: String::new(),
                },
                "built-in",
            ),
            (
                Command::Custom {
                    verb: "a b".into(),
                    rest: String::new(),
                },
                "not a verb",
            ),
        ] {
            match Script::from_commands(vec![command]) {
                Err(ScriptError::Parse { message, .. }) => {
                    assert!(message.contains(expected), "{message}");
                }
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn line_rejections() {
        let cases = [
            ("fr$ame 1", "unknown command `fr$ame`"),
            ("-frame 1", "unknown command"),
            ("frames", "usage: frames"),
            ("frames 1 2", "usage: frames"),
            ("frames -1", "not a whole number"),
            ("frames 0", "outside 1–1000000"),
            ("frames 1000001", "outside"),
            ("fps 0", "outside 1–1000"),
            ("fps 1001", "outside"),
            ("touch 1 press 0 0", "unknown touch phase"),
            ("touch 1 start 0", "usage: touch"),
            ("touch 1 start NaN 0", "not a finite number"),
            ("touch 1 start 0 inf", "not a finite number"),
            ("touch 1 start 0 0 1.5", "pressure 1.5"),
            ("hover 1", "usage: hover"),
            ("tap 1 2 3", "usage: tap"),
            ("drag 1 0 0 1 1", "usage: drag"),
            ("drag 1 0 0 1 1 0", "outside"),
            ("suspend now", "usage: suspend"),
        ];
        for (source, expected) in cases {
            let (line, message) = rejected(&format!("frames 1\n\n{source}"));
            assert_eq!(line, 3, "{source}");
            assert!(message.contains(expected), "{source}: {message}");
        }
    }

    #[test]
    fn order_rejections() {
        let cases = [
            ("frames 1\nfps 30", 2, "`fps` after the first frame"),
            ("touch 1 start 0 0\ntouch 1 start 0 0", 2, "already down"),
            ("touch 1 move 0 0", 1, "not down"),
            (
                "touch 1 start 0 0\ntouch 1 end 0 0\ntouch 1 cancel 0 0",
                3,
                "not down",
            ),
            ("touch 0 start 0 0\ntap 1 1", 2, "touch 0 is already down"),
            (
                "touch 5 start 0 0\ndrag 5 0 0 1 1 1",
                2,
                "touch 5 is already down",
            ),
            ("screenshot", 1, "before any frame"),
            ("frames 1\nscreenshot a\nscreenshot a", 3, "already taken"),
            (
                "frames 3\nscreenshot screenshot-000003\nscreenshot",
                3,
                "already taken",
            ),
            ("frames 1\nscreenshot a.png", 2, "must be 1–64"),
            ("suspend\nsuspend", 2, "already suspended"),
            ("resume", 1, "while running"),
            ("suspend\ntap 0 0", 2, "while suspended"),
            ("suspend\ndrag 0 0 0 1 1 1", 2, "while suspended"),
            ("suspend\ntouch 0 start 0 0", 2, "while suspended"),
            ("suspend\nhover 0 0", 2, "while suspended"),
            ("suspend\nkey a", 2, "while suspended"),
            ("frames 1\nsuspend\nscreenshot", 3, "while suspended"),
        ];
        for (source, line, expected) in cases {
            let (got_line, message) = rejected(source);
            assert_eq!(got_line, line, "{source}");
            assert!(message.contains(expected), "{source}: {message}");
        }
        let long = "x".repeat(65);
        assert!(
            rejected(&format!("frames 1\nscreenshot {long}"))
                .1
                .contains("1–64")
        );
        // Touches left down at the end are fine.
        assert!(Script::parse("touch 1 start 0 0\nframes 1").is_ok());
    }

    #[test]
    fn from_commands_numbers_lines_and_checks() {
        let script =
            Script::from_commands(vec![Command::Frames(2), Command::Screenshot(None)]).unwrap();
        assert_eq!(
            script.actions(),
            [
                (1, Action::Frames(2)),
                (
                    2,
                    Action::Screenshot {
                        name: "screenshot-000002".into(),
                        frame: 2,
                        compare: None,
                    }
                ),
            ]
        );
        let error = Script::from_commands(vec![Command::Resume]).unwrap_err();
        assert!(matches!(error, ScriptError::Parse { line: 1, .. }));
        assert_eq!(error.to_string(), "script line 1: `resume` while running");
    }
}
