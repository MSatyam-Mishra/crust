//! `<DataTable />`: the table with the furniture on it.
//!
//! shadcn's data table is [`Table`](crate::Table) plus what TanStack Table
//! gives it — a checkbox down the left that selects rows, headers you can
//! click to sort by, and a row-actions button at the end of every row. This is
//! the same table with the same three things, drawn the same way.
//!
//! Sorting, filtering and paging are the caller's: this draws the controls and
//! says what was clicked, and the rows it is handed are the rows it shows.
//! That is how TanStack works too — the table is a view of your data, not the
//! owner of it.
//!
//! ```no_run
//! use shadcn_ui::*;
//!
//! # fn demo(selected: Vec<bool>, sort: Sort) -> Widget {
//! DataTable::new()
//!     .column(DataColumn::new("Status"))
//!     .column(DataColumn::new("Email").sortable(sort))
//!     .column(DataColumn::new("Amount").right())
//!     .selectable(selected)
//!     .on_select(|row, now| { let _ = (row, now); })
//!     .on_select_all(|now| { let _ = now; })
//!     .on_sort(|column| { let _ = column; })
//!     .rows(vec![DataRow::new(children![
//!         Text::new("Success"),
//!         Text::new("ken99@example.com"),
//!         Text::new("$316.00"),
//!     ])])
//!     .on_action(|row| { let _ = row; })
//!     .into_widget()
//! # }
//! ```

use std::rc::Rc;

use crust::widgets::*;

use crate::button::Button;
use crate::table::{CellAlign, Table, TableCell, TableHead, TableRow};
use crate::theme::Theme;
use crate::toggle::Checkbox;

/// `w-12` on the checkbox column, and roughly the same on the actions one.
pub const CHECKBOX_COLUMN: f32 = 48.0;
pub const ACTIONS_COLUMN: f32 = 52.0;

/// Which way a column is sorted, if it is sorted at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    /// Sortable, but not the column being sorted by: two arrows back to back.
    #[default]
    None,
    Ascending,
    Descending,
}

impl Sort {
    /// The next state a click moves to, the way clicking a header cycles.
    pub fn next(self) -> Sort {
        match self {
            Sort::None | Sort::Descending => Sort::Ascending,
            Sort::Ascending => Sort::Descending,
        }
    }

    fn icon(self) -> IconData {
        match self {
            Sort::None => Icons::SWAP_VERT,
            Sort::Ascending => Icons::ARROW_UPWARD,
            Sort::Descending => Icons::ARROW_DOWNWARD,
        }
    }
}

/// One column: its title, how its cells line up, and whether it sorts.
pub struct DataColumn {
    title: String,
    align: CellAlign,
    sort: Option<Sort>,
    width: Option<f32>,
}

impl DataColumn {
    pub fn new(title: impl Into<String>) -> Self {
        DataColumn { title: title.into(), align: CellAlign::default(), sort: None, width: None }
    }

    /// Makes the header a button that asks to sort by this column. The
    /// direction shown is the one passed in — the caller does the sorting.
    pub fn sortable(mut self, sort: Sort) -> Self {
        self.sort = Some(sort);
        self
    }

    pub fn align(mut self, align: CellAlign) -> Self {
        self.align = align;
        self
    }

    /// `text-right`, which is where an amount goes.
    pub fn right(self) -> Self {
        self.align(CellAlign::Right)
    }

    pub fn center(self) -> Self {
        self.align(CellAlign::Center)
    }

    /// A fixed width, instead of sharing what is left over.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
}

/// One row: a cell per column, in the order the columns were given.
#[derive(Clone, Default)]
pub struct DataRow {
    cells: Vec<Widget>,
}

impl DataRow {
    pub fn new(cells: Vec<Widget>) -> Self {
        DataRow { cells }
    }
}

