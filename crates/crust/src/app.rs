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
use std::time::Duration;
use web_time::Instant;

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

/// What can wake the event loop from outside a window event: a future that
/// finished, or the platform's assistive technology asking about the app.
#[derive(Debug)]
pub(crate) enum UserEvent {
    /// Something off the UI thread has work for it.
    Wake,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    Accessibility(accesskit_winit::Event),
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl From<accesskit_winit::Event> for UserEvent {
    fn from(event: accesskit_winit::Event) -> UserEvent {
        UserEvent::Accessibility(event)
    }
}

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
    let trace_start = Instant::now();
    let trace = std::env::var_os("CRUST_TRACE_STARTUP").is_some();
    macro_rules! mark {
        ($what:expr) => {
            if trace {
                eprintln!("[startup] {} at {:.1} ms", $what, trace_start.elapsed().as_secs_f64() * 1000.0);
            }
        };
    }
    mark!("entered run_app");
    warm_up_accessibility();
    #[cfg(target_os = "android")]
    let event_loop = {
        use winit::platform::android::EventLoopBuilderExtAndroid;
        EventLoop::<UserEvent>::with_user_event()
            .with_android_app(crate::android::app())
            .build()
            .expect("crust: failed to create the event loop")
    };
    #[cfg(not(target_os = "android"))]
    let event_loop =
        EventLoop::<UserEvent>::with_user_event().build().expect("crust: failed to create the event loop");
    event_loop.set_control_flow(ControlFlow::Wait);
    // Futures woken on other threads (network, timers, dialogs) wake the event loop.
    let proxy = Mutex::new(event_loop.create_proxy());
    crate::runtime::set_event_loop_waker(move || {
        let _ = proxy.lock().unwrap().send_event(UserEvent::Wake);
    });
    // `crust run` sets this, so tools can drive the app while it runs. A debug
    // build on a phone always opens the port: there is no environment to set
    // there, and `crust run -d <device>` forwards it with `adb forward`.
    // A reload hands the app what the last run kept; see `State::save`.
    if let Some(path) = std::env::var_os("CRUST_RESTORE") {
        match std::fs::read_to_string(&path).ok().and_then(|text| serde_json::from_str(&text).ok()) {
            Some(saved) => crate::framework::restore_state(saved),
            None => eprintln!("crust: could not read the state to restore from {path:?}"),
        }
    }
    let devtools_wanted = std::env::var_os("CRUST_DEVTOOLS").is_some()
        || (cfg!(target_os = "android") && cfg!(debug_assertions));
    if devtools_wanted {
        match crate::devtools::serve() {
            Ok(port) => println!("crust: devtools listening on 127.0.0.1:{port}"),
            Err(e) => eprintln!("crust: could not open the devtools port: {e}"),
        }
    }
    mark!("event loop ready");
    let first = NewWindow { id: window::next_id(), options, app: app.into_widget() };
    #[allow(unused_mut)]
    let mut runner = Runner {
        windows: Vec::new(),
        pending: vec![first],
        modifiers: ModifiersState::empty(),
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        proxy: event_loop.create_proxy(),
    };
    // A browser tab cannot be blocked, so there the loop is handed to the page
    // and `run_app` returns at once.
    #[cfg(target_family = "wasm")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn_app(runner);
    }
    #[cfg(not(target_family = "wasm"))]
    event_loop.run_app(&mut runner).expect("crust: event loop terminated with an error");
}

