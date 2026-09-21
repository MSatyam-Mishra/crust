//! The heart of Crust: widgets, state, and the build process.
//!
//! Crust mirrors Flutter's three-tree architecture:
//!
//! * **Widgets** are cheap, immutable descriptions of UI ([`Widget`]).
//! * **Elements** give widgets an identity across rebuilds. Crust identifies an
//!   element by its position in the tree (parent, slot or [`Key`], widget type),
//!   and stores each [`StatefulWidget`]'s [`State`] under that identity.
//! * **Render objects** ([`RenderObject`]) do layout, painting and hit testing.
//!
//! Whenever `set_state` is called the widget tree is rebuilt from the root;
//! state objects survive because their element identity is stable.

use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::{Deref, DerefMut};
use std::rc::{Rc, Weak};

use crate::geometry::{EdgeInsets, Size};
use crate::input::KeyEvent;
use crate::render::RenderObject;

/// `VoidCallback` in Flutter.
pub type VoidCallback = Rc<dyn Fn()>;
/// `ValueChanged<T>` in Flutter.
pub type ValueChanged<T> = Rc<dyn Fn(T)>;
/// A function that builds a widget, like Flutter's `WidgetBuilder`.
pub type WidgetBuilder = Rc<dyn Fn(&mut BuildContext) -> Widget>;
/// Handles key presses for a focused element.
pub type KeyHandler = Rc<dyn Fn(&KeyEvent)>;

thread_local! {
    static NEEDS_BUILD: Cell<bool> = const { Cell::new(false) };
}

/// Schedules a rebuild of the widget tree on the next frame.
pub fn mark_needs_build() {
    NEEDS_BUILD.with(|f| f.set(true));
}

pub(crate) fn take_needs_build() -> bool {
    NEEDS_BUILD.with(|f| f.replace(false))
}

// ---------------------------------------------------------------------------
// Keys and element identity
// ---------------------------------------------------------------------------

/// Stable identity of an element across rebuilds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ElementId(pub(crate) u64);

impl ElementId {
    /// The raw identity, used by the inspector to match widgets between frames.
    pub fn value(&self) -> u64 {
        self.0
    }
}

/// Identifies a widget among its siblings so its state follows it when the list is reordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key(u64);

impl Key {
    pub fn new(value: impl Hash) -> Key {
        let mut h = DefaultHasher::new();
        value.hash(&mut h);
        Key(h.finish())
    }
}

/// Flutter's `ValueKey(value)`.
#[allow(non_snake_case)]
pub fn ValueKey(value: impl Hash) -> Key {
    Key::new(value)
}

// ---------------------------------------------------------------------------
// Widget traits
// ---------------------------------------------------------------------------

/// A widget that describes part of the UI by composing other widgets.
pub trait StatelessWidget: 'static {
    fn build(&self, context: &mut BuildContext) -> Widget;
}

/// A widget with mutable [`State`] that persists across rebuilds.
pub trait StatefulWidget: 'static + Sized {
    type State: State<Widget = Self>;
    fn create_state(&self) -> Self::State;
}

/// The logic and mutable data of a [`StatefulWidget`].
pub trait State: 'static + Sized {
    type Widget: StatefulWidget<State = Self>;

    /// Called once, when the state is inserted into the tree.
    fn init_state(&mut self, _widget: &Self::Widget) {}

    /// Called whenever the parent rebuilds with a new widget configuration.
    /// `widget` is the new configuration, `old_widget` the one it replaces —
    /// compare them to start an animation when a property changed.
    fn did_update_widget(&mut self, _widget: &Self::Widget, _old_widget: &Self::Widget) {}

    /// Called when the state is removed from the tree permanently.
    fn dispose(&mut self) {}

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget;
}

/// A widget that directly creates a [`RenderObject`]. Implement this to add new
/// layout or painting primitives.
pub trait RenderObjectWidget: 'static {
    fn create_render_object(&self, context: &mut BuildContext) -> Box<dyn RenderObject>;
}

// ---------------------------------------------------------------------------
// Type-erased widget
// ---------------------------------------------------------------------------

trait ErasedWidget: 'static {
    fn widget_type(&self) -> TypeId;
    fn type_name(&self) -> &'static str;
    fn build_render(self: Rc<Self>, cx: &mut BuildContext) -> Box<dyn RenderObject>;
    fn as_any(&self) -> &dyn Any;
}

struct StatelessElement<T>(T);
struct StatefulElement<T>(T);
struct RenderElement<T>(T);