/// A shadcn data table. See the [module documentation](self) for an example.
pub struct DataTable {
    columns: Vec<DataColumn>,
    rows: Vec<DataRow>,
    caption: Option<String>,
    /// One per row. Empty means no checkbox column at all.
    selected: Vec<bool>,
    on_select: Option<Rc<dyn Fn(usize, bool)>>,
    on_select_all: Option<Rc<dyn Fn(bool)>>,
    on_sort: Option<Rc<dyn Fn(usize)>>,
    on_action: Option<Rc<dyn Fn(usize)>>,
    /// The `N of M row(s) selected` line and the paging buttons under it.
    footer: bool,
    on_previous: Option<VoidCallback>,
    on_next: Option<VoidCallback>,
}

impl DataTable {
    pub fn new() -> Self {
        DataTable {
            columns: Vec::new(),
            rows: Vec::new(),
            caption: None,
            selected: Vec::new(),
            on_select: None,
            on_select_all: None,
            on_sort: None,
            on_action: None,
            footer: false,
            on_previous: None,
            on_next: None,
        }
    }

    pub fn column(mut self, column: DataColumn) -> Self {
        self.columns.push(column);
        self
    }

    pub fn columns(mut self, columns: Vec<DataColumn>) -> Self {
        self.columns = columns;
        self
    }

    pub fn rows(mut self, rows: Vec<DataRow>) -> Self {
        self.rows = rows;
        self
    }

    /// Adds the checkbox column, with one flag per row. The header's box is
    /// ticked when every row is.
    pub fn selectable(mut self, selected: Vec<bool>) -> Self {
        self.selected = selected;
        self
    }

    /// Called with the row and what its box would become.
    pub fn on_select(mut self, f: impl Fn(usize, bool) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called with what the header's box would become.
    pub fn on_select_all(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_select_all = Some(Rc::new(f));
        self
    }

    /// Called with the column that was clicked. Sort your own rows and pass
    /// them back in with the new [`Sort`] on that column.
    pub fn on_sort(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_sort = Some(Rc::new(f));
        self
    }

    /// Adds the row-actions column, and is called with the row whose `…` was
    /// pressed.
    pub fn on_action(mut self, f: impl Fn(usize) + 'static) -> Self {
        self.on_action = Some(Rc::new(f));
        self
    }

    /// `<TableCaption />`, under the table.
    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.caption = Some(caption.into());
        self
    }

    /// The bar under the table: how many rows are selected, and Previous and
    /// Next. A button with no handler is disabled, which is how the ends of
    /// the paging are spelled.
    pub fn pagination(mut self) -> Self {
        self.footer = true;
        self
    }

    pub fn on_previous(mut self, f: impl Fn() + 'static) -> Self {
        self.footer = true;
        self.on_previous = Some(Rc::new(f));
        self
    }

    pub fn on_next(mut self, f: impl Fn() + 'static) -> Self {
        self.footer = true;
        self.on_next = Some(Rc::new(f));
        self
    }

    fn selectable_rows(&self) -> bool {
        !self.selected.is_empty()
    }
}

impl Default for DataTable {
    fn default() -> Self {
        DataTable::new()
    }
}

impl StatelessWidget for DataTable {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        let checkboxes = self.selectable_rows();
        let actions = self.on_action.is_some();

        // ---- the header --------------------------------------------------
        let mut head: Vec<Widget> = Vec::new();
        if checkboxes {
            let all = self.selected.iter().all(|s| *s);
            let mut box_ = Checkbox::new(all);
            if let Some(on_select_all) = self.on_select_all.clone() {
                box_ = box_.on_changed(move |now| on_select_all(now));
            }
            head.push(TableHead::with(box_).into_widget());
        }
        for (index, column) in self.columns.iter().enumerate() {
            let head_cell = match column.sort {
                Some(sort) => {
                    let on_sort = self.on_sort.clone();
                    TableHead::with(SortButton {
                        title: column.title.clone(),
                        sort,
                        on_pressed: on_sort.map(|f| Rc::new(move || f(index)) as VoidCallback),
                    })
                }
                None => TableHead::new(column.title.clone()),
            };
            head.push(head_cell.align(column.align).into_widget());
        }
        if actions {
            // The actions column has no title, as it has none in shadcn.
            head.push(TableHead::new("").into_widget());
        }

