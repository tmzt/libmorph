//! Scripted runs: the app driven by a [`Script`] into an offscreen texture,
//! with no window or event loop.

use std::path::Path;
use std::time::Duration;

use libdevice::InsetType;

use super::shell::Shell;
use crate::camera::ScriptFrame;
use crate::gpu::{self, DeviceRequest};
use crate::media::{MediaSource, ScriptAnswer, ScriptFile};
use crate::screenshot::{self, Entry, ExitBy, Manifest};
use crate::script::{Action, Report, Screenshot, Script, ScriptError, ScriptReply, ScriptRun};
use crate::{Audio, MorphApp, MorphContext, MorphError, SafeArea};

/// See [`crate::script::run`].
///
/// `desktop` is a desktop window's size in points, run at one pixel a point.
pub(crate) fn run<A: MorphApp>(
    script: &Script,
    run: ScriptRun,
    desktop: Option<(u32, u32)>,
) -> Result<Report, MorphError> {
    let dir = run.out.create().map_err(ScriptError::Io)?;
    println!("libmorph: output {}", dir.display());

    let request = DeviceRequest {
        force_fallback_adapter: run.fallback_adapter,
        pipeline_cache: false,
    };
    let gpu = pollster::block_on(async {
        let instance = gpu::instance(None).await;
        gpu::bring_up(
            instance,
            None,
            request,
            A::limits,
            A::features,
            A::MEMORY_HINTS,
        )
        .await
    })?;
    let adapter = gpu.opened.adapter.get_info();
    let mut spec = run.spec;
    if let Some((width, height)) = desktop {
        // The host, as a desktop window reports it (runner/winit.rs, `place`).
        spec.id = "desktop";
        spec.name = "Desktop";
        spec.geometry.width = width;
        spec.geometry.height = height;
        spec.pixel_ratio = 1.0;
        spec.insets = libdevice::SystemInsets::default();
        spec.cutouts = &[];
        spec.corners = libdevice::Corners::default();
    }
    let size = (spec.geometry.width, spec.geometry.height);
    // Asked as on every host, but scripted runs stay silent.
    let _ = super::audio_setup::<A>();
    let mut ctx = MorphContext::new(gpu, spec, run.args, Audio::silent());
    ctx.safe_area = SafeArea::from(spec.insets(InsetType::SafeDrawing));
    ctx.scripted = true;
    ctx.camera.scripted();
    ctx.media.scripted();
    // The app's directories, inside the output and empty for each run.
    ctx.data_dir = crate::storage::fresh(&dir.join("storage"));
    ctx.cache_dir = crate::storage::fresh(&dir.join("cache"));
    #[cfg(feature = "secure-store")]
    {
        ctx.secure_store = Some(crate::SecureStore::memory());
        ctx.key_store = Some(crate::Vault::memory());
    }

    let fps = script.fps();
    let mut shell = Shell::<A>::start_offscreen(ctx, size, Duration::from_secs(1) / fps);
    if run.overlay && desktop.is_none() {
        shell.enable_overlay();
    }
    let mut manifest = Manifest {
        script: script.path().map(|path| path.display().to_string()),
        device: spec.id.to_owned(),
        size: shell.ctx.surface_size,
        format: format!("{:?}", shell.ctx.surface_format),
        fps,
        adapter_name: adapter.name,
        adapter_backend: format!("{:?}", adapter.backend),
        exit_by: ExitBy::End,
        exit_line: script.last_line(),
        screenshots: Vec::new(),
    };

    // Whatever happens, the app is shut down (one `on_suspend`) before the
    // result is reported.
    let played = play(&mut shell, script, &dir, &mut manifest);
    // Frames run whether or not they were requested (the script is the
    // clock); the requests are counted, so a script shows that an idle
    // screen asks for none (plan 20261213_01, decision 8).
    println!(
        "libmorph: frames requested: {}",
        shell.ctx.frames.app_requests()
    );
    shell.shutdown();
    played?;

    std::fs::write(dir.join("run.json"), manifest.to_json()).map_err(ScriptError::Io)?;
    let screenshots = manifest
        .screenshots
        .into_iter()
        .map(|entry| Screenshot {
            path: dir.join(&entry.file),
            frame: entry.frame,
            line: entry.line,
            pixels_crc32: entry.pixels_crc32,
        })
        .collect();
    Ok(Report { dir, screenshots })
}

