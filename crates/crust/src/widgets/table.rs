//! `Table`: a grid of widgets with sized columns and borders, like Flutter's.
//!
//! ```ignore
//! Table::new(vec![
//!     TableRow::new(children![Text::new("Name"), Text::new("Age")]),
//!     TableRow::new(children![Text::new("Ada"), Text::new("36")]),
//! ])
//! .border(TableBorder::all(Colors::GREY, 1.0))
//! .column_widths([(0, TableColumnWidth::Intrinsic)])
//! ```

use std::collections::HashMap;

use crate::canvas::Canvas;
use crate::decoration::{BorderSide, BoxDecoration};
use crate::framework::{BuildContext, IntoWidget, RenderObjectWidget, StatelessWidget, Widget};
use crate::geometry::{BoxConstraints, Offset, Rect, Size};
use crate::render::{HitTestResult, RenderObject};
use crate::widgets::layout::{Column, CrossAxisAlignment, MainAxisSize, Row};

/// How wide a table column is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TableColumnWidth {
    /// Exactly this many logical pixels (`FixedColumnWidth`).
    Fixed(f32),
    /// A share of the space left after the other columns (`FlexColumnWidth`).
    Flex(f32),
    /// As wide as the widest cell in the column (`IntrinsicColumnWidth`).
    Intrinsic,
    /// A fraction of the table's width (`FractionColumnWidth`).
    Fraction(f32),
}

/// `FixedColumnWidth(80.0)`.
#[allow(non_snake_case)]
pub fn FixedColumnWidth(width: f32) -> TableColumnWidth {
    TableColumnWidth::Fixed(width)
}

/// `FlexColumnWidth(2.0)`: twice the share of a `FlexColumnWidth(1.0)` column.
#[allow(non_snake_case)]
pub fn FlexColumnWidth(flex: f32) -> TableColumnWidth {
    TableColumnWidth::Flex(flex)
}

/// `IntrinsicColumnWidth()`: as wide as the column's widest cell.
#[allow(non_snake_case)]
pub fn IntrinsicColumnWidth() -> TableColumnWidth {
    TableColumnWidth::Intrinsic
}

/// `FractionColumnWidth(0.25)`: a quarter of the table's width.
#[allow(non_snake_case)]
pub fn FractionColumnWidth(fraction: f32) -> TableColumnWidth {
    TableColumnWidth::Fraction(fraction)
}

/// Where a cell sits in a row that is taller than it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TableCellVerticalAlignment {
    Top,
    #[default]
    Middle,
    Bottom,
    /// Stretch the cell to the row's height.
    Fill,
}

impl TableCellVerticalAlignment {
    pub const TOP: Self = Self::Top;
    pub const MIDDLE: Self = Self::Middle;
    pub const BOTTOM: Self = Self::Bottom;
    pub const FILL: Self = Self::Fill;
}

/// The lines drawn around and inside a table. Every side defaults to no line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableBorder {
    pub top: BorderSide,
    pub right: BorderSide,
    pub bottom: BorderSide,
    pub left: BorderSide,
    pub horizontal_inside: BorderSide,
    pub vertical_inside: BorderSide,
}

impl Default for TableBorder {
    fn default() -> Self {
        TableBorder {
            top: BorderSide::NONE,
            right: BorderSide::NONE,
            bottom: BorderSide::NONE,
            left: BorderSide::NONE,
            horizontal_inside: BorderSide::NONE,
            vertical_inside: BorderSide::NONE,
        }
    }
}

impl TableBorder {
    /// No lines at all.
    pub fn none() -> TableBorder {
        TableBorder::default()
    }

    /// The same line everywhere (`TableBorder.all`).
    pub fn all(color: crate::color::Color, width: f32) -> TableBorder {
        let side = BorderSide::new(color, width);
        TableBorder {
            top: side,
            right: side,
            bottom: side,
            left: side,
            horizontal_inside: side,
            vertical_inside: side,
        }
    }

    /// Different lines inside and outside (`TableBorder.symmetric`).
    pub fn symmetric(inside: BorderSide, outside: BorderSide) -> TableBorder {
        TableBorder {
            top: outside,
            right: outside,
            bottom: outside,
            left: outside,
            horizontal_inside: inside,
            vertical_inside: inside,
        }
    }

    /// Only horizontal lines between rows.
    pub fn horizontal(side: BorderSide) -> TableBorder {
        TableBorder { horizontal_inside: side, ..TableBorder::default() }
    }

