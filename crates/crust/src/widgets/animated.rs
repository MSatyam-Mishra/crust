//! Transition widgets and implicit animations —
//! `package:flutter/src/widgets/{transitions,implicit_animations}.dart`.
//!
//! Two families live here:
//!
//! * **Transitions** (`FadeTransition`, `SlideTransition`, ...) are driven by an
//!   [`Animation`] you own, usually an [`AnimationController`] in your state.
//! * **Implicit animations** (`AnimatedContainer`, `AnimatedOpacity`, ...) own a
//!   controller internally: give them a new value and they animate to it.

use std::rc::Rc;
use std::time::Duration;

use crate::animation::{Animation, AnimationController, Curve, Lerp, Tween};
use crate::canvas::{Canvas, Matrix};
use crate::color::Color;
use crate::decoration::BoxDecoration;
use crate::framework::{
    BuildContext, IntoWidget, RenderObjectWidget, State, StateContext, StatefulWidget, StatelessWidget, Widget,
};
use crate::geometry::{Alignment, Axis, BoxConstraints, EdgeInsets, Offset, Size};
use crate::render::{HitTestResult, ParentData, RenderObject};
use crate::widgets::basic::{Align, ClipRect, Container, Opacity, Padding};
use crate::widgets::layout::{Stack, StackFit};

// ---------------------------------------------------------------------------
// Transform
// ---------------------------------------------------------------------------

/// Applies a 2D transform to its child before painting it, like Flutter's
/// `Transform`. The child is laid out untransformed, so the transform never
/// changes the space the widget occupies.
///
/// Painting goes through an offscreen layer, so text and images rotate and
/// scale correctly along with shapes.
pub struct Transform {
    matrix: Matrix,
    origin: Alignment,
    /// Skips the layer entirely when the transform is the identity.
    child: Widget,
}

impl Transform {
    /// An arbitrary affine transform about the center of the child.
    pub fn new<M>(matrix: Matrix, child: impl IntoWidget<M>) -> Self {
        Transform { matrix, origin: Alignment::CENTER, child: child.into_widget() }
    }

    /// `Transform.rotate(angle: radians)`, clockwise about the center.
    pub fn rotate<M>(radians: f32, child: impl IntoWidget<M>) -> Self {
        Transform::new(Matrix::rotate(radians), child)
    }

    /// `Transform.scale(scale: ...)` about the center.
    pub fn scale<M>(scale: f32, child: impl IntoWidget<M>) -> Self {
        Transform::new(Matrix::scale(scale, scale), child)
    }

    /// Scales each axis independently.
    pub fn scale_xy<M>(x: f32, y: f32, child: impl IntoWidget<M>) -> Self {
        Transform::new(Matrix::scale(x, y), child)
    }

    /// `Transform.translate(offset: ...)`, in logical pixels.
    pub fn translate<M>(offset: Offset, child: impl IntoWidget<M>) -> Self {
        Transform::new(Matrix::translate(offset.dx, offset.dy), child)
    }

    /// The point the transform is applied about (default: the center).
    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.origin = alignment;
        self
    }
}

impl RenderObjectWidget for Transform {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderTransform {
            matrix: self.matrix,
            origin: self.origin,
            child: cx.build_child(0, &self.child),
            size: Size::ZERO,
        })
    }
}

struct RenderTransform {
    matrix: Matrix,
    origin: Alignment,
    child: Box<dyn RenderObject>,
    size: Size,
}

impl RenderTransform {
    /// The transform's origin, in this object's own coordinates.
    fn origin_offset(&self) -> Offset {
        Offset::new(self.size.width * (self.origin.x + 1.0) / 2.0, self.size.height * (self.origin.y + 1.0) / 2.0)
    }
}

