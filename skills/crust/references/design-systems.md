# Design systems

Crust ships more than one set of components. Pick one per app and import it
instead of the others — they all define a `Theme`, and several define a `Card`,
a `Checkbox` and a `Switch`, so two glob imports in one file is an error the
moment you use a shared name.

| System | Import | Where it lives |
|---|---|---|
| Material 3 | `use crust::material::*;` | in the framework |
| shadcn/ui | `use shadcn_ui::*;` | `packages/ui/shadcn` |
| Cupertino | — | `packages/ui/cupertino`, not built yet |
| No design system | `use crust::widgets::*;` | in the framework |

`crust::material` and `shadcn_ui` both re-export `crust::widgets`, so whichever
you pick, one import gives you `Column`, `Row`, `Text`, `Container`,
`GestureDetector` and the rest as well.

## Depending on a package the SDK ships

```yaml
# crust.yaml
dependencies:
  crust:
    sdk: crust
  shadcn_ui:
    sdk: crust
```

`crust pkg add shadcn_ui` writes that for you.

`sdk: crust` means "a package this SDK carries". The command looks for a
`crust.yaml` with that name under the SDK's `packages/` folder, wherever it
sits — `shadcn_ui` is in `packages/ui/shadcn`, and the folder name does not
have to match. A package the SDK ships wins over a crates.io crate of the same
name; `crust pkg add name:^1.0.0` asks for the published one instead. Run
`crust pkg get` after editing the manifest by hand, as always.

If the name is wrong, `crust pkg get` says so rather than guessing a version.

---

# shadcn_ui

