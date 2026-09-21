//! Development tools: the widget inspector, debug painting, the performance
//! overlay, frame statistics and hot restart — Flutter's DevTools, built in.
//!
//! Everything here is driven by flags that are off by default and cost nothing
//! while they are off. Turn them on from the app:
//!
//! ```ignore
//! devtools::toggle("debug_paint");
//! println!("{}", devtools::dump_tree());
//! ```
//!
//! …or, more usually, from the keys `crust run` prints, from the buttons in the
//! VS Code extension, or over the control port ([`serve`]), which is how both of
//! those reach a running app.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use web_time::Instant;

use crate::canvas::Canvas;
use crate::color::{Color, Colors};
use crate::framework::ElementId;
use crate::geometry::{Offset, Rect, Size};
use crate::text::{TextAlign, TextStyle};

// ---------------------------------------------------------------------------
// Flags
// ---------------------------------------------------------------------------

/// Which debugging aids are switched on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DebugFlags {
    /// Outline every widget's box, like `debugPaintSizeEnabled`.
    pub debug_paint: bool,
    /// Draw the frame time graph, like Flutter's performance overlay.
    pub performance_overlay: bool,
    /// Tint each frame's boxes differently, to see what repaints.
    pub repaint_rainbow: bool,
    /// Run animations at a fifth of their speed.
    pub slow_animations: bool,
    /// Tap a widget to select it, like the widget inspector's select mode.
    pub inspector: bool,
}

impl DebugFlags {
    /// Whether anything needs the extra per-widget instrumentation.
    fn instrumented(&self) -> bool {
        self.debug_paint || self.repaint_rainbow || self.inspector
    }
}

/// Every flag's name, in the order tools show them.
pub const FLAG_NAMES: &[&str] =
    &["debug_paint", "performance_overlay", "repaint_rainbow", "slow_animations", "inspector"];

thread_local! {
    static FLAGS: RefCell<DebugFlags> = const { RefCell::new(DebugFlags {
        debug_paint: false,
        performance_overlay: false,
        repaint_rainbow: false,
        slow_animations: false,
        inspector: false,
    }) };
    static STATE: RefCell<DevState> = RefCell::new(DevState::default());
}

thread_local! {
    /// Set when instrumentation is on, so widgets can check it cheaply.
    static INSTRUMENTED: Cell<bool> = const { Cell::new(false) };
    /// Raised by [`hot_restart`], acted on at the start of the next frame.
    static HOT_RESTART: Cell<bool> = const { Cell::new(false) };
    /// How many hot restarts this app has done.
    static RESTARTS: Cell<u64> = const { Cell::new(0) };
}

pub fn flags() -> DebugFlags {
    FLAGS.with(|f| *f.borrow())
}

/// Turns one flag on or off by name; returns its new value, or `None` if the
/// name is not a flag.
pub fn set_flag(name: &str, value: bool) -> Option<bool> {
    let updated = FLAGS.with(|f| {
        let mut flags = f.borrow_mut();
        match name {
            "debug_paint" => flags.debug_paint = value,
            "performance_overlay" => flags.performance_overlay = value,
            "repaint_rainbow" => flags.repaint_rainbow = value,
            "slow_animations" => flags.slow_animations = value,
            "inspector" => flags.inspector = value,
            _ => return None,
        }
        Some(*flags)
    })?;
    INSTRUMENTED.with(|i| i.set(updated.instrumented()));
    if !updated.inspector {
        STATE.with(|s| s.borrow_mut().selection = None);
    }
    crate::framework::mark_needs_build();
    Some(value)
}

/// Flips a flag and returns its new value.
pub fn toggle(name: &str) -> Option<bool> {
    let current = match name {
        "debug_paint" => flags().debug_paint,
        "performance_overlay" => flags().performance_overlay,
        "repaint_rainbow" => flags().repaint_rainbow,
        "slow_animations" => flags().slow_animations,
        "inspector" => flags().inspector,
        _ => return None,
    };
    set_flag(name, !current)
}