/// Starts loading the platform's accessibility stack in the background.
///
/// Windows loads it the first time anything touches it, and that takes about
/// as long as everything else at startup put together. Nothing here waits for
/// it: the window, the first build and the first frame carry on while it loads,
/// and the adapter that needs it is created afterwards.
#[cfg(windows)]
fn warm_up_accessibility() {
    std::thread::Builder::new()
        .name("crust-a11y-warmup".into())
        .spawn(|| {
            use windows_sys::Win32::UI::Accessibility::{UiaLookupId, AutomationIdentifierType_Property};
            // The cheapest call that makes Windows load and start UI Automation.
            // It is process-wide, so the adapter created on the UI thread a few
            // milliseconds later finds it ready.
            const CONTROL_TYPE_PROPERTY: windows_sys::core::GUID = windows_sys::core::GUID::from_u128(
                0x673f_9e1f_36d9_4cc3_adcb_af28_3c4f_ad09,
            );
            unsafe { UiaLookupId(AutomationIdentifierType_Property, &CONTROL_TYPE_PROPERTY) };
        })
        .ok();
}

#[cfg(not(windows))]
fn warm_up_accessibility() {}

/// Prints how far into startup something happened. Set `CRUST_TRACE_STARTUP`
/// to see where an app's first frame goes.
fn startup_mark(what: &str) {
    use std::sync::OnceLock;
    static START: OnceLock<Instant> = OnceLock::new();
    if std::env::var_os("CRUST_TRACE_STARTUP").is_none() {
        return;
    }
    let start = START.get_or_init(Instant::now);
    eprintln!("[startup] {what} at {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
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
    /// Whether a frame has ever reached this window.
    painted_once: bool,
    /// Whether the window has been put on screen yet.
    shown: bool,
    /// One frame of this window's display, from its refresh rate.
    frame_interval: Duration,
    last_frame: Option<Instant>,
    /// When the next frame is due, kept on the display's own grid rather than
    /// counted from when the last frame happened to start.
    next_deadline: Option<Instant>,
    /// Tells the platform's screen readers what is on this window. `None` until
    /// the window exists; it does nothing until something asks it to.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    accessibility: Option<accesskit_winit::Adapter>,
    /// Why the last attempt at a drawing surface failed, reported once if the
    /// window never gets one.
    surface_error: Option<String>,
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
    /// Used to hand the platform's accessibility questions to the UI thread.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    proxy: winit::event_loop::EventLoopProxy<UserEvent>,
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
            painted_once: false,
            shown: false,
            frame_interval: DEFAULT_FRAME_INTERVAL,
            last_frame: None,
            next_deadline: None,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            accessibility: None,
            surface_error: None,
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

    /// Sends the description of the frame just painted to the platform, so a
    /// screen reader reads what is on the screen now. Does nothing while no
    /// assistive technology is listening.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    fn publish_semantics(&mut self) {
        if !crate::semantics::enabled() {
            return;
        }
        let title = self.title.clone().unwrap_or_else(|| self.options.title.clone());
        if let Some(adapter) = self.accessibility.as_mut() {
            adapter.update_if_active(|| {
                crate::a11y::tree_update(&title).unwrap_or_else(|| crate::a11y::empty_update(&title))
            });
        }
    }

    /// Shows the window once it has something in it. Does nothing on a window
    /// the app asked to keep hidden, or after the first time.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    fn show_when_ready(&mut self) {
        if self.shown || self.options.hidden_at_launch {
            return;
        }
        self.shown = true;
        if let Some(window) = &self.window {
            window.set_visible(true);
            startup_mark("window shown, with the first frame in it");
        }
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    fn show_when_ready(&mut self) {}

    /// Gives the canvas the whole page, and keeps it that way.
    #[cfg(target_family = "wasm")]
    fn follow_page_size(&mut self) {
        let (Some(window), Some((width, height))) = (self.window.as_ref(), crate::web::page_size()) else {
            return;
        };
        let wanted = LogicalSize::new(width, height);
        let current = window.inner_size().to_logical::<f64>(window.scale_factor());
        if (current.width - width).abs() < 1.0 && (current.height - height).abs() < 1.0 {
            return;
        }
        let _ = window.request_inner_size(wanted);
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

    /// Whether this window has a frame to draw: something changed, or an
    /// animation is running.
    fn wants_frame(&mut self) -> bool {
        self.window.is_some() && (self.pipeline.needs_frame() || self.animating)
    }

    /// When the next frame may be drawn.
    ///
    /// Never sooner than one frame of this window's display after the last one:
    /// a 60 Hz screen cannot show more than 60 frames a second, and drawing
    /// them anyway only spends battery.
    fn next_frame(&mut self) -> Option<Instant> {
        if !self.wants_frame() {
            return None;
        }
        Some(self.next_deadline.unwrap_or_else(Instant::now))
    }

    fn draw_frame(&mut self) {
        self.paint_frame();
        // However the frame was drawn — on the GPU or the CPU — the window can
        // now be shown with something in it.
        self.show_when_ready();
        // The frame that was just painted described itself on the way past;
        // hand that description to the platform.
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        self.publish_semantics();
    }

    fn paint_frame(&mut self) {
        // A browser window can be resized without telling the canvas, so the
        // canvas is kept the size of the page.
        #[cfg(target_family = "wasm")]
        self.follow_page_size();
        let safe_area = self.safe_area();
        let Some(window) = self.window.clone() else { return };
        let reported = window.inner_size();
        // How many real pixels a frame is rasterised into. A phone reports 3,
        // which is nine times the work of 1 — and this renderer does that work
        // on the CPU, for the whole surface, every frame. Capping it is the
        // difference between a page that scrolls and one that does not; the
        // browser scales the result back up, and at these sizes almost nobody
        // can tell. See [`crate::set_max_pixel_ratio`].
        let reported_scale = window.scale_factor() as f32;
        let scale = reported_scale.min(crate::max_pixel_ratio()).max(0.1);
        let physical = if scale < reported_scale {
            let factor = scale / reported_scale;
            winit::dpi::PhysicalSize::new(
                ((reported.width as f32 * factor).round() as u32).max(1),
                ((reported.height as f32 * factor).round() as u32).max(1),
            )
        } else {
            reported
        };
        let (Some(w), Some(h)) = (NonZeroU32::new(physical.width), NonZeroU32::new(physical.height)) else {
            return;
        };
        self.scale = scale;
        let now = Instant::now();
        self.last_frame = Some(now);
        // Frames are due on a fixed grid: one that took a moment longer than
        // its share does not push the next one back, so sixty frames a second
        // really are sixty and not fifty-nine.
        self.next_deadline = Some(match self.next_deadline {
            Some(previous) if previous + self.frame_interval > now => previous + self.frame_interval,
            // Behind by a frame or more (or just back from being idle): start
            // the grid again from here rather than trying to catch up.
            _ => now + self.frame_interval,
        });
        let logical = Size::new(physical.width as f32 / self.scale, physical.height as f32 / self.scale);
        if let Some(padding) = safe_area {
            self.pipeline.set_safe_area(padding);
        }
        let id = self.id;
        startup_mark("frame: building");
        let changed = window::with_current(id, || self.pipeline.update(logical, self.scale));
        startup_mark("frame: built");
        // Whether anything is still animating is decided here, before the
        // frame is given up on: an app whose last animation has stopped has to
        // notice, or it goes on asking for frames it does not draw and never
        // lets the thread sleep.
        self.animating = crate::runtime::take_animation_request();
        // Nothing changed and the window already has a frame on it: there is
        // nothing to draw. An animation nobody is watching costs this much.
        if !changed && self.painted_once {
            return;
        }
        self.painted_once = true;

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
        // Painting can ask for another frame too, for whatever it drew.
        self.animating |= crate::runtime::take_animation_request();
        // A phone's window, and a page's canvas, take the frame as it is, with
        // no conversion.
        #[cfg(any(target_os = "android", target_family = "wasm"))]
        {
            #[cfg(target_os = "android")]
            let presented = crate::android::present(&window, canvas.pixels(), w.get(), h.get());
            #[cfg(target_family = "wasm")]
            let presented = crate::web::present(&window, canvas.pixels(), w.get(), h.get());
            if presented {
                self.canvas = Some(canvas);
                startup_mark("frame: painted");
                return;
            }
        }
        // On a phone the window exists before the surface behind it does, so
        // the first attempt can come too early; try again while drawing.
        if self.surface.is_none() {
            self.create_cpu_surface();
        }
        if self.surface.is_none() {
            if let Some(error) = self.surface_error.take() {
                eprintln!("crust: could not create a drawing surface: {error}");
            }
        }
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
        startup_mark("frame: painted");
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
        self.animating |= crate::runtime::take_animation_request();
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
            // Not an error yet: on Android the window is handed over in
            // stages, and the next frame usually succeeds. Only a surface that
            // never arrives is a problem, and then nothing is drawn to see.
            Err(e) => self.surface_error = Some(e.to_string()),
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

    /// Offers the platform's input method while a text field has focus: the
    /// on-screen keyboard on a phone, the composition window on a desktop.
    fn sync_soft_keyboard(&mut self) {
        // Only text asks for a keyboard; a focused button does not.
        let focused = self.pipeline.wants_input_method();
        if focused == self.keyboard_shown {
            return;
        }
        self.keyboard_shown = focused;
        #[cfg(target_os = "android")]
        {
            crate::android::set_input_method(focused);
        }
        #[cfg(not(target_os = "android"))]
        if let Some(window) = &self.window {
            window.set_ime_allowed(focused);
            if focused {
                // Where the composition window should appear.
                if let Some(position) = self.pipeline.cursor_position() {
                    window.set_ime_cursor_area(
                        LogicalPosition::new(position.dx as f64, position.dy as f64),
                        LogicalSize::new(1.0, 24.0),
                    );
                }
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
        // The window is made hidden and shown once it has a frame in it: a
        // window that appears blank and fills in a moment later looks broken,
        // and a screen reader has to be told about a window before it is shown
        // anyway.
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            attributes = attributes.with_visible(false);
        }
        // In a browser the window is a canvas, put into the page and sized to
        // fill it.
        #[cfg(target_family = "wasm")]
        {
            use winit::platform::web::WindowAttributesExtWebSys;
            attributes = attributes.with_append(true);
        }
        startup_mark("creating the window");
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(e) => {
                eprintln!("crust: could not open a window: {e}");
                return;
            }
        };
        startup_mark("window created");
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let adapter = {
            accesskit_winit::Adapter::with_event_loop_proxy(event_loop, &window, self.proxy.clone())
        };
        // The app may have been suspended for minutes; don't let animations
        // see that as one enormous frame.
        crate::animation::reset_clock();

        startup_mark("accessibility ready");
        let state = &mut self.windows[index];
        state.window = Some(window.clone());
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            state.accessibility = Some(adapter);
        }
        state.update_refresh_rate();
        #[cfg(feature = "gpu")]
        {
            state.gpu_unavailable = false;
        }
        // Not on the web. The software surface takes the page's canvas and
        // transfers its control to an offscreen context, after which nothing
        // can ask that canvas for a 2D context again — including
        // `web::present`, which writes a frame straight into it and is the
        // faster path by a distance. Claimed here, that path could never run;
        // the draw loop creates this surface lazily if the fast one fails, so
        // nothing is lost by waiting.
        #[cfg(not(target_family = "wasm"))]
        if !wants_gpu() {
            state.create_cpu_surface();
        }
        window::register(id, window, options.arguments.clone());
        if options.center {
            WindowController::from_id(id).center();
        }
        // A window that is not on screen yet is not asked to redraw, so the
        // first frame is drawn here; the window is shown once it holds it.
        if let Some(state) = self.windows.get_mut(index) {
            state.draw_frame();
        }
    }

    /// Hands the platform's accessibility questions to the right window.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    fn accessibility_event(&mut self, event: accesskit_winit::Event) {
        use accesskit_winit::WindowEvent as A11yEvent;
        let Some(index) = self.index_of(event.window_id) else { return };
        match event.window_event {
            // Something (a screen reader, an automation tool) wants to know
            // what is on the screen. From now on, frames describe themselves.
            A11yEvent::InitialTreeRequested => {
                crate::semantics::set_enabled(true);
                self.windows[index].request_redraw();
            }
            A11yEvent::ActionRequested(request) => {
                let id = self.windows[index].id;
                let acted = window::with_current(id, || crate::a11y::perform(&request));
                if acted {
                    self.windows[index].request_redraw();
                }
            }
            A11yEvent::AccessibilityDeactivated => crate::semantics::set_enabled(false),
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

    /// Applies what the Android keyboard did since the last frame to whichever
    /// text field has focus.
    #[cfg(target_os = "android")]
    fn apply_ime_events(&mut self) {
        let events = crate::android::take_ime_events();
        if events.is_empty() {
            return;
        }
        for state in &mut self.windows {
            let id = state.id;
            let mut acted = false;
            for event in &events {
                acted |= window::with_current(id, || state.pipeline.ime(event));
            }
            if acted {
                state.request_redraw();
            }
        }
    }

    /// Runs woken futures and redraws the windows whose state changed.
    fn run_futures(&mut self) {
        // No timer thread in a browser: the frame loop keeps that clock.
        #[cfg(target_family = "wasm")]
        crate::runtime::poll_timers();
        crate::runtime::poll_ready();
        // Whether that woke anything is decided when the loop is about to
        // wait, together with the display's own pace.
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

impl ApplicationHandler<UserEvent> for Runner {
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Wake => {}
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            UserEvent::Accessibility(event) => self.accessibility_event(event),
        }
        self.process_requests(event_loop);
        self.run_futures();
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        if let StartCause::ResumeTimeReached { .. } = cause {
            let now = Instant::now();
            for state in &mut self.windows {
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
        #[cfg(target_os = "android")]
        self.apply_ime_events();

        // A tool sent a command over the control port. The commands run on the
        // UI thread, as part of a frame, so an idle app has to draw one to
        // answer.
        if crate::devtools::has_pending_commands() {
            for state in &mut self.windows {
                state.request_redraw();
            }
        }

        // Draw the windows whose next frame is due, and sleep until the next
        // one is. Frames are paced by the display: asking for them faster only
        // spends work nobody sees.
        let now = Instant::now();
        let mut next: Option<Instant> = None;
        for state in &mut self.windows {
            // In a browser the page keeps the clock: asking for a frame puts
            // the app on the next one the browser draws. Pacing it with a timer
            // of our own only lands between them — and costs a third of them.
            #[cfg(target_family = "wasm")]
            if state.wants_frame() {
                state.request_redraw();
            }
            #[cfg(not(target_family = "wasm"))]
            match state.next_frame() {
                Some(at) if at <= now => state.request_redraw(),
                Some(at) => next = Some(next.map_or(at, |soonest: Instant| soonest.min(at))),
                None => {}
            }
        }
        let _ = now;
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
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            // The platform adapter watches for focus and resizes of its window.
            let state = &mut self.windows[index];
            if let (Some(adapter), Some(window)) = (state.accessibility.as_mut(), state.window.clone()) {
                adapter.process_event(&window, &event);
            }
        }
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
                // A Chinese, Japanese or Korean input method (or any other
                // that composes) works through these.
                WindowEvent::Ime(ime) => {
                    use winit::event::Ime;
                    let event = match ime {
                        Ime::Preedit(text, cursor) => Some(crate::input::ImeEvent::Compose {
                            text: text.clone(),
                            // winit gives byte offsets into the preedit; the
                            // caret goes after it unless it says otherwise.
                            cursor: cursor.map(|_| 1).unwrap_or(1),
                        }),
                        Ime::Commit(text) => Some(crate::input::ImeEvent::Commit(text.clone())),
                        Ime::Disabled => Some(crate::input::ImeEvent::Finish),
                        Ime::Enabled => None,
                    };
                    if let Some(event) = event {
                        redraw |= state.pipeline.ime(&event);
                    }
                }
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