        // ---- the rows ------------------------------------------------------
        let rows: Vec<TableRow> = self
            .rows
            .iter()
            .enumerate()
            .map(|(row, data)| {
                let mut cells: Vec<Widget> = Vec::new();
                if checkboxes {
                    let checked = self.selected.get(row).copied().unwrap_or(false);
                    let mut box_ = Checkbox::new(checked);
                    if let Some(on_select) = self.on_select.clone() {
                        box_ = box_.on_changed(move |now| on_select(row, now));
                    }
                    cells.push(TableCell::with(box_).into_widget());
                }
                for (index, cell) in data.cells.iter().enumerate() {
                    let align = self.columns.get(index).map(|c| c.align).unwrap_or_default();
                    cells.push(TableCell::with(cell.clone()).align(align).into_widget());
                }
                if let Some(on_action) = self.on_action.clone() {
                    cells.push(
                        TableCell::with(
                            Button::icon(Icons::MORE_HORIZ).ghost().small().on_pressed(move || on_action(row)),
                        )
                        .center()
                        .into_widget(),
                    );
                }
                TableRow::new(cells).selected(self.selected.get(row).copied().unwrap_or(false))
            })
            .collect();

        // ---- the widths ----------------------------------------------------
        // The checkbox and the actions are as wide as their buttons; of the
        // rest, the columns whose text runs left share what is left over and
        // the ones that end on the right are as wide as their content — which
        // is what an amount column wants.
        let mut widths: Vec<(usize, TableColumnWidth)> = Vec::new();
        let mut at = 0;
        if checkboxes {
            widths.push((at, FixedColumnWidth(CHECKBOX_COLUMN)));
            at += 1;
        }
        for column in &self.columns {
            let width = match (column.width, column.align) {
                (Some(width), _) => FixedColumnWidth(width),
                (None, CellAlign::Left) => FlexColumnWidth(1.0),
                (None, _) => IntrinsicColumnWidth(),
            };
            widths.push((at, width));
            at += 1;
        }
        if actions {
            widths.push((at, FixedColumnWidth(ACTIONS_COLUMN)));
        }

        let mut table = Table::new().header(TableRow::new(head)).rows(rows).column_widths(widths);
        if let Some(caption) = &self.caption {
            table = table.caption(caption.clone());
        }

        if !self.footer {
            return table.into_widget();
        }

        // ---- the bar under it ----------------------------------------------
        let chosen = self.selected.iter().filter(|s| **s).count();
        let total = self.rows.len();
        let counted = if checkboxes {
            Text::new(format!("{chosen} of {total} row(s) selected.")).style(theme.muted()).into_widget()
        } else {
            SizedBox::new().into_widget()
        };
        let mut previous = Button::new("Previous").outline().small();
        if let Some(on_previous) = self.on_previous.clone() {
            previous = previous.on_pressed(move || on_previous());
        }
        let mut next = Button::new("Next").outline().small();
        if let Some(on_next) = self.on_next.clone() {
            next = next.on_pressed(move || on_next());
        }

        Column::new(children![
            table,
            SizedBox::new().height(16.0),
            Row::new(children![
                Expanded::new(counted),
                previous,
                SizedBox::new().width(8.0),
                next,
            ])
            .cross_axis_alignment(CrossAxisAlignment::Center),
        ])
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .main_axis_size(MainAxisSize::Min)
        .into_widget()
    }
}

/// A header that sorts. shadcn writes it as `<Button variant="ghost">` with
/// the arrows after the label, so that is what it is: a ghost button, which
/// is why a sortable heading is darker than the ones beside it and lights up
/// under the pointer.
struct SortButton {
    title: String,
    sort: Sort,
    on_pressed: Option<VoidCallback>,
}

impl StatelessWidget for SortButton {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let button = Button::new(self.title.clone())
            .ghost()
            .small()
            .trailing(Icon::new(self.sort.icon()))
            .on_pressed_opt(self.on_pressed.clone());
        // The label already reads out; this adds which way it is sorted.
        Semantics::new(button)
            .label(format!(
                "{}, sorted {}",
                self.title,
                match self.sort {
                    Sort::None => "neither way",
                    Sort::Ascending => "ascending",
                    Sort::Descending => "descending",
                }
            ))
            .merge()
            .into_widget()
    }
}