impl RenderObject for RenderTransform {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        self.size = self.child.layout(c);
        self.size
    }

    fn size(&self) -> Size {
        self.size
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        if self.matrix.is_identity() {
            self.child.paint(canvas, offset);
            return;
        }
        canvas.push_layer();
        self.child.paint(canvas, offset);
        canvas.pop_layer(self.matrix.about(self.origin_offset() + offset));
    }

    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        if self.matrix.is_identity() {
            return self.child.hit_test(position, result);
        }
        // Map the pointer back through the transform so the child is hit where
        // it is drawn, not where it was laid out.
        let Some(inverse) = self.matrix.about(self.origin_offset()).invert() else { return false };
        self.child.hit_test(inverse.apply(position), result)
    }

    fn parent_data(&self) -> ParentData {
        self.child.parent_data()
    }
}

/// Offsets its child by a fraction of the child's own size — the render object
/// behind [`SlideTransition`], and Flutter's `FractionalTranslation`.
pub struct FractionalTranslation {
    translation: Offset,
    child: Widget,
}

impl FractionalTranslation {
    pub fn new<M>(translation: Offset, child: impl IntoWidget<M>) -> Self {
        FractionalTranslation { translation, child: child.into_widget() }
    }
}

impl RenderObjectWidget for FractionalTranslation {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        Box::new(RenderFractionalTranslation {
            translation: self.translation,
            child: cx.build_child(0, &self.child),
            size: Size::ZERO,
        })
    }
}

struct RenderFractionalTranslation {
    translation: Offset,
    child: Box<dyn RenderObject>,
    size: Size,
}

impl RenderFractionalTranslation {
    fn shift(&self) -> Offset {
        Offset::new(self.translation.dx * self.size.width, self.translation.dy * self.size.height)
    }
}

impl RenderObject for RenderFractionalTranslation {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        self.size = self.child.layout(c);
        self.size
    }

    fn size(&self) -> Size {
        self.size
    }

    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        self.child.paint(canvas, offset + self.shift());
    }

    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        self.child.hit_test(position - self.shift(), result)
    }

    fn parent_data(&self) -> ParentData {
        self.child.parent_data()
    }
}

// ---------------------------------------------------------------------------
// Explicit transitions
// ---------------------------------------------------------------------------

/// Rebuilds `builder` on every frame of `animation` — Flutter's `AnimatedBuilder`.
///
/// Crust rebuilds the tree from the root whenever an animation ticks, so this
/// is mostly a readability helper: it hands the current value to the builder.
pub struct AnimatedBuilder {
    animation: Animation<f32>,
    builder: Rc<dyn Fn(&mut BuildContext, f32) -> Widget>,
}

impl AnimatedBuilder {
    pub fn new<F, W, M>(animation: Animation<f32>, builder: F) -> Self
    where
        F: Fn(&mut BuildContext, f32) -> W + 'static,
        W: IntoWidget<M>,
    {
        AnimatedBuilder { animation, builder: Rc::new(move |cx, v| builder(cx, v).into_widget()) }
    }
}

impl StatelessWidget for AnimatedBuilder {
    fn build(&self, context: &mut BuildContext) -> Widget {
        (self.builder)(context, self.animation.value())
    }
}

/// Fades its child in and out with an animation — Flutter's `FadeTransition`.
pub struct FadeTransition {
    opacity: Animation<f32>,
    child: Widget,
}

impl FadeTransition {
    pub fn new<M>(opacity: Animation<f32>, child: impl IntoWidget<M>) -> Self {
        FadeTransition { opacity, child: child.into_widget() }
    }
}

impl StatelessWidget for FadeTransition {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        Opacity::new(self.opacity.value().clamp(0.0, 1.0), self.child.clone()).into_widget()
    }
}

/// Grows and shrinks its child — Flutter's `ScaleTransition`.
pub struct ScaleTransition {
    scale: Animation<f32>,
    alignment: Alignment,
    child: Widget,
}

impl ScaleTransition {
    pub fn new<M>(scale: Animation<f32>, child: impl IntoWidget<M>) -> Self {
        ScaleTransition { scale, alignment: Alignment::CENTER, child: child.into_widget() }
    }

    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }
}