impl<T: StatelessWidget> ErasedWidget for StatelessElement<T> {
    fn widget_type(&self) -> TypeId {
        TypeId::of::<T>()
    }
    fn type_name(&self) -> &'static str {
        std::any::type_name::<T>()
    }
    fn as_any(&self) -> &dyn Any {
        &self.0
    }
    fn build_render(self: Rc<Self>, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let child = self.0.build(cx);
        cx.build_child(0, &child)
    }
}

impl<T: StatefulWidget> ErasedWidget for StatefulElement<T> {
    fn widget_type(&self) -> TypeId {
        TypeId::of::<T>()
    }
    fn type_name(&self) -> &'static str {
        std::any::type_name::<T>()
    }
    fn as_any(&self) -> &dyn Any {
        &self.0
    }
    fn build_render(self: Rc<Self>, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let cell = cx.shared.clone().obtain_state(cx.id, cx.frame, &self);
        let child = {
            let state = cell.borrow();
            let mut scx = StateContext { context: cx, widget: &self.0, state: Rc::downgrade(&cell) };
            state.build(&mut scx)
        };
        cx.build_child(0, &child)
    }
}

impl<T: RenderObjectWidget> ErasedWidget for RenderElement<T> {
    fn widget_type(&self) -> TypeId {
        TypeId::of::<T>()
    }
    fn type_name(&self) -> &'static str {
        std::any::type_name::<T>()
    }
    fn as_any(&self) -> &dyn Any {
        &self.0
    }
    fn build_render(self: Rc<Self>, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        self.0.create_render_object(cx)
    }
}

/// An immutable, cheaply clonable handle to any widget.
#[derive(Clone)]
pub struct Widget {
    inner: Rc<dyn ErasedWidget>,
    key: Option<Key>,
}

impl Widget {
    fn from_erased(e: impl ErasedWidget) -> Widget {
        Widget { inner: Rc::new(e), key: None }
    }

    /// Attaches a [`Key`] so this widget keeps its state when siblings are reordered.
    pub fn with_key(mut self, key: Key) -> Widget {
        self.key = Some(key);
        self
    }

    pub fn key(&self) -> Option<Key> {
        self.key
    }

    /// The concrete widget, if it is a `T`.
    pub fn downcast_ref<T: 'static>(&self) -> Option<&T> {
        self.inner.as_any().downcast_ref::<T>()
    }

    /// The runtime type of the widget this handle describes.
    pub fn widget_type(&self) -> TypeId {
        self.inner.widget_type()
    }

    /// The widget's Rust type name, for debugging.
    pub fn type_name(&self) -> &'static str {
        self.inner.type_name()
    }

    /// Whether `b` can replace `a` in the tree without rebuilding it from
    /// scratch — Flutter's `Widget.canUpdate`: same type, same key.
    pub fn can_update(a: &Widget, b: &Widget) -> bool {
        a.widget_type() == b.widget_type() && a.key == b.key
    }
}

impl fmt::Debug for Widget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Widget({})", self.inner.type_name())
    }
}

/// Converts any kind of widget into a [`Widget`]. The `Marker` parameter lets
/// Rust pick the right conversion for stateless, stateful and render widgets
/// automatically — you never name it.
pub trait IntoWidget<Marker> {
    fn into_widget(self) -> Widget;
}

#[doc(hidden)]
pub struct StatelessMarker;
#[doc(hidden)]
pub struct StatefulMarker;
#[doc(hidden)]
pub struct RenderMarker;

impl IntoWidget<()> for Widget {
    fn into_widget(self) -> Widget {
        self
    }
}

impl<T: StatelessWidget> IntoWidget<StatelessMarker> for T {
    fn into_widget(self) -> Widget {
        Widget::from_erased(StatelessElement(self))
    }
}

impl<T: StatefulWidget> IntoWidget<StatefulMarker> for T {
    fn into_widget(self) -> Widget {
        Widget::from_erased(StatefulElement(self))
    }
}

impl<T: RenderObjectWidget> IntoWidget<RenderMarker> for T {
    fn into_widget(self) -> Widget {
        Widget::from_erased(RenderElement(self))
    }
}

/// Builds a `Vec<Widget>` from widgets of different types:
/// `children![Text::new("a"), Icon::new(Icons::ADD)]`.
#[macro_export]
macro_rules! children {
    ($($w:expr),* $(,)?) => {
        ::std::vec![$($crate::framework::IntoWidget::into_widget($w)),*]
    };
}

// ---------------------------------------------------------------------------
// App-wide shared state (the element tree's storage)
// ---------------------------------------------------------------------------