[shadcn/ui](https://ui.shadcn.com) rebuilt on Crust's renderer. It is the same
design, not a port of the code: the oklch palette converted to sRGB once, and
every Tailwind class resolved to the number it compiles to — `h-9` is 36,
`px-4` is 16, `rounded-md` is 8, `text-sm` is 14.

A complete, compiling app is in [../examples/shadcn.rs](../examples/shadcn.rs).

## The theme

One `Shadcn` at the root carries the theme; every component reads it from
there. Without one they fall back to the light theme, so a component used on
its own still looks right.

```rust
Shadcn::light(app)                       // or Shadcn::dark(app)
Shadcn::new(Theme::dark(), app)          // the long form
```

`Theme` has `colors`, `radius`, `text` and `dark`. Change it with the
builders rather than constructing one field by field:

```rust
Theme::light().with_radius(4.0)          // --radius, and the other three follow

let mut colors = Theme::dark().colors;   // the palette, one token at a time
colors.primary = hex(0x7C3AED);
colors.primary_foreground = hex(0xFFFFFF);
Theme::dark().with_colors(colors)
```

Read the theme inside your own widgets with `Theme::of(context)`. It works
from a `BuildContext` and from a `StateContext`.

| Token | Light | Dark |
|---|---|---|
| `background` / `foreground` | `#FFFFFF` / `#0A0A0A` | `#0A0A0A` / `#FAFAFA` |
| `card` / `card_foreground` | `#FFFFFF` / `#0A0A0A` | `#171717` / `#FAFAFA` |
| `primary` / `primary_foreground` | `#171717` / `#FAFAFA` | `#E5E5E5` / `#171717` |
| `secondary`, `muted`, `accent` | `#F5F5F5` | `#262626` |
| `muted_foreground` | `#737373` | `#A1A1A1` |
| `destructive` | `#E7000B` | `#FF6467` |
| `border`, `input` | `#E5E5E5` | white at 10% / 15% |
| `ring` | `#A1A1A1` | `#737373` |

`Radius { sm: 6, md: 8, lg: 10, xl: 14 }`, `TypeScale { xs: 12, sm: 14, base: 16, lg: 18 }`.

## Button

```rust
Button::new("Save changes").on_pressed(save)
Button::new("Cancel").outline().on_pressed(cancel)
Button::new("Delete").destructive().small().on_pressed(delete)
Button::new("Continue").block()                 // w-full
Button::icon(Icons::CHECK).ghost().on_pressed(confirm)
Button::new("Add").leading(Icon::new(Icons::ADD)).secondary().on_pressed(add)
Button::new("Not yet")                          // no handler = disabled
```

Variants: the default, `.secondary()`, `.destructive()`, `.outline()`,
`.ghost()`, `.link()`, or `.variant(ButtonVariant::Ghost)`.
Sizes: the default (36), `.small()` (32), `.large()` (40), and `Button::icon`
(36 square). `.block()` fills a bounded width and hugs an unbounded one, so in
a `Row` it needs an `Expanded` around it.

**A button with no `on_pressed` is disabled**, drawn at half opacity and
ignoring the pointer. That is how you spell a form that is not ready yet:
`.on_pressed_opt(is_valid.then(|| handler))`.

## Input, TextField and Label

```rust
Input::new()
    .label("Email")                  // a Label above it, already spaced
    .controller(email.clone())       // a TextEditingController you own
    .placeholder("m@example.com")
    .on_changed(|text| ...)
    .on_submitted(|text| ...)

Input::new().password()              // obscured
Input::new().invalid()               // aria-invalid: destructive border and ring
Input::new().enabled(false)
Input::new().width(240.0)            // otherwise it fills its column
```

`TextField` is an alias of `Input`, so code written against Material keeps
building once the import changes.

The focus ring is drawn **outside** the field and takes no room in the layout,
the way a CSS outline does — but the widget reserves 3 pixels around itself so
the halo is not clipped at the edge of a column. A field at the very edge of a
tight layout will look 3 pixels inset; that is deliberate.

## Textarea

```rust
Textarea::new()
    .label("Your message")
    .controller(message.clone())
    .placeholder("Type your message here.")
    .rows(3)                 // how tall it starts
    .max_rows(8)             // stop growing here and scroll inside
    .invalid()
    .on_changed(|text| ...)
```

`min-h-16` to start with, and it grows a line at a time as the text does —
shadcn's `field-sizing-content`. Enter puts in a new line rather than
submitting, the up and down arrows move between lines, and pasting keeps the
line breaks it was given.

## Table

```rust
Table::new()
    .caption("A list of your recent invoices.")
    .header(TableRow::new(children![
        TableHead::new("Invoice"),
        TableHead::new("Status"),
        TableHead::new("Amount").right(),
    ]))
    .rows(vec![
        TableRow::new(children![
            TableCell::new("INV001").medium(),
            TableCell::with(Badge::new("Paid").secondary()),
            TableCell::new("$250.00").right(),
        ])
        .selected(selected == Some(0)),
    ])
    .footer(TableRow::new(children![/* … */]))
```

`TableCell::new(text)` for a string, `TableCell::with(widget)` for anything
else. `.right()`, `.center()`, `.medium()` (font-medium) and `.muted()` on a
cell; `.right()` and `.center()` on a head.

By default the **first column takes the space left over** and the rest are as
wide as their widest cell, which is what a `w-full` HTML table does. Override
with `.column_widths([(0, FixedColumnWidth(120.0)), (2, IntrinsicColumnWidth())])`.

Rows tint on hover on their own. To make one **clickable**, put the handler on
a cell — the pointer lands on cells, not on rows:

```rust
TableCell::with(GestureDetector::new(Text::new(number)).on_tap(move || select(index)))
```

## DataTable

`<Table />` with what TanStack Table gives shadcn's data table: a checkbox
column, headings that sort, a row-actions button, and the bar underneath.

```rust
DataTable::new()
    .column(DataColumn::new("Status"))
    .column(DataColumn::new("Email").sortable(sort))   // a ghost button with arrows
    .column(DataColumn::new("Amount").right())
    .selectable(ticked)                 // one bool per row; adds the checkbox column
    .on_select(|row, now| ...)          // what that row's box would become
    .on_select_all(|now| ...)           // the heading's box
    .on_sort(|column| ...)              // sort your own rows and pass them back
    .on_action(|row| ...)               // adds the `…` column
    .rows(vec![DataRow::new(children![/* one widget per column */])])
    .caption("A list of your recent invoices.")
    .pagination()                       // `N of M row(s) selected` + Previous/Next
    .on_next(|| ...)                    // a paging button with no handler is disabled
```

**It shows the rows it is given.** Sorting, filtering and paging are yours to
do — `on_sort` says which column was clicked and `Sort::next()` gives the
direction to move to, exactly as TanStack leaves the data to you. If you
reorder the rows, reorder the `selectable` flags with them.

Left-aligned columns share the width left over and right-aligned ones are as
wide as their content, so an amount column stays snug against the actions.
`DataColumn::width(n)` overrides that.

A data table needs room: `WidgetTester::new` is a 420-wide phone, so tests for
one want `WidgetTester::with_size`.

## Dialog

```rust
// At build time, where there is a context:
Dialog::new()
    .title("Share this project")
    .description("Anyone with the link will be able to view it.")
    .content(children![Input::new().label("Link")])
    .action(Button::new("Cancel").outline().on_pressed(|| ()))
    .action(Button::new("Copy link").on_pressed(copy))
    .show(context);

// The one that has to be answered: no closing by clicking past it.
AlertDialog::new("Are you absolutely sure?")
    .description("This cannot be undone.")
    .cancel("Cancel")
    .confirm(Button::new("Continue").destructive().on_pressed(delete))
    .show(context);
```

A dialog goes into the [`Overlay`], so it escapes whatever clip, scroll view
or column the page is made of. `Shadcn` and `MaterialApp` both provide one.

**Opening one from a callback** needs a context that outlives the build:

```rust
let here = context.handle();              // a ContextHandle
Button::new("Open").on_pressed(move || {
    Dialog::new().title("Hello").show(&here);
})
```

An action button closes the dialog *and* runs its own handler — in that order.
`action_keeping_open` is for one that starts something the dialog then reports
on. `show` hands back an `OverlayEntry`, so whatever opened a dialog can also
close it.

## Card

```rust
Card::new(children![
    CardHeader::new()
        .title("Login")
        .description("Enter your email to sign in.")
        .action(Button::new("Sign up").link().on_pressed(sign_up)),
    CardContent::new(children![/* … */]).gap(16.0),
    CardFooter::new(children![Button::new("Sign in").block().on_pressed(submit)]).stretch(),
])
.width(360.0)
```

`CardTitle` and `CardDescription` are usable on their own as a page heading.
`CardFooter::new(...).stretch()` shares the width between its children, which
is what makes a `.block()` button fill it; `.between()` pushes them apart.

## The rest

```rust
Badge::new("Paid").secondary()          // .destructive(), .outline(), or the default
Alert::new().title("…").description("…").icon(Icons::INFO)   // .destructive()
Separator::new()                        // .vertical(), .spacing(16.0)
Checkbox::new(checked).label("Accept the terms").on_changed(|now| ...)
Switch::new(on).label("Airplane mode").on_changed(|now| ...)
Tabs::new(index)
    .tab(Tab::new("Account").content(widget))
    .tab(Tab::new("Password").content(widget))
    .on_changed(|index| ...)
Avatar::new("AM").image("https://example.com/me.png")
Progress::new(0.66)
Skeleton::new().width(240.0).height(16.0)
```

`Checkbox` and `Switch` are given **what they would become**, not what they
are: `on_changed(|now| ...)` receives the flipped value. Neither keeps its own
state — hold it in your `State` and pass it back in, the way Flutter's do.

`Separator::new()` fills the width it is given. A vertical one has no length of
its own, so it needs a parent that gives it one: a `Row` with
`CrossAxisAlignment::Stretch`, or a `SizedBox`.

## Writing tests against it

The package's own tests read pixels off a rendered frame rather than inspecting
the tree, which is what actually checks that something looks like shadcn:

```rust
let mut tester = WidgetTester::new(Shadcn::light(Center::new(Button::new("Go").on_pressed(|| ()))));
tester.pump();
let label = tester.find_text("Go").expect("the label is painted");
// `px-4`: the fill reaches 16 past the label.
assert_eq!(tester.pixel(Offset::new(label.left - 8.0, label.center().dy)), Color(0xFF171717));
```

Two things to know:

* A one-pixel line at a fractional position is split across two rows by
  anti-aliasing, so scan a couple of rows for the darkest rather than pinning
  the exact one.
* `Skeleton` pulses for as long as it is on screen, so a test with one in it
  must use `pump_for`, not `pump_and_settle` — there is never a frame with
  nothing animating.

## Not there yet

Dialog, sheet, popover, dropdown menu, tooltip and the command palette all
need an overlay layer that floats above the whole app, which does not exist in
Crust yet. `Form` is react-hook-form glue in shadcn; the pieces it composes are
all here.
