//! The desktop runner: owns the app's windows and feeds their events into a
//! [`Pipeline`] each.
//!
//! Every window has its own widget tree, renderer and state, but they all share
//! one thread and one event loop, so opening a second window is cheap and the
//! windows can share data directly (see [`crate::window`]).
//!
//! Frames are paced by the screen: a 120 Hz display gets 120 frames a second,
//! a 60 Hz display gets 60.

use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key as WKey, ModifiersState, NamedKey};
use winit::window::{CursorIcon, Icon, Window, WindowId as WinitWindowId};

use crate::canvas::Canvas;
use crate::framework::IntoWidget;
use crate::geometry::{EdgeInsets, Offset, Size};
use crate::input::{KeyEvent, LogicalKey, MouseCursor};
use crate::pipeline::Pipeline;
use crate::window::{self, NewWindow, Request, WindowController, WindowId, WindowOptions};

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
    // `crust run` sets this, so tools can drive the app while it runs. A debug
    // build on a phone always opens the port: there is no environment to set
    // there, and `crust run -d <device>` forwards it with `adb forward`.
    let devtools_wanted = std::env::var_os("CRUST_DEVTOOLS").is_some()
        || (cfg!(target_os = "android") && cfg!(debug_assertions));
    if devtools_wanted {
        match crate::devtools::serve() {
            Ok(port) => println!("crust: devtools listening on 127.0.0.1:{port}"),
            Err(e) => eprintln!("crust: could not open the devtools port: {e}"),
        }
    }
    let first = NewWindow { id: window::next_id(), options, app: app.into_widget() };
    let mut runner = Runner { windows: Vec::new(), pending: vec![first], modifiers: ModifiersState::empty() };
    event_loop.run_app(&mut runner).expect("crust: event loop terminated with an error");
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

/// Used until the display's refresh rate is known.
const DEFAULT_FRAME_INTERVAL: Duration = Duration::from_micros(16_667);

/// How long one frame lasts on a display running at `rate` hertz. Rates outside
/// 20–480 Hz are treated as bad readings and clamped.
fn frame_interval(rate: f32) -> Duration {
    Duration::from_secs_f32(1.0 / rate.clamp(20.0, 480.0))
}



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

/// One window: its OS window, its widget tree and how it is drawn.
struct WindowState {
    id: WindowId,
    options: WindowOptions,
    /// `None` between suspend and resume on Android.
    window: Option<Arc<Window>>,
    /// The CPU backend's pixel buffer; `None` when the GPU backend draws.
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
    canvas: Option<Canvas>,
    pipeline: Pipeline,
    scale: f32,
    cursor: MouseCursor,
    title: Option<String>,
    touch: Option<TouchTrack>,
    keyboard_shown: bool,
    last_safe_area: Option<EdgeInsets>,
    /// Something painted in the last frame asked for another frame.
    animating: bool,
    /// One frame of this window's display, from its refresh rate.
    frame_interval: Duration,
    last_frame: Option<Instant>,
    #[cfg(feature = "gpu")]
    gpu: Option<crate::gpu::GpuBackend>,
    #[cfg(feature = "gpu")]
    gpu_unavailable: bool,
}

struct Runner {
    windows: Vec<WindowState>,
    /// Windows asked for but not created yet (the event loop creates them).
    pending: Vec<NewWindow>,
    modifiers: ModifiersState,
}

impl WindowState {
    fn new(id: WindowId, options: WindowOptions, app: crate::framework::Widget) -> WindowState {
        WindowState {
            id,
            options,
            window: None,
            surface: None,
            canvas: None,
            pipeline: Pipeline::new(app),
            scale: 1.0,
            cursor: MouseCursor::Basic,
            title: None,
            touch: None,
            keyboard_shown: false,
            last_safe_area: None,
            animating: false,
            frame_interval: DEFAULT_FRAME_INTERVAL,
            last_frame: None,
            #[cfg(feature = "gpu")]
            gpu: None,
            #[cfg(feature = "gpu")]
            gpu_unavailable: false,
        }
    }

    fn request_redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// Matches this window's frame pacing to the screen it is on, so a 120 Hz
    /// display is driven at 120 Hz rather than a hard-coded 60.
    fn update_refresh_rate(&mut self) {
        if let Some(window) = &self.window {
            let rate = window::refresh_rate(window);
            self.frame_interval = frame_interval(rate);
            self.pipeline.set_refresh_rate(rate);
        }
    }

