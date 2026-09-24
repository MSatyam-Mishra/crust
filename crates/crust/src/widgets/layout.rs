//! Multi-child layout: Row, Column, Flex, Expanded, Stack, Positioned, IndexedStack.

use crate::canvas::Canvas;
use crate::framework::{BuildContext, IntoWidget, RenderObjectWidget, Widget};
use crate::geometry::{Alignment, Axis, BoxConstraints, Offset, Size};
use crate::render::{FlexFit, HitTestResult, ParentData, PositionedData, RenderObject};
use crate::widgets::basic::SizedBox;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MainAxisAlignment {
    #[default]
    Start,
    End,
    Center,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CrossAxisAlignment {
    Start,
    End,
    #[default]
    Center,
    Stretch,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MainAxisSize {
    Min,
    #[default]
    Max,
}

// ---------------------------------------------------------------------------
// Flex / Row / Column
// ---------------------------------------------------------------------------

/// Lays out children along an axis. Use [`Row`] or [`Column`].
pub struct Flex {
    direction: Axis,
    main_axis_alignment: MainAxisAlignment,
    cross_axis_alignment: CrossAxisAlignment,
    main_axis_size: MainAxisSize,
    spacing: f32,
    children: Vec<Widget>,
}

impl Flex {
    pub fn new(direction: Axis, children: Vec<Widget>) -> Self {
        Flex {
            direction,
            main_axis_alignment: MainAxisAlignment::Start,
            cross_axis_alignment: CrossAxisAlignment::Center,
            main_axis_size: MainAxisSize::Max,
            spacing: 0.0,
            children,
        }
    }

    pub fn main_axis_alignment(mut self, a: MainAxisAlignment) -> Self {
        self.main_axis_alignment = a;
        self
    }

    pub fn cross_axis_alignment(mut self, a: CrossAxisAlignment) -> Self {
        self.cross_axis_alignment = a;
        self
    }

    pub fn main_axis_size(mut self, s: MainAxisSize) -> Self {
        self.main_axis_size = s;
        self
    }

    /// Gap between children along the main axis.
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }
}

/// Lays children out horizontally: `Row::new(children![...])`.
pub struct Row;

impl Row {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(children: Vec<Widget>) -> Flex {
        Flex::new(Axis::Horizontal, children)
    }
}

/// Lays children out vertically: `Column::new(children![...])`.
pub struct Column;

impl Column {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(children: Vec<Widget>) -> Flex {
        Flex::new(Axis::Vertical, children)
    }
}

impl RenderObjectWidget for Flex {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let children = cx.build_children(&self.children);
        let n = children.len();
        Box::new(RenderFlex {
            direction: self.direction,
            main_axis_alignment: self.main_axis_alignment,
            cross_axis_alignment: self.cross_axis_alignment,
            main_axis_size: self.main_axis_size,
            spacing: self.spacing,
            children,
            offsets: vec![Offset::ZERO; n],
            size: Size::ZERO,
        })
    }
}

struct RenderFlex {
    direction: Axis,
    main_axis_alignment: MainAxisAlignment,
    cross_axis_alignment: CrossAxisAlignment,
    main_axis_size: MainAxisSize,
    spacing: f32,
    children: Vec<Box<dyn RenderObject>>,
    offsets: Vec<Offset>,
    size: Size,
}

impl RenderFlex {
    fn main(&self, s: Size) -> f32 {
        if self.direction == Axis::Horizontal { s.width } else { s.height }
    }
    fn cross(&self, s: Size) -> f32 {
        if self.direction == Axis::Horizontal { s.height } else { s.width }
    }
    fn make_size(&self, main: f32, cross: f32) -> Size {
        if self.direction == Axis::Horizontal { Size::new(main, cross) } else { Size::new(cross, main) }
    }
    fn make_offset(&self, main: f32, cross: f32) -> Offset {
        if self.direction == Axis::Horizontal { Offset::new(main, cross) } else { Offset::new(cross, main) }
    }
    fn child_constraints(&self, min_main: f32, max_main: f32, min_cross: f32, max_cross: f32) -> BoxConstraints {
        if self.direction == Axis::Horizontal {
            BoxConstraints::new(min_main, max_main, min_cross, max_cross)
        } else {
            BoxConstraints::new(min_cross, max_cross, min_main, max_main)
        }
    }
}

