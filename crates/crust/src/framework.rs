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
//! `set_state` rebuilds only the widget that called it: every element keeps the
//! render objects it built last time, so the rest of the screen is left alone.
//! State objects survive rebuilds because their element identity is stable.

use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::{Deref, DerefMut};
use std::rc::{Rc, Weak};

use crate::geometry::{BoxConstraints, EdgeInsets, Size};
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
/// Handles what an input method does to a focused text field.
pub type ImeHandler = Rc<dyn Fn(&crate::input::ImeEvent)>;
/// How the engine holds a [`KeyHandler`]: the widget owns it, the engine borrows it.
pub(crate) type WeakKeyHandler = Weak<dyn Fn(&KeyEvent)>;
/// The same for an [`ImeHandler`].
pub(crate) type WeakImeHandler = Weak<dyn Fn(&crate::input::ImeEvent)>;

thread_local! {
    static NEEDS_BUILD: Cell<bool> = const { Cell::new(false) };
    /// The element being built right now — the nearest one that can be rebuilt
    /// on its own. Anything read during its build (an animation's value, say)
    /// knows who to tell when it changes.
    static BUILDING: Cell<Option<ElementId>> = const { Cell::new(None) };
    /// Elements that something outside a build asked to rebuild. Drained by
    /// the engine at the start of the next frame.
    static DIRTY: RefCell<Vec<ElementId>> = const { RefCell::new(Vec::new()) };
}

/// The element currently being built, if a build is in progress.
///
/// Used by things a widget can read and that change later — animations — so
/// they can rebuild exactly the widgets that looked at them.
pub fn building_element() -> Option<ElementId> {
    BUILDING.with(|b| b.get())
}

/// Asks for one element to be rebuilt on the next frame, from anywhere.
pub fn mark_element_dirty(id: ElementId) {
    DIRTY.with(|d| d.borrow_mut().push(id));
}

/// Hands the engine the elements that asked to be rebuilt since the last frame.
pub(crate) fn take_dirty_elements() -> Vec<ElementId> {
    DIRTY.with(|d| std::mem::take(&mut *d.borrow_mut()))
}

/// Schedules a rebuild of the whole widget tree on the next frame.
///
/// Most changes are narrower than this: `set_state` rebuilds one widget, and
/// the engine uses this only when something global changed — the window size,
/// a new font, an animation frame.
pub fn mark_needs_build() {
    NEEDS_BUILD.with(|f| f.set(true));
}

pub(crate) fn take_needs_build() -> bool {
    NEEDS_BUILD.with(|f| f.replace(false))
}

// ---------------------------------------------------------------------------
// State kept across a reload
// ---------------------------------------------------------------------------

thread_local! {
    /// What the last run of the app kept, waiting for the widgets that saved
    /// it to be built again. Emptied as it is handed back.
    static SAVED_STATE: RefCell<HashMap<u64, serde_json::Value>> = RefCell::new(HashMap::new());
}

/// Hands the engine what a previous run of the app saved, so the widgets that
/// saved it take it back as they are built. `crust run` does this for you when
/// it reloads an app; see [`State::save`].
pub fn restore_state(saved: HashMap<u64, serde_json::Value>) {
    SAVED_STATE.with(|s| *s.borrow_mut() = saved);
}

/// Whether anything is still waiting to be handed back.
pub fn has_saved_state() -> bool {
    SAVED_STATE.with(|s| !s.borrow().is_empty())
}

