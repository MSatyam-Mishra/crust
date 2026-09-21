//! `DataTable` and `PaginatedDataTable`: Material data tables with sorting,
//! selection checkboxes and pagination.
//!
//! ```ignore
//! DataTable::new(
//!     vec![
//!         DataColumn::new(Text::new("Name")),
//!         DataColumn::new(Text::new("Age")).numeric(true),
//!     ],
//!     vec![DataRow::new(vec![DataCell::new(Text::new("Ada")), DataCell::new(Text::new("36"))])],
//! )
//! ```

use std::rc::Rc;

use crate::color::Color;
use crate::decoration::{BorderSide, BoxDecoration};
use crate::framework::{
    BuildContext, IntoWidget, State, StateContext, StatefulWidget, StatelessWidget, ValueChanged, VoidCallback, Widget,
};
use crate::geometry::{Alignment, BoxConstraints, EdgeInsets, Axis};
use crate::material::buttons::{IconButton, InkWell};
use crate::material::components::{Card, Checkbox};
use crate::material::theme::Theme;
use crate::text::TextStyle;
use crate::widgets::{
    Align, Center, Column, ConstrainedBox, Container, CrossAxisAlignment, DefaultTextStyle, Icon, Icons,
    MainAxisAlignment, MainAxisSize, Padding, Row, SingleChildScrollView, SizedBox, Table, TableBorder,
    TableCellVerticalAlignment, TableColumnWidth, TableRow, Text,
};

/// Called when a sortable column heading is tapped: `(column_index, ascending)`.
pub type SortCallback = Rc<dyn Fn(usize, bool)>;

/// A column of a [`DataTable`].
#[derive(Clone)]
pub struct DataColumn {
    pub label: Widget,
    pub tooltip: Option<String>,
    /// Numeric columns are right-aligned.
    pub numeric: bool,
    pub on_sort: Option<SortCallback>,
}

impl DataColumn {
    pub fn new<M>(label: impl IntoWidget<M>) -> Self {
        DataColumn { label: label.into_widget(), tooltip: None, numeric: false, on_sort: None }
    }

    pub fn label<M>(mut self, label: impl IntoWidget<M>) -> Self {
        self.label = label.into_widget();
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    pub fn numeric(mut self, numeric: bool) -> Self {
        self.numeric = numeric;
        self
    }

    /// Makes the column sortable; the callback receives the column index and
    /// whether the new order is ascending.
    pub fn on_sort(mut self, f: impl Fn(usize, bool) + 'static) -> Self {
        self.on_sort = Some(Rc::new(f));
        self
    }
}

/// Shown when a `DataColumn` ends up outside a table.
impl StatelessWidget for DataColumn {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        self.label.clone()
    }
}

/// One cell of a [`DataRow`].
#[derive(Clone)]
pub struct DataCell {
    pub child: Widget,
    pub placeholder: bool,
    pub show_edit_icon: bool,
    pub on_tap: Option<VoidCallback>,
}

impl DataCell {
    pub fn new<M>(child: impl IntoWidget<M>) -> Self {
        DataCell { child: child.into_widget(), placeholder: false, show_edit_icon: false, on_tap: None }
    }

    /// An empty cell (`DataCell.empty`).
    pub fn empty() -> Self {
        DataCell::new(SizedBox::shrink())
    }

    /// Dims the content, for "no value yet" cells.
    pub fn placeholder(mut self, placeholder: bool) -> Self {
        self.placeholder = placeholder;
        self
    }

    pub fn show_edit_icon(mut self, show: bool) -> Self {
        self.show_edit_icon = show;
        self
    }

    pub fn on_tap(mut self, f: impl Fn() + 'static) -> Self {
        self.on_tap = Some(Rc::new(f));
        self
    }
}

impl StatelessWidget for DataCell {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        self.child.clone()
    }
}

/// A row of a [`DataTable`].
#[derive(Clone, Default)]
pub struct DataRow {
    pub cells: Vec<DataCell>,
    pub selected: bool,
    pub on_select_changed: Option<ValueChanged<bool>>,
    pub on_long_press: Option<VoidCallback>,
    pub color: Option<Color>,
}

impl DataRow {
    pub fn new(cells: impl IntoDataCells) -> Self {
        DataRow { cells: cells.into_data_cells(), ..DataRow::default() }
    }

