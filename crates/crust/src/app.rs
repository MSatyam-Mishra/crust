//! The desktop runner: owns the OS window and feeds its events into the [`Pipeline`].

use std::num::NonZeroU32;
use std::rc::Rc;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key as WKey, ModifiersState, NamedKey};
use winit::window::{CursorIcon, Window, WindowId};

use crate::canvas::Canvas;
use crate::framework::IntoWidget;
use crate::geometry::{Offset, Size};
use crate::input::{KeyEvent, LogicalKey, MouseCursor};
use crate::pipeline::Pipeline;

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
    let event_loop = EventLoop::new().expect("crust: failed to create the event loop");
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut runner = Runner {
        options,
        pipeline: Pipeline::new(app.into_widget()),
        surface: None,
        canvas: None,
        scale: 1.0,
        modifiers: ModifiersState::empty(),
        cursor: MouseCursor::Basic,
        title: None,
    };
    event_loop.run_app(&mut runner).expect("crust: event loop terminated with an error");
}

struct Surface {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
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
}

impl Runner {
    fn draw_frame(&mut self) {
        let Some(surface) = self.surface.as_mut() else { return };
        let physical = surface.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(physical.width), NonZeroU32::new(physical.height)) else {
            return;
        };
        self.scale = surface.window.scale_factor() as f32;
        let logical = Size::new(physical.width as f32 / self.scale, physical.height as f32 / self.scale);
        self.pipeline.update(logical, self.scale);

        let title = self.pipeline.window_title();
        if title.is_some() && title != self.title {
            surface.window.set_title(title.as_deref().unwrap_or_default());
            self.title = title;
        }

        let mut canvas = match self.canvas.take() {
            Some(c) if c.physical_size() == (w.get(), h.get()) && c.scale() == self.scale => c,
            _ => Canvas::new(w.get(), h.get(), self.scale),
        };
        self.pipeline.paint(&mut canvas);
        if surface.surface.resize(w, h).is_ok() {
            if let Ok(mut buffer) = surface.surface.buffer_mut() {
                for (dst, px) in buffer.iter_mut().zip(canvas.pixels().as_chunks::<4>().0) {
                    *dst = ((px[0] as u32) << 16) | ((px[1] as u32) << 8) | px[2] as u32;
                }
                let _ = buffer.present();
            }
        }
        self.canvas = Some(canvas);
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
            WKey::Named(NamedKey::Space) => LogicalKey::Character(" ".into()),
            WKey::Character(s) => LogicalKey::Character(s.to_string()),
            _ => LogicalKey::Other,
        };
        KeyEvent {
            key,
            text: event.text.as_ref().map(|t| t.to_string()),
            ctrl: self.modifiers.control_key(),
            shift: self.modifiers.shift_key(),
            alt: self.modifiers.alt_key(),
            meta: self.modifiers.super_key(),
        }
    }
}

impl ApplicationHandler for Runner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.surface.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title(self.options.title.clone())
            .with_inner_size(LogicalSize::new(self.options.width as f64, self.options.height as f64))
            .with_resizable(self.options.resizable);
        let window = Rc::new(event_loop.create_window(attrs).expect("crust: failed to create window"));
        let context = softbuffer::Context::new(window.clone()).expect("crust: failed to create graphics context");
        let surface = softbuffer::Surface::new(&context, window.clone()).expect("crust: failed to create surface");
        window.request_redraw();
        self.surface = Some(Surface { window, surface });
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
                    let dy = match delta {
                        MouseScrollDelta::LineDelta(_, y) => -y * 48.0,
                        MouseScrollDelta::PixelDelta(p) => -(p.y as f32) / self.scale,
                    };
                    self.pipeline.scroll(pos, dy);
                }
            }
            WindowEvent::ModifiersChanged(m) => self.modifiers = m.state(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let ev = self.key_event(&event);
                self.pipeline.key(&ev);
            }
            _ => {}
        }
        self.sync_cursor();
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
}
