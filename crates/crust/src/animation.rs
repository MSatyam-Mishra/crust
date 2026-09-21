//! Animations: [`AnimationController`], [`Curve`]s, [`Tween`]s and the
//! transition widgets, mirroring `package:flutter/animation.dart`.
//!
//! An [`AnimationController`] produces a value that changes over time. Create
//! one in `init_state`, keep it in your [`State`](crate::framework::State), and
//! read `controller.value()` (or an [`Animation`] derived from it) in `build`:
//!
//! ```ignore
//! struct FaderState { controller: AnimationController, fade: Animation<f32> }
//!
//! impl State for FaderState {
//!     type Widget = Fader;
//!
//!     fn init_state(&mut self, _widget: &Fader) {
//!         self.controller = AnimationController::new(Duration::from_millis(400));
//!         self.fade = self.controller.curved(Curve::EaseInOut);
//!         self.controller.forward();
//!     }
//!
//!     fn build(&self, _context: &mut StateContext<Self>) -> Widget {
//!         FadeTransition::new(self.fade.clone(), Text::new("Hello")).into_widget()
//!     }
//! }
//! ```
//!
//! Every running controller marks the tree for rebuild and asks the engine for
//! another frame, so there is no `vsync`/`TickerProvider` to pass around: the
//! engine ticks whatever is still alive.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

use crate::color::Color;
use crate::framework::mark_needs_build;
use crate::geometry::{Alignment, BorderRadius, EdgeInsets, Offset, Rect, Size};

// ---------------------------------------------------------------------------
// Curves
// ---------------------------------------------------------------------------

/// Remembers that the widget being built has read this animation, so the next
/// move rebuilds it and nothing else.
fn note_read(inner: &Rc<RefCell<Inner>>) {
    if let Some(id) = crate::framework::building_element() {
        if let Ok(mut inner) = inner.try_borrow_mut() {
            inner.dependents.insert(id);
        }
    }
}