    /// `DataRow.byIndex(index: i, cells: [...])`; the index is only used for keys.
    pub fn by_index(_index: usize, cells: impl IntoDataCells) -> Self {
        DataRow::new(cells)
    }

    pub fn cells(mut self, cells: impl IntoDataCells) -> Self {
        self.cells = cells.into_data_cells();
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Shows a checkbox and makes the whole row tappable.
    pub fn on_select_changed(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_select_changed = Some(Rc::new(f));
        self
    }

    pub fn on_long_press(mut self, f: impl Fn() + 'static) -> Self {
        self.on_long_press = Some(Rc::new(f));
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

impl StatelessWidget for DataRow {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        Row::new(self.cells.iter().map(|c| c.child.clone()).collect()).into_widget()
    }
}

macro_rules! into_list {
    ($trait:ident, $method:ident, $item:ty) => {
        /// Accepts either typed values or the widgets the `flutter!` syntax produces.
        pub trait $trait {
            fn $method(self) -> Vec<$item>;
        }

        impl $trait for Vec<$item> {
            fn $method(self) -> Vec<$item> {
                self
            }
        }

        impl $trait for Vec<Widget> {
            fn $method(self) -> Vec<$item> {
                self.into_iter().filter_map(|w| w.downcast_ref::<$item>().cloned()).collect()
            }
        }
    };
}

into_list!(IntoDataColumns, into_data_columns, DataColumn);
into_list!(IntoDataRows, into_data_rows, DataRow);
into_list!(IntoDataCells, into_data_cells, DataCell);

// ---------------------------------------------------------------------------
// DataTable
// ---------------------------------------------------------------------------

/// A Material data table.
pub struct DataTable {
    columns: Vec<DataColumn>,
    rows: Vec<DataRow>,
    sort_column_index: Option<usize>,
    sort_ascending: bool,
    on_select_all: Option<ValueChanged<bool>>,
    show_checkbox_column: bool,
    heading_row_height: f32,
    data_row_height: f32,
    horizontal_margin: f32,
    column_spacing: f32,
    divider_thickness: f32,
    show_bottom_border: bool,
    heading_row_color: Option<Color>,
    heading_text_style: Option<TextStyle>,
    data_text_style: Option<TextStyle>,
    border: Option<TableBorder>,
}

impl Default for DataTable {
    fn default() -> Self {
        DataTable::new(Vec::<DataColumn>::new(), Vec::<DataRow>::new())
    }
}

impl DataTable {
    pub fn new(columns: impl IntoDataColumns, rows: impl IntoDataRows) -> Self {
        DataTable {
            columns: columns.into_data_columns(),
            rows: rows.into_data_rows(),
            sort_column_index: None,
            sort_ascending: true,
            on_select_all: None,
            show_checkbox_column: true,
            heading_row_height: 56.0,
            data_row_height: 52.0,
            horizontal_margin: 24.0,
            column_spacing: 56.0,
            divider_thickness: 1.0,
            show_bottom_border: false,
            heading_row_color: None,
            heading_text_style: None,
            data_text_style: None,
            border: None,
        }
    }

    pub fn columns(mut self, columns: impl IntoDataColumns) -> Self {
        self.columns = columns.into_data_columns();
        self
    }

    pub fn rows(mut self, rows: impl IntoDataRows) -> Self {
        self.rows = rows.into_data_rows();
        self
    }

    /// Which column the data is sorted by (shows the arrow).
    pub fn sort_column_index(mut self, index: usize) -> Self {
        self.sort_column_index = Some(index);
        self
    }

    pub fn sort_ascending(mut self, ascending: bool) -> Self {
        self.sort_ascending = ascending;
        self
    }

    /// Shows the "select all" checkbox in the heading row.
    pub fn on_select_all(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_select_all = Some(Rc::new(f));
        self
    }

    pub fn show_checkbox_column(mut self, show: bool) -> Self {
        self.show_checkbox_column = show;
        self
    }

    pub fn heading_row_height(mut self, height: f32) -> Self {
        self.heading_row_height = height;
        self
    }

    pub fn data_row_height(mut self, height: f32) -> Self {
        self.data_row_height = height;
        self
    }

    /// Flutter's `dataRowMinHeight` (Crust uses one height for every data row).
    pub fn data_row_min_height(self, height: f32) -> Self {
        self.data_row_height(height)
    }

    pub fn data_row_max_height(self, height: f32) -> Self {
        self.data_row_height(height)
    }

    pub fn horizontal_margin(mut self, margin: f32) -> Self {
        self.horizontal_margin = margin;
        self
    }

    pub fn column_spacing(mut self, spacing: f32) -> Self {
        self.column_spacing = spacing;
        self
    }

    pub fn divider_thickness(mut self, thickness: f32) -> Self {
        self.divider_thickness = thickness;
        self
    }

    pub fn show_bottom_border(mut self, show: bool) -> Self {
        self.show_bottom_border = show;
        self
    }

    pub fn heading_row_color(mut self, color: Color) -> Self {
        self.heading_row_color = Some(color);
        self
    }

    pub fn heading_text_style(mut self, style: TextStyle) -> Self {
        self.heading_text_style = Some(style);
        self
    }

    pub fn data_text_style(mut self, style: TextStyle) -> Self {
        self.data_text_style = Some(style);
        self
    }

    pub fn border(mut self, border: TableBorder) -> Self {
        self.border = Some(border);
        self
    }

    fn has_checkboxes(&self) -> bool {
        self.show_checkbox_column && (self.on_select_all.is_some() || self.rows.iter().any(|r| r.on_select_changed.is_some()))
    }

    /// Horizontal padding of the cell in `column`, following Material's spec.
    fn cell_padding(&self, column: usize, columns: usize, checkboxes: bool) -> EdgeInsets {
        let left = if column == 0 && !checkboxes { self.horizontal_margin } else { self.column_spacing / 2.0 };
        let right = if column + 1 == columns { self.horizontal_margin } else { self.column_spacing / 2.0 };
        EdgeInsets::only().left(left).right(right)
    }
}

impl StatelessWidget for DataTable {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        let cs = theme.color_scheme;
        let checkboxes = self.has_checkboxes();
        let columns = self.columns.len();

        let heading_style = self
            .heading_text_style
            .clone()
            .unwrap_or_else(|| theme.text_theme.title_small.color(cs.on_surface))
            .font_weight(crate::text::FontWeight::W500);
        let data_style = self.data_text_style.clone().unwrap_or_else(|| theme.text_theme.body_medium.color(cs.on_surface));

        // Heading row.
        let mut heading_cells: Vec<Widget> = Vec::new();
        if checkboxes {
            let all_selected = !self.rows.is_empty() && self.rows.iter().all(|r| r.selected);
            let mut checkbox = Checkbox::new(all_selected);
            if let Some(cb) = &self.on_select_all {
                let cb = cb.clone();
                checkbox = checkbox.on_changed(move |v| cb(v));
            }
            heading_cells.push(
                Padding::new(EdgeInsets::only().left(self.horizontal_margin - 12.0), Center::new(checkbox)).into_widget(),
            );
        }
        for (index, column) in self.columns.iter().enumerate() {
            let sorted = self.sort_column_index == Some(index);
            let mut content: Vec<Widget> = vec![column.label.clone()];
            if sorted {
                let icon = if self.sort_ascending { Icons::ARROW_UPWARD } else { Icons::ARROW_DOWNWARD };
                content.push(
                    Padding::new(EdgeInsets::only().left(4.0), Icon::new(icon).size(16.0).color(cs.on_surface))
                        .into_widget(),
                );
            }
            let label = Row::new(content)
                .main_axis_size(MainAxisSize::Min)
                .main_axis_alignment(if column.numeric { MainAxisAlignment::End } else { MainAxisAlignment::Start });
            let label: Widget = match &column.on_sort {
                Some(on_sort) => {
                    let on_sort = on_sort.clone();
                    // Tapping a sorted column reverses it; another column starts ascending.
                    let ascending = if sorted { !self.sort_ascending } else { true };
                    InkWell::new(Padding::new(EdgeInsets::symmetric(0.0, 4.0), label))
                        .on_tap(move || on_sort(index, ascending))
                        .into_widget()
                }
                None => label.into_widget(),
            };
            heading_cells.push(
                Padding::new(
                    self.cell_padding(index, columns, checkboxes),
                    Align::new(if column.numeric { Alignment::CENTER_RIGHT } else { Alignment::CENTER_LEFT }, label),
                )
                .into_widget(),
            );
        }
        let heading_row = TableRow::new(vec![SizedBox::new()
            .height(self.heading_row_height)
            .child(DefaultTextStyle::new(heading_style, Row::new(heading_cells)))
            .into_widget()]);

        // Data rows.
        let divider = BorderSide::new(cs.outline_variant, self.divider_thickness);
        let mut rows: Vec<TableRow> = Vec::new();
        for (index, row) in self.rows.iter().enumerate() {
            let mut cells: Vec<Widget> = Vec::new();
            if checkboxes {
                let mut checkbox = Checkbox::new(row.selected);
                if let Some(cb) = &row.on_select_changed {
                    let cb = cb.clone();
                    checkbox = checkbox.on_changed(move |v| cb(v));
                }
                cells.push(
                    Padding::new(EdgeInsets::only().left(self.horizontal_margin - 12.0), Center::new(checkbox))
                        .into_widget(),
                );
            }
            for (column_index, column) in self.columns.iter().enumerate() {
                let cell = row.cells.get(column_index).cloned().unwrap_or_else(DataCell::empty);
                let mut content: Vec<Widget> = vec![cell.child.clone()];
                if cell.show_edit_icon {
                    content.push(
                        Padding::new(EdgeInsets::only().left(8.0), Icon::new(Icons::EDIT).size(16.0).color(cs.on_surface_variant))
                            .into_widget(),
                    );
                }
                let mut content: Widget = Row::new(content)
                    .main_axis_size(MainAxisSize::Min)
                    .main_axis_alignment(if column.numeric { MainAxisAlignment::End } else { MainAxisAlignment::Start })
                    .into_widget();
                if cell.placeholder {
                    content = DefaultTextStyle::new(data_style.clone().color(cs.on_surface.with_opacity(0.38)), content).into_widget();
                }
                if let Some(on_tap) = &cell.on_tap {
                    let on_tap = on_tap.clone();
                    content = InkWell::new(content).on_tap(move || on_tap()).into_widget();
                }
                cells.push(
                    Padding::new(
                        self.cell_padding(column_index, columns, checkboxes),
                        Align::new(if column.numeric { Alignment::CENTER_RIGHT } else { Alignment::CENTER_LEFT }, content),
                    )
                    .into_widget(),
                );
            }

            let background = row
                .color
                .or_else(|| row.selected.then(|| cs.primary.with_opacity(0.08)))
                .unwrap_or(crate::color::Colors::TRANSPARENT);
            let mut decoration = BoxDecoration::new().color(background);
            let last = index + 1 == self.rows.len();
            if !last || self.show_bottom_border {
                decoration = decoration.border(crate::decoration::Border { side: divider });
            }
            let content = SizedBox::new()
                .height(self.data_row_height)
                .child(DefaultTextStyle::new(data_style.clone(), Row::new(cells)));
            let content: Widget = match &row.on_select_changed {
                Some(cb) => {
                    let (cb, selected) = (cb.clone(), row.selected);
                    InkWell::new(content).on_tap(move || cb(!selected)).into_widget()
                }
                None => content.into_widget(),
            };
            rows.push(TableRow::new(vec![content]).decoration(decoration));
        }

        // One outer column so the heading row stays above the data rows.
        let heading: Widget = match self.heading_row_color {
            Some(color) => Container::new().color(color).child(heading_row.clone()).into_widget(),
            None => heading_row.into_widget(),
        };
        let mut children: Vec<Widget> = vec![heading];
        children.extend(rows.into_iter().map(|r| {
            let decoration = r.decoration.clone();
            let child = r.children.first().cloned().unwrap_or_else(|| SizedBox::shrink().into_widget());
            match decoration {
                Some(d) => Container::new().decoration(d).child(child).into_widget(),
                None => child,
            }
        }));

        let mut table = Column::new(children).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min).into_widget();
        if let Some(border) = self.border {
            table = Table::new(vec![TableRow::new(vec![table])])
                .border(border)
                .default_column_width(TableColumnWidth::Flex(1.0))
                .default_vertical_alignment(TableCellVerticalAlignment::Fill)
                .into_widget();
        }
        table
    }
}