    /// When the next animation frame is due.
    fn next_frame(&self) -> Option<Instant> {
        if !self.animating || self.window.is_none() {
            return None;
        }
        Some(match self.last_frame {
            Some(last) => last + self.frame_interval,
            None => Instant::now(),
        })
    }

    fn draw_frame(&mut self) {
        let safe_area = self.safe_area();
        let Some(window) = self.window.clone() else { return };
        let physical = window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(physical.width), NonZeroU32::new(physical.height)) else {
            return;
        };
        self.scale = window.scale_factor() as f32;
        self.last_frame = Some(Instant::now());
        let logical = Size::new(physical.width as f32 / self.scale, physical.height as f32 / self.scale);
        if let Some(padding) = safe_area {
            self.pipeline.set_safe_area(padding);
        }
        let id = self.id;
        window::with_current(id, || self.pipeline.update(logical, self.scale));

        let title = self.pipeline.window_title();
        if title.is_some() && title != self.title {
            window.set_title(title.as_deref().unwrap_or_default());
            self.title = title;
        }

        #[cfg(feature = "gpu")]
        {
            self.start_gpu(w.get(), h.get());
            if self.gpu.is_some() {
                window::with_current(id, || self.draw_frame_gpu(w.get(), h.get()));
                return;
            }
        }

