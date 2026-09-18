//! Basic building blocks: text, padding, alignment, sizing, decoration, images...

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::assets::RootBundle;
use crate::canvas::{Canvas, ImageData};
use crate::color::Color;
use crate::decoration::BoxDecoration;
use crate::framework::{BuildContext, ReadContext, IntoWidget, RenderObjectWidget, StatelessWidget, Widget};
use crate::geometry::{Alignment, BoxConstraints, EdgeInsets, Offset, Rect, Size};
use crate::render::{hit_test_child, HitTestResult, RenderObject};
use crate::text::{TextAlign, TextLayout, TextOverflow, TextStyle};

pub(crate) fn build_opt(
    cx: &mut BuildContext,
    slot: usize,
    widget: &Option<Widget>,
) -> Option<Box<dyn RenderObject>> {
    widget.as_ref().map(|w| cx.build_child(slot, w))
}

// ---------------------------------------------------------------------------
// Text
// ---------------------------------------------------------------------------

/// A run of text with a single style.
pub struct Text {
    data: String,
    style: Option<TextStyle>,
    text_align: TextAlign,
    max_lines: Option<usize>,
    soft_wrap: bool,
    overflow: TextOverflow,
}

impl Text {
    pub fn new(data: impl Into<String>) -> Self {
        Text {
            data: data.into(),
            style: None,
            text_align: TextAlign::Start,
            max_lines: None,
            soft_wrap: true,
            overflow: TextOverflow::Clip,
        }
    }

    pub fn style(mut self, style: TextStyle) -> Self {
        self.style = Some(style);
        self
    }

    pub fn text_align(mut self, align: TextAlign) -> Self {
        self.text_align = align;
        self
    }

    pub fn max_lines(mut self, lines: usize) -> Self {
        self.max_lines = Some(lines);
        self
    }

    pub fn soft_wrap(mut self, wrap: bool) -> Self {
        self.soft_wrap = wrap;
        self
    }

    /// What to do with text that doesn't fit: clip it, end with "…", or let it overflow.
    pub fn overflow(mut self, overflow: TextOverflow) -> Self {
        self.overflow = overflow;
        self
    }
}

impl RenderObjectWidget for Text {
    fn create_render_object(&self, context: &mut BuildContext) -> Box<dyn RenderObject> {
        let base = DefaultTextStyle::of(context);
        let style = match &self.style {
            Some(s) => base.merge(s),
            None => base,
        };
        Box::new(RenderParagraph {
            text: self.data.clone(),
            style,
            align: self.text_align,
            max_lines: self.max_lines,
            soft_wrap: self.soft_wrap,
            overflow: self.overflow,
            layout: None,
            size: Size::ZERO,
        })
    }
}

struct RenderParagraph {
    text: String,
    style: TextStyle,
    align: TextAlign,
    max_lines: Option<usize>,
    soft_wrap: bool,
    overflow: TextOverflow,
    layout: Option<TextLayout>,
    size: Size,
}

impl RenderObject for RenderParagraph {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        let max_w = if self.soft_wrap || self.overflow == TextOverflow::Ellipsis { c.max_width } else { f32::INFINITY };
        let lines = if self.soft_wrap { self.max_lines } else { Some(1) };
        let layout = TextLayout::with_overflow(&self.text, &self.style, max_w, lines, self.overflow);
        self.size = c.constrain(layout.size);
        self.layout = Some(layout);
        self.size
    }
    fn size(&self) -> Size {
        self.size
    }
    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        if let Some(layout) = &self.layout {
            let clip = self.overflow == TextOverflow::Clip && layout.size.width > self.size.width + 0.5;
            if clip {
                canvas.push_clip(Rect::from_offset_size(offset, self.size));
            }
            canvas.draw_text(layout, offset, self.align, self.size.width);
            if clip {
                canvas.pop_clip();
            }
        }
    }
    fn hit_test(&self, position: Offset, _result: &mut HitTestResult) -> bool {
        self.size.contains(position)
    }
}

/// The text style inherited by descendant [`Text`] widgets.
pub struct DefaultTextStyle {
    style: TextStyle,
    child: Widget,
}