// ---------------------------------------------------------------------------
// PaginatedDataTable
// ---------------------------------------------------------------------------

/// Supplies rows to a [`PaginatedDataTable`], like Flutter's `DataTableSource`.
pub trait DataTableSource {
    fn row_count(&self) -> usize;
    fn get_row(&self, index: usize) -> Option<DataRow>;
    fn selected_row_count(&self) -> usize {
        0
    }
    fn is_row_count_approximate(&self) -> bool {
        false
    }
}

/// Any list of rows works as a source.
impl DataTableSource for Vec<DataRow> {
    fn row_count(&self) -> usize {
        self.len()
    }
    fn get_row(&self, index: usize) -> Option<DataRow> {
        self.get(index).cloned()
    }
    fn selected_row_count(&self) -> usize {
        self.iter().filter(|r| r.selected).count()
    }
}

/// A [`DataTable`] that shows one page of rows at a time, with a footer.
pub struct PaginatedDataTable {
    header: Option<Widget>,
    actions: Vec<Widget>,
    columns: Vec<DataColumn>,
    source: Rc<dyn DataTableSource>,
    rows_per_page: usize,
    sort_column_index: Option<usize>,
    sort_ascending: bool,
    on_select_all: Option<ValueChanged<bool>>,
    on_page_changed: Option<ValueChanged<usize>>,
    show_checkbox_column: bool,
    show_first_last_buttons: bool,
    column_spacing: f32,
    horizontal_margin: f32,
}