trait StateCell {
    fn dispose(&self);
    fn into_any(self: Rc<Self>) -> Rc<dyn Any>;
}

impl<S: State> StateCell for RefCell<S> {
    fn dispose(&self) {
        if let Ok(mut s) = self.try_borrow_mut() {
            s.dispose();
        }
    }
    fn into_any(self: Rc<Self>) -> Rc<dyn Any> {
        self
    }
}

struct StateSlot {
    widget_type: TypeId,
    cell: Rc<dyn StateCell>,
    widget: Rc<dyn Any>,
    last_seen: u64,
}

pub(crate) struct AppShared {
    states: RefCell<HashMap<ElementId, StateSlot>>,
    pub(crate) focused: Cell<Option<ElementId>>,
    pub(crate) key_handlers: RefCell<HashMap<ElementId, KeyHandler>>,
    pub(crate) back_handler: RefCell<Option<Rc<dyn Fn() -> bool>>>,
    pub(crate) window_title: RefCell<Option<String>>,
}

impl AppShared {
    pub(crate) fn new() -> Rc<AppShared> {
        Rc::new(AppShared {
            states: RefCell::new(HashMap::new()),
            focused: Cell::new(None),
            key_handlers: RefCell::new(HashMap::new()),
            back_handler: RefCell::new(None),
            window_title: RefCell::new(None),
        })
    }

    fn obtain_state<W: StatefulWidget>(
        &self,
        id: ElementId,
        frame: u64,
        element: &Rc<StatefulElement<W>>,
    ) -> Rc<RefCell<W::State>> {
        let existing = {
            let mut states = self.states.borrow_mut();
            match states.get_mut(&id) {
                Some(slot) if slot.widget_type == TypeId::of::<W>() => {
                    slot.last_seen = frame;
                    let old = std::mem::replace(&mut slot.widget, element.clone() as Rc<dyn Any>);
                    slot.cell.clone().into_any().downcast::<RefCell<W::State>>().ok().map(|c| (c, old))
                }
                _ => None,
            }
        };
        if let Some((cell, old)) = existing {
            if let Ok(old) = old.downcast::<StatefulElement<W>>() {
                if !Rc::ptr_eq(&old, element) {
                    cell.borrow_mut().did_update_widget(&element.0, &old.0);
                }
            }
            return cell;
        }

        // A different widget type now occupies this slot, or it is brand new.
        let replaced = self.states.borrow_mut().remove(&id);
        if let Some(slot) = replaced {
            slot.cell.dispose();
        }
        let mut state = element.0.create_state();
        state.init_state(&element.0);
        let cell = Rc::new(RefCell::new(state));
        self.states.borrow_mut().insert(
            id,
            StateSlot {
                widget_type: TypeId::of::<W>(),
                cell: cell.clone(),
                widget: element.clone(),
                last_seen: frame,
            },
        );
        cell
    }

    /// Throws away every state object, as a hot restart does.
    pub(crate) fn clear_states(&self) {
        let states: Vec<StateSlot> = self.states.borrow_mut().drain().map(|(_, slot)| slot).collect();
        for slot in states {
            slot.cell.dispose();
        }
        self.focused.set(None);
        self.key_handlers.borrow_mut().clear();
        self.back_handler.borrow_mut().take();
    }

    /// Disposes every state whose element was not visited in `frame`.
    fn collect_garbage(&self, frame: u64) {
        let dead: Vec<StateSlot> = {
            let mut states = self.states.borrow_mut();
            let ids: Vec<ElementId> =
                states.iter().filter(|(_, s)| s.last_seen != frame).map(|(id, _)| *id).collect();
            ids.into_iter().filter_map(|id| states.remove(&id)).collect()
        };
        for slot in dead {
            slot.cell.dispose();
        }
    }
}

// ---------------------------------------------------------------------------
// BuildContext
// ---------------------------------------------------------------------------

/// Information about the display, like Flutter's `MediaQueryData`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MediaQueryData {
    pub size: Size,
    pub device_pixel_ratio: f32,
    /// Parts of the screen covered by system UI (status bar, gesture bar, notch).
    pub padding: EdgeInsets,
    /// How many frames a second this window's display shows, e.g. 120.0.
    pub refresh_rate: f32,
}

impl MediaQueryData {
    /// The same data with the safe-area padding removed (it has been consumed).
    pub fn remove_padding(self) -> MediaQueryData {
        MediaQueryData { padding: EdgeInsets::ZERO, ..self }
    }

    /// One frame of this display.
    pub fn frame_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs_f32(1.0 / self.refresh_rate.clamp(20.0, 480.0))
    }
}