impl RenderObject for RenderFlex {
    #[allow(clippy::needless_range_loop)] // children and sizes are indexed in lockstep
    fn layout(&mut self, c: BoxConstraints) -> Size {
        let horizontal = self.direction == Axis::Horizontal;
        let (min_main, max_main) = if horizontal { (c.min_width, c.max_width) } else { (c.min_height, c.max_height) };
        let (min_cross, max_cross) = if horizontal { (c.min_height, c.max_height) } else { (c.min_width, c.max_width) };
        let bounded = max_main.is_finite();
        let stretch = self.cross_axis_alignment == CrossAxisAlignment::Stretch && max_cross.is_finite();
        let cross_min_child = if stretch { max_cross } else { 0.0 };

        let n = self.children.len();
        let mut sizes = vec![Size::ZERO; n];
        let mut total_flex = 0u32;
        let mut allocated = 0.0f32;
        let mut cross_size = 0.0f32;
        let spacing_total = self.spacing * n.saturating_sub(1) as f32;

        // Pass 1: inflexible children.
        for i in 0..n {
            match self.children[i].parent_data() {
                ParentData::Flex { flex, .. } if flex > 0 && bounded => total_flex += flex,
                _ => {
                    let cc = self.child_constraints(0.0, f32::INFINITY, cross_min_child, max_cross);
                    let s = self.children[i].layout(cc);
                    allocated += self.main(s);
                    cross_size = cross_size.max(self.cross(s));
                    sizes[i] = s;
                }
            }
        }

        // Pass 2: flexible children share the remaining space.
        if total_flex > 0 {
            let free = (max_main - allocated - spacing_total).max(0.0);
            let per_flex = free / total_flex as f32;
            for i in 0..n {
                if let ParentData::Flex { flex, fit } = self.children[i].parent_data() {
                    if flex == 0 {
                        continue;
                    }
                    let main = per_flex * flex as f32;
                    let min = if fit == FlexFit::Tight { main } else { 0.0 };
                    let cc = self.child_constraints(min, main, cross_min_child, max_cross);
                    let s = self.children[i].layout(cc);
                    allocated += self.main(s);
                    cross_size = cross_size.max(self.cross(s));
                    sizes[i] = s;
                }
            }
        }

        let content_main = allocated + spacing_total;
        let main_size = if self.main_axis_size == MainAxisSize::Max && bounded {
            max_main
        } else {
            content_main.max(min_main).min(max_main)
        };
        let cross_extent = if stretch { max_cross } else { cross_size.max(min_cross).min(max_cross) };

        let remaining = (main_size - content_main).max(0.0);
        let (leading, between) = match self.main_axis_alignment {
            MainAxisAlignment::Start => (0.0, 0.0),
            MainAxisAlignment::End => (remaining, 0.0),
            MainAxisAlignment::Center => (remaining / 2.0, 0.0),
            MainAxisAlignment::SpaceBetween if n > 1 => (0.0, remaining / (n - 1) as f32),
            MainAxisAlignment::SpaceBetween => (0.0, 0.0),
            MainAxisAlignment::SpaceAround if n > 0 => (remaining / n as f32 / 2.0, remaining / n as f32),
            MainAxisAlignment::SpaceAround => (0.0, 0.0),
            MainAxisAlignment::SpaceEvenly => (remaining / (n + 1) as f32, remaining / (n + 1) as f32),
        };

        let mut pos = leading;
        let mut offsets = Vec::with_capacity(n);
        for s in &sizes {
            let child_cross = self.cross(*s);
            let cross_pos = match self.cross_axis_alignment {
                CrossAxisAlignment::Start | CrossAxisAlignment::Stretch => 0.0,
                CrossAxisAlignment::End => cross_extent - child_cross,
                CrossAxisAlignment::Center => (cross_extent - child_cross) / 2.0,
            };
            offsets.push(self.make_offset(pos, cross_pos));
            pos += self.main(*s) + self.spacing + between;
        }
        self.offsets = offsets;
        self.size = self.make_size(main_size, cross_extent);
        self.size
    }

    fn size(&self) -> Size {
        self.size
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        for (child, o) in self.children.iter().zip(&self.offsets) {
            child.paint(canvas, offset + *o);
        }
    }

    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        for (child, o) in self.children.iter().zip(&self.offsets).rev() {
            let local = position - *o;
            if child.size().contains(local) && child.hit_test(local, result) {
                return true;
            }
        }
        false
    }
}

// ---------------------------------------------------------------------------
// Expanded / Flexible / Spacer
// ---------------------------------------------------------------------------