impl StatelessWidget for ScaleTransition {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let s = self.scale.value();
        Transform::scale(s, self.child.clone()).alignment(self.alignment).into_widget()
    }
}

/// Rotates its child. The animation's value is in **turns** (1.0 = 360°), like
/// Flutter's `RotationTransition`.
pub struct RotationTransition {
    turns: Animation<f32>,
    alignment: Alignment,
    child: Widget,
}

impl RotationTransition {
    pub fn new<M>(turns: Animation<f32>, child: impl IntoWidget<M>) -> Self {
        RotationTransition { turns, alignment: Alignment::CENTER, child: child.into_widget() }
    }

    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }
}

impl StatelessWidget for RotationTransition {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let radians = self.turns.value() * std::f32::consts::TAU;
        Transform::rotate(radians, self.child.clone()).alignment(self.alignment).into_widget()
    }
}

/// Slides its child by a fraction of its own size — Flutter's `SlideTransition`.
/// An offset of `(1.0, 0.0)` is one full width to the right.
pub struct SlideTransition {
    position: Animation<Offset>,
    child: Widget,
}

impl SlideTransition {
    pub fn new<M>(position: Animation<Offset>, child: impl IntoWidget<M>) -> Self {
        SlideTransition { position, child: child.into_widget() }
    }
}

impl StatelessWidget for SlideTransition {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        FractionalTranslation::new(self.position.value(), self.child.clone()).into_widget()
    }
}

/// Reveals its child by growing it along one axis, clipping the rest —
/// Flutter's `SizeTransition`.
pub struct SizeTransition {
    factor: Animation<f32>,
    axis: Axis,
    /// -1 anchors the reveal at the start of the axis, 1 at the end.
    axis_alignment: f32,
    child: Widget,
}

impl SizeTransition {
    pub fn new<M>(factor: Animation<f32>, child: impl IntoWidget<M>) -> Self {
        SizeTransition { factor, axis: Axis::Vertical, axis_alignment: -1.0, child: child.into_widget() }
    }

    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    pub fn axis_alignment(mut self, alignment: f32) -> Self {
        self.axis_alignment = alignment;
        self
    }
}

impl StatelessWidget for SizeTransition {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let factor = self.factor.value().max(0.0);
        let align = match self.axis {
            Axis::Vertical => Align::new(Alignment::new(0.0, self.axis_alignment), self.child.clone())
                .height_factor(factor),
            Axis::Horizontal => Align::new(Alignment::new(self.axis_alignment, 0.0), self.child.clone())
                .width_factor(factor),
        };
        ClipRect::new(align).into_widget()
    }
}

/// Animates the alignment of its child — Flutter's `AlignTransition`.
pub struct AlignTransition {
    alignment: Animation<Alignment>,
    child: Widget,
}

impl AlignTransition {
    pub fn new<M>(alignment: Animation<Alignment>, child: impl IntoWidget<M>) -> Self {
        AlignTransition { alignment, child: child.into_widget() }
    }
}

impl StatelessWidget for AlignTransition {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        Align::new(self.alignment.value(), self.child.clone()).into_widget()
    }
}

// ---------------------------------------------------------------------------
// The shared machinery behind the implicit animations
// ---------------------------------------------------------------------------

/// Animates from wherever it currently is to whatever target it is last given.
/// Every `AnimatedXxx` widget's state holds one of these.
struct Implicit<T: Lerp> {
    controller: AnimationController,
    from: T,
    to: T,
    curve: Curve,
}

impl<T: Lerp + PartialEq> Implicit<T> {
    fn new(value: T, duration: Duration, curve: Curve) -> Implicit<T> {
        let controller = AnimationController::new(duration);
        controller.set_value(1.0);
        Implicit { controller, from: value.clone(), to: value, curve }
    }