/// Whether widgets should be wrapped for inspection this frame.
pub(crate) fn instrumented() -> bool {
    INSTRUMENTED.with(|i| i.get())
}

/// How much slower animations run (1.0 normally, 5.0 with `slow_animations`).
pub fn time_dilation() -> f32 {
    if flags().slow_animations {
        5.0
    } else {
        1.0
    }
}

// ---------------------------------------------------------------------------
// Hot restart
// ---------------------------------------------------------------------------

/// Throws away every widget's state and rebuilds from the root, like Flutter's
/// hot restart — without restarting the process or closing the window.
pub fn hot_restart() {
    HOT_RESTART.with(|h| h.set(true));
    crate::framework::mark_needs_build();
    crate::runtime::wake_event_loop();
}

pub(crate) fn take_hot_restart() -> bool {
    if HOT_RESTART.with(|h| h.replace(false)) {
        RESTARTS.with(|r| r.set(r.get() + 1));
        true
    } else {
        false
    }
}

/// How many times the app has been hot restarted.
pub fn restart_count() -> u64 {
    RESTARTS.with(|r| r.get())
}

// ---------------------------------------------------------------------------
// The widget tree recorded while painting
// ---------------------------------------------------------------------------

/// One widget in the tree the inspector shows.
#[derive(Clone, Debug, PartialEq)]
pub struct InspectorNode {
    pub name: String,
    pub id: u64,
    pub rect: Rect,
    pub depth: usize,
}

#[derive(Default)]
struct DevState {
    /// The widgets painted in the last frame, in paint order.
    tree: Vec<InspectorNode>,
    building: Vec<InspectorNode>,
    depth: usize,
    /// The widget the inspector selected, if any.
    selection: Option<InspectorNode>,
    frames: VecDeque<FrameTiming>,
    build_started: Option<Instant>,
    last_build: Duration,
    last_frame_at: Option<Instant>,
    /// Frames since the app started.
    frame_count: u64,
    /// What the widgets would like back after a reload, refreshed each frame
    /// while a tool is asking for it.
    saved_state: serde_json::Value,
    /// Whether anything has asked, so the work is only done when it is wanted.
    saving_state: bool,
}

/// How long one frame took.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameTiming {
    /// Building and laying out the widgets.
    pub build: Duration,
    /// Painting (and, with the GPU backend, handing work to the driver).
    pub paint: Duration,
    /// Time since the previous frame.
    pub interval: Duration,
}

impl FrameTiming {
    pub fn total(&self) -> Duration {
        self.build + self.paint
    }
}

/// Frames kept for the overlay and for `frame_stats`.
const HISTORY: usize = 120;

pub(crate) fn begin_build() {
    STATE.with(|s| s.borrow_mut().build_started = Some(Instant::now()));
}

pub(crate) fn end_build() {
    STATE.with(|s| {
        let mut state = s.borrow_mut();
        if let Some(started) = state.build_started.take() {
            state.last_build = started.elapsed();
        }
    });
}

pub(crate) fn begin_frame() {
    STATE.with(|s| {
        let mut state = s.borrow_mut();
        state.building.clear();
        state.depth = 0;
    });
}

pub(crate) fn end_frame(paint: Duration) {
    STATE.with(|s| {
        let mut state = s.borrow_mut();
        let tree = std::mem::take(&mut state.building);
        if !tree.is_empty() {
            state.tree = tree;
        }
        let now = Instant::now();
        let interval = state.last_frame_at.map(|last| now - last).unwrap_or_default();
        state.last_frame_at = Some(now);
        state.frame_count += 1;
        let build = state.last_build;
        state.frames.push_back(FrameTiming { build, paint, interval });
        while state.frames.len() > HISTORY {
            state.frames.pop_front();
        }
    });
}