pub struct MediaQuery;

impl MediaQuery {
    pub fn of(context: &impl ReadContext) -> MediaQueryData {
        context
            .read::<MediaQueryData>()
            .map(|m| *m)
            .unwrap_or(MediaQueryData {
                size: Size::ZERO,
                device_pixel_ratio: 1.0,
                padding: EdgeInsets::ZERO,
                refresh_rate: 60.0,
            })
    }

    pub fn size_of(context: &impl ReadContext) -> Size {
        Self::of(context).size
    }

    /// `MediaQuery.paddingOf(context)`: the safe-area insets.
    pub fn padding_of(context: &impl ReadContext) -> EdgeInsets {
        Self::of(context).padding
    }

    /// The display's refresh rate in hertz; Crust paints at this rate.
    pub fn refresh_rate_of(context: &impl ReadContext) -> f32 {
        Self::of(context).refresh_rate
    }
}

/// Anything inherited values (theme, navigator, ...) can be read from:
/// a [`BuildContext`], a [`StateContext`] or a [`ContextHandle`] captured by a callback.
pub trait ReadContext {
    fn read<T: Any>(&self) -> Option<Rc<T>>;
}

/// A cheap, `'static` snapshot of a [`BuildContext`] that callbacks can capture,
/// so code like `Navigator::of(&handle)` works after `build` has returned.
#[derive(Clone)]
pub struct ContextHandle {
    values: Rc<HashMap<TypeId, Rc<dyn Any>>>,
}

impl ReadContext for ContextHandle {
    fn read<T: Any>(&self) -> Option<Rc<T>> {
        self.values.get(&TypeId::of::<T>()).and_then(|v| v.clone().downcast::<T>().ok())
    }
}

impl ReadContext for BuildContext {
    fn read<T: Any>(&self) -> Option<Rc<T>> {
        BuildContext::read(self)
    }
}

impl<S: State> ReadContext for StateContext<'_, S> {
    fn read<T: Any>(&self) -> Option<Rc<T>> {
        self.context.read::<T>()
    }
}

/// A handle to the location of a widget in the tree.
pub struct BuildContext {
    pub(crate) shared: Rc<AppShared>,
    pub(crate) id: ElementId,
    pub(crate) frame: u64,
    inherited: HashMap<TypeId, Vec<Rc<dyn Any>>>,
}

impl BuildContext {
    /// The identity of the element currently being built.
    pub fn element_id(&self) -> ElementId {
        self.id
    }

    /// Builds `widget` as child number `slot` of the current element.
    pub fn build_child(&mut self, slot: usize, widget: &Widget) -> Box<dyn RenderObject> {
        let parent = self.id;
        let mut h = DefaultHasher::new();
        parent.0.hash(&mut h);
        match widget.key {
            Some(k) => (1u8, k.0).hash(&mut h),
            None => (0u8, slot as u64).hash(&mut h),
        }
        widget.inner.widget_type().hash(&mut h);
        self.id = ElementId(h.finish());
        let id = self.id;
        let render = widget.inner.clone().build_render(self);
        self.id = parent;
        if crate::devtools::instrumented() {
            // The inspector needs to know which widget painted what.
            return Box::new(crate::devtools::DebugNode::new(widget.inner.type_name(), id, render));
        }
        render
    }

    pub fn build_children(&mut self, widgets: &[Widget]) -> Vec<Box<dyn RenderObject>> {
        widgets.iter().enumerate().map(|(i, w)| self.build_child(i, w)).collect()
    }

    /// Makes `value` visible to all descendants built inside `f` (an inherited widget).
    pub fn provide<T: Any, R>(&mut self, value: Rc<T>, f: impl FnOnce(&mut BuildContext) -> R) -> R {
        let tid = TypeId::of::<T>();
        self.inherited.entry(tid).or_default().push(value);
        let r = f(self);
        if let Some(stack) = self.inherited.get_mut(&tid) {
            stack.pop();
        }
        r
    }

    /// Looks up the nearest ancestor-provided value of type `T`.
    pub fn read<T: Any>(&self) -> Option<Rc<T>> {
        self.inherited
            .get(&TypeId::of::<T>())
            .and_then(|stack| stack.last())
            .and_then(|v| v.clone().downcast::<T>().ok())
    }

    /// A `'static` snapshot of the inherited values visible here, for use in callbacks.
    pub fn handle(&self) -> ContextHandle {
        let values = self
            .inherited
            .iter()
            .filter_map(|(tid, stack)| stack.last().map(|v| (*tid, v.clone())))
            .collect();
        ContextHandle { values: Rc::new(values) }
    }

