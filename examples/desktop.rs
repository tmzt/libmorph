//! A desktop window (feature `desktop`) with a list that scrolls with the
//! wheel, the trackpad and a drag, and a button that shows the hand cursor and
//! changes colour when clicked. A right click logs where it was.
//!
//! It turns on the standard Settings item, Edit menu and Window menu. N
//! opens another window (macOS), each drawing and scrolling on its own.
//! E starts a text field (its text is logged; Escape ends it), where Cut,
//! Copy and Paste act on the text; outside it, ⌘ keys are logged as keys.
//!
//! `cargo run --example desktop --features desktop` (macOS; elsewhere it
//! runs in the emulated device). On Android it is
//! `examples/android/build.sh desktop --install`, for a tablet, a keyboard
//! and a mouse.

use libmorph::{
    Cursor, Frame, Key, KeyStatus, MorphApp, MorphContext, RenderStatus, Resize, StandardItem,
    TextInputEvent, TextInputOptions, Touch, TouchPhase, wgpu,
};

/// Rows of the list, in points.
const ROWS: usize = 60;
const ROW_HEIGHT: f32 = 48.0;
const ROW_GAP: f32 = 4.0;
/// The list's left edge and the button, in points.
const MARGIN: f32 = 24.0;
const BUTTON: (f32, f32, f32, f32) = (MARGIN, MARGIN, 200.0, 56.0);

/// One rectangle in physical pixels, and its colour.
#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    rect: [f32; 4],
    color: [f32; 4],
}

struct Gpu {
    pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    bind: wgpu::BindGroup,
    screen: wgpu::Buffer,
}

/// Which window an event or frame is for: each keeps its own scroll.
#[cfg(feature = "desktop")]
type Here = libmorph::WindowId;
#[cfg(not(feature = "desktop"))]
type Here = u8;

#[cfg(feature = "desktop")]
fn here(ctx: &MorphContext) -> Here {
    ctx.window()
}
#[cfg(not(feature = "desktop"))]
fn here(_ctx: &MorphContext) -> Here {
    0
}

pub struct DesktopDemo {
    gpu: Option<Gpu>,
    /// How far each window's list is scrolled, in physical pixels.
    offsets: std::collections::HashMap<Here, f32>,
    /// The scroll of the window being handled.
    offset: f32,
    scale: f32,
    pressed: bool,
    clicks: u32,
    /// A finger or the mouse dragging the list: its touch id and last y.
    drag: Option<(u64, f32)>,
}

const MAX_RECTS: usize = ROWS + 1;

const SHADER: &str = "
struct Rect { rect: vec4<f32>, color: vec4<f32> };
@group(0) @binding(0) var<storage, read> rects: array<Rect>;
@group(0) @binding(1) var<uniform> screen: vec4<f32>;
struct Out { @builtin(position) pos: vec4<f32>, @location(0) color: vec4<f32> };
@vertex fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Out {
    let corners = array<vec2<f32>, 6>(vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
                                      vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0));
    let r = rects[i];
    let p = r.rect.xy + corners[v] * r.rect.zw;
    let ndc = vec2(p.x / screen.x * 2.0 - 1.0, 1.0 - p.y / screen.y * 2.0);
    return Out(vec4(ndc, 0.0, 1.0), r.color);
}
@fragment fn fs(o: Out) -> @location(0) vec4<f32> { return o.color; }
";

impl DesktopDemo {
    /// Take the scroll of the window `ctx` is for into `offset`.
    fn enter(&mut self, ctx: &MorphContext) {
        self.offset = self.offsets.get(&here(ctx)).copied().unwrap_or(0.0);
    }

    /// Keep `offset` as that window's scroll.
    fn leave(&mut self, ctx: &MorphContext) {
        self.offsets.insert(here(ctx), self.offset);
    }

    fn button(&self) -> (f32, f32, f32, f32) {
        let s = self.scale;
        (BUTTON.0 * s, BUTTON.1 * s, BUTTON.2 * s, BUTTON.3 * s)
    }

    fn over_button(&self, x: f32, y: f32) -> bool {
        let (bx, by, bw, bh) = self.button();
        (bx..bx + bw).contains(&x) && (by..by + bh).contains(&y)
    }

    /// The list's top, below the button, in physical pixels.
    fn list_top(&self) -> f32 {
        (BUTTON.1 + BUTTON.3 + MARGIN) * self.scale
    }