struct DefaultTextStyleData(TextStyle);

impl DefaultTextStyle {
    /// Merges `style` into the inherited default text style for `child`.
    pub fn new<M>(style: TextStyle, child: impl IntoWidget<M>) -> Self {
        DefaultTextStyle { style, child: child.into_widget() }
    }

    pub fn of(context: &impl ReadContext) -> TextStyle {
        context.read::<DefaultTextStyleData>().map(|d| d.0).unwrap_or_else(TextStyle::fallback)
    }
}

impl RenderObjectWidget for DefaultTextStyle {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let merged = Self::of(cx).merge(&self.style);
        cx.provide(Rc::new(DefaultTextStyleData(merged)), |cx| cx.build_child(0, &self.child))
    }
}

// ---------------------------------------------------------------------------
// Provider / Builder
// ---------------------------------------------------------------------------

/// Makes a value available to all descendants (Flutter's `InheritedWidget` /
/// the `provider` package). Read it with `Provider::<T>::of(context)`.
pub struct Provider<T: 'static> {
    value: Rc<T>,
    child: Widget,
}

impl<T: 'static> Provider<T> {
    pub fn new<M>(value: T, child: impl IntoWidget<M>) -> Self {
        Provider { value: Rc::new(value), child: child.into_widget() }
    }

    pub fn from_rc<M>(value: Rc<T>, child: impl IntoWidget<M>) -> Self {
        Provider { value, child: child.into_widget() }
    }

    pub fn of(context: &impl ReadContext) -> Option<Rc<T>> {
        context.read::<T>()
    }
}

impl<T: 'static> RenderObjectWidget for Provider<T> {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        cx.provide(self.value.clone(), |cx| cx.build_child(0, &self.child))
    }
}

/// Calls a closure to obtain its child, giving it a fresh `BuildContext`.
pub struct Builder {
    builder: Rc<dyn Fn(&mut BuildContext) -> Widget>,
}

impl Builder {
    pub fn new<F, W, M>(builder: F) -> Self
    where
        F: Fn(&mut BuildContext) -> W + 'static,
        W: IntoWidget<M>,
    {
        Builder { builder: Rc::new(move |cx| builder(cx).into_widget()) }
    }
}

impl StatelessWidget for Builder {
    fn build(&self, context: &mut BuildContext) -> Widget {
        (self.builder)(context)
    }
}

// ---------------------------------------------------------------------------
// Padding
// ---------------------------------------------------------------------------

pub struct Padding {
    padding: EdgeInsets,
    child: Option<Widget>,
}

impl Padding {
    pub fn new<M>(padding: EdgeInsets, child: impl IntoWidget<M>) -> Self {
        Padding { padding, child: Some(child.into_widget()) }
    }
}

impl RenderObjectWidget for Padding {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderPadding { padding: self.padding, child: build_opt(cx, 0, &self.child), size: Size::ZERO })
    }
}

struct RenderPadding {
    padding: EdgeInsets,
    child: Option<Box<dyn RenderObject>>,
    size: Size,
}

impl RenderObject for RenderPadding {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        let inner = c.deflate(self.padding);
        let cs = self.child.as_mut().map(|ch| ch.layout(inner)).unwrap_or(Size::ZERO);
        self.size = c.constrain(Size::new(
            cs.width + self.padding.horizontal(),
            cs.height + self.padding.vertical(),
        ));
        self.size
    }
    fn size(&self) -> Size {
        self.size
    }
    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        if let Some(ch) = &self.child {
            ch.paint(canvas, offset + self.padding.top_left());
        }
    }
    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        hit_test_child(&self.child, position, self.padding.top_left(), result)
    }
}

// ---------------------------------------------------------------------------
// Align / Center
// ---------------------------------------------------------------------------

pub struct Align {
    alignment: Alignment,
    width_factor: Option<f32>,
    height_factor: Option<f32>,
    child: Option<Widget>,
}

impl Align {
    pub fn new<M>(alignment: Alignment, child: impl IntoWidget<M>) -> Self {
        Align { alignment, width_factor: None, height_factor: None, child: Some(child.into_widget()) }
    }

