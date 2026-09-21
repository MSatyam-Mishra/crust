//! The GPU rendering backend: [Vello](https://github.com/linebender/vello) on
//! top of [wgpu](https://wgpu.rs).
//!
//! The CPU rasterizer paints straight into a pixel buffer, which is simple and
//! works everywhere, but it redraws the whole window on the CPU. With the `gpu`
//! feature the same painting calls are recorded into a display list and
//! replayed into a Vello scene, so shapes, images and glyphs are rasterized by
//! compute shaders on the graphics card. Large, animated UIs stay smooth.
//!
//! Widgets do not change: they still paint through [`Canvas`](crate::canvas::Canvas).
//! If no suitable adapter is found (old drivers, some virtual machines), the
//! runner falls back to the CPU backend. `CRUST_RENDERER=cpu` forces that too.

use std::collections::HashMap;
use std::sync::Arc;

use vello::kurbo::{Affine, BezPath, Circle, Line, Point, Rect as VRect, RoundedRect, Stroke};
use vello::peniko::{Blob, Color as VColor, Fill, FontData, ImageAlphaType, ImageBrush, ImageData, ImageFormat};
use vello::util::{RenderContext, RenderSurface};
use vello::{AaConfig, Glyph, RenderParams, Renderer, RendererOptions, Scene};
use winit::window::Window;

use crate::canvas::{Command, GlyphRun};
use crate::color::Color;
use crate::canvas::Matrix;
use crate::geometry::{Offset, Rect};

/// Everything the GPU backend needs for one window.
pub(crate) struct GpuBackend {
    context: RenderContext,
    surface: RenderSurface<'static>,
    renderer: Renderer,
    scene: Scene,
    /// Font files handed to Vello, by face id.
    fonts: HashMap<usize, FontData>,
    /// Uploaded images, by the address of the decoded image they came from.
    images: HashMap<usize, ImageBrush>,
}

fn color_of(c: Color) -> VColor {
    VColor::from_rgba8(c.red(), c.green(), c.blue(), c.alpha())
}

fn rect_of(r: Rect) -> VRect {
    VRect::new(r.left as f64, r.top as f64, r.right() as f64, r.bottom() as f64)
}

fn point_of(o: Offset) -> Point {
    Point::new(o.dx as f64, o.dy as f64)
}

fn affine_of(m: Matrix) -> Affine {
    Affine::new([m.sx as f64, m.ky as f64, m.kx as f64, m.sy as f64, m.tx as f64, m.ty as f64])
}

impl GpuBackend {
    /// Sets up wgpu and Vello for `window`, or explains why it could not.
    pub fn new(window: Arc<Window>, width: u32, height: u32) -> Result<GpuBackend, String> {
        let mut context = RenderContext::new();
        let surface = pollster::block_on(context.create_surface(
            window,
            width.max(1),
            height.max(1),
            wgpu::PresentMode::AutoVsync,
        ))
        .map_err(|e| format!("no GPU surface: {e}"))?;
        let device = &context.devices[surface.dev_id].device;
        let renderer = Renderer::new(
            device,
            RendererOptions { antialiasing_support: vello::AaSupport::area_only(), ..RendererOptions::default() },
        )
        .map_err(|e| format!("could not create the Vello renderer: {e}"))?;
        Ok(GpuBackend {
            context,
            surface,
            renderer,
            scene: Scene::new(),
            fonts: HashMap::new(),
            images: HashMap::new(),
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 && (self.surface.config.width != width || self.surface.config.height != height) {
            self.context.resize_surface(&mut self.surface, width, height);
        }
    }

    /// Draws one frame from a recorded display list.
    pub fn render(&mut self, commands: &[Command], scale: f32, background: Color) -> Result<(), String> {
        let (width, height) = (self.surface.config.width, self.surface.config.height);
        self.scene.reset();
        let base = Affine::scale(scale as f64);
        let mut builder = SceneBuilder {
            scene: &mut self.scene,
            fonts: &mut self.fonts,
            images: &mut self.images,
            transforms: vec![base],
            layers: 0,
        };
        builder.run(commands);
        let open_layers = builder.layers;
        for _ in 0..open_layers {
            self.scene.pop_layer();
        }

        let handle = &self.context.devices[self.surface.dev_id];
        let params = RenderParams {
            base_color: color_of(background),
            width,
            height,
            antialiasing_method: AaConfig::Area,
        };
        let frame = match self.surface.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            // The window is hidden or the surface needs reconfiguring; skip this frame.
            other => return Err(format!("no frame to draw into ({other:?})")),
        };
        self.renderer
            .render_to_texture(&handle.device, &handle.queue, &self.scene, &self.surface.target_view, &params)
            .map_err(|e| format!("GPU rendering failed: {e}"))?;
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = handle.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("crust blit") });
        self.surface.blitter.copy(&handle.device, &mut encoder, &self.surface.target_view, &view);
        handle.queue.submit([encoder.finish()]);
        frame.present();
        Ok(())
    }
}

