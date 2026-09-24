//! `<Table />`.
//!
//! `w-full caption-bottom text-sm`, with a header whose cells are `h-10 px-2
//! text-left align-middle font-medium text-muted-foreground`, body cells at
//! `p-2 align-middle`, a hairline between rows, `hover:bg-muted/50` on a row,
//! and a footer in `bg-muted/50 font-medium`.
//!
//! ```no_run
//! use shadcn_ui::*;
//!
//! # fn demo() -> Widget {
//! Table::new()
//!     .caption("A list of your recent invoices.")
//!     .header(TableRow::new(children![
//!         TableHead::new("Invoice"),
//!         TableHead::new("Status"),
//!         TableHead::new("Amount").right(),
//!     ]))
//!     .rows(vec![
//!         TableRow::new(children![
//!             TableCell::new("INV001").medium(),
//!             TableCell::new("Paid"),
//!             TableCell::new("$250.00").right(),
//!         ]),
//!     ])
//!     .footer(TableRow::new(children![
//!         TableCell::new("Total"),
//!         TableCell::new(""),
//!         TableCell::new("$250.00").right(),
//!     ]))
//!     .into_widget()
//! # }
//! ```

use crust::widgets::{
    Table as CrustTable, TableBorder, TableCellVerticalAlignment, TableColumnWidth, TableRow as CrustTableRow,
};
use crust::widgets::*;

use crate::theme::Theme;

/// `h-10` on a header cell.
pub const HEAD_HEIGHT: f32 = 40.0;
/// `p-2` on a body cell.
pub const CELL_PADDING: f32 = 8.0;

/// Where the text in a cell sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CellAlign {
    #[default]
    Left,
    Center,
    Right,
}

impl CellAlign {
    fn alignment(self) -> Alignment {
        match self {
            CellAlign::Left => Alignment::CENTER_LEFT,
            CellAlign::Center => Alignment::CENTER,
            CellAlign::Right => Alignment::CENTER_RIGHT,
        }
    }
}

/// One `<TableHead />`: a column title.
pub struct TableHead {
    text: Option<String>,
    child: Option<Widget>,
    align: CellAlign,
}

impl TableHead {
    pub fn new(text: impl Into<String>) -> Self {
        TableHead { text: Some(text.into()), child: None, align: CellAlign::default() }
    }

    /// A header cell holding a widget — a checkbox, a sort button.
    pub fn with<M>(child: impl IntoWidget<M>) -> Self {
        TableHead { text: None, child: Some(child.into_widget()), align: CellAlign::default() }
    }

    pub fn align(mut self, align: CellAlign) -> Self {
        self.align = align;
        self
    }

    /// `text-right`, which is where shadcn puts an amount.
    pub fn right(self) -> Self {
        self.align(CellAlign::Right)
    }

    pub fn center(self) -> Self {
        self.align(CellAlign::Center)
    }
}

impl StatelessWidget for TableHead {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        let style = theme.font(TextStyle::new())
            .font_size(theme.text.sm)
            .font_weight(FontWeight::W500)
            .color(theme.colors.muted_foreground)
            .height(1.0);
        let child: Widget = match (&self.text, &self.child) {
            (Some(text), _) => Text::new(text.clone()).style(style).into_widget(),
            (_, Some(child)) => DefaultTextStyle::new(style, child.clone()).into_widget(),
            _ => SizedBox::new().into_widget(),
        };
        Container::new()
            .height(HEAD_HEIGHT)
            .padding(EdgeInsets::symmetric(0.0, CELL_PADDING))
            .alignment(self.align.alignment())
            .child(child)
            .into_widget()
    }
}

/// One `<TableCell />`.
pub struct TableCell {
    text: Option<String>,
    child: Option<Widget>,
    align: CellAlign,
    /// `font-medium`, which shadcn's examples use on the first column.
    medium: bool,
    muted: bool,
}

impl TableCell {
    pub fn new(text: impl Into<String>) -> Self {
        TableCell { text: Some(text.into()), child: None, align: CellAlign::default(), medium: false, muted: false }
    }

    /// A cell holding a widget — a badge, a button, a checkbox.
    pub fn with<M>(child: impl IntoWidget<M>) -> Self {
        TableCell { text: None, child: Some(child.into_widget()), align: CellAlign::default(), medium: false, muted: false }
    }

    pub fn align(mut self, align: CellAlign) -> Self {
        self.align = align;
        self
    }

    pub fn right(self) -> Self {
        self.align(CellAlign::Right)
    }

    pub fn center(self) -> Self {
        self.align(CellAlign::Center)
    }

    /// `font-medium`.
    pub fn medium(mut self) -> Self {
        self.medium = true;
        self
    }

    /// `text-muted-foreground`.
    pub fn muted(mut self) -> Self {
        self.muted = true;
        self
    }
}

impl StatelessWidget for TableCell {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        let mut style = theme.body();
        if self.medium {
            style = style.font_weight(FontWeight::W500);
        }
        if self.muted {
            style = style.color(theme.colors.muted_foreground);
        }
        let child: Widget = match (&self.text, &self.child) {
            (Some(text), _) => Text::new(text.clone()).style(style).into_widget(),
            (_, Some(child)) => DefaultTextStyle::new(style, child.clone()).into_widget(),
            _ => SizedBox::new().into_widget(),
        };
        Container::new()
            .padding(EdgeInsets::all(CELL_PADDING))
            .alignment(self.align.alignment())
            .child(child)
            .into_widget()
    }
}

/// One `<TableRow />`: the cells across it, and whether it is selected.
#[derive(Clone, Default)]
pub struct TableRow {
    cells: Vec<Widget>,
    selected: bool,
}

