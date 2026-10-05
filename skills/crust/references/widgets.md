# The widgets

Everything here comes from one import:

```rust
use crust::material::*;
```

Builders take their required child first and options after, and a `build`
returns `.into_widget()`.

## Layout

| Widget | For |
|---|---|
| `Container::new()` | padding, margin, colour, decoration, size — the all-rounder |
| `Padding::new(EdgeInsets::all(16.0), child)` | space around one child |
| `Center::new(child)`, `Align::new(Alignment::TOP_LEFT, child)` | placing one child in a box |
| `Column::new(children![...])`, `Row::new(children![...])` | a stack of children, vertical or horizontal |
| `Flex`, `Expanded::new(child)`, `Flexible`, `Spacer::new()` | dividing the space a row or column has |
| `Stack::new(children![...])`, `Positioned` | children on top of each other |
| `IndexedStack` | one of several children, by index |
| `SizedBox::new().width(8.0).height(8.0)` | a fixed box, or a gap |
| `ConstrainedBox` | minimum and maximum sizes |
| `SafeArea::new(child)` | inside the notch, the status bar and the home indicator |
| `SingleChildScrollView::new(child)` | one child that scrolls |
| `ListView::builder(n, \|context, i\| ...)` | a long list, built as it scrolls |

`Column` and `Row` take `.main_axis_alignment(MainAxisAlignment::Center)`,
`.cross_axis_alignment(CrossAxisAlignment::Stretch)` and
`.main_axis_size(MainAxisSize::Min)`.

## Text and pictures

| Widget | For |
|---|---|
| `Text::new("hello")` | a string; `.style(TextStyle::new()...)` to change it |
| `DefaultTextStyle` | a style for everything below it |
| `Icon::new(Icons::HOME)` | one of the built-in vector icons — no font needed |
| `Image::asset("assets/logo.png")` | a picture from `crust.yaml`'s assets |
| `Image::network(url)`, `Image::file(path)`, `Image::memory(bytes)` | pictures from elsewhere |
| `CustomPaint::new(\|canvas, rect\| ...)` | drawing by hand — lines, paths, text |
| `ClipRect`, `ClipRRect`, `Opacity`, `DecoratedBox`, `ColoredBox` | shaping and tinting what is below |

`TextStyle::new()` takes `.font_size(20.0)`, `.color(...)`, `.font_weight(...)`,
`.font_family("Pacifico")` (declared under `crust: fonts:` in `crust.yaml`),
`.font_style(FontStyle::ITALIC)`, `.decoration(...)`, `.height(1.4)`,
`.letter_spacing(0.5)`. Any style can be varied with
`style.copy_with().font_size(28.0)`.

## Material

| Widget | For |
|---|---|
| `MaterialApp::new()` | the root: title, theme, home, routes, navigation |
| `Scaffold::new()` | a page: app bar, body, floating button, drawer, bottom bar |
| `AppBar::new().title(...)` | the bar at the top, with a back button when there is one |
| `ElevatedButton`, `FilledButton`, `OutlinedButton`, `TextButton`, `IconButton` | buttons, all `.on_pressed(...)` |
| `FloatingActionButton::new(Icon::new(Icons::ADD))` | the round button |
| `Card::new(child)`, `Material`, `InkWell` | surfaces, and the ripple on tap |
| `ListTile::new().leading(..).title(..).subtitle(..).trailing(..)` | a row of a list |
| `TextField::new().controller(...)` | typing, with `InputDecoration::new().label_text("Email")` |
| `TextField::new().max_lines(None)` | a text area: it wraps, grows, and Enter puts in a new line |
| `Checkbox::new(value).on_changed(...)`, `Switch::new(value).on_changed(...)` | two states |
| `CircularProgressIndicator`, `LinearProgressIndicator` | something is happening |
| `DataTable`, `PaginatedDataTable` | rows and columns, sortable |
| `Divider`, `CircleAvatar`, `Tooltip` | the small pieces |

`Overlay` is where anything that has to escape the page goes — a dialog, a
sheet, a menu. `MaterialApp` and `Shadcn` each put one above their content, so
`Overlay::of(context)` reaches it from anywhere below:

```rust
let entry = Overlay::of(context).insert(|_cx| Center::new(Text::new("over everything")));
entry.remove();
```

Entries fill the overlay and place themselves; the newest is on top; and the
back button closes the topmost before a page pops.

`Wrap` is the layout a `Row` cannot do: it puts children on a line and starts
a new one when the next would not fit. Tags, a toolbar of buttons, or a
paragraph built out of differently styled pieces all want it.

```rust
Wrap::new(tags).spacing(6.0).run_spacing(6.0)
```

Material is one of the design systems, not the only one: `shadcn_ui` is a
package the SDK ships, with the same widget names under shadcn's look.
See [design-systems.md](design-systems.md) for which to import and what each
one gives you.

## Gestures and input

```rust
GestureDetector::new(child)
    .on_tap(|| ())
    .on_tap_down(|| ())
    .on_tap_up(|| ())
    .on_tap_cancel(|| ())
    .behavior(HitTestBehavior::Opaque)
```

`MouseRegion` for hover and cursors, `IgnorePointer` to let taps through,
`EditableText` for a field without Material's decoration.

## Animation

Implicit — give it a new value and it finds its way there:
`AnimatedContainer`, `AnimatedOpacity`, `AnimatedPadding`, `AnimatedAlign`,
`AnimatedSwitcher`, `TweenAnimationBuilder`.

Explicit — you drive it with an `AnimationController`: `FadeTransition`,
`ScaleTransition`, `SlideTransition`, `RotationTransition`, `SizeTransition`,
`AlignTransition`, `Transform`, `AnimatedBuilder`. See
[state-and-async.md](state-and-async.md#animation).

## Async

`FutureBuilder::new(task, |context, snapshot| ...)` rebuilds as a `Task`
moves from waiting to done. See [state-and-async.md](state-and-async.md).

## Theme

`Theme::of(context)` inside `build`:

```rust
let theme = Theme::of(context);
theme.color_scheme.primary          // also: on_primary, surface, error, inverse_primary
theme.text_theme.headline_medium    // also: body_medium, title_large, label_small
```

Set it once at the root:

```rust
MaterialApp::new()
    .theme(ThemeData::new().color_scheme(ColorScheme::from_seed(Colors::DEEP_PURPLE)))
```

Dark mode is the same call with a dark scheme —
`ColorScheme::from_seed_dark(Colors::TEAL)` — so an app that can be switched
keeps the flag in the root state and hands down a different `ThemeData`.

## Making your own

A widget is a struct plus an `impl`. Stateless when everything it shows comes
from its fields:

```rust
struct Badge {
    count: i32,
}

impl StatelessWidget for Badge {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        Container::new()
            .padding(EdgeInsets::symmetric(2.0, 8.0))
            .decoration(
                BoxDecoration::new()
                    .color(theme.color_scheme.error)
                    .border_radius(BorderRadius::circular(10.0)),
            )
            .child(Text::new(self.count.to_string()))
            .into_widget()
    }
}
```

Use it like any other widget: `Badge { count: 3 }`.
