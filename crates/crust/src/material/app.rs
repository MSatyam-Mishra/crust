//! MaterialApp and the Navigator (route stack).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use crate::animation::{AnimationController, AnimationStatus, Curve, Tween};
use crate::framework::{
    mark_needs_build, ReadContext, BuildContext, IntoWidget, State, StateContext, StatefulWidget, StatelessWidget, Widget,
    WidgetBuilder,
};
use crate::geometry::Offset;
use crate::material::theme::{Theme, ThemeData};
use crate::widgets::{
    Builder, DefaultTextStyle, FadeTransition, IconTheme, IconThemeData, IndexedStack, Overlay, Provider,
    ScaleTransition,
    SlideTransition, StackFit, Text,
};

/// The root of a Material Design app.
pub struct MaterialApp {
    title: String,
    theme: ThemeData,
    home: Option<Widget>,
    routes: HashMap<String, WidgetBuilder>,
    initial_route: Option<String>,
    page_transition: PageTransition,
}

impl MaterialApp {
    pub fn new() -> Self {
        MaterialApp {
            title: String::new(),
            theme: ThemeData::new(),
            home: None,
            routes: HashMap::new(),
            initial_route: None,
            page_transition: PageTransition::default(),
        }
    }

    /// The window title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub fn theme(mut self, theme: ThemeData) -> Self {
        self.theme = theme;
        self
    }

    /// The widget for the default route (`/`).
    pub fn home<M>(mut self, home: impl IntoWidget<M>) -> Self {
        self.home = Some(home.into_widget());
        self
    }

    /// Registers a named route: `.route("/settings", |context| SettingsPage)`.
    pub fn route<F, W, M>(mut self, name: impl Into<String>, builder: F) -> Self
    where
        F: Fn(&mut BuildContext) -> W + 'static,
        W: IntoWidget<M>,
    {
        self.routes.insert(name.into(), Rc::new(move |cx| builder(cx).into_widget()));
        self
    }

    pub fn initial_route(mut self, name: impl Into<String>) -> Self {
        self.initial_route = Some(name.into());
        self
    }

    /// How pushed pages animate in — Flutter's `pageTransitionsTheme`.
    pub fn page_transition(mut self, transition: PageTransition) -> Self {
        self.page_transition = transition;
        self
    }

    /// Accepted for Flutter compatibility; Crust never shows a debug banner.
    pub fn debug_show_checked_mode_banner(self, _show: bool) -> Self {
        self
    }
}

impl Default for MaterialApp {
    fn default() -> Self {
        Self::new()
    }
}

impl StatelessWidget for MaterialApp {
    fn build(&self, context: &mut BuildContext) -> Widget {
        if !self.title.is_empty() {
            context.set_window_title(&self.title);
        }
        let theme = &self.theme;
        let navigator = Navigator {
            home: self.home.clone(),
            routes: Rc::new(self.routes.clone()),
            initial_route: self.initial_route.clone(),
            transition: self.page_transition,
        };
        Theme::new(
            theme.clone(),
            DefaultTextStyle::new(
                theme.text_theme.body_medium,
                IconTheme::new(
                    IconThemeData { color: Some(theme.color_scheme.on_surface), size: Some(24.0) },
                    // Above the navigator: a dialog covers the page that
                    // opened it, and stays put when another is pushed.
                    Overlay::new(navigator),
                ),
            ),
        )
        .into_widget()
    }
}

// ---------------------------------------------------------------------------
// Navigator
// ---------------------------------------------------------------------------

/// How a pushed page animates into view — Flutter's `PageTransitionsBuilder`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageTransition {
    /// The new page slides in from the right while the old one parallaxes out.
    /// This is the Material default.
    #[default]
    SlideRight,
    /// The new page slides up from the bottom (Material's modal feel).
    SlideUp,
    /// A plain cross-fade.
    Fade,
    /// Material 3's shared-axis feel: a fade combined with a small scale up.
    FadeScale,
    /// No animation: the page appears at once.
    None,
}