/// A mapping from linear time (0..1) to eased progress, like Flutter's `Curve`.
/// Use the named variants or [`Curve::Cubic`] for a custom bezier.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Curve {
    #[default]
    Linear,
    Ease,
    EaseIn,
    EaseOut,
    EaseInOut,
    EaseInCubic,
    EaseOutCubic,
    EaseInOutCubic,
    EaseInQuad,
    EaseOutQuad,
    EaseInOutQuad,
    EaseInQuart,
    EaseOutQuart,
    EaseInOutQuart,
    EaseInExpo,
    EaseOutExpo,
    EaseInOutExpo,
    EaseInBack,
    EaseOutBack,
    EaseInOutBack,
    /// Flutter's `Curves.decelerate`.
    Decelerate,
    /// Flutter's `Curves.fastOutSlowIn`, the Material standard easing.
    FastOutSlowIn,
    /// Flutter's `Curves.slowMiddle`.
    SlowMiddle,
    BounceIn,
    BounceOut,
    BounceInOut,
    ElasticIn,
    ElasticOut,
    ElasticInOut,
    /// A cubic bezier from (0,0) to (1,1) through (x1, y1) and (x2, y2).
    Cubic(f32, f32, f32, f32),
    /// Applies `curve` only between `begin` and `end` of the parent's timeline,
    /// like Flutter's `Interval`: `Curve::Interval(0.0, 0.5, &Curve::EaseOut)`.
    Interval(f32, f32, &'static Curve),
    /// Runs `curve` backwards, like Flutter's `FlippedCurve`.
    Flipped(&'static Curve),
    /// Holds 0 until `t`, then jumps to 1 (Flutter's `Threshold`).
    Threshold(f32),
}

impl Curve {
    /// Maps linear progress `t` (0..1) through this curve.
    pub fn transform(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Curve::Linear => t,
            Curve::Ease => cubic_bezier(0.25, 0.1, 0.25, 1.0, t),
            Curve::EaseIn => cubic_bezier(0.42, 0.0, 1.0, 1.0, t),
            Curve::EaseOut => cubic_bezier(0.0, 0.0, 0.58, 1.0, t),
            Curve::EaseInOut => cubic_bezier(0.42, 0.0, 0.58, 1.0, t),
            Curve::EaseInCubic => cubic_bezier(0.55, 0.055, 0.675, 0.19, t),
            Curve::EaseOutCubic => cubic_bezier(0.215, 0.61, 0.355, 1.0, t),
            Curve::EaseInOutCubic => cubic_bezier(0.645, 0.045, 0.355, 1.0, t),
            Curve::EaseInQuad => cubic_bezier(0.55, 0.085, 0.68, 0.53, t),
            Curve::EaseOutQuad => cubic_bezier(0.25, 0.46, 0.45, 0.94, t),
            Curve::EaseInOutQuad => cubic_bezier(0.455, 0.03, 0.515, 0.955, t),
            Curve::EaseInQuart => cubic_bezier(0.895, 0.03, 0.685, 0.22, t),
            Curve::EaseOutQuart => cubic_bezier(0.165, 0.84, 0.44, 1.0, t),
            Curve::EaseInOutQuart => cubic_bezier(0.77, 0.0, 0.175, 1.0, t),
            Curve::EaseInExpo => cubic_bezier(0.95, 0.05, 0.795, 0.035, t),
            Curve::EaseOutExpo => cubic_bezier(0.19, 1.0, 0.22, 1.0, t),
            Curve::EaseInOutExpo => cubic_bezier(1.0, 0.0, 0.0, 1.0, t),
            Curve::EaseInBack => cubic_bezier(0.6, -0.28, 0.735, 0.045, t),
            Curve::EaseOutBack => cubic_bezier(0.175, 0.885, 0.32, 1.275, t),
            Curve::EaseInOutBack => cubic_bezier(0.68, -0.55, 0.265, 1.55, t),
            Curve::Decelerate => {
                let inv = 1.0 - t;
                1.0 - inv * inv
            }
            Curve::FastOutSlowIn => cubic_bezier(0.4, 0.0, 0.2, 1.0, t),
            Curve::SlowMiddle => cubic_bezier(0.15, 0.85, 0.85, 0.15, t),
            Curve::BounceIn => 1.0 - bounce_out(1.0 - t),
            Curve::BounceOut => bounce_out(t),
            Curve::BounceInOut => {
                if t < 0.5 {
                    (1.0 - bounce_out(1.0 - t * 2.0)) * 0.5
                } else {
                    bounce_out(t * 2.0 - 1.0) * 0.5 + 0.5
                }
            }
            Curve::ElasticIn => elastic_in(t, 0.4),
            Curve::ElasticOut => elastic_out(t, 0.4),
            Curve::ElasticInOut => {
                if t < 0.5 {
                    elastic_in(t * 2.0, 0.45) * 0.5
                } else {
                    elastic_out(t * 2.0 - 1.0, 0.45) * 0.5 + 0.5
                }
            }
            Curve::Cubic(x1, y1, x2, y2) => cubic_bezier(*x1, *y1, *x2, *y2, t),
            Curve::Interval(begin, end, inner) => {
                let span = (end - begin).max(f32::EPSILON);
                inner.transform(((t - begin) / span).clamp(0.0, 1.0))
            }
            Curve::Flipped(inner) => 1.0 - inner.transform(1.0 - t),
            Curve::Threshold(at) => {
                if t < *at {
                    0.0
                } else {
                    1.0
                }
            }
        }
    }
}

/// Flutter's `Curves.xxx` constants, so the Dart spelling carries over.
pub struct Curves;

impl Curves {
    pub const LINEAR: Curve = Curve::Linear;
    pub const EASE: Curve = Curve::Ease;
    pub const EASE_IN: Curve = Curve::EaseIn;
    pub const EASE_OUT: Curve = Curve::EaseOut;
    pub const EASE_IN_OUT: Curve = Curve::EaseInOut;
    pub const EASE_IN_CUBIC: Curve = Curve::EaseInCubic;
    pub const EASE_OUT_CUBIC: Curve = Curve::EaseOutCubic;
    pub const EASE_IN_OUT_CUBIC: Curve = Curve::EaseInOutCubic;
    pub const DECELERATE: Curve = Curve::Decelerate;
    pub const FAST_OUT_SLOW_IN: Curve = Curve::FastOutSlowIn;
    pub const SLOW_MIDDLE: Curve = Curve::SlowMiddle;
    pub const BOUNCE_IN: Curve = Curve::BounceIn;
    pub const BOUNCE_OUT: Curve = Curve::BounceOut;
    pub const ELASTIC_IN: Curve = Curve::ElasticIn;
    pub const ELASTIC_OUT: Curve = Curve::ElasticOut;
}

fn bounce_out(t: f32) -> f32 {
    const N: f32 = 7.5625;
    const D: f32 = 2.75;
    if t < 1.0 / D {
        N * t * t
    } else if t < 2.0 / D {
        let t = t - 1.5 / D;
        N * t * t + 0.75
    } else if t < 2.5 / D {
        let t = t - 2.25 / D;
        N * t * t + 0.9375
    } else {
        let t = t - 2.625 / D;
        N * t * t + 0.984375
    }
}

