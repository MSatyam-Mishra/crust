//! # shadcn/ui for Crust
//!
//! shadcn/ui is a set of components you copy into a React project: a palette
//! written in oklch, a `--radius`, and about forty components built on
//! Tailwind classes. This package is the same design, drawn by Crust's own
//! renderer — no web view, no CSS, no React. A button here is 36 logical
//! pixels tall with 16 either side and an 8-pixel radius because that is what
//! `h-9 px-4 rounded-md` compiles to.
//!
//! ## Using it
//!
//! Add it beside the framework in your `crust.yaml`:
//!
//! ```yaml
//! dependencies:
//!   crust:
//!     sdk: crust
//!   shadcn_ui:
//!     sdk: crust
//! ```
//!
//! Then import this package *instead of* `crust::material`. It re-exports the
//! whole core widget set, so `Column`, `Text` and `Row` come with it, and the
//! names shadcn uses — `Button`, `Input`, `Table`, `Card` — are shadcn's:
//!
//! ```no_run
//! use shadcn_ui::*;
//!
//! fn main() {
//!     run_app(App);
//! }
//!
//! struct App;
//!
//! impl StatelessWidget for App {
//!     fn build(&self, _context: &mut BuildContext) -> Widget {
//!         Shadcn::light(Center::new(
//!             Card::new(children![
//!                 CardHeader::new().title("Login").description("Enter your email to sign in."),
//!                 CardContent::new(children![
//!                     Input::new().label("Email").placeholder("m@example.com"),
//!                     Input::new().label("Password").password(),
//!                 ]),
//!                 CardFooter::new(children![Button::new("Sign in").block()]).stretch(),
//!             ])
//!             .width(360.0),
//!         ))
//!         .into_widget()
//!     }
//! }
//! ```
//!
//! [`Shadcn`] goes at the root and carries the [`Theme`]; every component in
//! this package reads it from there. Without one they fall back to the light
//! theme, so nothing looks broken while you are still wiring things up.
//!
//! ## What is here
//!
//! | Component | shadcn |
//! |---|---|
//! | [`Button`] | `<Button />` — six variants, four sizes |
//! | [`Input`] (also [`TextField`]) | `<Input />` |
//! | [`Textarea`] | `<Textarea />` — several lines, growing with the text |
//! | [`Label`] | `<Label />` |
//! | [`Table`] | `<Table />` and everything in one |
//! | [`DataTable`] | `<DataTable />` — checkbox column, sortable headers, row actions |
//! | [`Card`] | `<Card />`, header, title, description, content, footer |
//! | [`Dialog`], [`AlertDialog`] | `<Dialog />`, `<AlertDialog />` — over the page, in the overlay |
//! | [`Badge`] | `<Badge />` |
//! | [`Alert`] | `<Alert />` |
//! | [`Separator`] | `<Separator />` |
//! | [`Checkbox`], [`Switch`] | `<Checkbox />`, `<Switch />` |
//! | [`Tabs`] | `<Tabs />` |
//! | [`Avatar`] | `<Avatar />` |
//! | [`Progress`], [`Skeleton`] | `<Progress />`, `<Skeleton />` |
//!
//! ## Mixing it with Material
//!
//! Don't, in one file. Both packages export a `Theme`, a `Card`, a `Checkbox`
//! and a `Switch`, and two glob imports of the same name is an error the
//! moment you use it. Import one or the other; if a file really needs both,
//! import this one and reach for `crust::material::Foo` by path.

#![deny(rustdoc::broken_intra_doc_links)]

mod alert;
mod avatar;
mod badge;
mod button;
mod card;
mod data_table;
mod dialog;
mod focus;
mod input;
mod progress;
mod separator;
mod table;
mod tabs;
mod textarea;
mod theme;
mod toggle;

// The core widget set, so one import is enough. A name defined below wins over
// anything this brings in, which is how `Table` here means shadcn's table and
// not the layout primitive it is built on.
pub use crust::widgets::*;

pub use crate::alert::{Alert, AlertVariant};
pub use crate::avatar::{Avatar, AVATAR_SIZE};
pub use crate::badge::{Badge, BadgeVariant, BADGE_HEIGHT};
pub use crate::button::{Button, ButtonState, Size as ButtonSize, Variant as ButtonVariant};
pub use crate::data_table::{
    DataColumn, DataRow, DataTable, Sort, ACTIONS_COLUMN, CHECKBOX_COLUMN,
};
pub use crate::dialog::{AlertDialog, Dialog, DIALOG_PADDING, DIALOG_WIDTH, SCRIM_OPACITY};
pub use crate::card::{Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle, CARD_GAP, CARD_PADDING};
pub use crate::input::{Input, InputState, Label, INPUT_HEIGHT};
pub use crate::progress::{Progress, Skeleton, SkeletonState, PROGRESS_HEIGHT};
pub use crate::separator::Separator;
pub use crate::table::{CellAlign, Table, TableCell, TableHead, TableRow, TableState, CELL_PADDING, HEAD_HEIGHT};
pub use crate::tabs::{Tab, Tabs, TabsState, TABS_HEIGHT, TABS_INSET};
pub use crate::textarea::{Textarea, TEXTAREA_MIN_HEIGHT};
pub use crate::theme::{hex, Colors as ThemeColors, Radius, Shadcn, Theme, TypeScale, SPACE};
pub use crate::toggle::{
    Checkbox, CheckboxState, Switch, SwitchState, CHECKBOX_SIZE, SWITCH_HEIGHT, SWITCH_THUMB, SWITCH_WIDTH,
};

/// The name Flutter and Material give the same widget. Code written against
/// `crust::material::TextField` keeps building when the import changes.
pub use crate::input::Input as TextField;

/// Crust's own `Table`, which this package's [`Table`] is laid out with.
/// Only needed for the column-width types, which are re-exported above.
pub use crust::widgets::Table as LayoutTable;
/// Crust's plain row and cell, for the same reason.
pub use crust::widgets::{TableCell as LayoutTableCell, TableRow as LayoutTableRow};