/// Run the script's actions until it ends, says `exit`, or the app asks to.
fn play<A: MorphApp>(
    shell: &mut Shell<A>,
    script: &Script,
    dir: &Path,
    manifest: &mut Manifest,
) -> Result<(), ScriptError> {
    for (line, action) in script.actions() {
        match action {
            // While suspended no frame runs; the time of `n` frames passes,
            // which is what a releasing app's `after` is counted in.
            Action::Frames(n) if shell.suspended() => shell.idle_frames(n),
            Action::Frames(n) => {
                for _ in 0..n {
                    shell.scripted_frame();
                    shell.poll_gpu();
                    if shell.exit_requested() {
                        break;
                    }
                }
            }
            Action::Touch(touch) => shell.touch(touch),
            Action::Hover(x, y) => shell.hover(x, y),
            Action::Key(key) => {
                let status = shell.key(key);
                log::debug!("libmorph: script line {line}: {key:?} -> {status:?}");
            }
            Action::Screenshot {
                name,
                frame,
                compare,
            } => {
                let rgb = read_rgb(shell)?;
                let compare = compare.map(|golden| {
                    let compare = compare_golden(&rgb, shell.ctx.surface_size, script, &golden);
                    match compare.result.percent() {
                        Some(percent) => log::info!(
                            "libmorph: script line {line}: {name}: {percent:.4}% match with {}",
                            compare.golden
                        ),
                        None => log::warn!(
                            "libmorph: script line {line}: {name}: compare with {} failed: {:?}",
                            compare.golden,
                            compare.result
                        ),
                    }
                    compare
                });
                let file = format!("{name}.png");
                let png = screenshot::encode_png(&rgb, shell.ctx.surface_size)
                    .map_err(|error| ScriptError::Encode(Box::new(error)))?;
                std::fs::write(dir.join(&file), png)?;
                manifest.screenshots.push(Entry {
                    file,
                    frame,
                    line,
                    pixels_crc32: screenshot::pixels_crc32(&rgb),
                    compare,
                });
            }
            // What `Adapter::resized` does for a `WindowResized`: the
            // window's new size reaches the target and the geometry the
            // app reads back. `surface_size` is set first so it stands
            // while suspended, where `resize` has no target to change and
            // the next `resume` attaches at this size.
            Action::Geometry { width, height } => {
                shell.ctx.surface_size = (width, height);
                (
                    shell.ctx.spec.geometry.width,
                    shell.ctx.spec.geometry.height,
                ) = (width, height);
                shell.resize((width, height));
            }
            Action::Resize { width, height } => {
                let ratio = shell.ctx.spec.pixel_ratio;
                let pixels = |points: u32| ((points as f32 * ratio).round() as u32).max(1);
                let size = (pixels(width), pixels(height));
                shell.ctx.surface_size = size;
                (
                    shell.ctx.spec.geometry.width,
                    shell.ctx.spec.geometry.height,
                ) = size;
                shell.resize(size);
                shell.resized(crate::Resize::from_physical(size, ratio));
            }
            Action::Suspend => shell.detach(),
            Action::Resume => shell.attach_offscreen(),
            Action::Open(url) => shell.open_url(&url),
            // A key and a value, with no action and no data: an intent that
            // is not a link, which is the case `on_open_url` cannot carry.
            Action::Intent(extras) => shell.intent(&crate::Intent {
                extras,
                is_new: true,
                ..crate::Intent::default()
            }),
            Action::GpuReport => shell.gpu_report("gpu-report"),
            Action::MemorySample(why) => shell.memory_sample(&why),
            Action::LowMemory => shell.low_memory(),
            Action::TrimMemory(level) => shell.trim_memory(level),
            Action::CameraQr(text) => {
                // The payload may be a secret: its length only.
                log::info!(
                    "libmorph: script line {line}: camera-qr ({} bytes)",
                    text.len()
                );
                if !shell.ctx.camera.script_qr(&text) {
                    log::warn!("libmorph: script line {line}: camera-qr with no QR scan running");
                }
            }
            Action::CameraFrame(path) => {
                let path = match script.path().and_then(Path::parent) {
                    Some(dir) => dir.join(path),
                    None => path,
                };
                let file = std::fs::read(&path).map_err(|error| {
                    ScriptError::Io(std::io::Error::new(
                        error.kind(),
                        format!("camera-frame {}: {error}", path.display()),
                    ))
                })?;
                let (width, height, rgba) =
                    screenshot::decode_png_rgba(&file).map_err(|error| {
                        ScriptError::Io(std::io::Error::other(format!(
                            "camera-frame {}: {error}",
                            path.display()
                        )))
                    })?;
                shell.ctx.camera.script_frame(ScriptFrame {
                    width,
                    height,
                    rgba,
                });
            }
            Action::App { verb, rest } => match shell.app.on_script(&mut shell.ctx, &verb, &rest) {
                ScriptReply::Ok => {}
                ScriptReply::Text(text) => {
                    log::info!("libmorph: script line {line}: {verb}: {text}");
                }
                ScriptReply::Unknown => {
                    return Err(ScriptError::App {
                        line,
                        message: format!("unknown command `{verb}` (the app does not handle it)"),
                    });
                }
                ScriptReply::Error(message) => {
                    return Err(ScriptError::App { line, message });
                }
            },
            Action::CameraDeny { settings_only } => shell.ctx.camera.script_deny(settings_only),
            Action::Media { paths, camera } => {
                let mut files = Vec::with_capacity(paths.len());
                for path in paths {
                    let path = match script.path().and_then(Path::parent) {
                        Some(dir) => dir.join(path),
                        None => path,
                    };
                    let bytes = std::fs::read(&path).map_err(|error| {
                        ScriptError::Io(std::io::Error::new(
                            error.kind(),
                            format!("media {}: {error}", path.display()),
                        ))
                    })?;
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    files.push(ScriptFile { name, bytes });
                }
                log::info!(
                    "libmorph: script line {line}: media ({} file(s), {} bytes)",
                    files.len(),
                    files.iter().map(|f| f.bytes.len()).sum::<usize>()
                );
                let source = if camera {
                    MediaSource::Camera
                } else {
                    MediaSource::Picked
                };
                let cache = shell.ctx.cache_dir.clone();
                shell
                    .ctx
                    .media
                    .script_answer(ScriptAnswer::Files { files, source }, cache.as_deref());
            }
            Action::MediaCancel => shell.ctx.media.script_answer(ScriptAnswer::Cancel, None),
            Action::MediaDeny { settings_only } => shell
                .ctx
                .media
                .script_answer(ScriptAnswer::Deny { settings_only }, None),
            Action::DiskSpace(space) => {
                log::info!("libmorph: script line {line}: disk-space {space:?}");
                shell.ctx.disk.scripted =
                    space.map(|(free, total)| crate::disk::DiskSpace::new(free, total));
                shell.scripted_disk_reading();
            }
            Action::AllFilesAccess(state) => {
                log::info!("libmorph: script line {line}: all-files-access {state:?}");
                shell.ctx.scripted_all_files_access = state;
            }
            Action::Exit => {
                manifest.exit_by = ExitBy::Script;
                manifest.exit_line = Some(line);
                return Ok(());
            }
        }
        // Camera answers to this command (and to calls the app made in
        // its hooks) arrive now, before the next frame.
        shell.camera_events();
        shell.media_events();
        shell.disk_events();
        if shell.exit_requested() {
            manifest.exit_by = ExitBy::App;
            manifest.exit_line = Some(line);
            return Ok(());
        }
    }
    Ok(())
}