impl PageTransition {
    /// The curve used for this transition's forward run.
    fn curve(self) -> Curve {
        match self {
            PageTransition::SlideRight | PageTransition::SlideUp => Curve::FastOutSlowIn,
            _ => Curve::EaseOut,
        }
    }

    fn duration(self) -> Duration {
        match self {
            PageTransition::None => Duration::ZERO,
            PageTransition::Fade => Duration::from_millis(200),
            _ => Duration::from_millis(300),
        }
    }

    /// Wraps the page that is entering (or, run backwards, the one leaving).
    fn wrap_incoming(self, controller: &AnimationController, page: Widget) -> Widget {
        let eased = controller.curved(self.curve());
        match self {
            PageTransition::None => page,
            PageTransition::Fade => FadeTransition::new(eased, page).into_widget(),
            PageTransition::SlideRight => {
                SlideTransition::new(eased.drive(Tween::new(Offset::new(1.0, 0.0), Offset::ZERO)), page).into_widget()
            }
            PageTransition::SlideUp => {
                SlideTransition::new(eased.drive(Tween::new(Offset::new(0.0, 1.0), Offset::ZERO)), page).into_widget()
            }
            PageTransition::FadeScale => {
                let scale = eased.drive(Tween::new(0.92f32, 1.0));
                FadeTransition::new(eased, ScaleTransition::new(scale, page)).into_widget()
            }
        }
    }

    /// Wraps the page left behind, which parallaxes for the sliding transitions.
    fn wrap_outgoing(self, controller: &AnimationController, page: Widget) -> Widget {
        let eased = controller.curved(self.curve());
        match self {
            PageTransition::SlideRight => {
                SlideTransition::new(eased.drive(Tween::new(Offset::ZERO, Offset::new(-0.25, 0.0))), page)
                    .into_widget()
            }
            _ => page,
        }
    }
}

/// A page pushed onto the [`Navigator`].
#[derive(Clone)]
pub struct MaterialPageRoute {
    builder: WidgetBuilder,
    transition: Option<PageTransition>,
}

impl MaterialPageRoute {
    /// `MaterialPageRoute::new(|context| SecondPage)`.
    pub fn new<F, W, M>(builder: F) -> Self
    where
        F: Fn(&mut BuildContext) -> W + 'static,
        W: IntoWidget<M>,
    {
        MaterialPageRoute { builder: Rc::new(move |cx| builder(cx).into_widget()), transition: None }
    }

    /// Overrides the app-wide transition for this one route.
    pub fn transition(mut self, transition: PageTransition) -> Self {
        self.transition = Some(transition);
        self
    }
}

#[derive(Clone)]
enum RouteKind {
    Home,
    Named(String),
    Page(WidgetBuilder),
}

#[derive(Clone)]
struct RouteEntry {
    kind: RouteKind,
    /// `None` uses the app-wide transition.
    transition: Option<PageTransition>,
}

impl RouteEntry {
    fn new(kind: RouteKind) -> RouteEntry {
        RouteEntry { kind, transition: None }
    }
}

/// Manages a stack of pages. `MaterialApp` creates one for you.
pub struct Navigator {
    home: Option<Widget>,
    routes: Rc<HashMap<String, WidgetBuilder>>,
    initial_route: Option<String>,
    transition: PageTransition,
}

impl Navigator {
    /// The nearest navigator — Flutter's `Navigator.of(context)`.
    ///
    /// Panics if there is no navigator above `context`.
    pub fn of(context: &impl ReadContext) -> NavigatorState {
        Self::maybe_of(context)
            .expect("Navigator::of() was called with a context that does not contain a Navigator")
    }

    pub fn maybe_of(context: &impl ReadContext) -> Option<NavigatorState> {
        context.read::<NavigatorState>().map(|n| (*n).clone())
    }