    fn list_height(&self) -> f32 {
        ROWS as f32 * (ROW_HEIGHT + ROW_GAP) * self.scale
    }

    fn rects(&self, size: (u32, u32)) -> Vec<Rect> {
        let s = self.scale;
        let top = self.list_top();
        let width = size.0 as f32 - 2.0 * MARGIN * s;
        let mut rects = Vec::with_capacity(MAX_RECTS);
        for row in 0..ROWS {
            let y = top + row as f32 * (ROW_HEIGHT + ROW_GAP) * s - self.offset;
            if y + ROW_HEIGHT * s < top || y > size.1 as f32 {
                continue;
            }
            let shade = 0.25 + 0.5 * (row as f32 / ROWS as f32);
            // A row scrolled partly above the list is cut at its top, so it
            // never reaches into the gap below the button.
            let clipped = (top - y).max(0.0);
            rects.push(Rect {
                rect: [MARGIN * s, y + clipped, width, ROW_HEIGHT * s - clipped],
                color: [0.15, shade, 0.9 - shade * 0.6, 1.0],
            });
        }
        let (bx, by, bw, bh) = self.button();
        let lit = if self.pressed { 1.0 } else { 0.8 };
        let hue = (self.clicks % 3) as f32;
        rects.push(Rect {
            rect: [bx, by, bw, bh],
            color: [
                lit * (hue == 0.0) as u8 as f32,
                lit * (hue == 1.0) as u8 as f32,
                lit * (hue == 2.0) as u8 as f32,
                1.0,
            ],
        });
        rects
    }

    fn clamp(&mut self, height: u32) {
        let visible = height as f32 - self.list_top();
        let max = (self.list_height() - visible).max(0.0);
        self.offset = self.offset.clamp(0.0, max);
    }
}

