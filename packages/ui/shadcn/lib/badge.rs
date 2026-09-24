//! `<Badge />`: `inline-flex items-center rounded-md border px-2 py-0.5
//! text-xs font-medium w-fit`.

use crust::widgets::*;

use crate::theme::Theme;

/// How tall a badge is: `text-xs` carries a 16-pixel line box in Tailwind, and
/// `py-0.5` and the border add two and one either side of it.
pub const BADGE_HEIGHT: f32 = 22.0;

/// Which of the four badge looks to use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeVariant {
    /// Filled in the primary colour.
    #[default]
    Default,
    Secondary,
    Destructive,
    /// The page colour with only the text showing — no fill, no border colour
    /// beyond the default one.
    Outline,
}

/// A small label: a status, a count, a tag.
///
/// ```no_run
/// use shadcn_ui::*;
///
/// # fn demo() -> Badge {
/// Badge::new("Paid").secondary()
/// # }
/// ```
pub struct Badge {
    text: String,
    variant: BadgeVariant,
    leading: Option<Widget>,
}

impl Badge {
    pub fn new(text: impl Into<String>) -> Self {
        Badge { text: text.into(), variant: BadgeVariant::default(), leading: None }
    }

    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn secondary(self) -> Self {
        self.variant(BadgeVariant::Secondary)
    }

    pub fn destructive(self) -> Self {
        self.variant(BadgeVariant::Destructive)
    }

    pub fn outline(self) -> Self {
        self.variant(BadgeVariant::Outline)
    }

    /// An icon before the text, `gap-1` away from it.
    pub fn leading<M>(mut self, widget: impl IntoWidget<M>) -> Self {
        self.leading = Some(widget.into_widget());
        self
    }
}

impl StatelessWidget for Badge {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        let c = theme.colors;
        // `border-transparent` on the filled variants: only the outline one
        // shows a line.
        let (background, foreground, border) = match self.variant {
            BadgeVariant::Default => (c.primary, c.primary_foreground, Colors::TRANSPARENT),
            BadgeVariant::Secondary => (c.secondary, c.secondary_foreground, Colors::TRANSPARENT),
            BadgeVariant::Destructive => (c.destructive, c.destructive_foreground, Colors::TRANSPARENT),
            BadgeVariant::Outline => (Colors::TRANSPARENT, c.foreground, c.border),
        };
        let style = theme.font(TextStyle::new())
            .font_size(theme.text.xs)
            .font_weight(FontWeight::W500)
            .color(foreground)
            .height(1.0);

        let label = Text::new(self.text.clone()).style(style);
        let content: Widget = match &self.leading {
            Some(leading) => Row::new(children![
                IconTheme::new(IconThemeData { size: Some(12.0), color: Some(foreground) }, leading.clone()),
                SizedBox::new().width(4.0),
                label,
            ])
            .main_axis_size(MainAxisSize::Min)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .into_widget(),
            None => label.into_widget(),
        };

        // `w-fit`: a badge is as wide as what is in it, so the row around it
        // has to stop the column stretching it. The height is fixed rather
        // than grown from the label, so the room above the text is the room
        // below it — a box that hugs a line of type is never centred on the
        // ink, because a font reserves more room under the baseline for
        // descenders than a capital needs above it.
        Align::new(
            Alignment::CENTER_LEFT,
            Container::new()
                .height(BADGE_HEIGHT)
                .padding(EdgeInsets::symmetric(0.0, 8.0))
                .decoration(
                    BoxDecoration::new()
                        .color(background)
                        .border(Border::all(border, 1.0))
                        .border_radius(BorderRadius::circular(theme.radius.md)),
                )
                .child(Align::new(Alignment::CENTER, content).width_factor(1.0)),
        )
        .width_factor(1.0)
        .height_factor(1.0)
        .into_widget()
    }
}