fn elastic_out(t: f32, period: f32) -> f32 {
    if t == 0.0 || t == 1.0 {
        return t;
    }
    let s = period / 4.0;
    t * 2.0f32.powf(-10.0 * t) * ((t - s) * std::f32::consts::TAU / period).sin() + 1.0
}

fn elastic_in(t: f32, period: f32) -> f32 {
    if t == 0.0 || t == 1.0 {
        return t;
    }
    let s = period / 4.0;
    let t = t - 1.0;
    -(2.0f32.powf(10.0 * t) * ((t - s) * std::f32::consts::TAU / period).sin())
}

/// Evaluates the y of a cubic bezier from (0,0) to (1,1) where x == `t`.
fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    // A bezier with p0 = 0 and p3 = 1, so only the two control values matter.
    fn eval(a: f32, b: f32, m: f32) -> f32 {
        let inv = 1.0 - m;
        3.0 * inv * inv * m * a + 3.0 * inv * m * m * b + m * m * m
    }
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    // Bisect for the parameter whose x equals t; 24 steps is far below a pixel.
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    let mut mid = t;
    for _ in 0..24 {
        mid = (lo + hi) * 0.5;
        if eval(x1, x2, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    eval(y1, y2, mid)
}

// ---------------------------------------------------------------------------
// Animation status
// ---------------------------------------------------------------------------

/// Where an animation is in its lifecycle, like Flutter's `AnimationStatus`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimationStatus {
    /// Stopped at the lower bound.
    Dismissed,
    /// Running towards the upper bound.
    Forward,
    /// Running towards the lower bound.
    Reverse,
    /// Stopped at the upper bound.
    Completed,
}

impl AnimationStatus {
    pub fn is_animating(self) -> bool {
        matches!(self, AnimationStatus::Forward | AnimationStatus::Reverse)
    }
}

// ---------------------------------------------------------------------------
// The controller
// ---------------------------------------------------------------------------

type StatusListener = Rc<dyn Fn(AnimationStatus)>;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Idle,
    Running,
    /// Loops; `true` bounces back and forth instead of restarting.
    Repeat(bool),
}

struct Inner {
    /// The elements that read this animation while they were building. They
    /// are the ones rebuilt when it moves; everything else is left alone.
    dependents: std::collections::HashSet<crate::framework::ElementId>,
    value: f32,
    lower: f32,
    upper: f32,
    duration: Duration,
    reverse_duration: Option<Duration>,
    mode: Mode,
    /// Direction of travel while running: +1 or -1.
    direction: f32,
    status: AnimationStatus,
    listeners: Vec<Rc<dyn Fn()>>,
    status_listeners: Vec<StatusListener>,
}

impl Inner {
    fn is_animating(&self) -> bool {
        self.mode != Mode::Idle
    }

    /// Advances by `dt` seconds, returning a status change to announce.
    fn advance(&mut self, dt: f32) -> Option<AnimationStatus> {
        if self.mode == Mode::Idle {
            return None;
        }
        let span = (self.upper - self.lower).abs();
        if span <= f32::EPSILON {
            self.mode = Mode::Idle;
            return None;
        }
        let duration =
            if self.direction < 0.0 { self.reverse_duration.unwrap_or(self.duration) } else { self.duration };
        let secs = duration.as_secs_f32();
        let step = if secs <= 0.0 { span } else { span * dt / secs };
        self.value += self.direction * step;

        match self.mode {
            Mode::Repeat(bounce) => {
                if self.value >= self.upper {
                    if bounce {
                        self.value = self.upper - (self.value - self.upper);
                        self.direction = -1.0;
                        self.status = AnimationStatus::Reverse;
                    } else {
                        self.value = self.lower + (self.value - self.upper) % span;
                    }
                } else if self.value <= self.lower {
                    if bounce {
                        self.value = self.lower + (self.lower - self.value);
                        self.direction = 1.0;
                        self.status = AnimationStatus::Forward;
                    } else {
                        self.value = self.upper - (self.lower - self.value) % span;
                    }
                }
                self.value = self.value.clamp(self.lower, self.upper);
                None
            }
            _ => {
                if self.direction > 0.0 && self.value >= self.upper {
                    self.value = self.upper;
                    self.mode = Mode::Idle;
                    self.status = AnimationStatus::Completed;
                    Some(AnimationStatus::Completed)
                } else if self.direction < 0.0 && self.value <= self.lower {
                    self.value = self.lower;
                    self.mode = Mode::Idle;
                    self.status = AnimationStatus::Dismissed;
                    Some(AnimationStatus::Dismissed)
                } else {
                    None
                }
            }
        }
    }
}