/// Called by [`DebugNode`] as it paints, to record the tree.
fn enter_node(name: &str, id: ElementId, rect: Rect) {
    STATE.with(|s| {
        let mut state = s.borrow_mut();
        let depth = state.depth;
        state.building.push(InspectorNode { name: name.to_string(), id: id.value(), rect, depth });
        state.depth += 1;
    });
}

fn exit_node() {
    STATE.with(|s| {
        let mut state = s.borrow_mut();
        state.depth = state.depth.saturating_sub(1);
    });
}

/// The widgets painted in the last frame, outermost first.
pub fn tree() -> Vec<InspectorNode> {
    STATE.with(|s| s.borrow().tree.clone())
}

/// A text drawing of the widget tree, like `debugDumpApp()`.
pub fn dump_tree() -> String {
    let nodes = tree();
    if nodes.is_empty() {
        return "No widgets have been painted yet. Turn on an inspector flag \
                (for example `debug_paint`) and paint a frame first."
            .to_string();
    }
    let mut out = String::new();
    for node in nodes {
        let indent = "  ".repeat(node.depth);
        out.push_str(&format!(
            "{indent}{} ({:.0}x{:.0} at {:.0},{:.0})\n",
            node.name, node.rect.width, node.rect.height, node.rect.left, node.rect.top
        ));
    }
    out
}

/// The chain of widgets under a point, outermost first — what the inspector
/// shows when you tap the screen.
pub fn inspect_at(point: Offset) -> Vec<InspectorNode> {
    tree().into_iter().filter(|node| node.rect.contains(point)).collect()
}

/// The widget the inspector has selected.
pub fn selection() -> Option<InspectorNode> {
    STATE.with(|s| s.borrow().selection.clone())
}

/// Selects the innermost widget under `point` (inspector mode).
pub(crate) fn select_at(point: Offset) -> Option<InspectorNode> {
    let node = inspect_at(point).into_iter().next_back();
    STATE.with(|s| s.borrow_mut().selection = node.clone());
    crate::framework::mark_needs_build();
    node
}

/// A summary of the widget under the last tap, for tools.
pub fn selection_description() -> String {
    match selection() {
        Some(node) => {
            let path = inspect_at(node.rect.center());
            let names: Vec<String> = path.iter().map(|n| n.name.clone()).collect();
            format!(
                "{} ({:.0}x{:.0} at {:.0},{:.0})\n{}",
                node.name,
                node.rect.width,
                node.rect.height,
                node.rect.left,
                node.rect.top,
                names.join(" › ")
            )
        }
        None => "Nothing selected. Turn on `inspector` and tap a widget.".to_string(),
    }
}

// ---------------------------------------------------------------------------
// Frame statistics
// ---------------------------------------------------------------------------

/// What the performance overlay shows, also available to tools and tests.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameStats {
    pub frames: u64,
    pub fps: f32,
    pub last: FrameTiming,
    pub average_build: Duration,
    pub average_paint: Duration,
    /// Frames that took longer than the display's frame budget.
    pub slow_frames: usize,
}

pub fn frame_stats() -> FrameStats {
    STATE.with(|s| {
        let state = s.borrow();
        let count = state.frames.len().max(1) as u32;
        let build: Duration = state.frames.iter().map(|f| f.build).sum::<Duration>() / count;
        let paint: Duration = state.frames.iter().map(|f| f.paint).sum::<Duration>() / count;
        let intervals: Vec<Duration> = state.frames.iter().map(|f| f.interval).filter(|d| !d.is_zero()).collect();
        let fps = if intervals.is_empty() {
            0.0
        } else {
            let average = intervals.iter().sum::<Duration>() / intervals.len() as u32;
            if average.is_zero() {
                0.0
            } else {
                1.0 / average.as_secs_f32()
            }
        };
        FrameStats {
            frames: state.frame_count,
            fps,
            last: state.frames.back().copied().unwrap_or_default(),
            average_build: build,
            average_paint: paint,
            slow_frames: state.frames.iter().filter(|f| f.total() > Duration::from_millis(16)).count(),
        }
    })
}