    pub fn width_factor(mut self, f: f32) -> Self {
        self.width_factor = Some(f);
        self
    }

    pub fn height_factor(mut self, f: f32) -> Self {
        self.height_factor = Some(f);
        self
    }
}

/// Centers its child. (`Center` is an `Align` with `Alignment::CENTER`.)
pub struct Center;

impl Center {
    #[allow(clippy::new_ret_no_self)]
    pub fn new<M>(child: impl IntoWidget<M>) -> Align {
        Align::new(Alignment::CENTER, child)
    }
}

impl RenderObjectWidget for Align {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderPositionedBox {
            alignment: self.alignment,
            width_factor: self.width_factor,
            height_factor: self.height_factor,
            child: build_opt(cx, 0, &self.child),
            child_offset: Offset::ZERO,
            size: Size::ZERO,
        })
    }
}

struct RenderPositionedBox {
    alignment: Alignment,
    width_factor: Option<f32>,
    height_factor: Option<f32>,
    child: Option<Box<dyn RenderObject>>,
    child_offset: Offset,
    size: Size,
}

impl RenderObject for RenderPositionedBox {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        let shrink_w = self.width_factor.is_some() || !c.has_bounded_width();
        let shrink_h = self.height_factor.is_some() || !c.has_bounded_height();
        match self.child.as_mut() {
            Some(ch) => {
                let cs = ch.layout(c.loosen());
                self.size = c.constrain(Size::new(
                    if shrink_w { cs.width * self.width_factor.unwrap_or(1.0) } else { f32::INFINITY },
                    if shrink_h { cs.height * self.height_factor.unwrap_or(1.0) } else { f32::INFINITY },
                ));
                self.child_offset = self.alignment.inscribe(self.size, cs);
            }
            None => {
                self.size = c.constrain(Size::new(
                    if shrink_w { 0.0 } else { f32::INFINITY },
                    if shrink_h { 0.0 } else { f32::INFINITY },
                ));
            }
        }
        self.size
    }
    fn size(&self) -> Size {
        self.size
    }
    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        if let Some(ch) = &self.child {
            ch.paint(canvas, offset + self.child_offset);
        }
    }
    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        hit_test_child(&self.child, position, self.child_offset, result)
    }
}

// ---------------------------------------------------------------------------
// SizedBox / ConstrainedBox
// ---------------------------------------------------------------------------

/// A box with a specific size.
pub struct SizedBox {
    width: Option<f32>,
    height: Option<f32>,
    child: Option<Widget>,
}

impl SizedBox {
    /// An unconstrained `SizedBox`; set `.width()`, `.height()` and `.child()`.
    pub fn new() -> Self {
        SizedBox { width: None, height: None, child: None }
    }

    pub fn from_size(width: f32, height: f32) -> Self {
        SizedBox { width: Some(width), height: Some(height), child: None }
    }

    pub fn square(dimension: f32) -> Self {
        Self::from_size(dimension, dimension)
    }

    /// Fills all available space.
    pub fn expand() -> Self {
        Self::from_size(f32::INFINITY, f32::INFINITY)
    }

    /// Takes up no space.
    pub fn shrink() -> Self {
        Self::from_size(0.0, 0.0)
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub fn child<M>(mut self, child: impl IntoWidget<M>) -> Self {
        self.child = Some(child.into_widget());
        self
    }
}

impl Default for SizedBox {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderObjectWidget for SizedBox {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderConstrainedBox {
            additional: BoxConstraints::tight_for(self.width, self.height),
            child: build_opt(cx, 0, &self.child),
            size: Size::ZERO,
        })
    }
}

/// Imposes additional constraints on its child.
pub struct ConstrainedBox {
    constraints: BoxConstraints,
    child: Option<Widget>,
}

impl ConstrainedBox {
    pub fn new<M>(constraints: BoxConstraints, child: impl IntoWidget<M>) -> Self {
        ConstrainedBox { constraints, child: Some(child.into_widget()) }
    }
}

impl RenderObjectWidget for ConstrainedBox {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderConstrainedBox {
            additional: self.constraints,
            child: build_opt(cx, 0, &self.child),
            size: Size::ZERO,
        })
    }
}