/// Drives a value forward and backward over a duration, like Flutter's
/// `AnimationController`. Cloning gives another handle to the same animation.
#[derive(Clone)]
pub struct AnimationController {
    inner: Rc<RefCell<Inner>>,
}

impl Default for AnimationController {
    fn default() -> Self {
        AnimationController::new(Duration::from_millis(300))
    }
}

impl AnimationController {
    /// A controller that runs from 0 to 1 over `duration`.
    pub fn new(duration: Duration) -> AnimationController {
        Self::bounded(duration, 0.0, 1.0, 0.0)
    }

    /// `AnimationController(duration:, lowerBound:, upperBound:, value:)`.
    pub fn bounded(duration: Duration, lower: f32, upper: f32, initial: f32) -> AnimationController {
        let value = initial.clamp(lower, upper);
        let status = if value >= upper { AnimationStatus::Completed } else { AnimationStatus::Dismissed };
        let inner = Rc::new(RefCell::new(Inner {
            dependents: Default::default(),
            value,
            lower,
            upper,
            duration,
            reverse_duration: None,
            mode: Mode::Idle,
            direction: 1.0,
            status,
            listeners: Vec::new(),
            status_listeners: Vec::new(),
        }));
        register(&inner);
        AnimationController { inner }
    }

    /// Uses a different duration when running backwards (`reverseDuration`).
    pub fn reverse_duration(self, duration: Duration) -> AnimationController {
        self.inner.borrow_mut().reverse_duration = Some(duration);
        self
    }

    /// Changes the forward duration in place.
    pub fn set_duration(&self, duration: Duration) {
        self.inner.borrow_mut().duration = duration;
    }

    pub fn duration(&self) -> Duration {
        self.inner.borrow().duration
    }

    /// The current value, between the lower and upper bounds.
    pub fn value(&self) -> f32 {
        note_read(&self.inner);
        self.inner.borrow().value
    }

    /// Jumps straight to `value` and stops.
    pub fn set_value(&self, value: f32) {
        {
            let mut inner = self.inner.borrow_mut();
            let clamped = value.clamp(inner.lower, inner.upper);
            inner.value = clamped;
            inner.mode = Mode::Idle;
            if clamped >= inner.upper {
                inner.status = AnimationStatus::Completed;
            } else if clamped <= inner.lower {
                inner.status = AnimationStatus::Dismissed;
            }
        }
        self.notify();
        mark_needs_build();
    }

    pub fn status(&self) -> AnimationStatus {
        self.inner.borrow().status
    }

    /// Whether the next frame will change this controller's value.
    pub fn is_animating(&self) -> bool {
        self.inner.borrow().is_animating()
    }

    pub fn is_completed(&self) -> bool {
        self.status() == AnimationStatus::Completed
    }

    pub fn is_dismissed(&self) -> bool {
        self.status() == AnimationStatus::Dismissed
    }

    /// Runs towards the upper bound.
    pub fn forward(&self) {
        self.start(1.0, Mode::Running, None);
    }

    /// Restarts at `from` and runs towards the upper bound.
    pub fn forward_from(&self, from: f32) {
        self.start(1.0, Mode::Running, Some(from));
    }

    /// Runs towards the lower bound.
    pub fn reverse(&self) {
        self.start(-1.0, Mode::Running, None);
    }

    pub fn reverse_from(&self, from: f32) {
        self.start(-1.0, Mode::Running, Some(from));
    }

    /// Loops from the lower to the upper bound forever.
    pub fn repeat(&self) {
        let lower = self.inner.borrow().lower;
        self.start(1.0, Mode::Repeat(false), Some(lower));
    }

    /// Loops back and forth (`repeat(reverse: true)`).
    pub fn repeat_reverse(&self) {
        self.start(1.0, Mode::Repeat(true), None);
    }

    /// Reverses if it is at or heading to the top, otherwise runs forward.
    pub fn toggle(&self) {
        match self.status() {
            AnimationStatus::Completed | AnimationStatus::Forward => self.reverse(),
            _ => self.forward(),
        }
    }

    /// Stops where it is.
    pub fn stop(&self) {
        self.inner.borrow_mut().mode = Mode::Idle;
    }

    /// Stops and jumps back to the lower bound.
    pub fn reset(&self) {
        let lower = self.inner.borrow().lower;
        self.set_value(lower);
    }