/// Gives a child of a Row/Column a share of the free space.
pub struct Flexible {
    flex: u32,
    fit: FlexFit,
    child: Widget,
}

impl Flexible {
    pub fn new<M>(child: impl IntoWidget<M>) -> Self {
        Flexible { flex: 1, fit: FlexFit::Loose, child: child.into_widget() }
    }

    pub fn flex(mut self, flex: u32) -> Self {
        self.flex = flex;
        self
    }

    pub fn fit(mut self, fit: FlexFit) -> Self {
        self.fit = fit;
        self
    }
}

/// Makes a child of a Row/Column fill the remaining space.
pub struct Expanded;

impl Expanded {
    #[allow(clippy::new_ret_no_self)]
    pub fn new<M>(child: impl IntoWidget<M>) -> Flexible {
        Flexible::new(child).fit(FlexFit::Tight)
    }
}

/// Empty flexible space inside a Row/Column.
pub struct Spacer;

impl Spacer {
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> Flexible {
        Expanded::new(SizedBox::shrink())
    }
}

impl RenderObjectWidget for Flexible {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderParentData {
            data: ParentData::Flex { flex: self.flex, fit: self.fit },
            child: cx.build_child(0, &self.child),
        })
    }
}

/// Passes layout straight through and exposes parent data to the parent.
struct RenderParentData {
    data: ParentData,
    child: Box<dyn RenderObject>,
}

impl RenderObject for RenderParentData {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        self.child.layout(c)
    }
    fn size(&self) -> Size {
        self.child.size()
    }
    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        self.child.paint(canvas, offset);
    }
    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        self.child.hit_test(position, result)
    }
    fn parent_data(&self) -> ParentData {
        self.data
    }
}

// ---------------------------------------------------------------------------
// Stack / Positioned / IndexedStack
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StackFit {
    #[default]
    Loose,
    Expand,
    Passthrough,
}

/// Overlays children on top of each other.
pub struct Stack {
    alignment: Alignment,
    fit: StackFit,
    children: Vec<Widget>,
}

impl Stack {
    pub fn new(children: Vec<Widget>) -> Self {
        Stack { alignment: Alignment::TOP_LEFT, fit: StackFit::Loose, children }
    }

    pub fn alignment(mut self, a: Alignment) -> Self {
        self.alignment = a;
        self
    }

    pub fn fit(mut self, fit: StackFit) -> Self {
        self.fit = fit;
        self
    }
}

impl RenderObjectWidget for Stack {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let children = cx.build_children(&self.children);
        let n = children.len();
        Box::new(RenderStack {
            alignment: self.alignment,
            fit: self.fit,
            children,
            offsets: vec![Offset::ZERO; n],
            index: None,
            under: None,
            size: Size::ZERO,
        })
    }
}

/// Positions a child of a [`Stack`].
pub struct Positioned {
    data: PositionedData,
    child: Widget,
}

impl Positioned {
    pub fn new<M>(child: impl IntoWidget<M>) -> Self {
        Positioned { data: PositionedData::default(), child: child.into_widget() }
    }

    /// Fills the whole stack.
    pub fn fill<M>(child: impl IntoWidget<M>) -> Self {
        Self::new(child).left(0.0).top(0.0).right(0.0).bottom(0.0)
    }

    pub fn left(mut self, v: f32) -> Self {
        self.data.left = Some(v);
        self
    }

    pub fn top(mut self, v: f32) -> Self {
        self.data.top = Some(v);
        self
    }

    pub fn right(mut self, v: f32) -> Self {
        self.data.right = Some(v);
        self
    }

    pub fn bottom(mut self, v: f32) -> Self {
        self.data.bottom = Some(v);
        self
    }

    pub fn width(mut self, v: f32) -> Self {
        self.data.width = Some(v);
        self
    }

    pub fn height(mut self, v: f32) -> Self {
        self.data.height = Some(v);
        self
    }
}

impl RenderObjectWidget for Positioned {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderParentData { data: ParentData::Positioned(self.data), child: cx.build_child(0, &self.child) })
    }
}

/// Shows only the child at `index`, but keeps the others (and their state) alive.
pub struct IndexedStack {
    index: usize,
    under: Option<usize>,
    fit: StackFit,
    children: Vec<Widget>,
}

impl IndexedStack {
    pub fn new(index: usize, children: Vec<Widget>) -> Self {
        IndexedStack { index, under: None, fit: StackFit::Loose, children }
    }