struct RenderConstrainedBox {
    additional: BoxConstraints,
    child: Option<Box<dyn RenderObject>>,
    size: Size,
}

impl RenderObject for RenderConstrainedBox {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        let inner = self.additional.enforce(c);
        self.size = match self.child.as_mut() {
            Some(ch) => inner.constrain(ch.layout(inner)),
            None => inner.constrain(Size::ZERO),
        };
        self.size
    }
    fn size(&self) -> Size {
        self.size
    }
    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        if let Some(ch) = &self.child {
            ch.paint(canvas, offset);
        }
    }
    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        hit_test_child(&self.child, position, Offset::ZERO, result)
    }
}

/// Fills bounded space, collapses to zero in unbounded directions (used by an empty `Container`).
struct FillBox;

impl RenderObjectWidget for FillBox {
    fn create_render_object(&self, _cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderFillBox { size: Size::ZERO })
    }
}

struct RenderFillBox {
    size: Size,
}

impl RenderObject for RenderFillBox {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        self.size = c.constrain(Size::new(
            if c.has_bounded_width() { c.max_width } else { 0.0 },
            if c.has_bounded_height() { c.max_height } else { 0.0 },
        ));
        self.size
    }
    fn size(&self) -> Size {
        self.size
    }
    fn paint(&self, _canvas: &mut Canvas, _offset: Offset) {}
    fn hit_test(&self, _position: Offset, _result: &mut HitTestResult) -> bool {
        false
    }
}

// ---------------------------------------------------------------------------
// DecoratedBox / ColoredBox
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DecorationPosition {
    #[default]
    Background,
    Foreground,
}

pub struct DecoratedBox {
    decoration: BoxDecoration,
    position: DecorationPosition,
    child: Option<Widget>,
}

impl DecoratedBox {
    pub fn new<M>(decoration: BoxDecoration, child: impl IntoWidget<M>) -> Self {
        DecoratedBox { decoration, position: DecorationPosition::Background, child: Some(child.into_widget()) }
    }

    pub fn position(mut self, position: DecorationPosition) -> Self {
        self.position = position;
        self
    }
}

impl RenderObjectWidget for DecoratedBox {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderDecoratedBox {
            decoration: self.decoration.clone(),
            position: self.position,
            child: build_opt(cx, 0, &self.child),
            size: Size::ZERO,
        })
    }
}

/// Paints a solid color behind its child.
pub struct ColoredBox;

impl ColoredBox {
    #[allow(clippy::new_ret_no_self)]
    pub fn new<M>(color: Color, child: impl IntoWidget<M>) -> DecoratedBox {
        DecoratedBox::new(BoxDecoration::new().color(color), child)
    }
}

struct RenderDecoratedBox {
    decoration: BoxDecoration,
    position: DecorationPosition,
    child: Option<Box<dyn RenderObject>>,
    size: Size,
}

impl RenderObject for RenderDecoratedBox {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        self.size = match self.child.as_mut() {
            Some(ch) => ch.layout(c),
            None => c.smallest(),
        };
        self.size
    }
    fn size(&self) -> Size {
        self.size
    }
    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        let rect = Rect::from_offset_size(offset, self.size);
        if self.position == DecorationPosition::Background {
            self.decoration.paint(canvas, rect);
        }
        if let Some(ch) = &self.child {
            ch.paint(canvas, offset);
        }
        if self.position == DecorationPosition::Foreground {
            self.decoration.paint(canvas, rect);
        }
    }
    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        let hit_child = hit_test_child(&self.child, position, Offset::ZERO, result);
        hit_child
            || (self.position == DecorationPosition::Background
                && self.decoration.is_opaque()
                && self.size.contains(position))
    }
}

// ---------------------------------------------------------------------------
// Container
// ---------------------------------------------------------------------------

/// A convenience widget combining padding, margin, sizing, alignment and decoration.
#[derive(Default)]
pub struct Container {
    alignment: Option<Alignment>,
    padding: Option<EdgeInsets>,
    color: Option<Color>,
    decoration: Option<BoxDecoration>,
    width: Option<f32>,
    height: Option<f32>,
    constraints: Option<BoxConstraints>,
    margin: Option<EdgeInsets>,
    child: Option<Widget>,
}

