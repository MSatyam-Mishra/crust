//! Multiple windows on desktop, like the `desktop_multi_window` and
//! `window_manager` packages rolled into one.
//!
//! ```ignore
//! // Open a second window with its own widget tree.
//! let editor = WindowController::create(
//!     WindowOptions::new().title("Editor").size(900.0, 600.0),
//!     EditorPage { document: document.clone() },
//! );
//! editor.center();
//! ```
//!
//! Every window runs on the same thread and the same event loop, so windows
//! share state directly — no engines, isolates or method channels needed to
//! pass a value from one window to another. [`WindowChannel`] is there anyway,
//! for code that prefers messages to shared state.
//!
//! Windows are a desktop feature (Windows, macOS, Linux, ChromeOS). On Android
//! the app always has exactly one window, and [`WindowController::create`]
//! reports that instead of opening one.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use serde_json::Value;
use winit::window::Window;

use crate::framework::{IntoWidget, Widget};
use crate::geometry::{Offset, Size};

/// Identifies a window for its whole lifetime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WindowId(pub u64);

impl std::fmt::Display for WindowId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "window {}", self.0)
    }
}

/// How a window looks when it opens.
#[derive(Clone, Debug)]
pub struct WindowOptions {
    pub title: String,
    pub width: f32,
    pub height: f32,
    pub resizable: bool,
    /// Open the window without showing it (`hiddenAtLaunch`), so it can be
    /// positioned first and shown with [`WindowController::show`].
    pub hidden_at_launch: bool,
    /// Place the window in the middle of the screen.
    pub center: bool,
    pub always_on_top: bool,
    /// Draw the system title bar and borders.
    pub decorations: bool,
    pub maximized: bool,
    pub fullscreen: bool,
    pub minimum_size: Option<Size>,
    pub maximum_size: Option<Size>,
    pub position: Option<Offset>,
    /// Anything the window wants to know about itself; read back with
    /// [`WindowController::arguments`].
    pub arguments: String,
}

impl Default for WindowOptions {
    fn default() -> Self {
        WindowOptions {
            title: "Crust App".into(),
            width: 420.0,
            height: 760.0,
            resizable: true,
            hidden_at_launch: false,
            center: false,
            always_on_top: false,
            decorations: true,
            maximized: false,
            fullscreen: false,
            minimum_size: None,
            maximum_size: None,
            position: None,
            arguments: String::new(),
        }
    }
}

macro_rules! option_setters {
    ($($name:ident: $ty:ty => $conv:expr;)*) => {
        $(
            pub fn $name(mut self, value: $ty) -> Self {
                self.$name = $conv(value);
                self
            }
        )*
    };
}

impl WindowOptions {
    pub fn new() -> Self {
        Self::default()
    }

