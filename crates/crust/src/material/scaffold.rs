//! Scaffold and AppBar: the basic Material page structure.

use crate::color::Color;
use crate::framework::{BuildContext, IntoWidget, MediaQuery, StatelessWidget, Widget};
use crate::geometry::{Alignment, EdgeInsets};
use crate::material::app::Navigator;
use crate::material::buttons::IconButton;
use crate::material::theme::Theme;
use crate::widgets::{
    Align, ColoredBox, Column, Container, CrossAxisAlignment, DefaultTextStyle, Expanded, Icon, IconTheme,
    IconThemeData, Icons, Padding, Positioned, Row, SafeArea, SizedBox, Stack, StackFit,
};

/// Implements the basic Material Design visual layout structure.
#[derive(Default)]
pub struct Scaffold {
    app_bar: Option<Widget>,
    body: Option<Widget>,
    floating_action_button: Option<Widget>,
    bottom_navigation_bar: Option<Widget>,
    background_color: Option<Color>,
}

impl Scaffold {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn app_bar<M>(mut self, app_bar: impl IntoWidget<M>) -> Self {
        self.app_bar = Some(app_bar.into_widget());
        self
    }

    pub fn body<M>(mut self, body: impl IntoWidget<M>) -> Self {
        self.body = Some(body.into_widget());
        self
    }

    pub fn floating_action_button<M>(mut self, fab: impl IntoWidget<M>) -> Self {
        self.floating_action_button = Some(fab.into_widget());
        self
    }

    pub fn bottom_navigation_bar<M>(mut self, bar: impl IntoWidget<M>) -> Self {
        self.bottom_navigation_bar = Some(bar.into_widget());
        self
    }

    pub fn background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }
}

impl StatelessWidget for Scaffold {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        let background = self.background_color.unwrap_or(theme.scaffold_background_color);
        let safe = MediaQuery::padding_of(context);

        let mut column = Vec::new();
        // The app bar paints under the status bar and pads its own content.
        if let Some(app_bar) = &self.app_bar {
            column.push(app_bar.clone());
        }
        let body = self.body.clone().unwrap_or_else(|| SizedBox::shrink().into_widget());
        let body = SafeArea::new(body)
            .top(self.app_bar.is_none())
            .bottom(self.bottom_navigation_bar.is_none());
        column.push(Expanded::new(body).into_widget());
        if let Some(bar) = &self.bottom_navigation_bar {
            column.push(SafeArea::new(bar.clone()).top(false).into_widget());
        }

        let mut layers = vec![Column::new(column).cross_axis_alignment(CrossAxisAlignment::Stretch).into_widget()];
        if let Some(fab) = &self.floating_action_button {
            let bottom = if self.bottom_navigation_bar.is_some() { 96.0 } else { 16.0 } + safe.bottom;
            layers.push(Positioned::new(fab.clone()).right(16.0 + safe.right).bottom(bottom).into_widget());
        }
        ColoredBox::new(background, Stack::new(layers).fit(StackFit::Expand)).into_widget()
    }
}

/// A Material Design app bar.
pub struct AppBar {
    title: Option<Widget>,
    leading: Option<Widget>,
    actions: Vec<Widget>,
    background_color: Option<Color>,
    foreground_color: Option<Color>,
    center_title: bool,
    automatically_imply_leading: bool,
    toolbar_height: f32,
}

impl AppBar {
    pub fn new() -> Self {
        AppBar {
            title: None,
            leading: None,
            actions: Vec::new(),
            background_color: None,
            foreground_color: None,
            center_title: false,
            automatically_imply_leading: true,
            toolbar_height: 64.0,
        }
    }

    pub fn title<M>(mut self, title: impl IntoWidget<M>) -> Self {
        self.title = Some(title.into_widget());
        self
    }

    pub fn leading<M>(mut self, leading: impl IntoWidget<M>) -> Self {
        self.leading = Some(leading.into_widget());
        self
    }

    pub fn actions(mut self, actions: Vec<Widget>) -> Self {
        self.actions = actions;
        self
    }

    pub fn background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    pub fn foreground_color(mut self, color: Color) -> Self {
        self.foreground_color = Some(color);
        self
    }

    pub fn center_title(mut self, center: bool) -> Self {
        self.center_title = center;
        self
    }

    /// Whether to show a back button automatically when the navigator can pop.
    pub fn automatically_imply_leading(mut self, value: bool) -> Self {
        self.automatically_imply_leading = value;
        self
    }

    pub fn toolbar_height(mut self, height: f32) -> Self {
        self.toolbar_height = height;
        self
    }
}

impl Default for AppBar {
    fn default() -> Self {
        Self::new()
    }
}

impl StatelessWidget for AppBar {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        let bg = self.background_color.unwrap_or(theme.color_scheme.surface);
        let fg = self.foreground_color.unwrap_or(theme.color_scheme.on_surface);

        let leading = self.leading.clone().or_else(|| {
            let navigator = Navigator::maybe_of(context)?;
            if self.automatically_imply_leading && navigator.can_pop() {
                Some(
                    IconButton::new(Icon::new(Icons::ARROW_BACK))
                        .on_pressed(move || {
                            navigator.pop();
                        })
                        .into_widget(),
                )
            } else {
                None
            }
        });

        let mut row = Vec::new();
        if let Some(leading) = &leading {
            row.push(SizedBox::new().width(56.0).child(Align::new(Alignment::CENTER, leading.clone())).into_widget());
        }
        let title = self.title.clone().unwrap_or_else(|| SizedBox::shrink().into_widget());
        let title_align = if self.center_title { Alignment::CENTER } else { Alignment::CENTER_LEFT };
        let title_padding = EdgeInsets::only().left(if leading.is_some() { 0.0 } else { 16.0 }).right(16.0);
        row.push(
            Expanded::new(Padding::new(
                title_padding,
                Align::new(title_align, DefaultTextStyle::new(theme.text_theme.title_large.color(fg), title)),
            ))
            .into_widget(),
        );
        row.extend(self.actions.iter().cloned());
        if !self.actions.is_empty() {
            row.push(SizedBox::new().width(4.0).into_widget());
        }

        IconTheme::new(
            IconThemeData { color: Some(fg), size: Some(24.0) },
            Container::new()
                .color(bg)
                .padding(EdgeInsets::only().top(MediaQuery::padding_of(context).top))
                .child(SizedBox::new().height(self.toolbar_height).child(Row::new(row))),
        )
        .into_widget()
    }
}
