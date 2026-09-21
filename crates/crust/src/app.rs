//! The desktop runner: owns the OS window and feeds its events into the [`Pipeline`].

use std::num::NonZeroU32;
use std::sync::Arc;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key as WKey, ModifiersState, NamedKey};
use winit::window::{CursorIcon, Icon, Window, WindowId};

use crate::canvas::Canvas;
use crate::framework::IntoWidget;
use crate::geometry::{Offset, Size};
use crate::input::{KeyEvent, LogicalKey, MouseCursor};
use crate::pipeline::Pipeline;

/// The app icon: the exe's icon resource on Windows (from windows/runner/Runner.rc),
/// otherwise the PNG embedded by `#[crust::main]` (linux/icon.png).
fn window_icon() -> Option<Icon> {
    #[cfg(windows)]
    {
        use winit::platform::windows::IconExtWindows;
        if let Ok(icon) = Icon::from_resource(101, None) {
            return Some(icon);
        }
    }
    let png = crate::WINDOW_ICON.get()?;
    let pixmap = tiny_skia::Pixmap::decode_png(png).ok()?;
    let rgba: Vec<u8> = pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    Icon::from_rgba(rgba, pixmap.width(), pixmap.height()).ok()
}

/// Initial window configuration.
#[derive(Clone, Debug)]
pub struct WindowOptions {
    pub title: String,
    pub width: f32,
    pub height: f32,
    pub resizable: bool,
}

impl Default for WindowOptions {
    fn default() -> Self {
        WindowOptions { title: "Crust App".into(), width: 420.0, height: 760.0, resizable: true }
    }
}

/// Inflates the given widget and attaches it to the screen — Flutter's `runApp`.
pub fn run_app<M>(app: impl IntoWidget<M>) {
    run_app_with(WindowOptions::default(), app)
}

/// Like [`run_app`] with custom window options.
pub fn run_app_with<M>(options: WindowOptions, app: impl IntoWidget<M>) {
    #[cfg(target_os = "android")]
    let event_loop = {
        use winit::platform::android::EventLoopBuilderExtAndroid;
        EventLoop::with_user_event()
            .with_android_app(crate::android::app())
            .build()
            .expect("crust: failed to create the event loop")
    };
    #[cfg(not(target_os = "android"))]
    let event_loop = EventLoop::with_user_event().build().expect("crust: failed to create the event loop");
    event_loop.set_control_flow(ControlFlow::Wait);
    // Futures woken on other threads (network, timers, dialogs) wake the event loop.
    let proxy = Mutex::new(event_loop.create_proxy());
    crate::runtime::set_event_loop_waker(move || {
        let _ = proxy.lock().unwrap().send_event(());
    });
    let mut runner = Runner {
        options,
        pipeline: Pipeline::new(app.into_widget()),
        surface: None,
        canvas: None,
        scale: 1.0,
        modifiers: ModifiersState::empty(),
        cursor: MouseCursor::Basic,
        title: None,
        touch: None,
        keyboard_shown: false,
        last_safe_area: None,
        animating: false,
        #[cfg(feature = "gpu")]
        gpu: None,
        #[cfg(feature = "gpu")]
        gpu_unavailable: false,
    };
    event_loop.run_app(&mut runner).expect("crust: event loop terminated with an error");
}

struct Surface {
    window: Arc<Window>,
    /// The CPU backend's pixel buffer; `None` when the GPU backend draws.
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
}

struct Runner {
    options: WindowOptions,
    pipeline: Pipeline,
    surface: Option<Surface>,
    canvas: Option<Canvas>,
    scale: f32,
    modifiers: ModifiersState,
    cursor: MouseCursor,
    title: Option<String>,
    touch: Option<TouchTrack>,
    keyboard_shown: bool,
    last_safe_area: Option<crate::geometry::EdgeInsets>,
    /// Something painted in the last frame asked for another frame.
    animating: bool,
    /// The GPU backend, when it is available and wanted.
    #[cfg(feature = "gpu")]
    gpu: Option<crate::gpu::GpuBackend>,
    /// Set once the GPU backend has been ruled out for this window.
    #[cfg(feature = "gpu")]
    gpu_unavailable: bool,
}