    pub fn top(mut self, side: BorderSide) -> Self {
        self.top = side;
        self
    }
    pub fn bottom(mut self, side: BorderSide) -> Self {
        self.bottom = side;
        self
    }
    pub fn left(mut self, side: BorderSide) -> Self {
        self.left = side;
        self
    }
    pub fn right(mut self, side: BorderSide) -> Self {
        self.right = side;
        self
    }
    pub fn horizontal_inside(mut self, side: BorderSide) -> Self {
        self.horizontal_inside = side;
        self
    }
    pub fn vertical_inside(mut self, side: BorderSide) -> Self {
        self.vertical_inside = side;
        self
    }
}

/// One row of a [`Table`]. Used on its own it behaves like a [`Row`].
#[derive(Clone, Default)]
pub struct TableRow {
    pub children: Vec<Widget>,
    pub decoration: Option<BoxDecoration>,
}

impl TableRow {
    pub fn new(children: Vec<Widget>) -> Self {
        TableRow { children, decoration: None }
    }

    /// Painted behind the whole row (background color, borders).
    pub fn decoration(mut self, decoration: BoxDecoration) -> Self {
        self.decoration = Some(decoration);
        self
    }

    pub fn children(mut self, children: Vec<Widget>) -> Self {
        self.children = children;
        self
    }
}

impl StatelessWidget for TableRow {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        Row::new(self.children.clone()).main_axis_size(MainAxisSize::Min).into_widget()
    }
}

/// Rows written as widgets (the `flutter!` syntax) or as [`TableRow`] values.
pub trait IntoTableRows {
    fn into_table_rows(self) -> Vec<TableRow>;
}

impl IntoTableRows for Vec<TableRow> {
    fn into_table_rows(self) -> Vec<TableRow> {
        self
    }
}

impl IntoTableRows for Vec<Widget> {
    fn into_table_rows(self) -> Vec<TableRow> {
        self.into_iter()
            .map(|w| match w.downcast_ref::<TableRow>() {
                Some(row) => row.clone(),
                // Anything else becomes a single-cell row.
                None => TableRow::new(vec![w]),
            })
            .collect()
    }
}

/// A grid of widgets with configurable column widths.
pub struct Table {
    rows: Vec<TableRow>,
    column_widths: HashMap<usize, TableColumnWidth>,
    default_column_width: TableColumnWidth,
    default_vertical_alignment: TableCellVerticalAlignment,
    border: Option<TableBorder>,
}

impl Default for Table {
    fn default() -> Self {
        Table::new(Vec::<TableRow>::new())
    }
}

impl Table {
    pub fn new(children: impl IntoTableRows) -> Self {
        Table {
            rows: children.into_table_rows(),
            column_widths: HashMap::new(),
            default_column_width: TableColumnWidth::Flex(1.0),
            default_vertical_alignment: TableCellVerticalAlignment::Middle,
            border: None,
        }
    }

    /// Alias of [`Table::new`] for the `children:` argument of the Flutter syntax.
    pub fn children(mut self, children: impl IntoTableRows) -> Self {
        self.rows = children.into_table_rows();
        self
    }

    /// Widths for specific columns: `[(0, TableColumnWidth::Intrinsic)]`.
    pub fn column_widths(mut self, widths: impl IntoIterator<Item = (usize, TableColumnWidth)>) -> Self {
        self.column_widths = widths.into_iter().collect();
        self
    }

    pub fn default_column_width(mut self, width: TableColumnWidth) -> Self {
        self.default_column_width = width;
        self
    }

    pub fn default_vertical_alignment(mut self, alignment: TableCellVerticalAlignment) -> Self {
        self.default_vertical_alignment = alignment;
        self
    }

    pub fn border(mut self, border: TableBorder) -> Self {
        self.border = Some(border);
        self
    }

    fn column_count(&self) -> usize {
        self.rows.iter().map(|r| r.children.len()).max().unwrap_or(0)
    }
}

impl RenderObjectWidget for Table {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let columns = self.column_count();
        let mut cells = Vec::new();
        let mut slot = 0;
        for row in &self.rows {
            for column in 0..columns {
                let child = row.children.get(column).cloned();
                cells.push(child.map(|w| {
                    let r = cx.build_child(slot, &w);
                    slot += 1;
                    r
                }));
            }
        }
        let widths = (0..columns)
            .map(|i| *self.column_widths.get(&i).unwrap_or(&self.default_column_width))
            .collect();
        Box::new(RenderTable {
            cells,
            columns,
            widths,
            decorations: self.rows.iter().map(|r| r.decoration.clone()).collect(),
            alignment: self.default_vertical_alignment,
            border: self.border,
            column_positions: Vec::new(),
            row_positions: Vec::new(),
            size: Size::ZERO,
        })
    }
}

