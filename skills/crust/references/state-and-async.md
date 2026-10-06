# State, animation and everything that takes time

## The life of a State

```rust
impl State for PageState {
    type Widget = Page;

    fn init_state(&mut self, widget: &Page) {}        // once, when it enters the tree
    fn did_update_widget(&mut self, new: &Page, old: &Page) {}  // the parent rebuilt with new configuration
    fn build(&self, context: &mut StateContext<Self>) -> Widget { todo!() }
    fn dispose(&mut self) {}                          // once, when it leaves — stop what you started
}
```

`create_state()` on the widget makes the state; `init_state` is where
controllers are started, because it runs once rather than on every build.

## Changing state

Inside `build`, where `context` is at hand:

```rust
// A callback that takes no argument.
.on_pressed(context.set_state(|state| state.count += 1))

// A callback that takes the new value.
.on_changed(context.set_state_with(|state: &mut PageState, on: bool| state.dark = on))
```

Anywhere else — a listener, a task, a timer — take a handle in `build` and
move it into the closure:

```rust
let handle = context.state_handle();
spawn(async move {
    let text = load().await;
    handle.set_state(move |state| state.text = text);
});
```

A handle is `Clone` and outlives the build that made it. `mark_needs_build()`
exists for the rare case where something outside any state changed.

## Async

| Call | What it is for |
|---|---|
| `spawn(async { ... })` | fire and forget, on the UI thread's own loop |
| `Task::new(async { ... })` | a future the tree can watch with `FutureBuilder` |
| `delayed(Duration::from_millis(300)).await` | waiting, without blocking the frame |
| `compute(\|\| heavy())` | work on another thread, awaited back here |
| `block_on(async { ... })` | only in tests and `main`, never inside `build` |

```rust
struct PageState {
    users: Task<Result<Json, String>>,
}

fn fetch() -> Task<Result<Json, String>> {
    Task::new(async {
        let response = Http::new().get("https://example.com/users").await.map_err(|e: HttpException| e.to_string())?;
        Ok(response.data)
    })
}
```

and in `build`:

```rust
FutureBuilder::new(self.users.clone(), |_context, snapshot| {
    if snapshot.connection_state == ConnectionState::Waiting {
        return CircularProgressIndicator::new().into_widget();
    }
    match &snapshot.data {
        Some(Ok(users)) => Text::new(format!("{} users", users.as_array().map_or(0, |a| a.len()))).into_widget(),
        Some(Err(problem)) => Text::new(problem.clone()).into_widget(),
        None => SizedBox::new().into_widget(),
    }
})
```

Never block the UI thread: no `std::thread::sleep`, no synchronous file reads
of anything large, no busy loops. `compute` is for the heavy work.

## HTTP

`Http` is the client, shaped like Dart's:

```rust
let http = Http::new();
let response = http.get("https://example.com/users").await?;
let one = http.post("https://example.com/users").data(json!({"name": "Ada"})).await?;
response.data["name"].as_str();            // the body, parsed as JSON
response.status_code;
```

`BaseOptions` for a client with a base URL, headers and timeouts;
`Options` per request; `CancelToken` to abandon one; `FormData` and
`MultipartFile` for uploads; `HttpException` (with `HttpExceptionType`) for what
went wrong. The browser build has no HTTP yet.

## Animation

Implicit is usually enough — hand a widget a new value:

```rust
AnimatedContainer::new()
    .duration(Duration::from_millis(300))
    .curve(Curves::EASE_IN_OUT)
    .width(if self.big { 220.0 } else { 120.0 })
    .color(theme.color_scheme.primary)
```

Explicit, when the movement is the point:

```rust
fn init_state(&mut self, _widget: &Page) {
    self.controller = AnimationController::new(Duration::from_millis(900));
    self.controller.repeat_reverse();          // also: forward(), reverse(), repeat(), stop()
}

fn dispose(&mut self) {
    self.controller.dispose();                 // always
}

fn build(&self, context: &mut StateContext<Self>) -> Widget {
    // Reading the value here is what ties this widget to the animation:
    // it rebuilds as the value moves, and nothing else does.
    let t = self.controller.value();
    Opacity::new(t, Text::new("Breathing")).into_widget()
}
```

`Tween::new(0.0, 100.0)`, `ColorTween`, `CurvedAnimation` and `Curves::*` shape
the numbers in between. `controller.add_listener(...)` runs a closure on every
tick, for work that is not a rebuild.

An animation nobody reads costs nothing to draw, and an app with nothing
animating draws no frames at all.

## Scrolling from code

```rust
struct PageState {
    scroll: ScrollController,   // made in create_state, kept for the page's life
}

self.scroll.jump_to(0.0);
self.scroll.animate_to(self.scroll.max_scroll_extent(), Duration::from_millis(400), Curves::EASE_OUT);
self.scroll.scroll_to_end();
self.scroll.offset();                       // where it is now
self.scroll.add_listener(|| ());            // while it moves
```

Hand it to the list with `.controller(self.scroll.clone())`. The scrollbar is
draggable, and a press on the track jumps the thumb there.

## Navigation

```rust
let navigator = Navigator::of(context);     // taken in build, moved into the callback
navigator.push(MaterialPageRoute::new(|_context| DetailPage { id }));
navigator.pop();
```

Named routes are declared one at a time —
`MaterialApp::new().route("/settings", |_context| SettingsPage)` with
`.initial_route("/")` — and pushed with
`Navigator::push_named(context, "/settings")`. The system back button pops.

## Timers and repeating work

```rust
let handle = context.state_handle();
spawn(async move {
    loop {
        delayed(Duration::from_secs(1)).await;
        handle.set_state(|state| state.seconds += 1);
    }
});
```

Nothing here needs cancelling by hand: when the state goes, `set_state` on a
dead handle does nothing.