// ---------------------------------------------------------------------------
// The render object that makes it all visible
// ---------------------------------------------------------------------------

/// Wraps every widget while instrumentation is on: records the tree as it
/// paints, and draws the debug outlines.
/// Paints one element while the debug tools are on: records where it ended up,
/// so the inspector can find it, and draws the outlines the flags ask for.
///
/// Every element goes through here when an inspector flag is on, and nowhere
/// near it when they are all off.
pub(crate) fn paint_node(
    name: &'static str,
    id: ElementId,
    size: Size,
    canvas: &mut Canvas,
    offset: Offset,
    paint_child: &dyn Fn(&mut Canvas),
) {
    let rect = Rect::from_offset_size(offset, size);
    enter_node(name, id, rect);
    paint_child(canvas);
    exit_node();

    let flags = flags();
    if flags.debug_paint && !rect.is_empty() {
        canvas.stroke_rrect(rect, 0.0, Color(0x6633_66FF), 1.0);
    }
    if flags.repaint_rainbow && !rect.is_empty() {
        let frames = STATE.with(|s| s.borrow().frame_count);
        let hue = ((frames + id.value()) % 6) as usize;
        let colors = [Colors::RED, Colors::ORANGE, Colors::GREEN, Colors::TEAL, Colors::BLUE, Colors::PURPLE];
        canvas.stroke_rrect(rect, 0.0, colors[hue].with_opacity(0.6), 2.0);
    }
    if let Some(selected) = selection() {
        if selected.id == id.value() {
            canvas.draw_rect(rect, Color(0x3300_8CFF));
            canvas.stroke_rrect(rect, 0.0, Color(0xFF00_8CFF), 2.0);
        }
    }
}

// ---------------------------------------------------------------------------
// Overlays painted on top of the app
// ---------------------------------------------------------------------------

/// Draws the performance overlay and the inspector's label.
pub(crate) fn paint_overlays(canvas: &mut Canvas, size: Size) {
    let flags = flags();
    if flags.performance_overlay {
        paint_performance_overlay(canvas, size);
    }
    if flags.inspector {
        paint_inspector_label(canvas, size);
    }
}

fn label_style(color: Color) -> TextStyle {
    TextStyle::new().font_size(11.0).color(color)
}

fn paint_performance_overlay(canvas: &mut Canvas, size: Size) {
    let (width, height) = (size.width.min(360.0), 64.0);
    let rect = Rect::from_ltwh(size.width - width - 8.0, 8.0, width, height);
    canvas.draw_rrect(rect, 6.0, Color(0xCC00_0000));

    let stats = frame_stats();
    let frames: Vec<FrameTiming> = STATE.with(|s| s.borrow().frames.iter().copied().collect());
    // One bar per frame: build at the bottom, paint stacked above it. The line
    // across the middle is the 16 ms budget.
    let graph = rect.deflate(6.0);
    let budget = 16.0f32;
    let bar_width = (graph.width / HISTORY as f32).max(1.0);
    for (i, frame) in frames.iter().enumerate() {
        let x = graph.left + i as f32 * bar_width;
        let scale = |d: Duration| (d.as_secs_f32() * 1000.0 / (budget * 2.0)).min(1.0) * (graph.height - 14.0);
        let build = scale(frame.build);
        let paint = scale(frame.paint);
        let bottom = graph.bottom();
        canvas.draw_rect(Rect::from_ltwh(x, bottom - build, bar_width.max(1.0) - 0.5, build), Colors::LIGHT_BLUE);
        canvas.draw_rect(
            Rect::from_ltwh(x, bottom - build - paint, bar_width.max(1.0) - 0.5, paint),
            Colors::AMBER,
        );
    }
    let budget_y = graph.bottom() - (graph.height - 14.0) / 2.0;
    canvas.draw_rect(Rect::from_ltwh(graph.left, budget_y, graph.width, 1.0), Colors::WHITE.with_opacity(0.4));

    let text = format!(
        "{:.0} fps · build {:.1} ms · paint {:.1} ms",
        stats.fps,
        stats.average_build.as_secs_f32() * 1000.0,
        stats.average_paint.as_secs_f32() * 1000.0,
    );
    canvas.draw_text_run(&text, graph.left, graph.top + 10.0, &label_style(Colors::WHITE), Colors::WHITE);
}