    fn start(&self, direction: f32, mode: Mode, from: Option<f32>) {
        let status = {
            let mut inner = self.inner.borrow_mut();
            if let Some(v) = from {
                inner.value = v.clamp(inner.lower, inner.upper);
            }
            inner.direction = direction;
            inner.mode = mode;
            inner.status = if direction > 0.0 { AnimationStatus::Forward } else { AnimationStatus::Reverse };
            // Already at the target: finish now rather than stalling a frame.
            if !matches!(mode, Mode::Repeat(_)) {
                let done = (direction > 0.0 && inner.value >= inner.upper)
                    || (direction < 0.0 && inner.value <= inner.lower);
                if done {
                    inner.mode = Mode::Idle;
                    inner.status =
                        if direction > 0.0 { AnimationStatus::Completed } else { AnimationStatus::Dismissed };
                }
            }
            inner.status
        };
        self.notify();
        self.notify_status(status);
        mark_needs_build();
        crate::runtime::request_animation_frame();
    }

    /// Calls `f` every time the value changes (Flutter's `addListener`).
    pub fn add_listener(&self, f: impl Fn() + 'static) {
        self.inner.borrow_mut().listeners.push(Rc::new(f));
    }

    /// Calls `f` when the animation completes, dismisses or turns around.
    pub fn add_status_listener(&self, f: impl Fn(AnimationStatus) + 'static) {
        self.inner.borrow_mut().status_listeners.push(Rc::new(f));
    }

    /// Stops the controller and drops its listeners. Call it from `State::dispose`.
    pub fn dispose(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.mode = Mode::Idle;
        inner.listeners.clear();
        inner.status_listeners.clear();
    }

    fn notify(&self) {
        let listeners = self.inner.borrow().listeners.clone();
        for l in listeners {
            l();
        }
    }

    fn notify_status(&self, status: AnimationStatus) {
        let listeners = self.inner.borrow().status_listeners.clone();
        for l in listeners {
            l(status);
        }
    }

    /// This controller's raw value as an [`Animation`].
    pub fn animation(&self) -> Animation<f32> {
        Animation { inner: self.inner.clone(), eval: Rc::new(|t| t) }
    }

    /// The value passed through `curve` — Flutter's `CurvedAnimation`.
    pub fn curved(&self, curve: Curve) -> Animation<f32> {
        Animation { inner: self.inner.clone(), eval: Rc::new(move |t| curve.transform(t)) }
    }

    /// Maps this controller through a tween — Flutter's `controller.drive(tween)`.
    pub fn drive<T: Lerp>(&self, tween: Tween<T>) -> Animation<T> {
        self.animation().drive(tween)
    }
}

/// Flutter's `CurvedAnimation(parent: controller, curve: ...)`.
pub struct CurvedAnimation;

impl CurvedAnimation {
    #[allow(clippy::new_ret_no_self)] // Flutter's CurvedAnimation(parent:, curve:) returns an animation
    pub fn new(parent: &AnimationController, curve: Curve) -> Animation<f32> {
        parent.curved(curve)
    }
}

// ---------------------------------------------------------------------------
// Animation<T>
// ---------------------------------------------------------------------------

/// A value derived from an [`AnimationController`] by applying a [`Curve`]
/// and/or a [`Tween`]. Cheap to clone; always reads the controller live.
pub struct Animation<T> {
    inner: Rc<RefCell<Inner>>,
    eval: Rc<dyn Fn(f32) -> T>,
}

impl<T> Clone for Animation<T> {
    fn clone(&self) -> Self {
        Animation { inner: self.inner.clone(), eval: self.eval.clone() }
    }
}

impl<T: 'static> Animation<T> {
    /// The current value.
    pub fn value(&self) -> T {
        note_read(&self.inner);
        (self.eval)(self.inner.borrow().value)
    }

    /// The driving controller's raw progress, before curves and tweens.
    pub fn progress(&self) -> f32 {
        note_read(&self.inner);
        self.inner.borrow().value
    }

    pub fn status(&self) -> AnimationStatus {
        self.inner.borrow().status
    }

    pub fn is_animating(&self) -> bool {
        self.inner.borrow().is_animating()
    }

    pub fn is_completed(&self) -> bool {
        self.status() == AnimationStatus::Completed
    }

    pub fn is_dismissed(&self) -> bool {
        self.status() == AnimationStatus::Dismissed
    }

    /// Derives another animation by transforming this one's value.
    pub fn map<U: 'static>(&self, f: impl Fn(T) -> U + 'static) -> Animation<U> {
        let eval = self.eval.clone();
        Animation { inner: self.inner.clone(), eval: Rc::new(move |t| f(eval(t))) }
    }

    pub fn add_listener(&self, f: impl Fn() + 'static) {
        self.inner.borrow_mut().listeners.push(Rc::new(f));
    }

    pub fn add_status_listener(&self, f: impl Fn(AnimationStatus) + 'static) {
        self.inner.borrow_mut().status_listeners.push(Rc::new(f));
    }
}