    option_setters! {
        resizable: bool => std::convert::identity;
        hidden_at_launch: bool => std::convert::identity;
        center: bool => std::convert::identity;
        always_on_top: bool => std::convert::identity;
        decorations: bool => std::convert::identity;
        maximized: bool => std::convert::identity;
        fullscreen: bool => std::convert::identity;
        minimum_size: Size => Some;
        maximum_size: Size => Some;
        position: Offset => Some;
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    pub fn arguments(mut self, arguments: impl Into<String>) -> Self {
        self.arguments = arguments.into();
        self
    }
}

// ---------------------------------------------------------------------------
// The registry the runner and the app share
// ---------------------------------------------------------------------------

/// A window the app asked for, waiting for the event loop to create it.
pub(crate) struct NewWindow {
    pub id: WindowId,
    pub options: WindowOptions,
    pub app: Widget,
}

/// Work the event loop has to do, because only it can create and destroy windows.
pub(crate) enum Request {
    Create(Box<NewWindow>),
    Close(WindowId),
}

type Handler = Rc<dyn Fn(&str, Value) -> Result<Value, String>>;

#[derive(Default)]
struct Registry {
    requests: Vec<Request>,
    /// Live windows, in the order they were created.
    windows: Vec<(WindowId, Arc<Window>, String)>,
    current: Option<WindowId>,
    next_id: u64,
    channels: HashMap<(WindowId, String), Handler>,
    close_handlers: HashMap<WindowId, Rc<dyn Fn() -> bool>>,
    changed_listeners: Vec<Rc<dyn Fn()>>,
}

thread_local! {
    static REGISTRY: RefCell<Registry> = RefCell::new(Registry::default());
}

fn with_registry<R>(f: impl FnOnce(&mut Registry) -> R) -> R {
    REGISTRY.with(|r| f(&mut r.borrow_mut()))
}

pub(crate) fn take_requests() -> Vec<Request> {
    with_registry(|r| std::mem::take(&mut r.requests))
}

/// Called by the runner once a window exists.
pub(crate) fn register(id: WindowId, window: Arc<Window>, arguments: String) {
    with_registry(|r| r.windows.push((id, window, arguments)));
    notify_changed();
}

/// Called by the runner when a window is gone.
pub(crate) fn unregister(id: WindowId) {
    with_registry(|r| {
        r.windows.retain(|(other, _, _)| *other != id);
        r.channels.retain(|(owner, _), _| *owner != id);
        r.close_handlers.remove(&id);
    });
    notify_changed();
}

pub(crate) fn next_id() -> WindowId {
    with_registry(|r| {
        r.next_id += 1;
        WindowId(r.next_id)
    })
}

/// Whether the app still wants this window closed (`on_close_requested`).
pub(crate) fn may_close(id: WindowId) -> bool {
    let handler = with_registry(|r| r.close_handlers.get(&id).cloned());
    handler.map(|h| h()).unwrap_or(true)
}

fn notify_changed() {
    let listeners = with_registry(|r| r.changed_listeners.clone());
    for listener in listeners {
        listener();
    }
}

fn handle_of(id: WindowId) -> Option<Arc<Window>> {
    with_registry(|r| r.windows.iter().find(|(other, _, _)| *other == id).map(|(_, w, _)| w.clone()))
}

/// Runs `f` with the window marked as current (used by the runner).
pub(crate) fn with_current<R>(id: WindowId, f: impl FnOnce() -> R) -> R {
    let previous = with_registry(|r| r.current.replace(id));
    let result = f();
    with_registry(|r| r.current = previous);
    result
}

// ---------------------------------------------------------------------------
// WindowController
// ---------------------------------------------------------------------------

/// A handle to one window: create it, move it, show it, close it.
///
/// Handles are plain values; holding one does not keep the window open, and
/// calling a method on a window that has closed does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowController {
    id: WindowId,
}

impl WindowController {
    /// Opens another window running `app`, which has its own widget tree and
    /// its own state. The window appears on the next turn of the event loop.
    ///
    /// On Android this logs a warning and returns a handle to the one window.
    pub fn create<M>(options: WindowOptions, app: impl IntoWidget<M>) -> WindowController {
        if cfg!(target_os = "android") {
            eprintln!("crust: Android apps have a single window; WindowController::create was ignored");
            return WindowController::main();
        }
        let id = next_id();
        let request = Request::Create(Box::new(NewWindow { id, options, app: app.into_widget() }));
        with_registry(|r| r.requests.push(request));
        // The event loop may be idle; make sure it wakes up to create the window.
        crate::runtime::wake_event_loop();
        WindowController { id }
    }

    /// The window whose widget or callback is running right now.
    pub fn current() -> WindowController {
        let id = with_registry(|r| r.current.or_else(|| r.windows.first().map(|(id, _, _)| *id)));
        WindowController { id: id.unwrap_or(WindowId(1)) }
    }

    /// The first window the app opened.
    pub fn main() -> WindowController {
        let id = with_registry(|r| r.windows.first().map(|(id, _, _)| *id)).unwrap_or(WindowId(1));
        WindowController { id }
    }

    /// Every open window, oldest first.
    pub fn all() -> Vec<WindowController> {
        with_registry(|r| r.windows.iter().map(|(id, _, _)| WindowController { id: *id }).collect())
    }

    /// A handle to a window by id, whether or not it is still open.
    pub fn from_id(id: WindowId) -> WindowController {
        WindowController { id }
    }

    pub fn id(&self) -> WindowId {
        self.id
    }

    /// What [`WindowOptions::arguments`] was set to when the window was created.
    pub fn arguments(&self) -> String {
        with_registry(|r| {
            r.windows.iter().find(|(id, _, _)| *id == self.id).map(|(_, _, args)| args.clone()).unwrap_or_default()
        })
    }

    /// Whether the window is still open.
    pub fn is_open(&self) -> bool {
        handle_of(self.id).is_some()
    }

    fn with_window(&self, f: impl FnOnce(&Window)) {
        if let Some(window) = handle_of(self.id) {
            f(&window);
        }
    }

    /// Closes the window. Closing the last window quits the app.
    pub fn close(&self) {
        with_registry(|r| r.requests.push(Request::Close(self.id)));
        crate::runtime::wake_event_loop();
    }

    pub fn show(&self) {
        self.with_window(|w| {
            w.set_visible(true);
            w.focus_window();
        });
    }

    pub fn hide(&self) {
        self.with_window(|w| w.set_visible(false));
    }

    pub fn focus(&self) {
        self.with_window(|w| w.focus_window());
    }

