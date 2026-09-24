//! `<Alert />`: `relative w-full rounded-lg border px-4 py-3 text-sm`, with an
//! optional icon in the gutter and the description in muted text.

use crust::widgets::*;

use crate::card::spaced_column;
use crate::theme::Theme;

/// Which of the two alert looks to use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlertVariant {
    #[default]
    Default,
    /// `text-destructive`: the title, the icon and the description all turn red.
    Destructive,
}

/// A box that says something went wrong, or is about to.
///
/// ```no_run
/// use shadcn_ui::*;
///
/// # fn demo() -> Alert {
/// Alert::new()
///     .title("Your session has expired")
///     .description("Sign in again to carry on.")
///     .destructive()
/// # }
/// ```
pub struct Alert {
    title: Option<String>,
    description: Option<String>,
    icon: Option<IconData>,
    variant: AlertVariant,
}

impl Alert {
    pub fn new() -> Self {
        Alert { title: None, description: None, icon: None, variant: AlertVariant::default() }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The icon in the gutter to the left of the text.
    pub fn icon(mut self, icon: IconData) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn variant(mut self, variant: AlertVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn destructive(self) -> Self {
        self.variant(AlertVariant::Destructive)
    }
}

impl Default for Alert {
    fn default() -> Self {
        Alert::new()
    }
}

impl StatelessWidget for Alert {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        let c = theme.colors;
        let (foreground, muted) = match self.variant {
            AlertVariant::Default => (c.card_foreground, c.muted_foreground),
            // `text-destructive` and a description at 90% of it.
            AlertVariant::Destructive => (c.destructive, c.destructive.with_opacity(0.9)),
        };

        let mut lines: Vec<Widget> = Vec::new();
        if let Some(title) = &self.title {
            lines.push(
                Text::new(title.clone())
                    .style(
                        theme.font(TextStyle::new())
                            .font_size(theme.text.sm)
                            .font_weight(FontWeight::W500)
                            .color(foreground)
                            .height(1.0),
                    )
                    .into_widget(),
            );
        }
        if let Some(description) = &self.description {
            lines.push(
                Text::new(description.clone())
                    .style(theme.body().color(muted))
                    .into_widget(),
            );
        }
        // `gap-1` between the heading and the paragraph under it.
        let text = Column::new(spaced_column(lines, 4.0))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .main_axis_size(MainAxisSize::Min);

        let body: Widget = match self.icon {
            // `grid-cols-[calc(var(--spacing)*4)_1fr] gap-x-3`: a narrow gutter
            // for the icon, and the text taking what is left.
            Some(icon) => Row::new(children![
                Padding::new(EdgeInsets::only().top(1.0), Icon::new(icon).size(16.0).color(foreground)),
                SizedBox::new().width(12.0),
                Expanded::new(text),
            ])
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .into_widget(),
            None => text.into_widget(),
        };

        Semantics::new(
            Container::new()
                .padding(EdgeInsets::symmetric(12.0, 16.0))
                .decoration(
                    BoxDecoration::new()
                        .color(c.card)
                        .border(Border::all(
                            match self.variant {
                                AlertVariant::Default => c.border,
                                AlertVariant::Destructive => c.destructive.with_opacity(0.5),
                            },
                            1.0,
                        ))
                        .border_radius(BorderRadius::circular(theme.radius.lg)),
                )
                .child(body),
        )
        .role(SemanticsRole::Group)
        .merge()
        .into_widget()
    }
}