    pub fn fit(mut self, fit: StackFit) -> Self {
        self.fit = fit;
        self
    }

    /// Also paints the child at `index` *behind* the visible one, without
    /// making it hit-testable. The `Navigator` uses this to show the page
    /// underneath while a route transition is running.
    pub fn underlay(mut self, index: Option<usize>) -> Self {
        self.under = index;
        self
    }
}

impl RenderObjectWidget for IndexedStack {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let children = cx.build_children(&self.children);
        let n = children.len();
        Box::new(RenderStack {
            alignment: Alignment::TOP_LEFT,
            fit: self.fit,
            children,
            offsets: vec![Offset::ZERO; n],
            index: Some(self.index),
            under: self.under.filter(|u| *u != self.index),
            size: Size::ZERO,
        })
    }
}

struct RenderStack {
    alignment: Alignment,
    fit: StackFit,
    children: Vec<Box<dyn RenderObject>>,
    offsets: Vec<Offset>,
    /// `Some` for an IndexedStack: only that child is painted and hit-tested.
    index: Option<usize>,
    /// An extra child painted behind `index`, but never hit-tested.
    under: Option<usize>,
    size: Size,
}

impl RenderObject for RenderStack {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        let non_positioned = match self.fit {
            StackFit::Loose => c.loosen(),
            StackFit::Expand => BoxConstraints::tight(c.biggest()),
            StackFit::Passthrough => c,
        };
        let mut w = c.min_width;
        let mut h = c.min_height;
        let mut has_non_positioned = false;
        for child in self.children.iter_mut() {
            if !matches!(child.parent_data(), ParentData::Positioned(_)) {
                let s = child.layout(non_positioned);
                w = w.max(s.width);
                h = h.max(s.height);
                has_non_positioned = true;
            }
        }
        self.size = if has_non_positioned {
            c.constrain(Size::new(w, h))
        } else {
            let b = c.biggest();
            c.constrain(if b.width.is_finite() && b.height.is_finite() { b } else { c.smallest() })
        };

        let size = self.size;
        for (i, child) in self.children.iter_mut().enumerate() {
            match child.parent_data() {
                ParentData::Positioned(p) => {
                    let width = match (p.left, p.right) {
                        (Some(l), Some(r)) => Some((size.width - l - r).max(0.0)),
                        _ => p.width,
                    };
                    let height = match (p.top, p.bottom) {
                        (Some(t), Some(b)) => Some((size.height - t - b).max(0.0)),
                        _ => p.height,
                    };
                    let cs = child.layout(BoxConstraints::tight_for(width, height));
                    let aligned = self.alignment.inscribe(size, cs);
                    let x = match (p.left, p.right) {
                        (Some(l), _) => l,
                        (None, Some(r)) => size.width - r - cs.width,
                        _ => aligned.dx,
                    };
                    let y = match (p.top, p.bottom) {
                        (Some(t), _) => t,
                        (None, Some(b)) => size.height - b - cs.height,
                        _ => aligned.dy,
                    };
                    self.offsets[i] = Offset::new(x, y);
                }
                _ => {
                    self.offsets[i] = self.alignment.inscribe(size, child.size());
                }
            }
        }
        self.size
    }

    fn size(&self) -> Size {
        self.size
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        if let Some(u) = self.under {
            if let (Some(child), Some(o)) = (self.children.get(u), self.offsets.get(u)) {
                child.paint(canvas, offset + *o);
            }
        }
        for (i, (child, o)) in self.children.iter().zip(&self.offsets).enumerate() {
            if self.index.map(|idx| idx == i).unwrap_or(true) {
                child.paint(canvas, offset + *o);
            }
        }
    }

    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        for (i, (child, o)) in self.children.iter().zip(&self.offsets).enumerate().rev() {
            if self.index.map(|idx| idx != i).unwrap_or(false) {
                continue;
            }
            let local = position - *o;
            if child.size().contains(local) && child.hit_test(local, result) {
                return true;
            }
        }
        false
    }
}

// ---------------------------------------------------------------------------
// Wrap
// ---------------------------------------------------------------------------

/// How a run's children line up against each other, across the run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WrapCrossAlignment {
    Start,
    #[default]
    Center,
    End,
}