fn take_saved_state(id: ElementId) -> Option<serde_json::Value> {
    SAVED_STATE.with(|s| s.borrow_mut().remove(&id.0))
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

    /// What to keep when the app is rebuilt and started again — a hot reload.
    ///
    /// Crust is compiled, so reloading means a new program: state cannot
    /// survive by itself the way it does in a language with a running VM.
    /// A state that says what is worth keeping gets it back:
    ///
    /// ```ignore
    /// fn save(&self) -> Option<serde_json::Value> {
    ///     Some(serde_json::json!({ "count": self.count }))
    /// }
    ///
    /// fn restore(&mut self, saved: serde_json::Value) {
    ///     self.count = saved["count"].as_i64().unwrap_or(0) as i32;
    /// }
    /// ```
    ///
    /// Returning `None` (the default) means this widget starts fresh.
    fn save(&self) -> Option<serde_json::Value> {
        None
    }

    /// Takes back what [`State::save`] kept, once, as the widget is built for
    /// the first time after a reload.
    fn restore(&mut self, _saved: serde_json::Value) {}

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
    /// Whether this widget holds state, and so can ask to be rebuilt by itself.
    fn is_stateful(&self) -> bool {
        false
    }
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
    fn is_stateful(&self) -> bool {
        true
    }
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
    fn save(&self) -> Option<serde_json::Value>;
    fn into_any(self: Rc<Self>) -> Rc<dyn Any>;
}