    /// Moves the window to the middle of the screen it is on.
    pub fn center(&self) {
        self.with_window(|w| {
            let Some(monitor) = w.current_monitor().or_else(|| w.primary_monitor()) else { return };
            let screen = monitor.size();
            let size = w.outer_size();
            let position = monitor.position();
            let x = position.x + ((screen.width as i32 - size.width as i32) / 2).max(0);
            let y = position.y + ((screen.height as i32 - size.height as i32) / 2).max(0);
            w.set_outer_position(winit::dpi::PhysicalPosition::new(x, y));
        });
    }

    pub fn set_title(&self, title: impl AsRef<str>) {
        self.with_window(|w| w.set_title(title.as_ref()));
    }

    /// Resizes the window, in logical pixels.
    pub fn set_size(&self, width: f32, height: f32) {
        self.with_window(|w| {
            let _ = w.request_inner_size(winit::dpi::LogicalSize::new(width as f64, height as f64));
        });
    }

    /// Moves the window, in logical pixels relative to the desktop.
    pub fn set_position(&self, x: f32, y: f32) {
        self.with_window(|w| w.set_outer_position(winit::dpi::LogicalPosition::new(x as f64, y as f64)));
    }

    pub fn set_minimum_size(&self, size: Size) {
        self.with_window(|w| {
            w.set_min_inner_size(Some(winit::dpi::LogicalSize::new(size.width as f64, size.height as f64)))
        });
    }

    pub fn set_maximum_size(&self, size: Size) {
        self.with_window(|w| {
            w.set_max_inner_size(Some(winit::dpi::LogicalSize::new(size.width as f64, size.height as f64)))
        });
    }

    pub fn set_resizable(&self, resizable: bool) {
        self.with_window(|w| w.set_resizable(resizable));
    }

    pub fn set_always_on_top(&self, on_top: bool) {
        self.with_window(|w| {
            let level = if on_top { winit::window::WindowLevel::AlwaysOnTop } else { winit::window::WindowLevel::Normal };
            w.set_window_level(level);
        });
    }

    pub fn set_fullscreen(&self, fullscreen: bool) {
        self.with_window(|w| {
            w.set_fullscreen(fullscreen.then_some(winit::window::Fullscreen::Borderless(None)));
        });
    }

    pub fn set_maximized(&self, maximized: bool) {
        self.with_window(|w| w.set_maximized(maximized));
    }

    pub fn set_minimized(&self, minimized: bool) {
        self.with_window(|w| w.set_minimized(minimized));
    }

    /// Restores a minimized or maximized window.
    pub fn restore(&self) {
        self.with_window(|w| {
            w.set_minimized(false);
            w.set_maximized(false);
        });
    }

    pub fn set_decorations(&self, decorations: bool) {
        self.with_window(|w| w.set_decorations(decorations));
    }

    /// The window's size in logical pixels.
    pub fn size(&self) -> Size {
        handle_of(self.id)
            .map(|w| {
                let scale = w.scale_factor() as f32;
                let size = w.inner_size();
                Size::new(size.width as f32 / scale, size.height as f32 / scale)
            })
            .unwrap_or(Size::ZERO)
    }

    /// The window's position in logical pixels, if the platform reports it.
    pub fn position(&self) -> Option<Offset> {
        let window = handle_of(self.id)?;
        let scale = window.scale_factor() as f32;
        let position = window.outer_position().ok()?;
        Some(Offset::new(position.x as f32 / scale, position.y as f32 / scale))
    }

    pub fn is_visible(&self) -> bool {
        handle_of(self.id).and_then(|w| w.is_visible()).unwrap_or(false)
    }

    pub fn is_focused(&self) -> bool {
        handle_of(self.id).map(|w| w.has_focus()).unwrap_or(false)
    }

    /// The refresh rate of the screen this window is on, in hertz.
    /// A 120 Hz display reports 120.0, and Crust paints at that rate.
    pub fn refresh_rate(&self) -> f32 {
        handle_of(self.id).map(|w| refresh_rate(&w)).unwrap_or(60.0)
    }

    /// Asks before the window closes. Returning `false` keeps it open, like
    /// `window_manager`'s `setPreventClose`.
    pub fn on_close_requested(&self, handler: impl Fn() -> bool + 'static) {
        let id = self.id;
        with_registry(|r| r.close_handlers.insert(id, Rc::new(handler)));
    }

    /// Runs `listener` whenever a window opens or closes.
    pub fn on_windows_changed(listener: impl Fn() + 'static) {
        with_registry(|r| r.changed_listeners.push(Rc::new(listener)));
    }
}