/// Compare the capture with a golden PNG, relative to the script's file. Any
/// failure to read it is a result, not an error: a comparison never fails a
/// run.
fn compare_golden(
    rgb: &[u8],
    size: (u32, u32),
    script: &Script,
    golden: &Path,
) -> screenshot::Compare {
    let path = match script.path().and_then(Path::parent) {
        Some(dir) => dir.join(golden),
        None => golden.to_owned(),
    };
    let result = match std::fs::read(&path) {
        Err(error) => screenshot::CompareResult::Error(format!("{}: {error}", path.display())),
        Ok(file) => match screenshot::decode_png_rgba(&file) {
            Err(error) => screenshot::CompareResult::Error(format!("{}: {error}", path.display())),
            Ok((w, h, rgba)) => screenshot::compare_rgb_rgba(rgb, size, (w, h, &rgba)),
        },
    };
    screenshot::Compare {
        golden: golden.display().to_string(),
        result,
    }
}

/// Copy the offscreen texture back as tight RGB rows. Blocks until the GPU
/// has finished everything submitted so far.
fn read_rgb<A: MorphApp>(shell: &Shell<A>) -> Result<Vec<u8>, ScriptError> {
    let texture = shell
        .offscreen()
        .expect("the script checker rejects screenshots while suspended");
    let (width, height) = shell.ctx.surface_size;
    let bytes_per_row = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
        * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let Some(gpu) = shell.ctx.gpu() else {
        return Err(readback("there is no device"));
    };
    let device = &gpu.device;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("libmorph screenshot"),
        size: u64::from(bytes_per_row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("libmorph screenshot"),
    });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit([encoder.finish()]);
    let (sender, mapped) = std::sync::mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, .., move |result| {
        let _ = sender.send(result);
    });
    // The wait runs the map callback before it returns.
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(readback)?;
    mapped
        .try_recv()
        .map_err(|_| readback("the buffer was not mapped"))?
        .map_err(readback)?;
    let rgb = {
        let view = buffer.get_mapped_range(..).map_err(readback)?;
        screenshot::unpad_rgb(&view, (width, height), bytes_per_row)
    };
    buffer.unmap();
    Ok(rgb)
}

fn readback(error: impl std::fmt::Display) -> ScriptError {
    ScriptError::Io(std::io::Error::other(format!(
        "screenshot readback: {error}"
    )))
}
