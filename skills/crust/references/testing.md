# Testing, and looking at what is running

## Widget tests

Tests live in `test/*.rs` and run with `crust test`. `WidgetTester` builds the
app without opening a window, so a test is as fast as a unit test.

```rust
use crust::material::*;
use crust::testing::WidgetTester;

#[test]
fn tapping_the_button_counts_up() {
    let mut tester = WidgetTester::new(MaterialApp::new().home(HomePage));
    assert!(tester.has_text("0"));

    tester.tap_text("Add");
    assert!(tester.has_text("1"));
}
```

| Call | What it does |
|---|---|
| `WidgetTester::new(widget)` | builds it at a default size |
| `WidgetTester::with_size(widget, Size::new(400.0, 800.0))` | at a size you choose |
| `pump()` | one frame: rebuild, lay out, paint |
| `pump_for(Duration::from_millis(300))` | advances animations in 16 ms frames — virtual time, so the result never depends on how fast the machine is |
| `pump_and_settle()` | frames until nothing is animating |
| `tap_text("Add")`, `tap_at(Offset::new(20.0, 40.0))` | a tap |
| `press_at`, `drag_to`, `release_at` | a drag, in three parts |
| `double_tap_at`, `triple_tap_at`, `hover`, `scroll_at` | the rest of the pointer |
| `enter_text("hello")`, `send_key(LogicalKey::Enter)`, `send_shortcut("a")` | the keyboard |
| `has_text("1")`, `texts()`, `find_text("Add")` | what is on the screen |
| `pixel(Offset::new(10.0, 10.0))` | the colour actually painted there |
| `screenshot("out.png")` | the frame, as a file |
| `semantics()` | the tree a screen reader would read |

Pixels are the way to test what layout and painting really did:

```rust
#[test]
fn the_card_is_clipped_to_its_corner() {
    let mut tester = WidgetTester::with_size(page(), Size::new(200.0, 200.0));
    tester.pump();
    assert_eq!(tester.pixel(Offset::new(100.0, 100.0)), Colors::RED);
    assert_ne!(tester.pixel(Offset::new(1.0, 1.0)), Colors::RED, "the corner is rounded off");
}
```

Async in a test: `settle_async(Duration::from_secs(2))` runs the event loop
until the tasks finish, and `wait_for(timeout, |tester| tester.has_text("done"))`
waits for a condition.

## While the app is running

`crust run` stays attached, and single keys drive it:

```
r  Hot reload (rebuild the changed code, keeping state)   R  Hot restart (reset state, no rebuild)
p  Debug paint       P  Performance overlay               i  Widget inspector
b  Repaint rainbow   S  Slow animations                   t  Dump the widget tree
f  Frame statistics  l  Show the selected widget          q  Quit
```

`crust run --watch` does `r` on every save. The old version stays on the screen
while the new one builds, and a build that fails leaves it running.

## Keeping state across a reload

A reload is a new program, so nothing survives by itself. What a state says is
worth keeping does:

```rust
impl State for CounterState {
    fn save(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "count": self.count }))
    }

    fn restore(&mut self, saved: serde_json::Value) {
        self.count = saved["count"].as_i64().unwrap_or(0) as i32;
    }
}
```

## What a frame costs

```rust
let stats = crust::devtools::frame_stats();
stats.fps;              // frames a second, over the last stretch
stats.average_build;    // rebuilding and laying out
stats.average_paint;    // painting
```

Press `f` while `crust run` is attached to print the same thing. A frame that
changes nothing is not drawn at all, so an idle app should show no frames and
no CPU.