    /// `Navigator.push(context, route)`.
    pub fn push(context: &impl ReadContext, route: MaterialPageRoute) {
        Self::of(context).push(route)
    }

    /// `Navigator.pushNamed(context, name)`.
    pub fn push_named(context: &impl ReadContext, name: &str) {
        Self::of(context).push_named(name)
    }

    /// `Navigator.pop(context)`.
    pub fn pop(context: &impl ReadContext) -> bool {
        Self::of(context).pop()
    }

    pub fn can_pop(context: &impl ReadContext) -> bool {
        Self::maybe_of(context).map(|n| n.can_pop()).unwrap_or(false)
    }
}

/// A handle to a navigator's route stack. Cheap to clone and safe to move into callbacks.
#[derive(Clone)]
pub struct NavigatorState {
    stack: Rc<RefCell<Vec<RouteEntry>>>,
    /// The page being popped, kept alive until its exit animation finishes.
    leaving: Rc<RefCell<Option<RouteEntry>>>,
    /// 0 = the animating page is fully off screen, 1 = fully in place.
    anim: AnimationController,
    default_transition: Rc<RefCell<PageTransition>>,
}

impl NavigatorState {
    /// The transition belonging to whichever route is animating.
    fn active_transition(&self) -> PageTransition {
        let explicit = match &*self.leaving.borrow() {
            Some(entry) => entry.transition,
            None => self.stack.borrow().last().and_then(|e| e.transition),
        };
        explicit.unwrap_or(*self.default_transition.borrow())
    }

    /// Settles a transition still in flight, so the next push or pop starts clean.
    fn finish_pending(&self) {
        if self.leaving.borrow().is_some() {
            *self.leaving.borrow_mut() = None;
        }
        self.anim.set_value(1.0);
    }

    fn animate_in(&self) {
        let duration = self.active_transition().duration();
        self.anim.set_duration(duration);
        if duration.is_zero() {
            self.anim.set_value(1.0);
        } else {
            self.anim.forward_from(0.0);
        }
    }

    fn push_entry(&self, entry: RouteEntry) {
        self.finish_pending();
        self.stack.borrow_mut().push(entry);
        self.animate_in();
        mark_needs_build();
    }

    pub fn push(&self, route: MaterialPageRoute) {
        self.push_entry(RouteEntry { kind: RouteKind::Page(route.builder), transition: route.transition });
    }

    pub fn push_named(&self, name: &str) {
        self.push_entry(RouteEntry::new(RouteKind::Named(name.to_string())));
    }

    pub fn push_replacement(&self, route: MaterialPageRoute) {
        self.finish_pending();
        {
            let mut stack = self.stack.borrow_mut();
            stack.pop();
            stack.push(RouteEntry { kind: RouteKind::Page(route.builder), transition: route.transition });
        }
        self.animate_in();
        mark_needs_build();
    }

    /// Pops the top-most route. Returns `false` if only the root route remains.
    pub fn pop(&self) -> bool {
        self.finish_pending();
        let popped = {
            let mut stack = self.stack.borrow_mut();
            if stack.len() > 1 {
                stack.pop()
            } else {
                None
            }
        };
        let Some(entry) = popped else { return false };
        let duration = entry.transition.unwrap_or(*self.default_transition.borrow()).duration();
        if duration.is_zero() {
            mark_needs_build();
            return true;
        }
        *self.leaving.borrow_mut() = Some(entry);
        self.anim.set_duration(duration);
        self.anim.reverse_from(1.0);
        mark_needs_build();
        true
    }

    pub fn can_pop(&self) -> bool {
        self.stack.borrow().len() > 1
    }

    /// Whether a page is sliding in or out right now.
    pub fn is_transitioning(&self) -> bool {
        self.anim.is_animating() || self.leaving.borrow().is_some()
    }
}

pub struct NavigatorStateImpl {
    handle: NavigatorState,
}