impl PaginatedDataTable {
    pub fn new(columns: impl IntoDataColumns, source: Rc<dyn DataTableSource>) -> Self {
        PaginatedDataTable {
            header: None,
            actions: Vec::new(),
            columns: columns.into_data_columns(),
            source,
            rows_per_page: 10,
            sort_column_index: None,
            sort_ascending: true,
            on_select_all: None,
            on_page_changed: None,
            show_checkbox_column: true,
            show_first_last_buttons: false,
            column_spacing: 56.0,
            horizontal_margin: 24.0,
        }
    }

    /// A table over a fixed list of rows.
    pub fn from_rows(columns: impl IntoDataColumns, rows: Vec<DataRow>) -> Self {
        Self::new(columns, Rc::new(rows))
    }

    pub fn header<M>(mut self, header: impl IntoWidget<M>) -> Self {
        self.header = Some(header.into_widget());
        self
    }

    pub fn actions(mut self, actions: Vec<Widget>) -> Self {
        self.actions = actions;
        self
    }

    pub fn rows_per_page(mut self, rows: usize) -> Self {
        self.rows_per_page = rows.max(1);
        self
    }

    pub fn sort_column_index(mut self, index: usize) -> Self {
        self.sort_column_index = Some(index);
        self
    }

    pub fn sort_ascending(mut self, ascending: bool) -> Self {
        self.sort_ascending = ascending;
        self
    }