fn paint_inspector_label(canvas: &mut Canvas, size: Size) {
    let Some(node) = selection() else {
        let text = "Inspector: tap a widget";
        let rect = Rect::from_ltwh(8.0, size.height - 30.0, 170.0, 22.0);
        canvas.draw_rrect(rect, 6.0, Color(0xCC00_8CFF));
        canvas.draw_text_run(text, rect.left + 8.0, rect.top + 15.0, &label_style(Colors::WHITE), Colors::WHITE);
        return;
    };
    let text = format!("{} · {:.0}×{:.0}", node.name, node.rect.width, node.rect.height);
    let width = crate::text::measure_text(&text, &label_style(Colors::WHITE)) + 16.0;
    let rect = Rect::from_ltwh(8.0, size.height - 30.0, width.min(size.width - 16.0), 22.0);
    canvas.draw_rrect(rect, 6.0, Color(0xEE00_8CFF));
    canvas.draw_text_run(&text, rect.left + 8.0, rect.top + 15.0, &label_style(Colors::WHITE), Colors::WHITE);
    let _ = TextAlign::Left;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_toggle_by_name() {
        assert_eq!(set_flag("debug_paint", true), Some(true));
        assert!(flags().debug_paint);
        assert!(instrumented());
        assert_eq!(toggle("debug_paint"), Some(false));
        assert!(!flags().debug_paint);
        assert_eq!(set_flag("nonsense", true), None);
        assert_eq!(toggle("nonsense"), None);
        // Slow animations don't need per-widget instrumentation.
        set_flag("slow_animations", true);
        assert_eq!(time_dilation(), 5.0);
        assert!(!instrumented());
        set_flag("slow_animations", false);
    }

    #[test]
    fn hot_restart_is_raised_once() {
        let before = restart_count();
        assert!(!take_hot_restart());
        hot_restart();
        assert!(take_hot_restart());
        assert!(!take_hot_restart());
        assert_eq!(restart_count(), before + 1);
    }

    #[test]
    fn frame_timings_are_collected() {
        begin_frame();
        begin_build();
        end_build();
        end_frame(Duration::from_millis(2));
        let stats = frame_stats();
        assert!(stats.frames >= 1);
        assert!(stats.last.paint >= Duration::from_millis(2));
    }
}

// ---------------------------------------------------------------------------
// The control port
// ---------------------------------------------------------------------------

/// A command waiting for the UI thread, and where to send the answer.
struct Pending {
    request: serde_json::Value,
    reply: std::sync::mpsc::Sender<serde_json::Value>,
}

/// Commands waiting for each UI thread. A process can run more than one app
/// (tests do), and every command belongs to the app whose port it arrived on.
fn queues() -> &'static Mutex<std::collections::HashMap<std::thread::ThreadId, Vec<Pending>>> {
    static QUEUES: OnceLock<Mutex<std::collections::HashMap<std::thread::ThreadId, Vec<Pending>>>> = OnceLock::new();
    QUEUES.get_or_init(Default::default)
}

/// Whether a tool has sent this UI thread a command that is still waiting. The
/// event loop asks before it goes to sleep, so an idle app still answers.
pub(crate) fn has_pending_commands() -> bool {
    let me = std::thread::current().id();
    queues().lock().unwrap().get(&me).is_some_and(|pending| !pending.is_empty())
}