impl StatefulWidget for Navigator {
    type State = NavigatorStateImpl;
    fn create_state(&self) -> NavigatorStateImpl {
        let first = match &self.initial_route {
            Some(r) if r != "/" => RouteEntry::new(RouteKind::Named(r.clone())),
            _ => RouteEntry::new(RouteKind::Home),
        };
        let anim = AnimationController::new(self.transition.duration());
        // The first route is already in place, so nothing animates at startup.
        anim.set_value(1.0);
        let leaving: Rc<RefCell<Option<RouteEntry>>> = Rc::new(RefCell::new(None));
        // When a pop finishes, the page that left is dropped and its state disposed.
        let slot = leaving.clone();
        anim.add_status_listener(move |status| {
            if status == AnimationStatus::Dismissed && slot.borrow().is_some() {
                *slot.borrow_mut() = None;
                mark_needs_build();
            }
        });
        NavigatorStateImpl {
            handle: NavigatorState {
                stack: Rc::new(RefCell::new(vec![first])),
                leaving,
                anim,
                default_transition: Rc::new(RefCell::new(self.transition)),
            },
        }
    }
}

impl State for NavigatorStateImpl {
    type Widget = Navigator;

    fn did_update_widget(&mut self, widget: &Navigator, _old: &Navigator) {
        *self.handle.default_transition.borrow_mut() = widget.transition;
    }

    fn dispose(&mut self) {
        self.handle.anim.dispose();
    }

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let build_page = |entry: &RouteEntry| -> Widget {
            match &entry.kind {
                RouteKind::Home => {
                    widget.home.clone().unwrap_or_else(|| Text::new("MaterialApp has no `home`").into_widget())
                }
                RouteKind::Named(name) => match widget.routes.get(name).cloned() {
                    Some(b) => Builder::new(move |cx| b(cx)).into_widget(),
                    None => Text::new(format!("Unknown route: {name}")).into_widget(),
                },
                RouteKind::Page(b) => {
                    let b = b.clone();
                    Builder::new(move |cx| b(cx)).into_widget()
                }
            }
        };

        let entries = self.handle.stack.borrow().clone();
        let leaving = self.handle.leaving.borrow().clone();
        let transition = self.handle.active_transition();
        let animating = self.handle.anim.is_animating() || leaving.is_some();

        // Settled pages keep their slot, and so keep their state; only the page
        // on its way out is appended, and only while it is still visible.
        let mut pages: Vec<Widget> = entries.iter().map(build_page).collect();
        let settled_top = pages.len() - 1;
        let (top, under) = match (&leaving, animating) {
            // Popping: the page that left is painted over the one it reveals.
            (Some(entry), _) => {
                pages.push(transition.wrap_incoming(&self.handle.anim, build_page(entry)));
                (pages.len() - 1, Some(settled_top))
            }
            // Pushing: the new top animates in over the page below it.
            (None, true) if settled_top > 0 => {
                let below = settled_top - 1;
                pages[settled_top] = transition.wrap_incoming(&self.handle.anim, pages[settled_top].clone());
                pages[below] = transition.wrap_outgoing(&self.handle.anim, pages[below].clone());
                (settled_top, Some(below))
            }
            (None, true) => {
                pages[settled_top] = transition.wrap_incoming(&self.handle.anim, pages[settled_top].clone());
                (settled_top, None)
            }
            (None, false) => (settled_top, None),
        };

        let navigator = self.handle.clone();
        // Whatever is over the page takes the back button first — a dialog
        // closes before the page under it goes anywhere.
        let overlay = Overlay::maybe_of(context);
        context.register_back_handler(move || {
            if let Some(overlay) = &overlay {
                if overlay.pop() {
                    return true;
                }
            }
            navigator.pop()
        });
        Provider::new(self.handle.clone(), IndexedStack::new(top, pages).underlay(under).fit(StackFit::Expand))
            .into_widget()
    }
}