impl TableRow {
    pub fn new(cells: Vec<Widget>) -> Self {
        TableRow { cells, selected: false }
    }

    /// `data-[state=selected]`: the row keeps the muted background.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

/// A shadcn table. See the [module documentation](self) for an example.
pub struct Table {
    header: Option<TableRow>,
    rows: Vec<TableRow>,
    footer: Option<TableRow>,
    caption: Option<String>,
    column_widths: Vec<(usize, TableColumnWidth)>,
    /// `hover:bg-muted/50`, which is on unless a table is purely a layout.
    hoverable: bool,
}

impl Table {
    pub fn new() -> Self {
        Table {
            header: None,
            rows: Vec::new(),
            footer: None,
            caption: None,
            column_widths: Vec::new(),
            hoverable: true,
        }
    }

    /// `<TableHeader />`: the one row of `TableHead` cells.
    pub fn header(mut self, row: TableRow) -> Self {
        self.header = Some(row);
        self
    }

    /// `<TableBody />`.
    pub fn rows(mut self, rows: Vec<TableRow>) -> Self {
        self.rows = rows;
        self
    }

    /// `<TableFooter />`: a totals row in `bg-muted/50 font-medium`.
    pub fn footer(mut self, row: TableRow) -> Self {
        self.footer = Some(row);
        self
    }

    /// `<TableCaption />`, below the table in muted text.
    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.caption = Some(caption.into());
        self
    }

    /// Widths for particular columns. By default the first column takes the
    /// space left over and the rest are as wide as their widest cell, which is
    /// what a `w-full` HTML table does with the columns shadcn puts in one.
    pub fn column_widths(mut self, widths: impl IntoIterator<Item = (usize, TableColumnWidth)>) -> Self {
        self.column_widths = widths.into_iter().collect();
        self
    }

    /// Turns the row highlight off.
    pub fn no_hover(mut self) -> Self {
        self.hoverable = false;
        self
    }

    fn column_count(&self) -> usize {
        self.header
            .iter()
            .chain(self.rows.iter())
            .chain(self.footer.iter())
            .map(|r| r.cells.len())
            .max()
            .unwrap_or(0)
    }
}

impl Default for Table {
    fn default() -> Self {
        Table::new()
    }
}

/// Which row the pointer is over. Body rows are numbered from zero; the header
/// and the footer never highlight, so they are not in here.
#[derive(Default)]
pub struct TableState {
    hovered: Option<usize>,
}

impl StatefulWidget for Table {
    type State = TableState;
    fn create_state(&self) -> TableState {
        TableState::default()
    }
}

impl State for TableState {
    type Widget = Table;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let theme = Theme::of(context);
        let c = theme.colors;
        let columns = widget.column_count();
        let enter = context.set_state_with(|s, row: usize| s.hovered = Some(row));

        // Each body cell reports the row it belongs to, so the whole row can
        // light up — `hover:bg-muted/50` is a row rule, and the cells are what
        // the pointer actually lands on.
        let watched = |cells: &[Widget], row: usize| -> Vec<Widget> {
            cells
                .iter()
                .map(|cell| {
                    let enter = enter.clone();
                    MouseRegion::new(cell.clone()).on_enter(move || enter(row)).into_widget()
                })
                .collect()
        };

        let mut out: Vec<CrustTableRow> = Vec::new();
        if let Some(header) = &widget.header {
            out.push(CrustTableRow::new(header.cells.clone()));
        }
        for (i, row) in widget.rows.iter().enumerate() {
            let hovered = widget.hoverable && self.hovered == Some(i);
            let mut crust_row = CrustTableRow::new(if widget.hoverable {
                watched(&row.cells, i)
            } else {
                row.cells.clone()
            });
            // `data-[state=selected]:bg-muted`, then `hover:bg-muted/50`.
            if row.selected {
                crust_row = crust_row.decoration(BoxDecoration::new().color(c.muted));
            } else if hovered {
                crust_row =
                    crust_row.decoration(BoxDecoration::new().color(Color::alpha_blend(c.muted.with_opacity(0.5), c.background)));
            }
            out.push(crust_row);
        }
        if let Some(footer) = &widget.footer {
            out.push(
                CrustTableRow::new(footer.cells.clone())
                    .decoration(BoxDecoration::new().color(Color::alpha_blend(c.muted.with_opacity(0.5), c.background))),
            );
        }

        let mut widths: Vec<(usize, TableColumnWidth)> =
            (0..columns).map(|i| (i, if i == 0 { TableColumnWidth::Flex(1.0) } else { TableColumnWidth::Intrinsic })).collect();
        for (index, width) in &widget.column_widths {
            if let Some(slot) = widths.iter_mut().find(|(i, _)| i == index) {
                slot.1 = *width;
            }
        }

        let table = CrustTable::new(out)
            .column_widths(widths)
            .default_vertical_alignment(TableCellVerticalAlignment::Middle)
            // `border-b` on every row but the last: a line between rows is
            // exactly that, and it leaves the bottom of the table open.
            .border(TableBorder::horizontal(BorderSide::new(c.border, 1.0)));

        let table: Widget = if widget.hoverable {
            MouseRegion::new(table).on_exit(context.set_state(|s| s.hovered = None)).into_widget()
        } else {
            table.into_widget()
        };

        let described = Semantics::new(table).role(SemanticsRole::List).into_widget();

        match &widget.caption {
            // `caption-bottom mt-4 text-sm text-muted-foreground`.
            Some(caption) => Column::new(children![
                described,
                Padding::new(
                    EdgeInsets::only().top(16.0),
                    Text::new(caption.clone()).style(theme.muted()).text_align(TextAlign::Center),
                ),
            ])
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .main_axis_size(MainAxisSize::Min)
            .into_widget(),
            None => described,
        }
    }
}
