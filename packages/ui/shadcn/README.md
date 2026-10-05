# shadcn_ui

shadcn/ui, drawn by Crust.

[shadcn/ui](https://ui.shadcn.com) is not a component library you install — it
is a set of components you copy into a React project, built on Tailwind and
Radix, with a palette written in oklch and one `--radius` that everything else
is derived from. This package is that design, rebuilt on Crust's own renderer.
No web view, no CSS, no React: a button here is 36 logical pixels tall with 16
either side and an 8-pixel radius because that is what `h-9 px-4 rounded-md`
compiles to.

![The light theme](doc/gallery-light.png)

![The dark theme](doc/gallery-dark.png)

## Using it

```sh
crust pkg add shadcn_ui
```

which writes:

```yaml
# crust.yaml
dependencies:
  crust:
    sdk: crust
  shadcn_ui:
    sdk: crust
```

Then import this package **instead of** `crust::material`. It re-exports the
whole core widget set, so `Column`, `Row` and `Text` come with it, and the
names shadcn uses are shadcn's:

```rust
use shadcn_ui::*;

#[crust::main]
fn main() {
    run_app(App);
}

struct App;

impl StatelessWidget for App {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        Shadcn::light(Center::new(
            Card::new(children![
                CardHeader::new().title("Login").description("Enter your email to sign in."),
                CardContent::new(children![
                    Input::new().label("Email").placeholder("m@example.com"),
                    Input::new().label("Password").password(),
                ]),
                CardFooter::new(children![Button::new("Sign in").block().on_pressed(|| ())]).stretch(),
            ])
            .width(360.0),
        ))
        .into_widget()
    }
}
```

`Shadcn` goes at the root and carries the `Theme`. Every component reads it
from there, so switching to `Shadcn::dark(...)` repaints the whole app.
Without one they fall back to the light theme, so nothing looks broken while
you are still wiring things up.

## What is here

| Crust | shadcn | Notes |
|---|---|---|
| `Button` | `<Button />` | six variants, four sizes, `leading`/`trailing` icons |
| `Input`, `TextField` | `<Input />` | placeholder, password, invalid, optional label |
| `Textarea` | `<Textarea />` | several lines, growing with the text as `field-sizing-content` does |
| `Label` | `<Label />` | |
| `Table`, `TableRow`, `TableHead`, `TableCell` | `<Table />` and friends | header, body, footer, caption, row hover and selection |
| `DataTable`, `DataColumn`, `DataRow` | `<DataTable />` | the checkbox column, sortable headings, a row-actions button and the paging bar |
| `Card`, `CardHeader`, `CardTitle`, `CardDescription`, `CardContent`, `CardFooter` | `<Card />` | |
| `Dialog`, `AlertDialog` | `<Dialog />`, `<AlertDialog />` | over the page, dimming it; closes on the scrim, a button, or the back button |
| `Badge` | `<Badge />` | default, secondary, destructive, outline |
| `Alert` | `<Alert />` | default and destructive, with an icon |
| `Separator` | `<Separator />` | horizontal and vertical |
| `Checkbox`, `Switch` | `<Checkbox />`, `<Switch />` | |
| `Tabs`, `Tab` | `<Tabs />` | |
| `Avatar` | `<Avatar />` | image with an initials fallback |
| `Progress`, `Skeleton` | `<Progress />`, `<Skeleton />` | |

`TextField` is an alias of `Input`, so code written against Material keeps
building when the import changes.

## The theme

`Theme` holds the colours, the radii and the type scale. The palette is
shadcn's own, converted from oklch once:

| Token | Light | Dark |
|---|---|---|
| `background` | `#FFFFFF` | `#0A0A0A` |
| `foreground` | `#0A0A0A` | `#FAFAFA` |
| `card` | `#FFFFFF` | `#171717` |
| `primary` | `#171717` | `#E5E5E5` |
| `primary_foreground` | `#FAFAFA` | `#171717` |
| `secondary`, `muted`, `accent` | `#F5F5F5` | `#262626` |
| `muted_foreground` | `#737373` | `#A1A1A1` |
| `destructive` | `#E7000B` | `#FF6467` |
| `border`, `input` | `#E5E5E5` | white at 10% / 15% |
| `ring` | `#A1A1A1` | `#737373` |

`--radius: 0.625rem` becomes `Radius { sm: 6, md: 8, lg: 10, xl: 14 }`. Change
it the way a shadcn project changes the variable:

```rust
Shadcn::new(Theme::light().with_radius(4.0), app)   // sharper corners everywhere
```

Or replace the palette outright while keeping the rest:

```rust
let mut colors = Theme::dark().colors;
colors.primary = hex(0x7C3AED);
colors.primary_foreground = hex(0xFFFFFF);
Shadcn::new(Theme::dark().with_colors(colors), app)
```

## Running the gallery

```sh
cd packages/ui/shadcn/example
crust run
```

Every component, in both themes, with a switch in the corner.

## Not here yet

* **The components that need to be positioned against something else** —
  popover, dropdown menu and tooltip all hang off the widget that opened them,
  which needs a way to ask where that widget ended up on screen. The overlay
  they sit in exists now; the anchoring does not.
* **Sheet and command palette.** Both are an overlay entry aligned to an edge,
  so they are a short job on top of what `Dialog` already does.
* **Form**, which in shadcn is a binding to react-hook-form. The pieces it
  composes — `Label`, `Input`, `Checkbox`, the descriptions and the messages —
  are all here.

## Testing what it looks like

The package's own tests are worth reading if you are adding a component: they
check the numbers a shadcn user would recognise, by reading pixels off a
rendered frame rather than by inspecting the tree.

```sh
cd packages/ui/shadcn
crust test
```

## Credit and licence

The design, the token names and the numbers are shadcn/ui's, which is
[MIT-licensed](https://github.com/shadcn-ui/ui/blob/main/LICENSE.md) by
[shadcn](https://github.com/shadcn). None of its code is here — this is a
reimplementation in Rust against a different renderer. The Rust in this
package is licensed like the rest of Crust, MIT or Apache-2.0.