/// Whether the GPU backend should be used: on by default when the `gpu`
/// feature is compiled in, unless `CRUST_RENDERER=cpu` says otherwise.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
fn wants_gpu() -> bool {
    match std::env::var("CRUST_RENDERER") {
        Ok(value) => value.eq_ignore_ascii_case("gpu"),
        Err(_) => cfg!(feature = "gpu"),
    }
}

/// Target interval between animation frames.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// The primary finger: a tap until it moves far enough, then a scroll drag.
struct TouchTrack {
    id: u64,
    start: Offset,
    last: Offset,
    /// The axis the drag is locked to, once it moved past the slop.
    drag_axis: Option<crate::geometry::Axis>,
}

/// Movement (logical px) after which a touch becomes a drag.
const TOUCH_SLOP: f32 = 8.0;

impl Runner {
    fn draw_frame(&mut self) {
        let safe_area = self.safe_area();
        let Some(surface) = self.surface.as_mut() else { return };
        let physical = surface.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(physical.width), NonZeroU32::new(physical.height)) else {
            return;
        };
        self.scale = surface.window.scale_factor() as f32;
        let logical = Size::new(physical.width as f32 / self.scale, physical.height as f32 / self.scale);
        if let Some(padding) = safe_area {
            self.pipeline.set_safe_area(padding);
        }
        self.pipeline.update(logical, self.scale);

        let title = self.pipeline.window_title();
        if title.is_some() && title != self.title {
            surface.window.set_title(title.as_deref().unwrap_or_default());
            self.title = title;
        }

        #[cfg(feature = "gpu")]
        {
            self.start_gpu(w.get(), h.get());
            if self.gpu.is_some() {
                self.draw_frame_gpu(w.get(), h.get());
                return;
            }
        }