struct RenderTable {
    /// Row-major, `columns` per row; `None` where a row has no cell.
    cells: Vec<Option<Box<dyn RenderObject>>>,
    columns: usize,
    widths: Vec<TableColumnWidth>,
    decorations: Vec<Option<BoxDecoration>>,
    alignment: TableCellVerticalAlignment,
    border: Option<TableBorder>,
    /// x offset and width of each column.
    column_positions: Vec<(f32, f32)>,
    /// y offset and height of each row.
    row_positions: Vec<(f32, f32)>,
    size: Size,
}

impl RenderTable {
    fn rows(&self) -> usize {
        self.cells.len().checked_div(self.columns).unwrap_or(0)
    }

    fn cell(&self, row: usize, column: usize) -> Option<&dyn RenderObject> {
        self.cells.get(row * self.columns + column).and_then(|c| c.as_deref())
    }

    /// The widest a column's cells want to be.
    fn intrinsic_width(&mut self, column: usize) -> f32 {
        let rows = self.rows();
        let mut width: f32 = 0.0;
        for row in 0..rows {
            if let Some(cell) = self.cells[row * self.columns + column].as_mut() {
                width = width.max(cell.layout(BoxConstraints::new(0.0, f32::INFINITY, 0.0, f32::INFINITY)).width);
            }
        }
        width
    }
}

impl RenderObject for RenderTable {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        if self.columns == 0 {
            self.size = c.smallest();
            return self.size;
        }
        let available = if c.max_width.is_finite() { c.max_width } else { f32::INFINITY };

        // 1. Columns that don't depend on the leftover space.
        let mut widths = vec![0.0f32; self.columns];
        let mut flex_total = 0.0;
        let mut used = 0.0;
        #[allow(clippy::needless_range_loop)] // the loop fills `widths[column]`
        for column in 0..self.columns {
            match self.widths[column] {
                TableColumnWidth::Fixed(w) => widths[column] = w,
                TableColumnWidth::Fraction(f) if available.is_finite() => widths[column] = available * f,
                TableColumnWidth::Flex(f) if available.is_finite() => {
                    flex_total += f.max(0.0);
                    continue;
                }
                // Without a width limit, flexible columns take their natural width.
                _ => widths[column] = self.intrinsic_width(column),
            }
            used += widths[column];
        }

        // 2. Share what is left between the flexible columns.
        if flex_total > 0.0 {
            let left = (available - used).max(0.0);
            for (column, width) in widths.iter_mut().enumerate() {
                if let TableColumnWidth::Flex(f) = self.widths[column] {
                    *width = left * (f.max(0.0) / flex_total);
                }
            }
        } else if available.is_finite() {
            // Intrinsic/fixed columns stretch to fill a bounded table.
            let total: f32 = widths.iter().sum();
            if total > available && total > 0.0 {
                let scale = available / total;
                for w in &mut widths {
                    *w *= scale;
                }
            }
        }

        // 3. Row heights from the cells laid out at their column's width.
        let rows = self.rows();
        let mut heights = vec![0.0f32; rows];
        for (row, height) in heights.iter_mut().enumerate() {
            for (column, width) in widths.iter().enumerate() {
                if let Some(cell) = self.cells[row * self.columns + column].as_mut() {
                    let size = cell.layout(BoxConstraints::new(*width, *width, 0.0, f32::INFINITY));
                    *height = height.max(size.height);
                }
            }
        }

        // 4. Cells that must fill their row are laid out again.
        if self.alignment == TableCellVerticalAlignment::Fill {
            for (row, &h) in heights.iter().enumerate() {
                for (column, &w) in widths.iter().enumerate() {
                    if let Some(cell) = self.cells[row * self.columns + column].as_mut() {
                        cell.layout(BoxConstraints::new(w, w, h, h));
                    }
                }
            }
        }