        let mut canvas = match self.canvas.take() {
            Some(c) if c.physical_size() == (w.get(), h.get()) && c.scale() == self.scale => c,
            _ => Canvas::new(w.get(), h.get(), self.scale),
        };
        window::with_current(id, || self.pipeline.paint(&mut canvas));
        self.animating = crate::runtime::take_animation_request();
        if let Some(surface) = self.surface.as_mut() {
            if surface.resize(w, h).is_ok() {
                if let Ok(mut buffer) = surface.buffer_mut() {
                    for (dst, px) in buffer.iter_mut().zip(canvas.pixels().as_chunks::<4>().0) {
                        *dst = 0xFF00_0000 | ((px[0] as u32) << 16) | ((px[1] as u32) << 8) | px[2] as u32;
                    }
                    let _ = buffer.present();
                }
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
        let Some(window) = self.window.clone() else { return };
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
        if self.surface.is_some() {
            return;
        }
        let Some(window) = self.window.clone() else { return };
        match softbuffer::Context::new(window.clone())
            .and_then(|context| softbuffer::Surface::new(&context, window.clone()))
        {
            Ok(s) => self.surface = Some(s),
            Err(e) => eprintln!("crust: could not create a drawing surface: {e}"),
        }
    }

    /// System UI insets in logical pixels (Android: derived from the content rect,
    /// which excludes the status and navigation bars).
    #[cfg(target_os = "android")]
    fn safe_area(&self) -> Option<EdgeInsets> {
        let window = self.window.as_ref()?;
        let size = window.inner_size();
        let scale = window.scale_factor() as f32;
        let r = crate::android::app().content_rect();
        if r.right <= r.left || r.bottom <= r.top {
            return None;
        }
        let px = |v: i32| v.max(0) as f32 / scale;
        Some(EdgeInsets::from_ltrb(
            px(r.left),
            px(r.top),
            px(size.width as i32 - r.right),
            px(size.height as i32 - r.bottom),
        ))
    }

    #[cfg(not(target_os = "android"))]
    fn safe_area(&self) -> Option<EdgeInsets> {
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
        if let Some(window) = &self.window {
            window.set_cursor(match cursor {
                MouseCursor::Click => CursorIcon::Pointer,
                MouseCursor::Text => CursorIcon::Text,
                MouseCursor::Forbidden => CursorIcon::NotAllowed,
                MouseCursor::Grab => CursorIcon::Grab,
                MouseCursor::Basic | MouseCursor::Defer => CursorIcon::Default,
            });
        }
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

impl Runner {
    fn index_of(&self, winit_id: WinitWindowId) -> Option<usize> {
        self.windows.iter().position(|s| s.window.as_ref().map(|w| w.id()) == Some(winit_id))
    }

    /// Creates the windows the app asked for, and closes the ones it dropped.
    fn process_requests(&mut self, event_loop: &ActiveEventLoop) {
        for request in window::take_requests() {
            match request {
                Request::Create(new) => self.pending.push(*new),
                Request::Close(id) => self.close_window(event_loop, id, false),
            }
        }
        if self.pending.is_empty() {
            return;
        }
        for new in std::mem::take(&mut self.pending) {
            self.open_window(event_loop, new);
        }
    }

    /// Opens a brand new window for `new`.
    fn open_window(&mut self, event_loop: &ActiveEventLoop, new: NewWindow) {
        let state = WindowState::new(new.id, new.options.clone(), new.app);
        self.windows.push(state);
        self.attach_window(event_loop, new.id);
    }

    /// Gives a window state a real OS window: at startup, and again after
    /// Android destroys it while the app is in the background.
    fn attach_window(&mut self, event_loop: &ActiveEventLoop, id: WindowId) {
        let Some(index) = self.windows.iter().position(|s| s.id == id) else { return };
        let options = self.windows[index].options.clone();
        let mut attributes = Window::default_attributes()
            .with_title(options.title.clone())
            .with_inner_size(LogicalSize::new(options.width as f64, options.height as f64))
            .with_resizable(options.resizable)
            .with_visible(!options.hidden_at_launch)
            .with_decorations(options.decorations)
            .with_maximized(options.maximized)
            .with_window_icon(window_icon());
        if let Some(min) = options.minimum_size {
            attributes = attributes.with_min_inner_size(LogicalSize::new(min.width as f64, min.height as f64));
        }
        if let Some(max) = options.maximum_size {
            attributes = attributes.with_max_inner_size(LogicalSize::new(max.width as f64, max.height as f64));
        }
        if let Some(position) = options.position {
            attributes = attributes.with_position(LogicalPosition::new(position.dx as f64, position.dy as f64));
        }
        if options.fullscreen {
            attributes = attributes.with_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
        }
        if options.always_on_top {
            attributes = attributes.with_window_level(winit::window::WindowLevel::AlwaysOnTop);
        }
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(e) => {
                eprintln!("crust: could not open a window: {e}");
                return;
            }
        };
        window.request_redraw();
        // The app may have been suspended for minutes; don't let animations
        // see that as one enormous frame.
        crate::animation::reset_clock();

        let state = &mut self.windows[index];
        state.window = Some(window.clone());
        state.update_refresh_rate();
        #[cfg(feature = "gpu")]
        {
            state.gpu_unavailable = false;
        }
        if !wants_gpu() {
            state.create_cpu_surface();
        }
        window::register(id, window, options.arguments.clone());
        if options.center {
            WindowController::from_id(id).center();
        }
    }

    /// Closes a window; `from_os` means the user clicked the close button.
    fn close_window(&mut self, event_loop: &ActiveEventLoop, id: WindowId, from_os: bool) {
        if from_os && !window::may_close(id) {
            return;
        }
        if let Some(index) = self.windows.iter().position(|s| s.id == id) {
            self.windows.remove(index);
            window::unregister(id);
        }
        if self.windows.is_empty() && self.pending.is_empty() {
            event_loop.exit();
        }
    }

    /// Runs woken futures and redraws the windows whose state changed.
    fn run_futures(&mut self) {
        crate::runtime::poll_ready();
        // `needs_frame` is per window, but state can change in any of them.
        for state in &mut self.windows {
            if state.pipeline.needs_frame() {
                state.request_redraw();
            }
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

impl ApplicationHandler<()> for Runner {
    fn user_event(&mut self, event_loop: &ActiveEventLoop, _event: ()) {
        self.process_requests(event_loop);
        self.run_futures();
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        if let StartCause::ResumeTimeReached { .. } = cause {
            let now = Instant::now();
            for state in &self.windows {
                if state.next_frame().map(|at| at <= now).unwrap_or(false) {
                    state.request_redraw();
                }
            }
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // On Android the native window is destroyed while the app is in the
        // background, so each window's surface is recreated on every resume.
        let orphaned: Vec<WindowId> = self.windows.iter().filter(|s| s.window.is_none()).map(|s| s.id).collect();
        for id in orphaned {
            self.attach_window(event_loop, id);
        }
        self.process_requests(event_loop);
    }

    /// The content rect can change without a window event (status bar shown,
    /// rotation), so check it after every batch of events.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // A callback may have asked for another window, and futures may have
        // been woken by the events just handled.
        self.process_requests(event_loop);
        self.run_futures();

        // A tool sent a command over the control port. The commands run on the
        // UI thread, as part of a frame, so an idle app has to draw one to
        // answer.
        if crate::devtools::has_pending_commands() {
            for state in &mut self.windows {
                state.request_redraw();
            }
        }

        // Wake up for the next animation frame of whichever window needs one
        // first; the interval comes from that window's display.
        let next = self.windows.iter().filter_map(|s| s.next_frame()).min();
        event_loop.set_control_flow(match next {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });

        for state in &mut self.windows {
            if let Some(padding) = state.safe_area() {
                if Some(padding) != state.last_safe_area {
                    state.last_safe_area = Some(padding);
                    state.request_redraw();
                }
            }
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        // Android destroys the native window while the app is in the background;
        // the widget trees stay alive, only the surfaces go.
        for state in &mut self.windows {
            #[cfg(feature = "gpu")]
            {
                state.gpu = None;
            }
            state.window = None;
            state.surface = None;
            state.canvas = None;
            window::unregister(state.id);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, winit_id: WinitWindowId, event: WindowEvent) {
        // Modifier keys belong to the app, not to one window.
        if let WindowEvent::ModifiersChanged(m) = &event {
            self.modifiers = m.state();
            return;
        }
        let Some(index) = self.index_of(winit_id) else { return };
        let id = self.windows[index].id;
        let mut redraw = false;
        let mut close = false;
        let modifiers = self.modifiers;
        let key = match &event {
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                Some(self.key_event(event))
            }
            _ => None,
        };

        window::with_current(id, || {
            let state = &mut self.windows[index];
            match event {
                WindowEvent::CloseRequested => close = true,
                WindowEvent::Resized(_) => {
                    state.update_refresh_rate();
                    redraw = true;
                }
                WindowEvent::ScaleFactorChanged { .. } | WindowEvent::Moved(_) => {
                    state.update_refresh_rate();
                    redraw = true;
                }
                WindowEvent::RedrawRequested => state.draw_frame(),
                WindowEvent::CursorMoved { position, .. } => {
                    let pos = Offset::new(position.x as f32 / state.scale, position.y as f32 / state.scale);
                    state.pipeline.pointer_move(Some(pos));
                }
                WindowEvent::CursorLeft { .. } => state.pipeline.pointer_move(None),
                WindowEvent::MouseInput { state: button_state, button: MouseButton::Left, .. } => {
                    if let Some(pos) = state.pipeline.cursor_position() {
                        match button_state {
                            ElementState::Pressed => state.pipeline.pointer_down(pos),
                            ElementState::Released => state.pipeline.pointer_up(pos),
                        }
                    }
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    if let Some(pos) = state.pipeline.cursor_position() {
                        let mut d = match delta {
                            MouseScrollDelta::LineDelta(x, y) => Offset::new(-x * 48.0, -y * 48.0),
                            MouseScrollDelta::PixelDelta(p) => {
                                Offset::new(-(p.x as f32) / state.scale, -(p.y as f32) / state.scale)
                            }
                        };
                        // Shift + wheel scrolls sideways.
                        if modifiers.shift_key() && d.dx == 0.0 {
                            d = Offset::new(d.dy, 0.0);
                        }
                        state.pipeline.scroll(pos, d);
                    }
                }
                WindowEvent::Touch(touch) => {
                    let pos =
                        Offset::new(touch.location.x as f32 / state.scale, touch.location.y as f32 / state.scale);
                    state.handle_touch(touch.id, touch.phase, pos);
                }
                WindowEvent::KeyboardInput { .. } => {
                    if let Some(ev) = key {
                        if ev.key == LogicalKey::Back {
                            // The system back gesture closes the window when
                            // nothing inside it can go back.
                            close = !state.pipeline.back();
                        } else {
                            state.pipeline.key(&ev);
                        }
                    }
                }
                _ => {}
            }
            state.sync_cursor();
            state.sync_soft_keyboard();
            if redraw || state.pipeline.needs_frame() {
                state.request_redraw();
            }
        });

        if close {
            self.close_window(event_loop, id, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_paced_by_the_display() {
        // A 120 Hz screen gets twice the frames of a 60 Hz one.
        assert_eq!(frame_interval(60.0).as_micros(), 16_666);
        assert_eq!(frame_interval(120.0).as_micros(), 8_333);
        assert_eq!(frame_interval(144.0).as_micros(), 6_944);
        // Nonsense readings fall back to a sane range.
        assert_eq!(frame_interval(0.0), frame_interval(20.0));
        assert_eq!(frame_interval(5000.0), frame_interval(480.0));
    }
}