impl Container {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn alignment(mut self, a: Alignment) -> Self {
        self.alignment = Some(a);
        self
    }

    pub fn padding(mut self, p: EdgeInsets) -> Self {
        self.padding = Some(p);
        self
    }

    pub fn margin(mut self, m: EdgeInsets) -> Self {
        self.margin = Some(m);
        self
    }

    pub fn color(mut self, c: Color) -> Self {
        self.color = Some(c);
        self
    }

    pub fn decoration(mut self, d: BoxDecoration) -> Self {
        self.decoration = Some(d);
        self
    }

    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = Some(h);
        self
    }

    pub fn constraints(mut self, c: BoxConstraints) -> Self {
        self.constraints = Some(c);
        self
    }

    pub fn child<M>(mut self, child: impl IntoWidget<M>) -> Self {
        self.child = Some(child.into_widget());
        self
    }
}

impl StatelessWidget for Container {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let constraints = match (self.width, self.height) {
            (None, None) => self.constraints,
            (w, h) => Some(self.constraints.map(|c| c.tighten(w, h)).unwrap_or(BoxConstraints::tight_for(w, h))),
        };

        let mut current = match &self.child {
            Some(c) => c.clone(),
            None if constraints.map(|c| c.is_tight()).unwrap_or(false) => SizedBox::shrink().into_widget(),
            None => FillBox.into_widget(),
        };
        if let Some(a) = self.alignment {
            current = Align { alignment: a, width_factor: None, height_factor: None, child: Some(current) }.into_widget();
        }
        if let Some(p) = self.padding {
            current = Padding { padding: p, child: Some(current) }.into_widget();
        }
        if let Some(c) = self.color {
            current = ColoredBox::new(c, current).into_widget();
        }
        if let Some(d) = &self.decoration {
            current = DecoratedBox::new(d.clone(), current).into_widget();
        }
        if let Some(c) = constraints {
            current = ConstrainedBox { constraints: c, child: Some(current) }.into_widget();
        }
        if let Some(m) = self.margin {
            current = Padding { padding: m, child: Some(current) }.into_widget();
        }
        current
    }
}

// ---------------------------------------------------------------------------
// SafeArea
// ---------------------------------------------------------------------------

/// Insets its child so it avoids system UI (status bar, gesture bar, notch).
pub struct SafeArea {
    child: Widget,
    top: bool,
    bottom: bool,
    left: bool,
    right: bool,
}

impl SafeArea {
    pub fn new<M>(child: impl IntoWidget<M>) -> Self {
        SafeArea { child: child.into_widget(), top: true, bottom: true, left: true, right: true }
    }

    pub fn top(mut self, v: bool) -> Self {
        self.top = v;
        self
    }

    pub fn bottom(mut self, v: bool) -> Self {
        self.bottom = v;
        self
    }

    pub fn left(mut self, v: bool) -> Self {
        self.left = v;
        self
    }

    pub fn right(mut self, v: bool) -> Self {
        self.right = v;
        self
    }
}

impl RenderObjectWidget for SafeArea {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let media = crate::framework::MediaQuery::of(cx);
        let p = media.padding;
        let pick = |on: bool, v: f32| if on { v } else { 0.0 };
        let insets = EdgeInsets::from_ltrb(pick(self.left, p.left), pick(self.top, p.top), pick(self.right, p.right), pick(self.bottom, p.bottom));
        let child = cx.provide(Rc::new(media.remove_padding()), |cx| cx.build_child(0, &self.child));
        Box::new(RenderPadding { padding: insets, child: Some(child), size: Size::ZERO })
    }
}

// ---------------------------------------------------------------------------
// Opacity / ClipRect
// ---------------------------------------------------------------------------

pub struct Opacity {
    opacity: f32,
    child: Widget,
}

impl Opacity {
    pub fn new<M>(opacity: f32, child: impl IntoWidget<M>) -> Self {
        Opacity { opacity, child: child.into_widget() }
    }
}

impl RenderObjectWidget for Opacity {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderEffect { effect: Effect::Opacity(self.opacity), child: cx.build_child(0, &self.child) })
    }
}