        let mut x = 0.0;
        self.column_positions = widths
            .iter()
            .map(|w| {
                let p = (x, *w);
                x += w;
                p
            })
            .collect();
        let mut y = 0.0;
        self.row_positions = heights
            .iter()
            .map(|h| {
                let p = (y, *h);
                y += h;
                p
            })
            .collect();
        self.size = c.constrain(Size::new(x, y));
        self.size
    }

    fn size(&self) -> Size {
        self.size
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        // Row backgrounds.
        for (row, (y, h)) in self.row_positions.iter().enumerate() {
            if let Some(Some(decoration)) = self.decorations.get(row) {
                decoration.paint(canvas, Rect::from_ltwh(offset.dx, offset.dy + y, self.size.width, *h));
            }
        }
        // Cells.
        for row in 0..self.rows() {
            let (y, h) = self.row_positions[row];
            for column in 0..self.columns {
                let Some(cell) = self.cell(row, column) else { continue };
                let (x, _) = self.column_positions[column];
                let dy = match self.alignment {
                    TableCellVerticalAlignment::Top | TableCellVerticalAlignment::Fill => 0.0,
                    TableCellVerticalAlignment::Middle => (h - cell.size().height) / 2.0,
                    TableCellVerticalAlignment::Bottom => h - cell.size().height,
                };
                cell.paint(canvas, offset + Offset::new(x, y + dy.max(0.0)));
            }
        }
        // Borders.
        if let Some(border) = &self.border {
            let rect = Rect::from_offset_size(offset, self.size);
            let line = |canvas: &mut Canvas, side: &BorderSide, from: Offset, to: Offset| {
                if side.width > 0.0 && !side.color.is_transparent() {
                    canvas.draw_line(from, to, side.color, side.width);
                }
            };
            for (y, _) in self.row_positions.iter().skip(1) {
                let y = offset.dy + y;
                line(canvas, &border.horizontal_inside, Offset::new(rect.left, y), Offset::new(rect.right(), y));
            }
            for (x, _) in self.column_positions.iter().skip(1) {
                let x = offset.dx + x;
                line(canvas, &border.vertical_inside, Offset::new(x, rect.top), Offset::new(x, rect.bottom()));
            }
            line(canvas, &border.top, rect.top_left(), Offset::new(rect.right(), rect.top));
            line(canvas, &border.bottom, Offset::new(rect.left, rect.bottom()), Offset::new(rect.right(), rect.bottom()));
            line(canvas, &border.left, rect.top_left(), Offset::new(rect.left, rect.bottom()));
            line(canvas, &border.right, Offset::new(rect.right(), rect.top), Offset::new(rect.right(), rect.bottom()));
        }
    }

    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        if !self.size.contains(position) {
            return false;
        }
        for row in (0..self.rows()).rev() {
            let (y, h) = self.row_positions[row];
            for column in (0..self.columns).rev() {
                let Some(cell) = self.cell(row, column) else { continue };
                let (x, _) = self.column_positions[column];
                let dy = match self.alignment {
                    TableCellVerticalAlignment::Top | TableCellVerticalAlignment::Fill => 0.0,
                    TableCellVerticalAlignment::Middle => (h - cell.size().height) / 2.0,
                    TableCellVerticalAlignment::Bottom => h - cell.size().height,
                };
                if cell.hit_test(position - Offset::new(x, y + dy.max(0.0)), result) {
                    return true;
                }
            }
        }
        true
    }
}

/// A table cell with its own vertical alignment (Flutter's `TableCell`).
pub struct TableCell {
    child: Widget,
    vertical_alignment: TableCellVerticalAlignment,
}

impl TableCell {
    pub fn new<M>(child: impl IntoWidget<M>) -> Self {
        TableCell { child: child.into_widget(), vertical_alignment: TableCellVerticalAlignment::Middle }
    }

    pub fn vertical_alignment(mut self, alignment: TableCellVerticalAlignment) -> Self {
        self.vertical_alignment = alignment;
        self
    }
}

impl StatelessWidget for TableCell {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let alignment = match self.vertical_alignment {
            TableCellVerticalAlignment::Top => CrossAxisAlignment::Start,
            TableCellVerticalAlignment::Bottom => CrossAxisAlignment::End,
            TableCellVerticalAlignment::Fill => CrossAxisAlignment::Stretch,
            TableCellVerticalAlignment::Middle => CrossAxisAlignment::Center,
        };
        Column::new(vec![self.child.clone()])
            .main_axis_size(MainAxisSize::Min)
            .cross_axis_alignment(alignment)
            .into_widget()
    }
}