/// Lays children out in a line, starting a new one whenever the next child
/// would not fit — Flutter's `Wrap`.
///
/// A `Row` puts everything on one line and overflows; this breaks instead, so
/// it is what a set of tags, a toolbar of buttons, or a paragraph built out of
/// differently styled pieces wants.
///
/// ```no_run
/// use crust::widgets::*;
///
/// # fn demo(tags: Vec<String>) -> Widget {
/// Wrap::new(tags.into_iter().map(|t| Text::new(t).into_widget()).collect())
///     .spacing(6.0)
///     .run_spacing(6.0)
///     .into_widget()
/// # }
/// ```
///
/// The width it reports is the width it was given when that is bounded, since
/// a wrapped line fills what it has. With no bound there is nothing to wrap
/// against and every child goes on one line.
pub struct Wrap {
    children: Vec<Widget>,
    spacing: f32,
    run_spacing: f32,
    alignment: WrapCrossAlignment,
}

impl Wrap {
    pub fn new(children: Vec<Widget>) -> Self {
        Wrap { children, spacing: 0.0, run_spacing: 0.0, alignment: WrapCrossAlignment::default() }
    }

    /// Between children on the same line.
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }

    /// Between one line and the next.
    pub fn run_spacing(mut self, spacing: f32) -> Self {
        self.run_spacing = spacing;
        self
    }

    /// How children shorter than their line sit in it.
    pub fn cross_axis_alignment(mut self, alignment: WrapCrossAlignment) -> Self {
        self.alignment = alignment;
        self
    }
}

impl RenderObjectWidget for Wrap {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let children = cx.build_children(&self.children);
        let n = children.len();
        Box::new(RenderWrap {
            children,
            offsets: vec![Offset::ZERO; n],
            spacing: self.spacing,
            run_spacing: self.run_spacing,
            alignment: self.alignment,
            size: Size::ZERO,
        })
    }
}

struct RenderWrap {
    children: Vec<Box<dyn RenderObject>>,
    offsets: Vec<Offset>,
    spacing: f32,
    run_spacing: f32,
    alignment: WrapCrossAlignment,
    size: Size,
}

impl RenderObject for RenderWrap {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        // Each child is as big as it wants to be; the line decides where it
        // goes, not how large it is.
        let loose = BoxConstraints::new(0.0, c.max_width, 0.0, f32::INFINITY);
        let sizes: Vec<Size> = self.children.iter_mut().map(|child| child.layout(loose)).collect();

        let limit = if c.max_width.is_finite() { c.max_width } else { f32::INFINITY };
        // One run at a time: where it starts in `offsets`, how wide it is, and
        // how tall its tallest child is.
        let mut runs: Vec<(usize, usize, f32)> = Vec::new();
        let mut start = 0;
        let mut x = 0.0f32;
        let mut run_height = 0.0f32;
        let mut widest = 0.0f32;

        for (index, size) in sizes.iter().enumerate() {
            let gap = if index == start { 0.0 } else { self.spacing };
            // A child that does not fit starts the next line — unless it is
            // the first on this one, in which case there is nowhere else for
            // it to go and it overflows on its own.
            if index > start && x + gap + size.width > limit {
                runs.push((start, index, run_height));
                widest = widest.max(x);
                start = index;
                x = size.width;
                run_height = size.height;
            } else {
                x += gap + size.width;
                run_height = run_height.max(size.height);
            }
            self.offsets[index] = Offset::new(x - size.width, 0.0);
        }
        if start < sizes.len() {
            runs.push((start, sizes.len(), run_height));
            widest = widest.max(x);
        }

        let mut y = 0.0f32;
        for (from, to, height) in &runs {
            for (index, size) in sizes.iter().enumerate().take(*to).skip(*from) {
                let dy = match self.alignment {
                    WrapCrossAlignment::Start => 0.0,
                    WrapCrossAlignment::Center => (height - size.height) / 2.0,
                    WrapCrossAlignment::End => height - size.height,
                };
                self.offsets[index] = Offset::new(self.offsets[index].dx, y + dy);
            }
            y += height + self.run_spacing;
        }
        // The last line adds no gap after it.
        let height = if runs.is_empty() { 0.0 } else { y - self.run_spacing };
        let width = if c.max_width.is_finite() { c.max_width } else { widest };
        self.size = c.constrain(Size::new(width, height));
        self.size
    }

    fn size(&self) -> Size {
        self.size
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        for (child, o) in self.children.iter().zip(&self.offsets) {
            child.paint(canvas, offset + *o);
        }
    }

    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        for (child, o) in self.children.iter().zip(&self.offsets).rev() {
            let local = position - *o;
            if child.size().contains(local) && child.hit_test(local, result) {
                return true;
            }
        }
        false
    }
}
