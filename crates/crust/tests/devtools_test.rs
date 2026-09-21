//! The development tools: hot restart, the widget inspector, debug painting,
//! the performance overlay and the control port.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::Duration;

use crust::devtools;
use crust::material::*;
use crust::testing::WidgetTester;

struct Counter;

struct CounterState {
    count: i32,
}

impl StatefulWidget for Counter {
    type State = CounterState;
    fn create_state(&self) -> CounterState {
        CounterState { count: 0 }
    }
}

impl State for CounterState {
    type Widget = Counter;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        flutter! {
            Scaffold(
                body: Center(
                    child: Column(
                        mainAxisAlignment: MainAxisAlignment.center,
                        children: <Widget>[
                            Text("Count: ${self.count}"),
                            ElevatedButton(
                                onPressed: () { setState(() { self.count++; }); },
                                child: const Text("Add"),
                            ),
                        ],
                    ),
                ),
            )
        }
    }
}

#[test]
fn hot_restart_resets_state_without_restarting_the_app() {
    let mut tester = WidgetTester::new(MaterialApp::new().home(Counter));
    tester.tap_text("Add");
    tester.tap_text("Add");
    assert!(tester.has_text("Count: 2"));

    let before = devtools::restart_count();
    devtools::hot_restart();
    tester.pump();

    assert!(tester.has_text("Count: 0"), "state should be gone: {:?}", tester.texts());
    assert_eq!(devtools::restart_count(), before + 1);
    // The app keeps running: it still responds to taps.
    tester.tap_text("Add");
    assert!(tester.has_text("Count: 1"));
}

#[test]
fn the_inspector_finds_widgets_under_a_point() {
    devtools::set_flag("inspector", true);
    let mut tester = WidgetTester::new(MaterialApp::new().home(Counter));
    tester.pump();

    let dump = devtools::dump_tree();
    assert!(dump.contains("Counter"), "{dump}");
    assert!(dump.contains("Text"), "{dump}");
    // Deeper widgets are indented under their parents.
    assert!(dump.contains("\n  "), "{dump}");

    let text = tester.find_text("Add").expect("the button label is painted");
    let path = devtools::inspect_at(text.center());
    let names: Vec<&str> = path.iter().map(|n| n.name.as_str()).collect();
    assert!(names.contains(&"ElevatedButton"), "{names:?}");
    assert!(names.contains(&"Text"), "{names:?}");
    // The innermost widget comes last, and its box is the one that was painted.
    let innermost = path.last().unwrap();
    assert!(innermost.rect.width <= tester.size().width);

    // In inspector mode a tap selects instead of pressing the button.
    tester.tap_at(text.center());
    let selection = devtools::selection().expect("a widget should be selected");
    assert!(devtools::selection_description().contains(&selection.name));
    assert!(tester.has_text("Count: 0"), "the tap must not reach the button");

    devtools::set_flag("inspector", false);
    assert!(devtools::selection().is_none());
    // With the inspector off, taps work again.
    tester.tap_text("Add");
    assert!(tester.has_text("Count: 1"));
}

#[test]
fn debug_paint_and_the_overlay_draw_without_breaking_the_app() {
    devtools::set_flag("debug_paint", true);
    devtools::set_flag("performance_overlay", true);
    let mut tester = WidgetTester::new(MaterialApp::new().home(Counter));
    tester.pump();
    tester.pump();

    // The app still works with the overlays on.
    assert!(tester.has_text("Count: 0"));
    tester.tap_text("Add");
    assert!(tester.has_text("Count: 1"));

    let stats = devtools::frame_stats();
    assert!(stats.frames >= 2, "{stats:?}");
    assert!(stats.average_build <= Duration::from_secs(1));
    devtools::set_flag("debug_paint", false);
    devtools::set_flag("performance_overlay", false);
}

#[test]
fn slow_animations_stretch_time() {
    devtools::set_flag("slow_animations", true);
    assert_eq!(devtools::time_dilation(), 5.0);
    devtools::set_flag("slow_animations", false);
    assert_eq!(devtools::time_dilation(), 1.0);
}

/// A tool connects over the control port and drives the app, the way
/// `crust run` and the VS Code extension do.
#[test]
fn tools_drive_the_app_over_the_control_port() {
    let port = devtools::serve().expect("the control port should open");
    let mut tester = WidgetTester::new(MaterialApp::new().home(Counter));
    tester.pump();

    // The tool runs on another thread, like a real one would.
    let tool = std::thread::spawn(move || {
        let stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut writer = stream;
        let mut call = |request: &str| {
            writeln!(writer, "{request}").unwrap();
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            serde_json::from_str::<serde_json::Value>(&line).unwrap()
        };
        let ping = call(r#"{"id": 1, "command": "ping"}"#);
        assert_eq!(ping["ok"], true);
        assert_eq!(ping["result"]["app"], "crust");

        let toggled = call(r#"{"id": 2, "command": "toggle", "flag": "debug_paint"}"#);
        assert_eq!(toggled["result"]["value"], true);

        let restart = call(r#"{"id": 3, "command": "hot_restart"}"#);
        assert_eq!(restart["ok"], true);

        let stats = call(r#"{"id": 4, "command": "frame_stats"}"#);
        assert!(stats["result"]["frames"].as_u64().unwrap() >= 1);

        let unknown = call(r#"{"id": 5, "command": "nope"}"#);
        assert_eq!(unknown["ok"], false);
    });

    // The app answers while it pumps frames.
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while !tool.is_finished() && std::time::Instant::now() < deadline {
        tester.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
    tool.join().expect("the tool should finish");

    // The commands took effect in the app.
    assert!(devtools::flags().debug_paint);
    tester.pump();
    assert!(tester.has_text("Count: 0"));
    devtools::set_flag("debug_paint", false);
}