/// The refresh rate of the monitor a window is on, in hertz (60 if unknown).
pub(crate) fn refresh_rate(window: &Window) -> f32 {
    window
        .current_monitor()
        .or_else(|| window.primary_monitor())
        .and_then(|m| m.refresh_rate_millihertz())
        .map(|millihertz| millihertz as f32 / 1000.0)
        .filter(|rate| *rate >= 20.0 && *rate <= 480.0)
        .unwrap_or(60.0)
}

// ---------------------------------------------------------------------------
// Messages between windows
// ---------------------------------------------------------------------------

/// A named channel for calling from one window into another, like
/// `desktop_multi_window`'s `WindowMethodChannel`.
///
/// Windows share a thread in Crust, so a call runs the handler directly and
/// returns its result; there is no serialization in between.
///
/// ```ignore
/// // In the window that answers:
/// WindowChannel::new("player").set_handler(|method, args| match method {
///     "play" => { start(args["track"].as_str().unwrap_or("")); Ok(Value::Null) }
///     other => Err(format!("unknown method: {other}")),
/// });
///
/// // In another window:
/// WindowChannel::new("player").invoke(target, "play", json!({"track": "a.mp3"}))?;
/// ```
#[derive(Clone, Debug)]
pub struct WindowChannel {
    name: String,
}

impl WindowChannel {
    pub fn new(name: impl Into<String>) -> WindowChannel {
        WindowChannel { name: name.into() }
    }

    /// Answers calls made to this channel in the current window.
    pub fn set_handler(&self, handler: impl Fn(&str, Value) -> Result<Value, String> + 'static) {
        let id = WindowController::current().id();
        let key = (id, self.name.clone());
        with_registry(|r| r.channels.insert(key, Rc::new(handler)));
    }

    /// Calls the handler another window registered for this channel.
    pub fn invoke(&self, target: WindowController, method: &str, arguments: Value) -> Result<Value, String> {
        let key = (target.id(), self.name.clone());
        let handler = with_registry(|r| r.channels.get(&key).cloned());
        match handler {
            Some(handler) => with_current(target.id(), || handler(method, arguments)),
            None => Err(format!("{} has no handler for channel '{}'", target.id(), self.name)),
        }
    }

    /// Calls every window that listens on this channel, including this one.
    pub fn broadcast(&self, method: &str, arguments: Value) -> Vec<(WindowController, Result<Value, String>)> {
        WindowController::all()
            .into_iter()
            .filter(|target| with_registry(|r| r.channels.contains_key(&(target.id(), self.name.clone()))))
            .map(|target| {
                let result = self.invoke(target, method, arguments.clone());
                (target, result)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_build_up() {
        let options = WindowOptions::new().title("Editor").size(800.0, 600.0).hidden_at_launch(true).center(true);
        assert_eq!(options.title, "Editor");
        assert_eq!((options.width, options.height), (800.0, 600.0));
        assert!(options.hidden_at_launch && options.center);
    }

    #[test]
    fn creating_a_window_queues_a_request() {
        // No event loop is running, so the request just waits.
        let controller = WindowController::create(WindowOptions::new().title("Second"), crate::widgets::Text::new("hi"));
        let requests = take_requests();
        assert_eq!(requests.len(), 1);
        match &requests[0] {
            Request::Create(new) => {
                assert_eq!(new.options.title, "Second");
                assert_eq!(new.id, controller.id());
            }
            _ => panic!("expected a create request"),
        }
        // Closing queues a request too.
        controller.close();
        assert!(matches!(take_requests().as_slice(), [Request::Close(_)]));
        // Without a real window, queries are harmless.
        assert!(!controller.is_open());
        assert_eq!(controller.size(), Size::ZERO);
        controller.set_title("ignored");
    }

    #[test]
    fn channels_route_between_windows() {
        let target = WindowId(42);
        with_current(target, || {
            WindowChannel::new("player").set_handler(|method, args| match method {
                "play" => Ok(Value::String(format!("playing {}", args["track"].as_str().unwrap_or("?")))),
                other => Err(format!("unknown method: {other}")),
            });
        });
        let channel = WindowChannel::new("player");
        let controller = WindowController::from_id(target);
        let played = channel.invoke(controller, "play", serde_json::json!({"track": "a.mp3"}));
        assert_eq!(played.unwrap(), Value::String("playing a.mp3".into()));
        assert!(channel.invoke(controller, "stop", Value::Null).is_err());
        // A window without a handler reports that clearly.
        let missing = channel.invoke(WindowController::from_id(WindowId(7)), "play", Value::Null);
        assert!(missing.unwrap_err().contains("no handler"));
        unregister(target);
    }
}