    /// The value to paint this frame.
    fn value(&self) -> T {
        T::lerp(&self.from, &self.to, self.curve.transform(self.controller.value()))
    }

    /// Points the animation at a new target, starting from the current value so
    /// a change mid-flight does not jump.
    fn retarget(&mut self, target: T, duration: Duration, curve: Curve) {
        self.curve = curve;
        self.controller.set_duration(duration);
        if target == self.to {
            return;
        }
        self.from = self.value();
        self.to = target;
        if duration.is_zero() {
            self.controller.set_value(1.0);
        } else {
            self.controller.forward_from(0.0);
        }
    }
}

impl<T: Lerp> Drop for Implicit<T> {
    fn drop(&mut self) {
        self.controller.dispose();
    }
}

/// Default duration for the implicit animations, matching Material's standard.
const DEFAULT_DURATION: Duration = Duration::from_millis(200);

// ---------------------------------------------------------------------------
// Implicit animations
// ---------------------------------------------------------------------------

/// Fades its child whenever `opacity` changes — Flutter's `AnimatedOpacity`.
pub struct AnimatedOpacity {
    opacity: f32,
    duration: Duration,
    curve: Curve,
    child: Widget,
}

impl AnimatedOpacity {
    pub fn new<M>(opacity: f32, child: impl IntoWidget<M>) -> Self {
        AnimatedOpacity { opacity, duration: DEFAULT_DURATION, curve: Curve::Linear, child: child.into_widget() }
    }

    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    pub fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }
}

pub struct AnimatedOpacityState {
    value: Implicit<f32>,
}

impl StatefulWidget for AnimatedOpacity {
    type State = AnimatedOpacityState;
    fn create_state(&self) -> AnimatedOpacityState {
        AnimatedOpacityState { value: Implicit::new(self.opacity, self.duration, self.curve) }
    }
}

impl State for AnimatedOpacityState {
    type Widget = AnimatedOpacity;

    fn did_update_widget(&mut self, widget: &AnimatedOpacity, _old: &AnimatedOpacity) {
        self.value.retarget(widget.opacity, widget.duration, widget.curve);
    }

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        Opacity::new(self.value.value().clamp(0.0, 1.0), context.widget().child.clone()).into_widget()
    }
}

/// Animates changes to its padding — Flutter's `AnimatedPadding`.
pub struct AnimatedPadding {
    padding: EdgeInsets,
    duration: Duration,
    curve: Curve,
    child: Widget,
}

impl AnimatedPadding {
    pub fn new<M>(padding: EdgeInsets, child: impl IntoWidget<M>) -> Self {
        AnimatedPadding {
            padding,
            duration: DEFAULT_DURATION,
            curve: Curve::FastOutSlowIn,
            child: child.into_widget(),
        }
    }

    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    pub fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }
}

pub struct AnimatedPaddingState {
    value: Implicit<EdgeInsets>,
}

impl StatefulWidget for AnimatedPadding {
    type State = AnimatedPaddingState;
    fn create_state(&self) -> AnimatedPaddingState {
        AnimatedPaddingState { value: Implicit::new(self.padding, self.duration, self.curve) }
    }
}

impl State for AnimatedPaddingState {
    type Widget = AnimatedPadding;

    fn did_update_widget(&mut self, widget: &AnimatedPadding, _old: &AnimatedPadding) {
        self.value.retarget(widget.padding, widget.duration, widget.curve);
    }

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        Padding::new(self.value.value(), context.widget().child.clone()).into_widget()
    }
}

/// Animates changes to its alignment — Flutter's `AnimatedAlign`.
pub struct AnimatedAlign {
    alignment: Alignment,
    duration: Duration,
    curve: Curve,
    child: Widget,
}

impl AnimatedAlign {
    pub fn new<M>(alignment: Alignment, child: impl IntoWidget<M>) -> Self {
        AnimatedAlign {
            alignment,
            duration: DEFAULT_DURATION,
            curve: Curve::FastOutSlowIn,
            child: child.into_widget(),
        }
    }

    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    pub fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }
}