impl Animation<f32> {
    /// An animation that never moves — a useful default before `init_state` runs.
    pub fn constant(value: f32) -> Animation<f32> {
        let inner = Rc::new(RefCell::new(Inner {
            dependents: Default::default(),
            value,
            lower: value,
            upper: value,
            duration: Duration::ZERO,
            reverse_duration: None,
            mode: Mode::Idle,
            direction: 1.0,
            status: AnimationStatus::Completed,
            listeners: Vec::new(),
            status_listeners: Vec::new(),
        }));
        Animation { inner, eval: Rc::new(|t| t) }
    }

    /// Applies a curve on top of this animation.
    pub fn curved(&self, curve: Curve) -> Animation<f32> {
        let eval = self.eval.clone();
        Animation { inner: self.inner.clone(), eval: Rc::new(move |t| curve.transform(eval(t))) }
    }

    /// Interpolates a tween with this animation as the parameter.
    pub fn drive<T: Lerp>(&self, tween: Tween<T>) -> Animation<T> {
        let eval = self.eval.clone();
        Animation { inner: self.inner.clone(), eval: Rc::new(move |t| tween.transform(eval(t))) }
    }

    /// `1.0 - value`, Flutter's `ReverseAnimation`.
    pub fn reversed(&self) -> Animation<f32> {
        let eval = self.eval.clone();
        Animation { inner: self.inner.clone(), eval: Rc::new(move |t| 1.0 - eval(t)) }
    }
}

impl Default for Animation<f32> {
    fn default() -> Self {
        Animation::constant(0.0)
    }
}

// ---------------------------------------------------------------------------
// Tweens
// ---------------------------------------------------------------------------

/// A type that can be interpolated, so it can be animated with a [`Tween`].
pub trait Lerp: Clone + 'static {
    fn lerp(a: &Self, b: &Self, t: f32) -> Self;
}

impl Lerp for f32 {
    fn lerp(a: &f32, b: &f32, t: f32) -> f32 {
        a + (b - a) * t
    }
}

impl Lerp for f64 {
    fn lerp(a: &f64, b: &f64, t: f32) -> f64 {
        a + (b - a) * t as f64
    }
}

impl Lerp for i32 {
    fn lerp(a: &i32, b: &i32, t: f32) -> i32 {
        (*a as f32 + (*b - *a) as f32 * t).round() as i32
    }
}

impl Lerp for Color {
    fn lerp(a: &Color, b: &Color, t: f32) -> Color {
        Color::lerp(*a, *b, t)
    }
}

impl Lerp for Offset {
    fn lerp(a: &Offset, b: &Offset, t: f32) -> Offset {
        Offset::new(a.dx + (b.dx - a.dx) * t, a.dy + (b.dy - a.dy) * t)
    }
}

impl Lerp for Size {
    fn lerp(a: &Size, b: &Size, t: f32) -> Size {
        Size::new(a.width + (b.width - a.width) * t, a.height + (b.height - a.height) * t)
    }
}

impl Lerp for EdgeInsets {
    fn lerp(a: &EdgeInsets, b: &EdgeInsets, t: f32) -> EdgeInsets {
        EdgeInsets::from_ltrb(
            a.left + (b.left - a.left) * t,
            a.top + (b.top - a.top) * t,
            a.right + (b.right - a.right) * t,
            a.bottom + (b.bottom - a.bottom) * t,
        )
    }
}

impl Lerp for BorderRadius {
    fn lerp(a: &BorderRadius, b: &BorderRadius, t: f32) -> BorderRadius {
        BorderRadius::circular(a.radius + (b.radius - a.radius) * t)
    }
}

impl Lerp for Alignment {
    fn lerp(a: &Alignment, b: &Alignment, t: f32) -> Alignment {
        Alignment::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
    }
}

impl Lerp for Rect {
    fn lerp(a: &Rect, b: &Rect, t: f32) -> Rect {
        Rect::from_ltwh(
            a.left + (b.left - a.left) * t,
            a.top + (b.top - a.top) * t,
            a.width + (b.width - a.width) * t,
            a.height + (b.height - a.height) * t,
        )
    }
}

impl<T: Lerp> Lerp for Option<T> {
    /// Interpolates when both sides are present; otherwise switches at the end.
    fn lerp(a: &Option<T>, b: &Option<T>, t: f32) -> Option<T> {
        match (a, b) {
            (Some(a), Some(b)) => Some(T::lerp(a, b, t)),
            (Some(a), None) => (t < 1.0).then(|| a.clone()),
            (None, Some(b)) => (t > 0.0).then(|| b.clone()),
            (None, None) => None,
        }
    }
}