impl MorphApp for DesktopDemo {
    fn init(ctx: &mut MorphContext) -> Self {
        let menus = ctx.menus();
        menus.enable_settings();
        menus.enable_edit_menu();
        menus.enable_window_list();
        let scale = ctx.scale_factor();
        let gpu = ctx.gpu().map(|gpu| {
            let device = &gpu.device;
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("rects"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("rects"),
                size: (MAX_RECTS * std::mem::size_of::<Rect>()) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let screen = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("screen"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("rects"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(ctx.surface_format().into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("rects"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: screen.as_entire_binding(),
                    },
                ],
            });
            Gpu {
                pipeline,
                buffer,
                bind,
                screen,
            }
        });
        Self {
            gpu,
            offsets: Default::default(),
            offset: 0.0,
            scale,
            pressed: false,
            clicks: 0,
            drag: None,
        }
    }

    fn render(&mut self, ctx: &mut MorphContext, frame: &Frame<'_>) -> RenderStatus {
        self.enter(ctx);
        let (Some(gpu), Some(ours)) = (ctx.gpu(), &self.gpu) else {
            return RenderStatus::Skipped;
        };
        let rects = self.rects(frame.size);
        let bytes: Vec<u8> = rects
            .iter()
            .flat_map(|r| r.rect.iter().chain(&r.color))
            .flat_map(|f| f.to_ne_bytes())
            .collect();
        gpu.queue.write_buffer(&ours.buffer, 0, &bytes);
        let screen: Vec<u8> = [frame.size.0 as f32, frame.size.1 as f32, 0.0, 0.0]
            .iter()
            .flat_map(|f| f.to_ne_bytes())
            .collect();
        gpu.queue.write_buffer(&ours.screen, 0, &screen);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.08,
                            g: 0.08,
                            b: 0.1,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&ours.pipeline);
            pass.set_bind_group(0, &ours.bind, &[]);
            pass.draw(0..6, 0..rects.len() as u32);
        }
        gpu.queue.submit([encoder.finish()]);
        RenderStatus::Drawn
    }

    fn on_scroll(&mut self, ctx: &mut MorphContext, _dx: f32, dy: f32, phase: TouchPhase) {
        log::debug!("scroll {dy} ({phase:?})");
        // Positive dy moves the content down: the list's start comes into view.
        self.enter(ctx);
        self.offset -= dy;
        self.clamp(ctx.surface_size().1);
        self.leave(ctx);
        log::info!("scrolled to {:.0} in {:?}", self.offset, here(ctx));
    }

    fn on_hover(&mut self, ctx: &mut MorphContext, x: f32, y: f32) {
        let cursor = if self.over_button(x, y) {
            Cursor::Hand
        } else {
            Cursor::Arrow
        };
        if ctx.cursor() != cursor {
            log::info!("cursor {cursor:?}");
            ctx.set_cursor(cursor);
        }
    }

    /// A press on the button clicks it; a drag anywhere else scrolls the
    /// list, as a finger does on a tablet.
    fn on_touch(&mut self, ctx: &mut MorphContext, touch: Touch) {
        match touch.phase {
            TouchPhase::Started if self.over_button(touch.x, touch.y) => self.pressed = true,
            TouchPhase::Started => {
                if self.drag.is_none() {
                    self.drag = Some((touch.id, touch.y));
                }
            }
            TouchPhase::Moved => {
                if let Some((id, last)) = self.drag
                    && id == touch.id
                {
                    self.enter(ctx);
                    self.offset -= touch.y - last;
                    self.clamp(ctx.surface_size().1);
                    self.leave(ctx);
                    self.drag = Some((id, touch.y));
                }
            }
            TouchPhase::Ended if self.pressed => {
                self.pressed = false;
                if self.over_button(touch.x, touch.y) {
                    self.clicks += 1;
                    log::info!("button clicked ({})", self.clicks);
                }
            }
            TouchPhase::Cancelled | TouchPhase::Ended => {
                self.pressed = false;
                if self.drag.is_some_and(|(id, _)| id == touch.id) {
                    self.drag = None;
                    self.enter(ctx);
                    log::info!("dragged to {:.0}", self.offset);
                }
            }
        }
    }

    fn on_menu(&mut self, _ctx: &mut MorphContext, item: StandardItem) {
        log::info!("menu {item:?}");
    }

    fn on_key(&mut self, ctx: &mut MorphContext, key: Key) -> KeyStatus {
        let modifiers = ctx.modifiers();
        log::info!(
            "key {key:?}{}{}{}{}",
            if modifiers.command {
                " with command"
            } else {
                ""
            },
            if modifiers.control {
                " with control"
            } else {
                ""
            },
            if modifiers.shift { " and shift" } else { "" },
            if modifiers.shortcut() {
                " (shortcut)"
            } else {
                ""
            },
        );
        if key == Key::Character('e') && !modifiers.command {
            ctx.start_text_input("", &TextInputOptions::default());
            log::info!("text input started");
        }
        // Android has one window per app (plan 20261206_01, decision 4).
        #[cfg(not(feature = "desktop"))]
        if key == Key::Character('n') && !modifiers.command {
            log::info!("only one window here");
        }
        #[cfg(feature = "desktop")]
        if key == Key::Character('n') && !modifiers.command {
            let desktop = libmorph::DesktopWindow::new(libmorph::WindowSize::Compact);
            match ctx.open_window(desktop) {
                Some(id) => {
                    let count = ctx.windows().len();
                    ctx.set_window_title(id, &format!("desktop {count}"));
                    log::info!("opened window {id:?}");
                }
                None => log::info!("only one window here"),
            }
        }
        KeyStatus::Handled
    }

    fn on_text_input(&mut self, _ctx: &mut MorphContext, event: &TextInputEvent) {
        log::info!("text input {event:?}");
    }

    fn on_secondary_click(&mut self, _ctx: &mut MorphContext, x: f32, y: f32) {
        log::info!("right click at ({x:.0}, {y:.0})");
    }

    #[cfg(feature = "desktop")]
    fn on_window_closed(&mut self, _ctx: &mut MorphContext, id: libmorph::WindowId) {
        self.offsets.remove(&id);
        log::info!("window {id:?} closed");
    }

    fn on_resize(&mut self, ctx: &mut MorphContext, size: Resize) {
        #[cfg(feature = "desktop")]
        let window = format!(" ({:?})", ctx.window());
        #[cfg(not(feature = "desktop"))]
        let window = "";
        log::info!(
            "resized to {}x{} at {}{window}",
            size.width,
            size.height,
            size.scale_factor
        );
        self.scale = size.scale_factor;
        self.clamp(ctx.surface_size().1);
    }
}

#[cfg(not(target_os = "android"))]
#[allow(dead_code)] // Android includes this file as a module (examples/android/desktop).
fn main() -> Result<(), libmorph::MorphError> {
    use libmorph::{DesktopWindow, Launch, Window, WindowSize};
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    libmorph::run_with::<DesktopDemo>(Launch::new(Window::Desktop(DesktopWindow::new(
        WindowSize::Compact,
    ))))
}
