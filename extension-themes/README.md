# Crust Dracula

A darker Dracula, in the orange of the [Crust](https://github.com/MSatyam-Mishra/crust)
framework's own mark — with a file icon set drawn to match.

> **Based on [Sweet Dracula](https://github.com/PROxZIMA/sweet-dracula) by
> PROxZIMA** (MIT), itself a fork of [Dracula](https://draculatheme.com) (MIT).
> This theme is that work with a different palette and a wider spread of
> languages; the original's licence travels with it.

![The theme in a window](images/preview-window.png)

## Where it comes from

[Sweet Dracula](https://github.com/PROxZIMA/sweet-dracula) is the base, and its
171 token rules come across as they are, so every language it already knew
stays coloured. Three things changed:

1. **The purple became orange.** Sweet Dracula's `#BD93F9` carries constants,
   `self`, decorators and headings; its `#FFB86C` carries parameters and
   generics. Both move onto one ramp, taken from the Crust icon:

   | | | | | | | |
   |---|---|---|---|---|---|---|
   | `#DE5E28` | `#EF7238` | `#FF8C42` | `#FFA45C` | `#FFC478` | `#FFDCA8` | `#FFECD2` |

2. **Every surface went darker.** Each colour dark enough to be a background is
   taken down a quarter, keeping its hue: the editor from `#161925` to
   `#10121B`, with widgets raised above it and the frame sunk below.

3. **More languages.** Keywords, declarations, operators, constants, macros and
   `self` now sit on the ramp, so code reads as one colour deepening and
   lifting. Cyan types, green functions and yellow strings stay as the anchors
   that keep it scannable; pink is kept for markup tags and regular
   expressions, where it earns its place.

![Rust, Flutter, Swift and the rest](images/preview-code.png)

Tuned for what a cross-platform project holds: **Rust** (lifetimes, macros,
attributes, `unsafe`), **Flutter/Dart**, **Swift**, **Kotlin**,
**JavaScript/TypeScript** (including JSX), **HTML**, **CSS/SCSS**, **YAML**,
**TOML**, **JSON** and **Markdown**. rust-analyzer's semantic tokens are
covered too — macros, lifetimes, `self`, enum members, unresolved references,
and mutable bindings underlined.

## About gradients

VS Code paints every colour in a theme flat. There is no gradient to give, in
the editor or anywhere else, and no extension can add one without patching the
app. So the gradient here is **stepped**, in the places where steps mean
something:

- **nested brackets** walk the ramp, deep at the outside and cream inside;
- **Markdown headings** do the same, `#` through `######`;
- **the window's surfaces** step from the frame up through the editor to the
  menus floating over it;
- **the terminal's** yellows, reds and their bright variants come from it too.

## The icons

![The file icons](images/preview-icons.png)

Thirty-three icons on one 16-pixel grid, in the same palette. `pubspec.yaml`
and `main.rs` wear the Crust mark, and folders are tinted by what is in them:
`lib` orange, `test` green, `assets` gold, the platform folders (`android`,
`ios`, `web`, `windows`, `macos`, `linux`) cyan, and `build`, `target` and
`node_modules` dimmed out of the way.

## Turning them on

- **Theme:** `Ctrl+K Ctrl+T` (`Cmd+K Cmd+T`) → **Crust Dracula**
- **Icons:** `Ctrl+Shift+P` → *File Icon Theme* → **Crust Icons**

Or in `settings.json`:

```json
{
  "workbench.colorTheme": "Crust Dracula",
  "workbench.iconTheme": "crust-icons"
}
```

## Crust

The framework this was drawn for is [Crust](https://github.com/MSatyam-Mishra/crust):
Flutter-style widgets, `setState`, `pubspec.yaml` and `crust run`, in Rust. Its
tooling is the separate **Crust** extension — this one is only the colours, and
needs nothing else installed.

## Licence

MIT.

This theme is derived from **Sweet Dracula** by PROxZIMA —
<https://github.com/PROxZIMA/sweet-dracula> — which is derived from **Dracula**
(Copyright © 2016 Dracula Theme). Both are MIT, and their notice travels with
this theme in [themes/LICENSE-sweet-dracula](themes/LICENSE-sweet-dracula).
Thanks to both for the groundwork.