/// Interpolates between two values, like Flutter's `Tween`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tween<T> {
    pub begin: T,
    pub end: T,
}

impl<T: Lerp> Tween<T> {
    pub fn new(begin: T, end: T) -> Tween<T> {
        Tween { begin, end }
    }

    /// The value at `t` (0..1), clamped outside that range.
    pub fn transform(&self, t: f32) -> T {
        T::lerp(&self.begin, &self.end, t.clamp(0.0, 1.0))
    }

    /// `tween.animate(parent)` — drives this tween with an animation.
    pub fn animate(&self, parent: &Animation<f32>) -> Animation<T> {
        parent.drive(self.clone())
    }
}

/// Flutter's `ColorTween`.
pub type ColorTween = Tween<Color>;

// ---------------------------------------------------------------------------
// The ticker registry
// ---------------------------------------------------------------------------

thread_local! {
    static TICKERS: RefCell<Vec<Weak<RefCell<Inner>>>> = const { RefCell::new(Vec::new()) };
    static LAST_TICK: Cell<Option<web_time::Instant>> = const { Cell::new(None) };
    /// When set, frames no longer advance animations from the wall clock; the
    /// owner of the clock (the widget tester) calls [`advance`] itself.
    static MANUAL_CLOCK: Cell<bool> = const { Cell::new(false) };
}

/// Hands control of animation time to the caller, so tests are deterministic.
pub(crate) fn set_manual_clock(manual: bool) {
    MANUAL_CLOCK.with(|m| m.set(manual));
    reset_clock();
}

fn register(inner: &Rc<RefCell<Inner>>) {
    TICKERS.with(|t| t.borrow_mut().push(Rc::downgrade(inner)));
}

/// The longest step a single frame may advance an animation by. A frame that
/// took longer (a stall, a breakpoint, a backgrounded app) is treated as this
/// long, so animations slow down instead of jumping to the end.
const MAX_FRAME_STEP: f32 = 1.0 / 20.0;

/// Advances every live controller by `dt` seconds. Returns whether any is still
/// animating, so the engine knows to schedule another frame.
pub(crate) fn advance(dt: f32) -> bool {
    let dt = dt.clamp(0.0, MAX_FRAME_STEP);
    // Collect the live controllers and forget the dead ones.
    let live: Vec<Rc<RefCell<Inner>>> = TICKERS.with(|t| {
        let mut list = t.borrow_mut();
        list.retain(|w| w.strong_count() > 0);
        list.iter().filter_map(|w| w.upgrade()).collect()
    });
    let mut animating = false;
    let mut changed = false;
    let mut dependents = Vec::new();
    for inner in live {
        dependents.push(inner.clone());
        let (status_change, running) = {
            let mut i = inner.borrow_mut();
            if !i.is_animating() {
                continue;
            }
            let change = i.advance(dt);
            (change, i.is_animating())
        };
        changed = true;
        animating |= running;
        // Listeners may call set_state or start other animations, so the
        // borrow is released before they run.
        let listeners = inner.borrow().listeners.clone();
        for l in listeners {
            l();
        }
        if let Some(status) = status_change {
            let listeners = inner.borrow().status_listeners.clone();
            for l in listeners {
                l(status);
            }
        }
    }
    if changed {
        // Only the widgets that read an animation are rebuilt. An animation
        // nobody looks at still runs — it just costs nothing to draw.
        for inner in &dependents {
            for id in inner.borrow_mut().dependents.drain() {
                crate::framework::mark_element_dirty(id);
            }
        }
    }
    animating
}

/// Advances animations using the wall clock. Called once per frame by the engine.
pub(crate) fn tick_frame() -> bool {
    if MANUAL_CLOCK.with(|m| m.get()) {
        return any_animating();
    }
    let now = web_time::Instant::now();
    let dt = LAST_TICK.with(|l| l.replace(Some(now))).map(|prev| (now - prev).as_secs_f32()).unwrap_or(0.0);
    // The `slow_animations` debugging flag stretches time, like Flutter's
    // timeDilation.
    advance(dt / crate::devtools::time_dilation())
}

/// Forgets the last frame time so the next tick does not see a huge delta
/// (used when the app resumes, or when a test takes over the clock).
pub(crate) fn reset_clock() {
    LAST_TICK.with(|l| l.set(None));
}