        let mut canvas = match self.canvas.take() {
            Some(c) if c.physical_size() == (w.get(), h.get()) && c.scale() == self.scale => c,
            _ => Canvas::new(w.get(), h.get(), self.scale),
        };
        self.pipeline.paint(&mut canvas);
        self.animating = crate::runtime::take_animation_request();
        let Some(surface) = self.surface.as_mut().and_then(|s| s.surface.as_mut()) else { return };
        if surface.resize(w, h).is_ok() {
            if let Ok(mut buffer) = surface.buffer_mut() {
                for (dst, px) in buffer.iter_mut().zip(canvas.pixels().as_chunks::<4>().0) {
                    *dst = 0xFF00_0000 | ((px[0] as u32) << 16) | ((px[1] as u32) << 8) | px[2] as u32;
                }
                let _ = buffer.present();
            }
        }
        self.canvas = Some(canvas);
    }

    /// Brings up the GPU backend the first time a frame is drawn. Drivers can
    /// fail in ways that panic (wgpu treats validation errors as bugs), so this
    /// is isolated: anything going wrong just means the CPU renderer is used.
    #[cfg(feature = "gpu")]
    fn start_gpu(&mut self, width: u32, height: u32) {
        if self.gpu.is_some() || self.gpu_unavailable || !wants_gpu() {
            return;
        }
        let Some(window) = self.surface.as_ref().map(|s| s.window.clone()) else { return };
        let started = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            crate::gpu::GpuBackend::new(window, width, height)
        }));
        match started {
            Ok(Ok(gpu)) => {
                self.gpu = Some(gpu);
                println!("crust: drawing with the GPU backend (wgpu + Vello)");
            }
            Ok(Err(e)) => {
                eprintln!("crust: GPU renderer unavailable ({e}); using the CPU renderer");
                self.gpu_unavailable = true;
            }
            Err(_) => {
                eprintln!("crust: the GPU driver rejected the surface; using the CPU renderer");
                self.gpu_unavailable = true;
            }
        }
        if self.gpu.is_none() {
            self.create_cpu_surface();
        }
    }

    /// Paints the frame by recording a display list and replaying it into Vello.
    #[cfg(feature = "gpu")]
    fn draw_frame_gpu(&mut self, width: u32, height: u32) {
        let mut canvas = Canvas::recording(width, height, self.scale);
        self.pipeline.paint(&mut canvas);
        self.animating = crate::runtime::take_animation_request();
        let commands = canvas.take_display_list();
        let background = crate::pipeline::background_color(&commands);
        let Some(gpu) = self.gpu.as_mut() else { return };
        let scale = self.scale;
        let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            gpu.resize(width, height);
            gpu.render(&commands, scale, background)
        }));
        let failure = match drawn {
            Ok(Ok(())) => return,
            Ok(Err(e)) => e,
            Err(_) => "the GPU driver reported a fatal error".to_string(),
        };
        eprintln!("crust: {failure}; falling back to the CPU renderer");
        self.gpu = None;
        self.gpu_unavailable = true;
        self.create_cpu_surface();
    }

    /// Creates the software surface used by the CPU backend.
    fn create_cpu_surface(&mut self) {
        let Some(surface) = self.surface.as_mut() else { return };
        if surface.surface.is_some() {
            return;
        }
        let window = surface.window.clone();
        match softbuffer::Context::new(window.clone())
            .and_then(|context| softbuffer::Surface::new(&context, window.clone()))
        {
            Ok(s) => surface.surface = Some(s),
            Err(e) => eprintln!("crust: could not create a drawing surface: {e}"),
        }
    }

    /// System UI insets in logical pixels (Android: derived from the content rect,
    /// which excludes the status and navigation bars).
    #[cfg(target_os = "android")]
    fn safe_area(&self) -> Option<crate::geometry::EdgeInsets> {
        let surface = self.surface.as_ref()?;
        let size = surface.window.inner_size();
        let scale = surface.window.scale_factor() as f32;
        let r = crate::android::app().content_rect();
        if r.right <= r.left || r.bottom <= r.top {
            return None;
        }
        let px = |v: i32| v.max(0) as f32 / scale;
        Some(crate::geometry::EdgeInsets::from_ltrb(
            px(r.left),
            px(r.top),
            px(size.width as i32 - r.right),
            px(size.height as i32 - r.bottom),
        ))
    }

    #[cfg(not(target_os = "android"))]
    fn safe_area(&self) -> Option<crate::geometry::EdgeInsets> {
        None
    }

    /// Shows the on-screen keyboard while a text field has focus (Android).
    fn sync_soft_keyboard(&mut self) {
        let focused = self.pipeline.has_focus();
        if focused == self.keyboard_shown {
            return;
        }
        self.keyboard_shown = focused;
        #[cfg(target_os = "android")]
        {
            let app = crate::android::app();
            if focused {
                app.show_soft_input(true);
            } else {
                app.hide_soft_input(true);
            }
        }
    }

    fn sync_cursor(&mut self) {
        let cursor = self.pipeline.cursor();
        if cursor == self.cursor {
            return;
        }
        self.cursor = cursor;
        if let Some(s) = &self.surface {
            s.window.set_cursor(match cursor {
                MouseCursor::Click => CursorIcon::Pointer,
                MouseCursor::Text => CursorIcon::Text,
                MouseCursor::Forbidden => CursorIcon::NotAllowed,
                MouseCursor::Grab => CursorIcon::Grab,
                MouseCursor::Basic | MouseCursor::Defer => CursorIcon::Default,
            });
        }
    }

    fn key_event(&self, event: &winit::event::KeyEvent) -> KeyEvent {
        let key = match &event.logical_key {
            WKey::Named(NamedKey::Backspace) => LogicalKey::Backspace,
            WKey::Named(NamedKey::Delete) => LogicalKey::Delete,
            WKey::Named(NamedKey::Enter) => LogicalKey::Enter,
            WKey::Named(NamedKey::Tab) => LogicalKey::Tab,
            WKey::Named(NamedKey::Escape) => LogicalKey::Escape,
            WKey::Named(NamedKey::ArrowLeft) => LogicalKey::ArrowLeft,
            WKey::Named(NamedKey::ArrowRight) => LogicalKey::ArrowRight,
            WKey::Named(NamedKey::ArrowUp) => LogicalKey::ArrowUp,
            WKey::Named(NamedKey::ArrowDown) => LogicalKey::ArrowDown,
            WKey::Named(NamedKey::Home) => LogicalKey::Home,
            WKey::Named(NamedKey::End) => LogicalKey::End,
            WKey::Named(NamedKey::GoBack) | WKey::Named(NamedKey::BrowserBack) => LogicalKey::Back,
            WKey::Named(NamedKey::Space) => LogicalKey::Character(" ".into()),
            WKey::Character(s) => LogicalKey::Character(s.to_string()),
            _ => LogicalKey::Other,
        };
        let mut text = event.text.as_ref().map(|t| t.to_string());
        // Android's key events carry the character in the key, not in `text`.
        if cfg!(target_os = "android") && text.is_none() {
            if let LogicalKey::Character(c) = &key {
                text = Some(c.clone());
            }
        }
        KeyEvent {
            key,
            text,
            ctrl: self.modifiers.control_key(),
            shift: self.modifiers.shift_key(),
            alt: self.modifiers.alt_key(),
            meta: self.modifiers.super_key(),
        }
    }
}