pub struct AnimatedAlignState {
    value: Implicit<Alignment>,
}

impl StatefulWidget for AnimatedAlign {
    type State = AnimatedAlignState;
    fn create_state(&self) -> AnimatedAlignState {
        AnimatedAlignState { value: Implicit::new(self.alignment, self.duration, self.curve) }
    }
}

impl State for AnimatedAlignState {
    type Widget = AnimatedAlign;

    fn did_update_widget(&mut self, widget: &AnimatedAlign, _old: &AnimatedAlign) {
        self.value.retarget(widget.alignment, widget.duration, widget.curve);
    }

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        Align::new(self.value.value(), context.widget().child.clone()).into_widget()
    }
}

/// The animatable properties of an [`AnimatedContainer`].
#[derive(Clone, Debug, Default, PartialEq)]
struct ContainerStyle {
    alignment: Option<Alignment>,
    padding: Option<EdgeInsets>,
    margin: Option<EdgeInsets>,
    color: Option<Color>,
    width: Option<f32>,
    height: Option<f32>,
    decoration: Option<BoxDecoration>,
}

impl Lerp for ContainerStyle {
    fn lerp(a: &ContainerStyle, b: &ContainerStyle, t: f32) -> ContainerStyle {
        ContainerStyle {
            alignment: Lerp::lerp(&a.alignment, &b.alignment, t),
            padding: Lerp::lerp(&a.padding, &b.padding, t),
            margin: Lerp::lerp(&a.margin, &b.margin, t),
            color: Lerp::lerp(&a.color, &b.color, t),
            width: Lerp::lerp(&a.width, &b.width, t),
            height: Lerp::lerp(&a.height, &b.height, t),
            decoration: Lerp::lerp(&a.decoration, &b.decoration, t),
        }
    }
}

/// A [`Container`] that animates whenever any of its properties change —
/// Flutter's `AnimatedContainer`. Colors, sizes, padding, margin, alignment and
/// decoration all interpolate.
pub struct AnimatedContainer {
    style: ContainerStyle,
    duration: Duration,
    curve: Curve,
    child: Option<Widget>,
}

impl Default for AnimatedContainer {
    fn default() -> Self {
        AnimatedContainer::new()
    }
}

impl AnimatedContainer {
    pub fn new() -> Self {
        AnimatedContainer {
            style: ContainerStyle::default(),
            duration: DEFAULT_DURATION,
            curve: Curve::FastOutSlowIn,
            child: None,
        }
    }

    pub fn child<M>(mut self, child: impl IntoWidget<M>) -> Self {
        self.child = Some(child.into_widget());
        self
    }

    pub fn alignment(mut self, alignment: Alignment) -> Self {
        self.style.alignment = Some(alignment);
        self
    }

    pub fn padding(mut self, padding: EdgeInsets) -> Self {
        self.style.padding = Some(padding);
        self
    }

    pub fn margin(mut self, margin: EdgeInsets) -> Self {
        self.style.margin = Some(margin);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.style.color = Some(color);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.style.width = Some(width);
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.style.height = Some(height);
        self
    }

    pub fn decoration(mut self, decoration: BoxDecoration) -> Self {
        self.style.decoration = Some(decoration);
        self
    }

    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    pub fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }
}

pub struct AnimatedContainerState {
    value: Implicit<ContainerStyle>,
}

impl StatefulWidget for AnimatedContainer {
    type State = AnimatedContainerState;
    fn create_state(&self) -> AnimatedContainerState {
        AnimatedContainerState { value: Implicit::new(self.style.clone(), self.duration, self.curve) }
    }
}

impl State for AnimatedContainerState {
    type Widget = AnimatedContainer;