/// Whether any controller is currently running.
pub(crate) fn any_animating() -> bool {
    TICKERS.with(|t| t.borrow().iter().filter_map(|w| w.upgrade()).any(|i| i.borrow().is_animating()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_span_zero_to_one() {
        for curve in [
            Curve::Linear,
            Curve::Ease,
            Curve::EaseInOut,
            Curve::FastOutSlowIn,
            Curve::Decelerate,
            Curve::BounceOut,
            Curve::ElasticOut,
            Curve::Cubic(0.3, 0.1, 0.7, 0.9),
        ] {
            assert!(curve.transform(0.0).abs() < 1e-3, "{curve:?} at 0");
            assert!((curve.transform(1.0) - 1.0).abs() < 1e-3, "{curve:?} at 1");
        }
    }

    #[test]
    fn ease_in_out_is_slow_at_both_ends() {
        let c = Curve::EaseInOut;
        assert!((c.transform(0.5) - 0.5).abs() < 1e-2);
        assert!(c.transform(0.25) < 0.25);
        assert!(c.transform(0.75) > 0.75);
    }

    #[test]
    fn interval_delays_then_runs() {
        let c = Curve::Interval(0.5, 1.0, &Curve::Linear);
        assert_eq!(c.transform(0.25), 0.0);
        assert!((c.transform(0.75) - 0.5).abs() < 1e-5);
        assert!((c.transform(1.0) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn controller_runs_forward_and_completes() {
        let c = AnimationController::new(Duration::from_millis(100));
        assert!(c.is_dismissed());
        c.forward();
        assert_eq!(c.status(), AnimationStatus::Forward);
        advance(0.05);
        assert!((c.value() - 0.5).abs() < 1e-3, "value {}", c.value());
        advance(0.05);
        assert_eq!(c.value(), 1.0);
        assert_eq!(c.status(), AnimationStatus::Completed);
        assert!(!c.is_animating());
    }

    #[test]
    fn controller_reverses() {
        let c = AnimationController::new(Duration::from_millis(100));
        c.set_value(1.0);
        c.reverse();
        advance(0.05);
        assert!((c.value() - 0.5).abs() < 1e-3, "value {}", c.value());
        advance(0.05);
        assert!(c.is_dismissed());
    }

    #[test]
    fn repeat_wraps_around() {
        let c = AnimationController::new(Duration::from_millis(100));
        c.repeat();
        advance(0.05);
        assert!((c.value() - 0.5).abs() < 1e-3);
        advance(0.05);
        // Wrapped back to the start rather than completing.
        assert!(c.value() < 0.1, "value {}", c.value());
        assert!(c.is_animating());
    }

    #[test]
    fn repeat_reverse_bounces() {
        let c = AnimationController::new(Duration::from_millis(100));
        c.repeat_reverse();
        advance(0.04);
        advance(0.04);
        advance(0.04);
        assert!(c.value() < 1.0);
        assert_eq!(c.status(), AnimationStatus::Reverse);
    }

    #[test]
    fn a_long_stalled_frame_does_not_jump_to_the_end() {
        let c = AnimationController::new(Duration::from_millis(100));
        c.forward();
        advance(10.0);
        assert!(c.value() < 1.0, "a 10s frame skipped the whole animation");
    }

    #[test]
    fn tween_and_curve_compose() {
        let c = AnimationController::new(Duration::from_millis(100));
        let anim = c.curved(Curve::Linear).drive(Tween::new(10.0f32, 20.0));
        assert_eq!(anim.value(), 10.0);
        c.forward();
        advance(0.05);
        assert!((anim.value() - 15.0).abs() < 1e-2, "{}", anim.value());
    }

    #[test]
    fn color_tween_interpolates() {
        let c = AnimationController::new(Duration::from_millis(100));
        let anim = c.drive(Tween::new(Color(0xFF00_0000), Color(0xFFFF_FFFF)));
        c.forward();
        advance(0.05);
        let mid = anim.value();
        assert!(mid.red() > 100 && mid.red() < 160, "{}", mid.red());
    }

    #[test]
    fn status_listeners_fire_once_on_completion() {
        let c = AnimationController::new(Duration::from_millis(50));
        let hits = Rc::new(Cell::new(0));
        let h = hits.clone();
        c.add_status_listener(move |s| {
            if s == AnimationStatus::Completed {
                h.set(h.get() + 1);
            }
        });
        c.forward();
        advance(0.04);
        advance(0.04);
        advance(0.04);
        assert_eq!(hits.get(), 1);
    }

    #[test]
    fn dropped_controllers_leave_the_registry() {
        {
            let c = AnimationController::new(Duration::from_millis(10));
            c.forward();
            advance(0.001);
        }
        let before = TICKERS.with(|t| t.borrow().len());
        advance(0.001);
        let after = TICKERS.with(|t| t.borrow().len());
        assert!(after < before, "registry did not shrink: {before} -> {after}");
    }
}