impl Runner {
    fn request_redraw(&self) {
        if let Some(s) = &self.surface {
            s.window.request_redraw();
        }
    }

    /// Runs woken futures and redraws if they changed any state.
    fn run_futures(&mut self) {
        crate::runtime::poll_ready();
        if self.pipeline.needs_frame() {
            self.request_redraw();
        }
    }
}

impl ApplicationHandler<()> for Runner {
    fn user_event(&mut self, _event_loop: &ActiveEventLoop, _event: ()) {
        self.run_futures();
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        if let StartCause::ResumeTimeReached { .. } = cause {
            if self.animating {
                self.request_redraw();
            }
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // On Android the native window is destroyed while the app is in the
        // background, so the surface is recreated on every resume.
        if self.surface.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title(self.options.title.clone())
            .with_inner_size(LogicalSize::new(self.options.width as f64, self.options.height as f64))
            .with_resizable(self.options.resizable)
            .with_window_icon(window_icon());
        let window = Arc::new(event_loop.create_window(attrs).expect("crust: failed to create window"));
        window.request_redraw();
        // The app may have been suspended for minutes; don't let animations
        // see that as one enormous frame.
        crate::animation::reset_clock();
        self.surface = Some(Surface { window, surface: None });

        // The GPU backend starts on the first frame, when the window has a
        // real size; until then, or if it fails, the CPU renderer draws.
        #[cfg(feature = "gpu")]
        if wants_gpu() {
            // Android recreates the window on resume, so let the GPU try again.
            self.gpu_unavailable = false;
            return;
        }
        self.create_cpu_surface();
    }

    /// The content rect can change without a window event (status bar shown,
    /// rotation), so check it after every batch of events.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Futures may have been woken by the events just handled.
        self.run_futures();
        event_loop.set_control_flow(if self.animating && self.surface.is_some() {
            ControlFlow::WaitUntil(Instant::now() + FRAME_INTERVAL)
        } else {
            ControlFlow::Wait
        });
        if let Some(padding) = self.safe_area() {
            if Some(padding) != self.last_safe_area {
                self.last_safe_area = Some(padding);
                if let Some(s) = &self.surface {
                    s.window.request_redraw();
                }
            }
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        // Android destroys the native window while the app is in the background.
        #[cfg(feature = "gpu")]
        {
            self.gpu = None;
        }
        self.surface = None;
        self.canvas = None;
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let mut redraw = false;
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => redraw = true,
            WindowEvent::RedrawRequested => self.draw_frame(),
            WindowEvent::CursorMoved { position, .. } => {
                let pos = Offset::new(position.x as f32 / self.scale, position.y as f32 / self.scale);
                self.pipeline.pointer_move(Some(pos));
            }
            WindowEvent::CursorLeft { .. } => self.pipeline.pointer_move(None),
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                if let Some(pos) = self.cursor_position() {
                    match state {
                        ElementState::Pressed => self.pipeline.pointer_down(pos),
                        ElementState::Released => self.pipeline.pointer_up(pos),
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if let Some(pos) = self.cursor_position() {
                    let mut d = match delta {
                        MouseScrollDelta::LineDelta(x, y) => Offset::new(-x * 48.0, -y * 48.0),
                        MouseScrollDelta::PixelDelta(p) => {
                            Offset::new(-(p.x as f32) / self.scale, -(p.y as f32) / self.scale)
                        }
                    };
                    // Shift + wheel scrolls sideways.
                    if self.modifiers.shift_key() && d.dx == 0.0 {
                        d = Offset::new(d.dy, 0.0);
                    }
                    self.pipeline.scroll(pos, d);
                }
            }
            WindowEvent::Touch(touch) => {
                let pos = Offset::new(touch.location.x as f32 / self.scale, touch.location.y as f32 / self.scale);
                self.handle_touch(touch.id, touch.phase, pos);
            }
            WindowEvent::ModifiersChanged(m) => self.modifiers = m.state(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let ev = self.key_event(&event);
                if ev.key == LogicalKey::Back {
                    if !self.pipeline.back() {
                        event_loop.exit();
                    }
                } else {
                    self.pipeline.key(&ev);
                }
            }
            _ => {}
        }
        self.sync_cursor();
        self.sync_soft_keyboard();
        if redraw || self.pipeline.needs_frame() {
            if let Some(s) = &self.surface {
                s.window.request_redraw();
            }
        }
    }
}

impl Runner {
    fn cursor_position(&self) -> Option<Offset> {
        self.pipeline.cursor_position()
    }