    fn did_update_widget(&mut self, widget: &AnimatedContainer, _old: &AnimatedContainer) {
        self.value.retarget(widget.style.clone(), widget.duration, widget.curve);
    }

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let style = self.value.value();
        let mut container = Container::new();
        if let Some(v) = style.alignment {
            container = container.alignment(v);
        }
        if let Some(v) = style.padding {
            container = container.padding(v);
        }
        if let Some(v) = style.margin {
            container = container.margin(v);
        }
        if let Some(v) = style.color {
            container = container.color(v);
        }
        if let Some(v) = style.width {
            container = container.width(v);
        }
        if let Some(v) = style.height {
            container = container.height(v);
        }
        if let Some(v) = style.decoration {
            container = container.decoration(v);
        }
        if let Some(child) = &context.widget().child {
            container = container.child(child.clone());
        }
        container.into_widget()
    }
}

/// Animates a value from wherever it is to a new target and rebuilds with it —
/// Flutter's `TweenAnimationBuilder`.
///
/// ```ignore
/// TweenAnimationBuilder::new(
///     Tween::new(0.0f32, self.progress),
///     Duration::from_millis(300),
///     |_cx, value| LinearProgressIndicator::new().value(value),
/// )
/// ```
pub struct TweenAnimationBuilder<T: Lerp + PartialEq> {
    tween: Tween<T>,
    duration: Duration,
    curve: Curve,
    builder: Rc<dyn Fn(&mut BuildContext, T) -> Widget>,
}

impl<T: Lerp + PartialEq> TweenAnimationBuilder<T> {
    pub fn new<F, W, M>(tween: Tween<T>, duration: Duration, builder: F) -> Self
    where
        F: Fn(&mut BuildContext, T) -> W + 'static,
        W: IntoWidget<M>,
    {
        TweenAnimationBuilder {
            tween,
            duration,
            curve: Curve::Linear,
            builder: Rc::new(move |cx, v| builder(cx, v).into_widget()),
        }
    }

    pub fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }
}

pub struct TweenAnimationBuilderState<T: Lerp + PartialEq> {
    value: Implicit<T>,
}

impl<T: Lerp + PartialEq> StatefulWidget for TweenAnimationBuilder<T> {
    type State = TweenAnimationBuilderState<T>;
    fn create_state(&self) -> TweenAnimationBuilderState<T> {
        // Starts at the tween's begin and immediately animates to its end.
        let mut value = Implicit::new(self.tween.begin.clone(), self.duration, self.curve);
        value.retarget(self.tween.end.clone(), self.duration, self.curve);
        TweenAnimationBuilderState { value }
    }
}

impl<T: Lerp + PartialEq> State for TweenAnimationBuilderState<T> {
    type Widget = TweenAnimationBuilder<T>;

    fn did_update_widget(&mut self, widget: &Self::Widget, _old: &Self::Widget) {
        self.value.retarget(widget.tween.end.clone(), widget.duration, widget.curve);
    }

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let value = self.value.value();
        let builder = context.widget().builder.clone();
        builder(context, value)
    }
}

/// Cross-fades between children when the child changes — Flutter's
/// `AnimatedSwitcher`.
///
/// Like Flutter, two children count as "the same" when they have the same type
/// and the same [`Key`](crate::framework::Key), so give the children keys when
/// they only differ in their content.
pub struct AnimatedSwitcher {
    child: Widget,
    duration: Duration,
    curve: Curve,
}

impl AnimatedSwitcher {
    pub fn new<M>(child: impl IntoWidget<M>) -> Self {
        AnimatedSwitcher { child: child.into_widget(), duration: DEFAULT_DURATION, curve: Curve::Linear }
    }

    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    pub fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }
}

pub struct AnimatedSwitcherState {
    controller: AnimationController,
    /// The child being faded out, if any.
    outgoing: Option<Widget>,
}

impl StatefulWidget for AnimatedSwitcher {
    type State = AnimatedSwitcherState;
    fn create_state(&self) -> AnimatedSwitcherState {
        let controller = AnimationController::new(self.duration);
        controller.set_value(1.0);
        AnimatedSwitcherState { controller, outgoing: None }
    }
}