/// Clips its child to its own bounds.
pub struct ClipRect {
    child: Widget,
}

impl ClipRect {
    pub fn new<M>(child: impl IntoWidget<M>) -> Self {
        ClipRect { child: child.into_widget() }
    }
}

impl RenderObjectWidget for ClipRect {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderEffect { effect: Effect::Clip, child: cx.build_child(0, &self.child) })
    }
}

/// Clips its child to a rounded rectangle.
pub struct ClipRRect {
    radius: f32,
    child: Widget,
}

impl ClipRRect {
    pub fn new<M>(child: impl IntoWidget<M>) -> Self {
        ClipRRect { radius: 0.0, child: child.into_widget() }
    }

    pub fn border_radius(mut self, radius: crate::geometry::BorderRadius) -> Self {
        self.radius = radius.radius;
        self
    }
}

impl RenderObjectWidget for ClipRRect {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderEffect { effect: Effect::ClipRRect(self.radius), child: cx.build_child(0, &self.child) })
    }
}

/// Makes its subtree invisible to pointer events while `ignoring` is true.
pub struct IgnorePointer {
    ignoring: bool,
    child: Widget,
}

impl IgnorePointer {
    pub fn new<M>(child: impl IntoWidget<M>) -> Self {
        IgnorePointer { ignoring: true, child: child.into_widget() }
    }

    pub fn ignoring(mut self, ignoring: bool) -> Self {
        self.ignoring = ignoring;
        self
    }
}

impl RenderObjectWidget for IgnorePointer {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let child = cx.build_child(0, &self.child);
        if self.ignoring {
            Box::new(RenderEffect { effect: Effect::IgnorePointer, child })
        } else {
            child
        }
    }
}

enum Effect {
    Opacity(f32),
    Clip,
    ClipRRect(f32),
    IgnorePointer,
}

struct RenderEffect {
    effect: Effect,
    child: Box<dyn RenderObject>,
}

impl RenderObject for RenderEffect {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        self.child.layout(c)
    }
    fn size(&self) -> Size {
        self.child.size()
    }
    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        match self.effect {
            Effect::Opacity(o) => {
                if o <= 0.0 {
                    return;
                }
                canvas.push_opacity(o);
                self.child.paint(canvas, offset);
                canvas.pop_opacity();
            }
            Effect::Clip => {
                canvas.push_clip(Rect::from_offset_size(offset, self.child.size()));
                self.child.paint(canvas, offset);
                canvas.pop_clip();
            }
            Effect::ClipRRect(radius) => {
                canvas.push_clip_rrect(Rect::from_offset_size(offset, self.child.size()), radius);
                self.child.paint(canvas, offset);
                canvas.pop_clip();
            }
            Effect::IgnorePointer => self.child.paint(canvas, offset),
        }
    }
    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        match self.effect {
            Effect::IgnorePointer => return false,
            Effect::Clip | Effect::ClipRRect(_) if !self.child.size().contains(position) => return false,
            _ => {}
        }
        self.child.hit_test(position, result)
    }
}

// ---------------------------------------------------------------------------
// CustomPaint
// ---------------------------------------------------------------------------

type Painter = Rc<dyn Fn(&mut Canvas, Rect)>;

/// Paints with a closure: `CustomPaint::new(|canvas, rect| canvas.draw_circle(rect.center(), 10.0, Colors::RED))`.
pub struct CustomPaint {
    painter: Painter,
    size: Size,
    child: Option<Widget>,
}

impl CustomPaint {
    pub fn new(painter: impl Fn(&mut Canvas, Rect) + 'static) -> Self {
        CustomPaint { painter: Rc::new(painter), size: Size::ZERO, child: None }
    }

    /// Preferred size when there is no child.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn child<M>(mut self, child: impl IntoWidget<M>) -> Self {
        self.child = Some(child.into_widget());
        self
    }
}

impl RenderObjectWidget for CustomPaint {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderCustomPaint {
            painter: self.painter.clone(),
            preferred: self.size,
            child: build_opt(cx, 0, &self.child),
            size: Size::ZERO,
        })
    }
}

