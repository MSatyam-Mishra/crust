//! MaterialApp and the Navigator (route stack).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::framework::{
    mark_needs_build, ReadContext, BuildContext, IntoWidget, State, StateContext, StatefulWidget, StatelessWidget, Widget,
    WidgetBuilder,
};
use crate::material::theme::{Theme, ThemeData};
use crate::widgets::{Builder, DefaultTextStyle, IconTheme, IconThemeData, IndexedStack, Provider, StackFit, Text};

/// The root of a Material Design app.
pub struct MaterialApp {
    title: String,
    theme: ThemeData,
    home: Option<Widget>,
    routes: HashMap<String, WidgetBuilder>,
    initial_route: Option<String>,
}

impl MaterialApp {
    pub fn new() -> Self {
        MaterialApp {
            title: String::new(),
            theme: ThemeData::new(),
            home: None,
            routes: HashMap::new(),
            initial_route: None,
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
        };
        Theme::new(
            theme.clone(),
            DefaultTextStyle::new(
                theme.text_theme.body_medium,
                IconTheme::new(
                    IconThemeData { color: Some(theme.color_scheme.on_surface), size: Some(24.0) },
                    navigator,
                ),
            ),
        )
        .into_widget()
    }
}

// ---------------------------------------------------------------------------
// Navigator
// ---------------------------------------------------------------------------

/// A page pushed onto the [`Navigator`].
#[derive(Clone)]
pub struct MaterialPageRoute {
    builder: WidgetBuilder,
}

impl MaterialPageRoute {
    /// `MaterialPageRoute::new(|context| SecondPage)`.
    pub fn new<F, W, M>(builder: F) -> Self
    where
        F: Fn(&mut BuildContext) -> W + 'static,
        W: IntoWidget<M>,
    {
        MaterialPageRoute { builder: Rc::new(move |cx| builder(cx).into_widget()) }
    }
}

#[derive(Clone)]
enum RouteEntry {
    Home,
    Named(String),
    Page(WidgetBuilder),
}

/// Manages a stack of pages. `MaterialApp` creates one for you.
pub struct Navigator {
    home: Option<Widget>,
    routes: Rc<HashMap<String, WidgetBuilder>>,
    initial_route: Option<String>,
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
}

impl NavigatorState {
    pub fn push(&self, route: MaterialPageRoute) {
        self.stack.borrow_mut().push(RouteEntry::Page(route.builder));
        mark_needs_build();
    }

    pub fn push_named(&self, name: &str) {
        self.stack.borrow_mut().push(RouteEntry::Named(name.to_string()));
        mark_needs_build();
    }

    pub fn push_replacement(&self, route: MaterialPageRoute) {
        let mut stack = self.stack.borrow_mut();
        stack.pop();
        stack.push(RouteEntry::Page(route.builder));
        mark_needs_build();
    }

    /// Pops the top-most route. Returns `false` if only the root route remains.
    pub fn pop(&self) -> bool {
        let mut stack = self.stack.borrow_mut();
        if stack.len() > 1 {
            stack.pop();
            mark_needs_build();
            true
        } else {
            false
        }
    }

    pub fn can_pop(&self) -> bool {
        self.stack.borrow().len() > 1
    }
}

pub struct NavigatorStateImpl {
    handle: NavigatorState,
}

impl StatefulWidget for Navigator {
    type State = NavigatorStateImpl;
    fn create_state(&self) -> NavigatorStateImpl {
        let first = match &self.initial_route {
            Some(r) if r != "/" => RouteEntry::Named(r.clone()),
            _ => RouteEntry::Home,
        };
        NavigatorStateImpl { handle: NavigatorState { stack: Rc::new(RefCell::new(vec![first])) } }
    }
}

impl State for NavigatorStateImpl {
    type Widget = Navigator;

    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let entries = self.handle.stack.borrow().clone();
        let pages: Vec<Widget> = entries
            .into_iter()
            .map(|entry| match entry {
                RouteEntry::Home => {
                    widget.home.clone().unwrap_or_else(|| Text::new("MaterialApp has no `home`").into_widget())
                }
                RouteEntry::Named(name) => match widget.routes.get(&name).cloned() {
                    Some(b) => Builder::new(move |cx| b(cx)).into_widget(),
                    None => Text::new(format!("Unknown route: {name}")).into_widget(),
                },
                RouteEntry::Page(b) => Builder::new(move |cx| b(cx)).into_widget(),
            })
            .collect();
        let navigator = self.handle.clone();
        context.register_back_handler(move || navigator.pop());
        let top = pages.len().saturating_sub(1);
        Provider::new(self.handle.clone(), IndexedStack::new(top, pages).fit(StackFit::Expand)).into_widget()
    }
}