/// Runs the commands that arrived over this app's control port. Called once per
/// frame on the UI thread, because everything they touch lives there.
pub(crate) fn poll_commands() {
    let me = std::thread::current().id();
    let pending = queues().lock().unwrap().remove(&me).unwrap_or_default();
    for Pending { request, reply } in pending {
        let _ = reply.send(handle_command(&request));
    }
}

/// What every widget in the running app wants to keep across a reload.
fn saved_state() -> serde_json::Value {
    STATE.with(|s| s.borrow().saved_state.clone())
}

/// Whether a tool has asked what should survive a reload.
pub(crate) fn wants_saved_state() -> bool {
    STATE.with(|s| s.borrow().saving_state)
}

/// Called by the engine once a frame while something is asking.
pub(crate) fn set_saved_state(state: serde_json::Value) {
    STATE.with(|s| s.borrow_mut().saved_state = state);
}

/// Answers one command. The protocol is one JSON object per line:
/// `{"command": "toggle", "flag": "debug_paint"}`.
pub fn handle_command(request: &serde_json::Value) -> serde_json::Value {
    use serde_json::json;
    let command = request["command"].as_str().unwrap_or_default();
    let flag = request["flag"].as_str().unwrap_or_default();
    let result = match command {
        "ping" => Ok(json!({"app": "crust", "version": env!("CARGO_PKG_VERSION")})),
        "flags" => Ok(flags_json()),
        "toggle" => match toggle(flag) {
            Some(value) => Ok(json!({"flag": flag, "value": value})),
            None => Err(format!("unknown flag '{flag}'; try one of {}", FLAG_NAMES.join(", "))),
        },
        "set" => {
            let value = request["value"].as_bool().unwrap_or(true);
            match set_flag(flag, value) {
                Some(value) => Ok(json!({"flag": flag, "value": value})),
                None => Err(format!("unknown flag '{flag}'; try one of {}", FLAG_NAMES.join(", "))),
            }
        }
        "hot_restart" => {
            let count = restart_count() + 1;
            hot_restart();
            Ok(json!({"restarts": count}))
        }
        // What the app would like to have back after it is rebuilt. The first
        // ask turns the collecting on, so an app nobody is reloading does none.
        "save_state" => {
            let already = STATE.with(|s| {
                let mut state = s.borrow_mut();
                let already = state.saving_state;
                state.saving_state = true;
                already
            });
            if !already {
                crate::framework::mark_needs_build();
            }
            Ok(json!({"state": saved_state(), "ready": already}))
        }
        "dump_tree" => Ok(json!({"tree": dump_tree()})),
        "widgets" => Ok(json!({
            "widgets": tree().iter().map(|n| json!({
                "name": n.name,
                "id": n.id,
                "depth": n.depth,
                "left": n.rect.left,
                "top": n.rect.top,
                "width": n.rect.width,
                "height": n.rect.height,
            })).collect::<Vec<_>>(),
        })),
        "inspect" => {
            let x = request["x"].as_f64().unwrap_or(0.0) as f32;
            let y = request["y"].as_f64().unwrap_or(0.0) as f32;
            let path = inspect_at(Offset::new(x, y));
            if let Some(node) = path.last().cloned() {
                STATE.with(|s| s.borrow_mut().selection = Some(node));
                crate::framework::mark_needs_build();
            }
            Ok(json!({"path": path.iter().map(|n| n.name.clone()).collect::<Vec<_>>()}))
        }
        "selection" => Ok(json!({"selection": selection_description()})),
        "frame_stats" => {
            let stats = frame_stats();
            Ok(json!({
                "frames": stats.frames,
                "fps": stats.fps,
                "build_ms": stats.average_build.as_secs_f32() * 1000.0,
                "paint_ms": stats.average_paint.as_secs_f32() * 1000.0,
                "slow_frames": stats.slow_frames,
            }))
        }
        "windows" => Ok(json!({
            "windows": crate::window::WindowController::all().iter().map(|w| json!({
                "id": w.id().0,
                "arguments": w.arguments(),
                "refresh_rate": w.refresh_rate(),
            })).collect::<Vec<_>>(),
        })),
        "quit" => {
            // Answer before the process goes away.
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_millis(100));
                std::process::exit(0);
            });
            Ok(json!({"quitting": true}))
        }
        other => Err(format!("unknown command '{other}'")),
    };
    match result {
        Ok(value) => json!({"id": request["id"].clone(), "ok": true, "result": value}),
        Err(error) => json!({"id": request["id"].clone(), "ok": false, "error": error}),
    }
}