struct RenderCustomPaint {
    painter: Painter,
    preferred: Size,
    child: Option<Box<dyn RenderObject>>,
    size: Size,
}

impl RenderObject for RenderCustomPaint {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        self.size = match self.child.as_mut() {
            Some(ch) => ch.layout(c),
            None => c.constrain(self.preferred),
        };
        self.size
    }
    fn size(&self) -> Size {
        self.size
    }
    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        (self.painter)(canvas, Rect::from_offset_size(offset, self.size));
        if let Some(ch) = &self.child {
            ch.paint(canvas, offset);
        }
    }
    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        hit_test_child(&self.child, position, Offset::ZERO, result) || self.size.contains(position)
    }
}

// ---------------------------------------------------------------------------
// Image
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoxFit {
    Fill,
    #[default]
    Contain,
    Cover,
}

thread_local! {
    static IMAGE_CACHE: RefCell<HashMap<String, Option<Rc<ImageData>>>> = RefCell::new(HashMap::new());
}

/// Displays a PNG image.
pub struct Image {
    image: Option<Rc<ImageData>>,
    width: Option<f32>,
    height: Option<f32>,
    fit: BoxFit,
}

impl Image {
    /// Loads an image declared under `crust: assets:` in `pubspec.yaml`.
    pub fn asset(path: &str) -> Self {
        let image = IMAGE_CACHE.with(|cache| {
            cache
                .borrow_mut()
                .entry(path.to_string())
                .or_insert_with(|| {
                    let img = RootBundle::load(path).ok().and_then(|b| ImageData::from_png(&b));
                    if img.is_none() {
                        eprintln!("crust: unable to load image asset '{path}'");
                    }
                    img.map(Rc::new)
                })
                .clone()
        });
        Image { image, width: None, height: None, fit: BoxFit::Contain }
    }

    /// Decodes PNG bytes held in memory.
    pub fn memory(bytes: &[u8]) -> Self {
        Image { image: ImageData::from_png(bytes).map(Rc::new), width: None, height: None, fit: BoxFit::Contain }
    }

    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = Some(h);
        self
    }

    pub fn fit(mut self, fit: BoxFit) -> Self {
        self.fit = fit;
        self
    }
}

impl RenderObjectWidget for Image {
    fn create_render_object(&self, _cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderImage {
            image: self.image.clone(),
            width: self.width,
            height: self.height,
            fit: self.fit,
            size: Size::ZERO,
        })
    }
}

struct RenderImage {
    image: Option<Rc<ImageData>>,
    width: Option<f32>,
    height: Option<f32>,
    fit: BoxFit,
    size: Size,
}

impl RenderObject for RenderImage {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        let c = c.tighten(self.width, self.height);
        let natural = self.image.as_ref().map(|i| i.size()).unwrap_or(Size::ZERO);
        if natural.width == 0.0 || natural.height == 0.0 {
            self.size = c.smallest();
            return self.size;
        }
        // Scale down to fit the constraints, preserving aspect ratio.
        let scale = (c.max_width / natural.width).min(c.max_height / natural.height).min(1.0);
        self.size = c.constrain(Size::new(natural.width * scale, natural.height * scale));
        self.size
    }
    fn size(&self) -> Size {
        self.size
    }
    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        let Some(image) = &self.image else { return };
        let bounds = Rect::from_offset_size(offset, self.size);
        let natural = image.size();
        let dst = match self.fit {
            BoxFit::Fill => bounds,
            BoxFit::Contain | BoxFit::Cover => {
                let sx = bounds.width / natural.width;
                let sy = bounds.height / natural.height;
                let s = if self.fit == BoxFit::Contain { sx.min(sy) } else { sx.max(sy) };
                let size = Size::new(natural.width * s, natural.height * s);
                Rect::from_offset_size(offset + Alignment::CENTER.inscribe(self.size, size), size)
            }
        };
        canvas.push_clip(bounds);
        canvas.draw_image(image, dst);
        canvas.pop_clip();
    }
    fn hit_test(&self, position: Offset, _result: &mut HitTestResult) -> bool {
        self.size.contains(position)
    }
}