    pub fn on_select_all(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_select_all = Some(Rc::new(f));
        self
    }

    /// Called with the index of the first row of the new page.
    pub fn on_page_changed(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_page_changed = Some(Rc::new(f));
        self
    }

    pub fn show_checkbox_column(mut self, show: bool) -> Self {
        self.show_checkbox_column = show;
        self
    }

    pub fn show_first_last_buttons(mut self, show: bool) -> Self {
        self.show_first_last_buttons = show;
        self
    }

    pub fn column_spacing(mut self, spacing: f32) -> Self {
        self.column_spacing = spacing;
        self
    }

    pub fn horizontal_margin(mut self, margin: f32) -> Self {
        self.horizontal_margin = margin;
        self
    }
}

pub struct PaginatedDataTableState {
    first_row: usize,
}

impl StatefulWidget for PaginatedDataTable {
    type State = PaginatedDataTableState;
    fn create_state(&self) -> PaginatedDataTableState {
        PaginatedDataTableState { first_row: 0 }
    }
}

impl State for PaginatedDataTableState {
    type Widget = PaginatedDataTable;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let theme = Theme::of(context);
        let cs = theme.color_scheme;
        let total = widget.source.row_count();
        let per_page = widget.rows_per_page;
        let first = self.first_row.min(total.saturating_sub(1) / per_page * per_page);
        let last = (first + per_page).min(total);