fn flags_json() -> serde_json::Value {
    let flags = flags();
    serde_json::json!({
        "debug_paint": flags.debug_paint,
        "performance_overlay": flags.performance_overlay,
        "repaint_rainbow": flags.repaint_rainbow,
        "slow_animations": flags.slow_animations,
        "inspector": flags.inspector,
    })
}

/// Opens the control port on localhost so `crust run`, the VS Code extension or
/// any other tool can drive the app. Returns the port it listened on.
///
/// `run_app` calls this automatically when `CRUST_DEVTOOLS` is set, which is
/// what `crust run` does; apps can also call it themselves.
pub fn serve() -> std::io::Result<u16> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    // Commands are run by the thread that opened the port: the app's UI thread.
    let app_thread = std::thread::current().id();
    std::thread::Builder::new().name("crust-devtools".into()).spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || serve_client(stream, app_thread));
        }
    })?;
    Ok(port)
}

/// One tool connection: JSON requests in, JSON answers out, one per line.
fn serve_client(stream: std::net::TcpStream, app_thread: std::thread::ThreadId) {
    use std::io::{BufRead, BufReader, Write};
    let reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut writer = stream;
    for line in reader.lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        let request: serde_json::Value = match serde_json::from_str(&line) {
            Ok(value) => value,
            Err(e) => {
                let _ = writeln!(writer, "{}", serde_json::json!({"ok": false, "error": e.to_string()}));
                continue;
            }
        };
        let (reply, answer) = std::sync::mpsc::channel();
        queues().lock().unwrap().entry(app_thread).or_default().push(Pending { request, reply });
        // The UI thread runs the command on its next frame.
        crate::framework::mark_needs_build();
        crate::runtime::wake_event_loop();
        let response = answer
            .recv_timeout(Duration::from_secs(5))
            .unwrap_or_else(|_| serde_json::json!({"ok": false, "error": "the app did not answer"}));
        if writeln!(writer, "{response}").is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod command_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn commands_report_results_and_errors() {
        let ping = handle_command(&json!({"id": 1, "command": "ping"}));
        assert_eq!(ping["ok"], true);
        assert_eq!(ping["id"], 1);

        let toggled = handle_command(&json!({"command": "toggle", "flag": "performance_overlay"}));
        assert_eq!(toggled["result"]["value"], true);
        assert_eq!(handle_command(&json!({"command": "flags"}))["result"]["performance_overlay"], true);
        handle_command(&json!({"command": "set", "flag": "performance_overlay", "value": false}));
        assert_eq!(handle_command(&json!({"command": "flags"}))["result"]["performance_overlay"], false);

        let bad = handle_command(&json!({"command": "toggle", "flag": "nope"}));
        assert_eq!(bad["ok"], false);
        assert!(bad["error"].as_str().unwrap().contains("unknown flag"));
        assert_eq!(handle_command(&json!({"command": "banana"}))["ok"], false);

        let restart = handle_command(&json!({"command": "hot_restart"}));
        assert_eq!(restart["ok"], true);
        assert!(take_hot_restart());

        assert!(handle_command(&json!({"command": "dump_tree"}))["result"]["tree"].is_string());
        assert!(handle_command(&json!({"command": "frame_stats"}))["result"]["fps"].is_number());
    }
}