impl State for AnimatedSwitcherState {
    type Widget = AnimatedSwitcher;

    fn did_update_widget(&mut self, widget: &AnimatedSwitcher, old: &AnimatedSwitcher) {
        if Widget::can_update(&widget.child, &old.child) {
            return;
        }
        self.controller.set_duration(widget.duration);
        self.outgoing = Some(old.child.clone());
        self.controller.forward_from(0.0);
    }

    fn dispose(&mut self) {
        self.controller.dispose();
    }

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let t = widget.curve.transform(self.controller.value());
        let incoming = Opacity::new(t, widget.child.clone());
        match &self.outgoing {
            // Once the fade finished the old child is dropped, so its state
            // is disposed and it stops costing anything.
            Some(_) if self.controller.is_completed() => incoming.into_widget(),
            Some(old) => Stack::new(vec![
                Opacity::new(1.0 - t, old.clone()).into_widget(),
                incoming.into_widget(),
            ])
            .fit(StackFit::Passthrough)
            .into_widget(),
            None => incoming.into_widget(),
        }
    }
}

// ---------------------------------------------------------------------------
// Lerp impls for decoration types
// ---------------------------------------------------------------------------

impl Lerp for BoxDecoration {
    fn lerp(a: &BoxDecoration, b: &BoxDecoration, t: f32) -> BoxDecoration {
        BoxDecoration {
            color: Lerp::lerp(&a.color, &b.color, t),
            border: Lerp::lerp(&a.border, &b.border, t),
            border_radius: Lerp::lerp(&a.border_radius, &b.border_radius, t),
            box_shadow: lerp_shadows(&a.box_shadow, &b.box_shadow, t),
            // A shape change is a discrete switch, so it flips at the halfway point.
            shape: if t < 0.5 { a.shape } else { b.shape },
        }
    }
}

impl Lerp for crate::decoration::Border {
    fn lerp(a: &crate::decoration::Border, b: &crate::decoration::Border, t: f32) -> crate::decoration::Border {
        crate::decoration::Border { side: Lerp::lerp(&a.side, &b.side, t) }
    }
}

impl Lerp for crate::decoration::BorderSide {
    fn lerp(
        a: &crate::decoration::BorderSide,
        b: &crate::decoration::BorderSide,
        t: f32,
    ) -> crate::decoration::BorderSide {
        crate::decoration::BorderSide {
            color: Color::lerp(a.color, b.color, t),
            width: a.width + (b.width - a.width) * t,
        }
    }
}

impl Lerp for crate::decoration::BoxShadow {
    fn lerp(
        a: &crate::decoration::BoxShadow,
        b: &crate::decoration::BoxShadow,
        t: f32,
    ) -> crate::decoration::BoxShadow {
        crate::decoration::BoxShadow {
            color: Color::lerp(a.color, b.color, t),
            elevation: a.elevation + (b.elevation - a.elevation) * t,
        }
    }
}