/// Turns display-list commands into a Vello scene.
struct SceneBuilder<'a> {
    scene: &'a mut Scene,
    fonts: &'a mut HashMap<usize, FontData>,
    images: &'a mut HashMap<usize, ImageBrush>,
    /// The transform stack; the first entry is the device scale.
    transforms: Vec<Affine>,
    /// How many Vello layers (clips, opacity groups) are open.
    layers: usize,
}

impl SceneBuilder<'_> {
    fn transform(&self) -> Affine {
        *self.transforms.last().unwrap_or(&Affine::IDENTITY)
    }

    fn run(&mut self, commands: &[Command]) {
        for command in commands {
            self.draw(command);
        }
    }

    fn draw(&mut self, command: &Command) {
        let t = self.transform();
        match command {
            // The background is painted by `RenderParams::base_color`.
            Command::Clear(_) => {}
            Command::Rect { rect, radius, color } => {
                self.fill(t, *color, &rounded(*rect, *radius));
            }
            Command::StrokeRect { rect, radius, color, width } => {
                let inset = rect.deflate(width / 2.0);
                self.stroke(t, *color, *width, &rounded(inset, (radius - width / 2.0).max(0.0)));
            }
            Command::Circle { center, radius, color } => {
                self.fill(t, *color, &Circle::new(point_of(*center), *radius as f64));
            }
            Command::StrokeCircle { center, radius, color, width } => {
                self.stroke(t, *color, *width, &Circle::new(point_of(*center), *radius as f64));
            }
            Command::Line { from, to, color, width } => {
                self.stroke(t, *color, *width, &Line::new(point_of(*from), point_of(*to)));
            }
            Command::FillPath { path, color } => {
                self.fill(t, *color, &bez_path(path));
            }
            Command::StrokePath { path, color, width } => {
                self.stroke(t, *color, *width, &bez_path(path));
            }
            Command::Shadow { rect, radius, elevation, color } => {
                // Vello draws real gaussian shadows, so elevation maps to a blur.
                let shadow = rect.translate(Offset::new(0.0, elevation * 0.5));
                self.scene.draw_blurred_rounded_rect(
                    t,
                    rect_of(shadow),
                    color_of(*color),
                    *radius as f64,
                    (*elevation as f64 * 0.6).max(0.5),
                );
            }
            Command::Image { image, dst } => {
                let brush = self.image_brush(image);
                let (w, h) = image.dimensions();
                if w == 0 || h == 0 {
                    return;
                }
                // Images are drawn at their natural size, so scale into `dst`.
                let placement = Affine::translate((dst.left as f64, dst.top as f64))
                    * Affine::scale_non_uniform(dst.width as f64 / w as f64, dst.height as f64 / h as f64);
                self.scene.draw_image(&brush, t * placement);
            }
            Command::Glyphs(run) => self.glyphs(t, run),
            Command::PushClip { rect, radius } => {
                // A layer is always clipped to its shape, so this is the clip.
                self.scene.push_layer(Fill::NonZero, vello::peniko::Mix::Normal, 1.0, t, &rounded(*rect, *radius));
                self.layers += 1;
            }
            Command::PushOpacity(alpha) => {
                self.scene.push_layer(Fill::NonZero, vello::peniko::Mix::Normal, *alpha, t, &huge_rect());
                self.layers += 1;
            }
            Command::PopClip | Command::PopOpacity => {
                if self.layers > 0 {
                    self.scene.pop_layer();
                    self.layers -= 1;
                }
            }
            // A layer is just a transform group on the GPU: no offscreen buffer needed.
            Command::PushLayer => self.transforms.push(t),
            Command::PopLayer(matrix) => {
                self.transforms.pop();
                let base = self.transform();
                // The matrix applies in logical pixels, inside the device scale.
                if let Some(index) = self.transforms.len().checked_sub(1) {
                    self.transforms[index] = base;
                }
                self.transforms.push(base * affine_of(*matrix));
            }
        }
    }

    fn fill(&mut self, transform: Affine, color: Color, shape: &impl vello::kurbo::Shape) {
        if color.is_transparent() {
            return;
        }
        self.scene.fill(Fill::NonZero, transform, color_of(color), None, shape);
    }

    fn stroke(&mut self, transform: Affine, color: Color, width: f32, shape: &impl vello::kurbo::Shape) {
        if color.is_transparent() || width <= 0.0 {
            return;
        }
        let stroke = Stroke::new(width as f64)
            .with_caps(vello::kurbo::Cap::Round)
            .with_join(vello::kurbo::Join::Round);
        self.scene.stroke(&stroke, transform, color_of(color), None, shape);
    }

    /// Uploads an image the first time it is drawn.
    fn image_brush(&mut self, image: &std::rc::Rc<crate::canvas::ImageData>) -> ImageBrush {
        let key = std::rc::Rc::as_ptr(image) as usize;
        if let Some(brush) = self.images.get(&key) {
            return brush.clone();
        }
        let (width, height) = image.dimensions();
        let data = Blob::new(Arc::new(image.rgba_bytes()) as Arc<dyn AsRef<[u8]> + Send + Sync>);
        let brush = ImageBrush::new(ImageData {
            data,
            format: ImageFormat::Rgba8,
            // Crust keeps decoded pixels premultiplied.
            alpha_type: ImageAlphaType::AlphaPremultiplied,
            width,
            height,
        });
        self.images.insert(key, brush.clone());
        brush
    }

    fn glyphs(&mut self, transform: Affine, run: &GlyphRun) {
        if run.glyphs.is_empty() || run.color.is_transparent() {
            return;
        }
        let Some(font) = self.font(run.face) else { return };
        let skew = (run.skew != 0.0).then(|| Affine::skew(run.skew as f64, 0.0));
        let color = color_of(run.color);
        let glyphs: Vec<Glyph> = run.glyphs.iter().map(|(id, x, y)| Glyph { id: *id as u32, x: *x, y: *y }).collect();
        let mut draw = self
            .scene
            .draw_glyphs(&font)
            .font_size(run.font_size)
            .transform(transform)
            .glyph_transform(skew)
            .brush(color)
            .hint(true);
        if run.bold_stroke > 0.0 {
            // Synthetic bold: Vello can thicken the outlines itself.
            let amount = vello::kurbo::Diagonal2 { xx: run.bold_stroke as f64, yy: 0.0 };
            draw = draw.font_embolden(vello::FontEmbolden::new(amount));
        }
        draw.draw(Fill::NonZero, glyphs.into_iter());
    }

    /// The font file for a face, shared with Vello's glyph cache.
    fn font(&mut self, face: usize) -> Option<FontData> {
        if let Some(font) = self.fonts.get(&face) {
            return Some(font.clone());
        }
        let bytes = crate::text::font_data(face)?;
        let font = FontData::new(Blob::new(Arc::new(bytes) as Arc<dyn AsRef<[u8]> + Send + Sync>), 0);
        self.fonts.insert(face, font.clone());
        Some(font)
    }
}

fn rounded(rect: Rect, radius: f32) -> RoundedRect {
    let r = radius.min(rect.width / 2.0).min(rect.height / 2.0).max(0.0) as f64;
    rect_of(rect).to_rounded_rect(r)
}

/// A rectangle large enough to cover any window, for opacity groups.
fn huge_rect() -> VRect {
    VRect::new(-1.0e6, -1.0e6, 1.0e6, 1.0e6)
}

fn bez_path(path: &crate::canvas::Path) -> BezPath {
    let mut out = BezPath::new();
    for &command in path.commands() {
        use crate::canvas::PathCmd as C;
        match command {
            C::MoveTo(x, y) => out.move_to((x as f64, y as f64)),
            C::LineTo(x, y) => out.line_to((x as f64, y as f64)),
            C::QuadTo(x1, y1, x, y) => out.quad_to((x1 as f64, y1 as f64), (x as f64, y as f64)),
            C::CubicTo(x1, y1, x2, y2, x, y) => {
                out.curve_to((x1 as f64, y1 as f64), (x2 as f64, y2 as f64), (x as f64, y as f64))
            }
            C::Close => out.close_path(),
        }
    }
    out
}
