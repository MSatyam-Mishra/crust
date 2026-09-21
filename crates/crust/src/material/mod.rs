//! Material Design widgets — the equivalent of `package:flutter/material.dart`.
//!
//! `use crust::material::*;` brings in everything: the core widgets plus Material.

mod app;
mod buttons;
mod components;
mod data_table;
mod progress;
mod scaffold;
mod theme;
mod tooltip;

pub use self::app::{MaterialApp, MaterialPageRoute, Navigator, NavigatorState, PageTransition};
pub use self::buttons::{
    ButtonStyle, ElevatedButton, FilledButton, FloatingActionButton, IconButton, InkWell, Material, OutlinedButton,
    TextButton,
};
pub use self::data_table::{
    DataCell, DataColumn, DataRow, DataTable, DataTableSource, IntoDataCells, IntoDataColumns, IntoDataRows,
    PaginatedDataTable, SortCallback,
};
pub use self::progress::{CircularProgressIndicator, LinearProgressIndicator};
pub use self::components::{Card, Checkbox, CircleAvatar, Divider, InputDecoration, ListTile, Switch, TextField};
pub use self::scaffold::{AppBar, Scaffold};
pub use self::theme::{Brightness, ColorScheme, TextTheme, Theme, ThemeData};
pub use self::tooltip::Tooltip;
pub use crate::widgets::*;