/// Interpolates two shadow lists pairwise; a missing shadow fades in from zero.
fn lerp_shadows(
    a: &[crate::decoration::BoxShadow],
    b: &[crate::decoration::BoxShadow],
    t: f32,
) -> Vec<crate::decoration::BoxShadow> {
    let zero = |s: &crate::decoration::BoxShadow| crate::decoration::BoxShadow {
        color: s.color.with_opacity(0.0),
        elevation: 0.0,
    };
    (0..a.len().max(b.len()))
        .map(|i| match (a.get(i), b.get(i)) {
            (Some(x), Some(y)) => Lerp::lerp(x, y, t),
            (Some(x), None) => Lerp::lerp(x, &zero(x), t),
            (None, Some(y)) => Lerp::lerp(&zero(y), y, t),
            (None, None) => unreachable!(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::advance;

    #[test]
    fn matrix_round_trips_through_its_inverse() {
        let m = Matrix::rotate(0.7).then(Matrix::scale(2.0, 3.0)).then(Matrix::translate(10.0, -4.0));
        let p = Offset::new(13.0, 29.0);
        let back = m.invert().expect("invertible").apply(m.apply(p));
        assert!((back.dx - p.dx).abs() < 1e-3 && (back.dy - p.dy).abs() < 1e-3, "{back:?}");
    }

    #[test]
    fn matrix_about_leaves_the_origin_fixed() {
        let origin = Offset::new(50.0, 20.0);
        let m = Matrix::rotate(1.1).then(Matrix::scale(3.0, 3.0)).about(origin);
        let moved = m.apply(origin);
        assert!((moved.dx - origin.dx).abs() < 1e-3 && (moved.dy - origin.dy).abs() < 1e-3, "{moved:?}");
    }

    #[test]
    fn a_degenerate_matrix_has_no_inverse() {
        assert!(Matrix::scale(0.0, 1.0).invert().is_none());
    }

    #[test]
    fn implicit_animates_towards_the_new_target() {
        let mut v = Implicit::new(0.0f32, Duration::from_millis(100), Curve::Linear);
        assert_eq!(v.value(), 0.0);
        v.retarget(10.0, Duration::from_millis(100), Curve::Linear);
        advance(0.05);
        assert!((v.value() - 5.0).abs() < 1e-2, "{}", v.value());
        advance(0.05);
        assert_eq!(v.value(), 10.0);
    }

    #[test]
    fn retargeting_mid_flight_starts_from_the_current_value() {
        let mut v = Implicit::new(0.0f32, Duration::from_millis(100), Curve::Linear);
        v.retarget(10.0, Duration::from_millis(100), Curve::Linear);
        advance(0.05);
        let mid = v.value();
        v.retarget(0.0, Duration::from_millis(100), Curve::Linear);
        // No jump: the next frame continues from where it was.
        assert!((v.value() - mid).abs() < 1e-3, "jumped from {mid} to {}", v.value());
        // A frame is capped at MAX_FRAME_STEP, so run the 100ms as two steps.
        advance(0.05);
        advance(0.05);
        assert_eq!(v.value(), 0.0);
    }

    #[test]
    fn retargeting_to_the_same_value_does_not_restart() {
        let mut v = Implicit::new(0.0f32, Duration::from_millis(100), Curve::Linear);
        v.retarget(10.0, Duration::from_millis(100), Curve::Linear);
        advance(0.05);
        advance(0.05);
        assert_eq!(v.value(), 10.0);
        v.retarget(10.0, Duration::from_millis(100), Curve::Linear);
        assert!(!v.controller.is_animating());
    }

    #[test]
    fn a_zero_duration_jumps_straight_there() {
        let mut v = Implicit::new(0.0f32, Duration::ZERO, Curve::Linear);
        v.retarget(10.0, Duration::ZERO, Curve::Linear);
        assert_eq!(v.value(), 10.0);
    }

    #[test]
    fn container_style_interpolates_every_property() {
        let a = ContainerStyle { color: Some(Color(0xFF00_0000)), width: Some(0.0), ..Default::default() };
        let b = ContainerStyle { color: Some(Color(0xFFFF_FFFF)), width: Some(100.0), ..Default::default() };
        let mid = Lerp::lerp(&a, &b, 0.5);
        assert_eq!(mid.width, Some(50.0));
        assert!(mid.color.unwrap().red() > 100);
    }

    #[test]
    fn shadow_lists_of_different_lengths_fade_in() {
        let shadow = crate::decoration::BoxShadow::new(Color(0xFF00_0000), 8.0);
        let out = lerp_shadows(&[], &[shadow], 0.5);
        assert_eq!(out.len(), 1);
        assert!((out[0].elevation - 4.0).abs() < 1e-3);
    }
}