impl<S: State> StateCell for RefCell<S> {
    fn dispose(&self) {
        if let Ok(mut s) = self.try_borrow_mut() {
            s.dispose();
        }
    }
    fn save(&self) -> Option<serde_json::Value> {
        self.try_borrow().ok().and_then(|s| s.save())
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

/// What one element owns: the subtree it built, and what it worked out about
/// its own size last time.
pub(crate) struct ElementCell {
    render: Box<dyn RenderObject>,
    /// Something below changed, so the last size cannot be trusted.
    needs_layout: bool,
    /// The constraints this element was last laid out with, and what came out.
    /// Asked for the same size again, it answers from here instead of laying
    /// out its whole subtree.
    measured: Option<(BoxConstraints, Size)>,
}

/// What an element remembers between frames: the render objects it built, the
/// widget that described it, and where it sits, so it can be rebuilt on its own
/// without touching its parents.
struct ElementEntry {
    /// The subtree this element built. Weak: the parent element owns it, so
    /// when the parent stops referring to it the element is gone too.
    render: Weak<RefCell<ElementCell>>,
    config: Rc<dyn ErasedWidget>,
    /// The inherited values (theme, media query, ...) in scope where it was built.
    scope: Option<Rc<Scope>>,
    /// The nearest element above this one, for telling parents that a child
    /// below them has to be laid out again.
    parent: Option<ElementId>,
    /// Distance from the root, so parents rebuild before their children.
    depth: u32,
    /// Something asked this element to build again.
    dirty: bool,
}

pub(crate) struct AppShared {
    states: RefCell<HashMap<ElementId, StateSlot>>,
    /// Every element in the tree, by identity.
    elements: RefCell<HashMap<ElementId, ElementEntry>>,
    /// Elements waiting to be rebuilt, in the order they were marked.
    dirty: RefCell<Vec<ElementId>>,
    pub(crate) focused: Cell<Option<ElementId>>,
    /// Weak: the widget that registered a handler owns it, so a text field that
    /// leaves the tree takes its keyboard handling with it.
    pub(crate) key_handlers: RefCell<HashMap<ElementId, WeakKeyHandler>>,
    /// The same, for input methods; also held weakly.
    pub(crate) ime_handlers: RefCell<HashMap<ElementId, WeakImeHandler>>,
    pub(crate) back_handler: RefCell<Option<Rc<dyn Fn() -> bool>>>,
    pub(crate) window_title: RefCell<Option<String>>,
}

impl AppShared {
    pub(crate) fn new() -> Rc<AppShared> {
        Rc::new(AppShared {
            states: RefCell::new(HashMap::new()),
            elements: RefCell::new(HashMap::new()),
            dirty: RefCell::new(Vec::new()),
            focused: Cell::new(None),
            key_handlers: RefCell::new(HashMap::new()),
            ime_handlers: RefCell::new(HashMap::new()),
            back_handler: RefCell::new(None),
            window_title: RefCell::new(None),
        })
    }

    /// Asks for one element to be built again on the next frame. This is what
    /// `set_state` does, and why a change deep in a screen does not cost a
    /// rebuild of everything above it.
    pub(crate) fn mark_dirty(&self, id: ElementId) {
        {
            let mut elements = self.elements.borrow_mut();
            match elements.get_mut(&id) {
                Some(entry) if entry.dirty => return,
                Some(entry) => entry.dirty = true,
                // Not in the tree (or not yet): nothing to rebuild.
                None => return,
            }
        }
        self.dirty.borrow_mut().push(id);
        self.mark_needs_layout(id);
    }

    /// Tells this element and everything above it that their layout may have
    /// changed. Their siblings keep the size they already worked out.
    fn mark_needs_layout(&self, id: ElementId) {
        let elements = self.elements.borrow();
        let mut next = Some(id);
        while let Some(current) = next {
            let Some(entry) = elements.get(&current) else { break };
            if let Some(cell) = entry.render.upgrade() {
                if let Ok(mut cell) = cell.try_borrow_mut() {
                    // Already on the path: everything above knows as well.
                    if cell.needs_layout && current != id {
                        break;
                    }
                    cell.needs_layout = true;
                }
            }
            next = entry.parent;
        }
    }

    pub(crate) fn has_dirty(&self) -> bool {
        !self.dirty.borrow().is_empty()
    }

    /// The subtree this element built last time, if it can be used as it is.
    ///
    /// Three things have to hold: the parent handed back the very same widget,
    /// the element itself did not ask to be rebuilt, and the inherited values
    /// around it are the same ones — a parent that provided a new theme gives
    /// its children a new scope, and they are rebuilt with it.
    fn reuse(
        &self,
        id: ElementId,
        widget: &Widget,
        scope: &Option<Rc<Scope>>,
    ) -> Option<Rc<RefCell<ElementCell>>> {
        let elements = self.elements.borrow();
        let entry = elements.get(&id)?;
        if entry.dirty || !Rc::ptr_eq(&entry.config, &widget.inner) || !same_scope(&entry.scope, scope) {
            return None;
        }
        entry.render.upgrade()
    }

    /// Remembers what an element built, so it can be reused or rebuilt alone.
    #[allow(clippy::too_many_arguments)]
    fn register(
        &self,
        id: ElementId,
        render: &Rc<RefCell<ElementCell>>,
        config: Rc<dyn ErasedWidget>,
        scope: Option<Rc<Scope>>,
        parent: Option<ElementId>,
        depth: u32,
    ) {
        self.elements.borrow_mut().insert(
            id,
            ElementEntry { render: Rc::downgrade(render), config, scope, parent, depth, dirty: false },
        );
    }

    /// Rebuilds every element that asked for it, parents first. Returns false
    /// when there was nothing to do.
    fn rebuild_dirty(self: &Rc<Self>, frame: u64) -> bool {
        let mut pending = std::mem::take(&mut *self.dirty.borrow_mut());
        if pending.is_empty() {
            return false;
        }
        // Shallowest first: rebuilding a parent rebuilds its children, which
        // takes them off the list.
        pending.sort_by_key(|id| self.elements.borrow().get(id).map(|e| e.depth).unwrap_or(0));
        for id in pending {
            let Some((render, config, scope, depth)) = ({
                let mut elements = self.elements.borrow_mut();
                match elements.get_mut(&id) {
                    // Already rebuilt as part of an ancestor.
                    Some(entry) if !entry.dirty => None,
                    Some(entry) => {
                        entry.dirty = false;
                        entry
                            .render
                            .upgrade()
                            .map(|render| (render, entry.config.clone(), entry.scope.clone(), entry.depth))
                    }
                    // Gone from the tree.
                    None => None,
                }
            }) else {
                continue;
            };
            // The children built below belong to this element: they are one
            // level deeper, and it is the parent they report to.
            let mut cx = BuildContext {
                shared: self.clone(),
                id,
                frame,
                scope,
                depth: depth + 1,
                tracked_parent: Some(id),
            };
            // As in `build_child`: what this element reads while it builds is
            // what brings it back when that changes.
            let was_building = BUILDING.with(|b| b.replace(Some(id)));
            let rebuilt = config.build_render(&mut cx);
            BUILDING.with(|b| b.set(was_building));
            // The parent still points at this cell, so the new subtree is in
            // the tree the moment it is put there.
            {
                let mut cell = render.borrow_mut();
                cell.render = rebuilt;
                cell.needs_layout = true;
                cell.measured = None;
            }
            self.mark_needs_layout(id);
        }
        true
    }

    /// Forgets elements that are no longer in the tree, and disposes the state
    /// they held. An element is gone when nothing refers to what it built.
    fn sweep(&self) {
        let dead: Vec<ElementId> = {
            let mut elements = self.elements.borrow_mut();
            let dead: Vec<ElementId> = elements
                .iter()
                .filter(|(_, entry)| entry.render.strong_count() == 0)
                .map(|(id, _)| *id)
                .collect();
            for id in &dead {
                elements.remove(id);
            }
            dead
        };
        if dead.is_empty() {
            return;
        }
        let mut key_handlers = self.key_handlers.borrow_mut();
        let mut states = self.states.borrow_mut();
        let mut gone = Vec::new();
        let mut ime_handlers = self.ime_handlers.borrow_mut();
        for id in dead {
            key_handlers.remove(&id);
            ime_handlers.remove(&id);
            if self.focused.get() == Some(id) {
                self.focused.set(None);
            }
            if let Some(slot) = states.remove(&id) {
                gone.push(slot);
            }
        }
        drop(states);
        drop(ime_handlers);
        drop(key_handlers);
        for slot in gone {
            slot.cell.dispose();
        }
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
        // A reload hands back what this widget kept last time, once.
        if let Some(saved) = take_saved_state(id) {
            state.restore(saved);
        }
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

    /// What every widget in the tree wants to keep across a reload, by element.
    pub(crate) fn save_states(&self) -> HashMap<u64, serde_json::Value> {
        self.states
            .borrow()
            .iter()
            .filter_map(|(id, slot)| slot.cell.save().map(|value| (id.0, value)))
            .collect()
    }

    /// Throws away every state object, as a hot restart does.
    pub(crate) fn clear_states(&self) {
        self.elements.borrow_mut().clear();
        self.dirty.borrow_mut().clear();
        let states: Vec<StateSlot> = self.states.borrow_mut().drain().map(|(_, slot)| slot).collect();
        for slot in states {
            slot.cell.dispose();
        }
        self.focused.set(None);
        self.key_handlers.borrow_mut().clear();
        self.back_handler.borrow_mut().take();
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

/// One inherited value, and everything visible outside it. Scopes are shared
/// between elements, so remembering what a widget could see costs one pointer
/// rather than a copy of the whole map.
pub(crate) struct Scope {
    parent: Option<Rc<Scope>>,
    type_id: TypeId,
    value: Rc<dyn Any>,
}

/// Whether two elements were built seeing exactly the same inherited values.
fn same_scope(a: &Option<Rc<Scope>>, b: &Option<Rc<Scope>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        _ => false,
    }
}

impl Scope {
    /// The innermost value of type `tid`, looking outwards.
    fn lookup(mut scope: Option<&Rc<Scope>>, tid: TypeId) -> Option<Rc<dyn Any>> {
        while let Some(current) = scope {
            if current.type_id == tid {
                return Some(current.value.clone());
            }
            scope = current.parent.as_ref();
        }
        None
    }
}

/// A cheap, `'static` snapshot of a [`BuildContext`] that callbacks can capture,
/// so code like `Navigator::of(&handle)` works after `build` has returned.
#[derive(Clone)]
pub struct ContextHandle {
    scope: Option<Rc<Scope>>,
}

impl ReadContext for ContextHandle {
    fn read<T: Any>(&self) -> Option<Rc<T>> {
        Scope::lookup(self.scope.as_ref(), TypeId::of::<T>()).and_then(|v| v.downcast::<T>().ok())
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
    /// The inherited values visible here, innermost first.
    scope: Option<Rc<Scope>>,
    /// Distance from the root of the tree.
    depth: u32,
    /// The nearest element above that keeps its own render objects.
    tracked_parent: Option<ElementId>,
}

impl BuildContext {
    /// The identity of the element currently being built.
    pub fn element_id(&self) -> ElementId {
        self.id
    }

    /// Builds `widget` as child number `slot` of the current element.
    ///
    /// If the element built this very widget last time and nothing below it
    /// asked to be rebuilt, what it built is used again and the whole subtree
    /// is skipped.
    pub fn build_child(&mut self, slot: usize, widget: &Widget) -> Box<dyn RenderObject> {
        let parent = self.id;
        let mut h = DefaultHasher::new();
        parent.0.hash(&mut h);
        match widget.key {
            Some(k) => (1u8, k.0).hash(&mut h),
            None => (0u8, slot as u64).hash(&mut h),
        }
        widget.inner.widget_type().hash(&mut h);
        let id = ElementId(h.finish());

        // Only widgets that can ask to be rebuilt on their own are given an
        // identity in the tree: a `StatefulWidget`, or anything at all while the
        // inspector is on and wants to see every widget.
        let tracked = widget.inner.is_stateful() || crate::devtools::instrumented();
        if tracked {
            if let Some(render) = self.shared.reuse(id, widget, &self.scope) {
                return Box::new(ElementNode::new(widget.inner.type_name(), id, render));
            }
        }

        let scope = self.scope.clone();
        let depth = self.depth;
        let grandparent = self.tracked_parent;
        self.id = id;
        self.depth = depth + 1;
        if tracked {
            self.tracked_parent = Some(id);
        }
        // Whatever this widget reads while it builds belongs to the nearest
        // element that can be rebuilt by itself.
        let was_building = BUILDING.with(|b| b.replace(self.tracked_parent));
        let built = widget.inner.clone().build_render(self);
        BUILDING.with(|b| b.set(was_building));
        self.id = parent;
        self.depth = depth;
        self.scope = scope.clone();
        self.tracked_parent = grandparent;

        if !tracked {
            return built;
        }
        let render = Rc::new(RefCell::new(ElementCell { render: built, needs_layout: true, measured: None }));
        self.shared.register(id, &render, widget.inner.clone(), scope, grandparent, depth);
        Box::new(ElementNode::new(widget.inner.type_name(), id, render))
    }

    pub fn build_children(&mut self, widgets: &[Widget]) -> Vec<Box<dyn RenderObject>> {
        widgets.iter().enumerate().map(|(i, w)| self.build_child(i, w)).collect()
    }

    /// Makes `value` visible to all descendants built inside `f` (an inherited widget).
    pub fn provide<T: Any, R>(&mut self, value: Rc<T>, f: impl FnOnce(&mut BuildContext) -> R) -> R {
        let outer = self.scope.take();
        self.scope = Some(Rc::new(Scope { parent: outer.clone(), type_id: TypeId::of::<T>(), value }));
        let r = f(self);
        self.scope = outer;
        r
    }

    /// Looks up the nearest ancestor-provided value of type `T`.
    pub fn read<T: Any>(&self) -> Option<Rc<T>> {
        Scope::lookup(self.scope.as_ref(), TypeId::of::<T>()).and_then(|v| v.downcast::<T>().ok())
    }

    /// A `'static` snapshot of the inherited values visible here, for use in callbacks.
    pub fn handle(&self) -> ContextHandle {
        ContextHandle { scope: self.scope.clone() }
    }

    /// Whether the current element holds keyboard focus.
    pub fn has_focus(&self) -> bool {
        self.shared.focused.get() == Some(self.id)
    }

    /// Registers the keyboard handler for `id`, used while it is focused.
    ///
    /// The handler is held weakly: keep the `Rc` in your render object, and the
    /// handler goes away when the widget does.
    pub fn register_key_handler(&self, id: ElementId, handler: &KeyHandler) {
        self.shared.key_handlers.borrow_mut().insert(id, Rc::downgrade(handler));
    }

    /// Registers what happens when an input method composes or commits text
    /// while `id` has focus. Held weakly, like the keyboard handler.
    pub fn register_ime_handler(&self, id: ElementId, handler: &ImeHandler) {
        self.shared.ime_handlers.borrow_mut().insert(id, Rc::downgrade(handler));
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

/// Builds the whole tree from the root. Used for the first frame and whenever
/// something everything depends on changed — the window size, the fonts.
pub(crate) fn build_root(
    shared: &Rc<AppShared>,
    frame: u64,
    root: &Widget,
    media: MediaQueryData,
    root_id: ElementId,
) -> Box<dyn RenderObject> {
    shared.back_handler.borrow_mut().take();
    shared.dirty.borrow_mut().clear();
    for entry in shared.elements.borrow_mut().values_mut() {
        entry.dirty = false;
    }
    let mut cx =
        BuildContext { shared: shared.clone(), id: root_id, frame, scope: None, depth: 0, tracked_parent: None };
    cx.provide(Rc::new(media), |cx| cx.build_child(0, root))
}

/// Rebuilds the elements that asked for it, leaving the rest of the tree alone.
/// Returns false when nothing was waiting.
pub(crate) fn rebuild_dirty(shared: &Rc<AppShared>, frame: u64) -> bool {
    shared.rebuild_dirty(frame)
}

/// Forgets elements that have left the tree and disposes their state.
pub(crate) fn sweep_elements(shared: &Rc<AppShared>) {
    shared.sweep();
}

// ---------------------------------------------------------------------------
// Element nodes
// ---------------------------------------------------------------------------

/// The render object of one element, shared with the element table so the
/// element can be rebuilt on its own: replacing what is inside this cell puts
/// the new subtree straight into the tree its parent already holds.
pub(crate) struct ElementNode {
    id: ElementId,
    /// The widget's type name, shortened for the inspector.
    name: &'static str,
    cell: Rc<RefCell<ElementCell>>,
}

impl ElementNode {
    fn new(name: &'static str, id: ElementId, cell: Rc<RefCell<ElementCell>>) -> ElementNode {
        // `crust::material::buttons::ElevatedButton` reads better as `ElevatedButton`.
        let short = name.rsplit("::").next().unwrap_or(name);
        let short = short.split('<').next().unwrap_or(short);
        ElementNode { id, name: short, cell }
    }
}

impl RenderObject for ElementNode {
    fn layout(&mut self, constraints: BoxConstraints) -> Size {
        let mut cell = self.cell.borrow_mut();
        // Nothing here or below changed, and the parent is asking for the same
        // size as last time: the answer is the one already worked out, and the
        // whole subtree is left alone.
        if !cell.needs_layout {
            if let Some((last, size)) = cell.measured {
                if last == constraints {
                    return size;
                }
            }
        }
        let size = cell.render.layout(constraints);
        cell.needs_layout = false;
        cell.measured = Some((constraints, size));
        size
    }

    fn size(&self) -> Size {
        self.cell.borrow().render.size()
    }

    fn paint(&self, canvas: &mut crate::canvas::Canvas, offset: crate::geometry::Offset) {
        if crate::devtools::instrumented() {
            crate::devtools::paint_node(self.name, self.id, self.size(), canvas, offset, &|canvas| {
                self.cell.borrow().render.paint(canvas, offset)
            });
            return;
        }
        self.cell.borrow().render.paint(canvas, offset);
    }

    fn hit_test(&self, position: crate::geometry::Offset, result: &mut crate::render::HitTestResult) -> bool {
        self.cell.borrow().render.hit_test(position, result)
    }

    fn parent_data(&self) -> crate::render::ParentData {
        self.cell.borrow().render.parent_data()
    }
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
        StateHandle {
            state: self.state.clone(),
            element: self.context.id,
            shared: Rc::downgrade(&self.context.shared),
        }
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
    /// The element to rebuild: `set_state` rebuilds this widget, not the app.
    element: ElementId,
    shared: Weak<AppShared>,
}

impl<S> Clone for StateHandle<S> {
    fn clone(&self) -> Self {
        StateHandle { state: self.state.clone(), element: self.element, shared: self.shared.clone() }
    }
}

impl<S: State> StateHandle<S> {
    pub fn set_state(&self, f: impl FnOnce(&mut S)) {
        if let Some(cell) = self.state.upgrade() {
            match cell.try_borrow_mut() {
                Ok(mut s) => {
                    f(&mut s);
                    // If the app is gone there is nothing left to rebuild.
                    if let Some(shared) = self.shared.upgrade() {
                        shared.mark_dirty(self.element);
                    }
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