        let rows: Vec<DataRow> = (first..last).filter_map(|i| widget.source.get_row(i)).collect();
        let mut table = DataTable::new(widget.columns.clone(), rows)
            .show_checkbox_column(widget.show_checkbox_column)
            .column_spacing(widget.column_spacing)
            .horizontal_margin(widget.horizontal_margin)
            .sort_ascending(widget.sort_ascending);
        if let Some(index) = widget.sort_column_index {
            table = table.sort_column_index(index);
        }
        if let Some(cb) = &widget.on_select_all {
            let cb = cb.clone();
            table = table.on_select_all(move |v| cb(v));
        }

        // Header: a title, or "N selected" while rows are selected.
        let selected = widget.source.selected_row_count();
        let header: Option<Widget> = if selected > 0 {
            Some(Text::new(format!("{selected} selected")).style(theme.text_theme.title_medium.color(cs.primary)).into_widget())
        } else {
            widget.header.clone()
        };
        let mut children: Vec<Widget> = Vec::new();
        if header.is_some() || !widget.actions.is_empty() {
            let mut bar: Vec<Widget> = Vec::new();
            bar.push(
                crate::widgets::Expanded::new(
                    header.unwrap_or_else(|| SizedBox::shrink().into_widget()),
                )
                .into_widget(),
            );
            bar.extend(widget.actions.clone());
            children.push(
                Padding::new(
                    EdgeInsets::symmetric(0.0, widget.horizontal_margin).top(8.0),
                    SizedBox::new().height(64.0).child(Row::new(bar)),
                )
                .into_widget(),
            );
        }
        children.push(
            SingleChildScrollView::new(table).scroll_direction(Axis::Horizontal).into_widget(),
        );

        // Footer: page range and navigation.
        let page_text = if total == 0 {
            "0 of 0".to_string()
        } else {
            let approx = if widget.source.is_row_count_approximate() { "~" } else { "" };
            format!("{}–{} of {approx}{}", first + 1, last, total)
        };
        let handle = context.state_handle();
        let on_page_changed = widget.on_page_changed.clone();
        let go = move |target: usize| {
            let handle = handle.clone();
            let on_page_changed = on_page_changed.clone();
            move || {
                handle.set_state(|s| s.first_row = target);
                if let Some(cb) = &on_page_changed {
                    cb(target);
                }
            }
        };
        let mut nav: Vec<Widget> = vec![
            Text::new(format!("Rows per page: {per_page}"))
                .style(theme.text_theme.body_small.color(cs.on_surface_variant))
                .into_widget(),
            SizedBox::new().width(24.0).into_widget(),
            Text::new(page_text).style(theme.text_theme.body_small.color(cs.on_surface_variant)).into_widget(),
            SizedBox::new().width(8.0).into_widget(),
        ];
        let previous = first.saturating_sub(per_page);
        let next = first + per_page;
        if widget.show_first_last_buttons {
            let mut button = IconButton::new(Icon::new(Icons::FIRST_PAGE));
            if first > 0 {
                button = button.on_pressed(go(0));
            }
            nav.push(button.into_widget());
        }
        let mut back = IconButton::new(Icon::new(Icons::CHEVRON_LEFT));
        if first > 0 {
            back = back.on_pressed(go(previous));
        }
        nav.push(back.into_widget());
        let mut forward = IconButton::new(Icon::new(Icons::CHEVRON_RIGHT));
        if next < total {
            forward = forward.on_pressed(go(next));
        }
        nav.push(forward.into_widget());
        if widget.show_first_last_buttons {
            let mut button = IconButton::new(Icon::new(Icons::LAST_PAGE));
            if next < total {
                let last_page = (total.saturating_sub(1)) / per_page * per_page;
                button = button.on_pressed(go(last_page));
            }
            nav.push(button.into_widget());
        }
        children.push(
            Padding::new(
                EdgeInsets::symmetric(8.0, 8.0),
                Row::new(nav).main_axis_alignment(MainAxisAlignment::End),
            )
            .into_widget(),
        );

        Card::new(
            ConstrainedBox::new(
                BoxConstraints::new(0.0, f32::INFINITY, 0.0, f32::INFINITY),
                Column::new(children).main_axis_size(MainAxisSize::Min).cross_axis_alignment(CrossAxisAlignment::Stretch),
            ),
        )
        .into_widget()
    }
}