    /// Whether the current element holds keyboard focus.
    pub fn has_focus(&self) -> bool {
        self.shared.focused.get() == Some(self.id)
    }

    /// Registers the keyboard handler for `id`, used while it is focused.
    pub fn register_key_handler(&self, id: ElementId, handler: KeyHandler) {
        self.shared.key_handlers.borrow_mut().insert(id, handler);
    }

    /// Handles the system back button. The innermost handler registered during a
    /// build wins; it returns `false` if it could not go back (the app then exits).
    pub fn register_back_handler(&self, handler: impl Fn() -> bool + 'static) {
        *self.shared.back_handler.borrow_mut() = Some(Rc::new(handler));
    }

    /// Sets the OS window title.
    pub fn set_window_title(&self, title: &str) {
        *self.shared.window_title.borrow_mut() = Some(title.to_string());
    }
}

pub(crate) fn build_root(
    shared: &Rc<AppShared>,
    frame: u64,
    root: &Widget,
    media: MediaQueryData,
) -> Box<dyn RenderObject> {
    shared.key_handlers.borrow_mut().clear();
    shared.back_handler.borrow_mut().take();
    let mut cx = BuildContext { shared: shared.clone(), id: ElementId(0), frame, inherited: HashMap::new() };
    let tree = cx.provide(Rc::new(media), |cx| cx.build_child(0, root));
    shared.collect_garbage(frame);
    tree
}

// ---------------------------------------------------------------------------
// StateContext and set_state
// ---------------------------------------------------------------------------

/// The [`BuildContext`] handed to [`State::build`]. Gives access to the widget
/// configuration (`context.widget()`) and to `set_state`.
pub struct StateContext<'a, S: State> {
    context: &'a mut BuildContext,
    widget: &'a S::Widget,
    state: Weak<RefCell<S>>,
}

impl<S: State> Deref for StateContext<'_, S> {
    type Target = BuildContext;
    fn deref(&self) -> &BuildContext {
        self.context
    }
}

impl<S: State> DerefMut for StateContext<'_, S> {
    fn deref_mut(&mut self) -> &mut BuildContext {
        self.context
    }
}

impl<'a, S: State> StateContext<'a, S> {
    /// The current widget configuration, like `widget` inside a Flutter `State`.
    pub fn widget(&self) -> &'a S::Widget {
        self.widget
    }

    /// A handle that can mutate this state later, from any callback.
    pub fn state_handle(&self) -> StateHandle<S> {
        StateHandle { state: self.state.clone() }
    }

    /// Returns a callback that runs `f` on the state and schedules a rebuild:
    ///
    /// ```ignore
    /// ElevatedButton::new(Text::new("+")).on_pressed(context.set_state(|s| s.counter += 1))
    /// ```
    pub fn set_state(&self, f: impl Fn(&mut S) + 'static) -> impl Fn() + Clone + 'static {
        let handle = self.state_handle();
        let f = Rc::new(f);
        move || handle.set_state(|s| f(s))
    }

    /// Like [`StateContext::set_state`] but for callbacks that receive a value (`ValueChanged<T>`).
    pub fn set_state_with<T: 'static>(&self, f: impl Fn(&mut S, T) + 'static) -> impl Fn(T) + Clone + 'static {
        let handle = self.state_handle();
        let f = Rc::new(f);
        move |value: T| handle.set_state(|s| f(s, value))
    }
}

/// A weak handle to a [`State`] that can call `set_state` from anywhere.
pub struct StateHandle<S> {
    state: Weak<RefCell<S>>,
}

impl<S> Clone for StateHandle<S> {
    fn clone(&self) -> Self {
        StateHandle { state: self.state.clone() }
    }
}

impl<S: State> StateHandle<S> {
    pub fn set_state(&self, f: impl FnOnce(&mut S)) {
        if let Some(cell) = self.state.upgrade() {
            match cell.try_borrow_mut() {
                Ok(mut s) => {
                    f(&mut s);
                    mark_needs_build();
                }
                Err(_) => eprintln!("crust: set_state() called while the widget was building; ignored"),
            }
        }
    }

    /// Whether the state is still in the tree (Flutter's `mounted`).
    pub fn mounted(&self) -> bool {
        self.state.strong_count() > 0
    }

    pub fn read<R>(&self, f: impl FnOnce(&S) -> R) -> Option<R> {
        self.state.upgrade().and_then(|c| c.try_borrow().ok().map(|s| f(&s)))
    }
}