    fn handle_touch(&mut self, id: u64, phase: TouchPhase, pos: Offset) {
        match phase {
            TouchPhase::Started => {
                if self.touch.is_some() {
                    return; // only the first finger is tracked
                }
                self.touch = Some(TouchTrack { id, start: pos, last: pos, drag_axis: None });
                self.pipeline.pointer_move(Some(pos));
                self.pipeline.pointer_down(pos);
            }
            TouchPhase::Moved => {
                let Some(t) = self.touch.as_mut().filter(|t| t.id == id) else { return };
                if t.drag_axis.is_none() && (pos - t.start).distance() > TOUCH_SLOP {
                    let moved = pos - t.start;
                    t.drag_axis = Some(if moved.dx.abs() > moved.dy.abs() {
                        crate::geometry::Axis::Horizontal
                    } else {
                        crate::geometry::Axis::Vertical
                    });
                    self.pipeline.cancel_press();
                }
                if let Some(axis) = t.drag_axis {
                    let delta = match axis {
                        crate::geometry::Axis::Horizontal => Offset::new(t.last.dx - pos.dx, 0.0),
                        crate::geometry::Axis::Vertical => Offset::new(0.0, t.last.dy - pos.dy),
                    };
                    let start = t.start;
                    t.last = pos;
                    self.pipeline.scroll(start, delta);
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if self.touch.as_ref().map(|t| t.id) != Some(id) {
                    return;
                }
                let Some(t) = self.touch.take() else { return };
                if phase == TouchPhase::Ended && t.drag_axis.is_none() {
                    self.pipeline.pointer_up(pos);
                } else {
                    self.pipeline.cancel_press();
                }
                // Fingers don't hover.
                self.pipeline.pointer_move(None);
            }
        }
    }
}
