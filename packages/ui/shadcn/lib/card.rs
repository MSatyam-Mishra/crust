//! `<Card />` and the pieces that go in one.
//!
//! `flex flex-col gap-6 rounded-xl border bg-card py-6 text-card-foreground
//! shadow-sm`, with every section padded `px-6`.
//!
//! ```no_run
//! use shadcn_ui::*;
//!
//! # fn demo() -> Widget {
//! Card::new(children![
//!     CardHeader::new().title("Login").description("Enter your email to sign in."),
//!     CardContent::new(children![Input::new().label("Email")]),
//!     CardFooter::new(children![Button::new("Sign in").block()]).stretch(),
//! ])
//! .into_widget()
//! # }
//! ```

use crust::widgets::*;

use crate::theme::Theme;

/// `px-6` on every section of a card.
pub const CARD_PADDING: f32 = 24.0;
/// `gap-6` between them, and `py-6` above and below.
pub const CARD_GAP: f32 = 24.0;

/// Puts `gap` between each pair of widgets in a column.
pub(crate) fn spaced_column(children: Vec<Widget>, gap: f32) -> Vec<Widget> {
    let mut out = Vec::with_capacity(children.len() * 2);
    for child in children {
        if !out.is_empty() {
            out.push(SizedBox::new().height(gap).into_widget());
        }
        out.push(child);
    }
    out
}

/// The same, across a row.
pub(crate) fn spaced_row(children: Vec<Widget>, gap: f32) -> Vec<Widget> {
    let mut out = Vec::with_capacity(children.len() * 2);
    for child in children {
        if !out.is_empty() {
            out.push(SizedBox::new().width(gap).into_widget());
        }
        out.push(child);
    }
    out
}

/// A shadcn card.
pub struct Card {
    children: Vec<Widget>,
    width: Option<f32>,
}

impl Card {
    pub fn new(children: Vec<Widget>) -> Self {
        Card { children, width: None }
    }

    /// `w-[350px]` and friends: a card that does not fill its column.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
}

impl StatelessWidget for Card {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        let c = theme.colors;
        let column = Column::new(spaced_column(self.children.clone(), CARD_GAP))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .main_axis_size(MainAxisSize::Min);
        let surface = Container::new()
            .padding(EdgeInsets::symmetric(CARD_GAP, 0.0))
            .decoration(
                BoxDecoration::new()
                    .color(c.card)
                    .border(Border::all(c.border, 1.0))
                    .border_radius(BorderRadius::circular(theme.radius.xl))
                    // `shadow-sm`: a hint of one, not a drop shadow.
                    .box_shadow(vec![BoxShadow::new(Colors::BLACK.with_opacity(if theme.dark { 0.4 } else { 0.06 }), 2.0)]),
            )
            .child(DefaultTextStyle::new(theme.body().color(c.card_foreground), column));

        let card: Widget = match self.width {
            Some(width) => SizedBox::new().width(width).child(surface).into_widget(),
            None => surface.into_widget(),
        };
        Semantics::new(card).role(SemanticsRole::Group).into_widget()
    }
}

/// `<CardHeader />`: a title, an optional description, and anything else.
pub struct CardHeader {
    title: Option<String>,
    description: Option<String>,
    action: Option<Widget>,
    children: Vec<Widget>,
}

impl CardHeader {
    pub fn new() -> Self {
        CardHeader { title: None, description: None, action: None, children: Vec::new() }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// `<CardAction />`: a button or a link at the right of the header.
    pub fn action<M>(mut self, action: impl IntoWidget<M>) -> Self {
        self.action = Some(action.into_widget());
        self
    }

    /// Anything below the title and description.
    pub fn children(mut self, children: Vec<Widget>) -> Self {
        self.children = children;
        self
    }
}

impl Default for CardHeader {
    fn default() -> Self {
        CardHeader::new()
    }
}

impl StatelessWidget for CardHeader {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let mut column: Vec<Widget> = Vec::new();
        if let Some(title) = &self.title {
            column.push(CardTitle::new(title.clone()).into_widget());
        }
        if let Some(description) = &self.description {
            column.push(CardDescription::new(description.clone()).into_widget());
        }
        column.extend(self.children.iter().cloned());
        // `gap-1.5` between the title and what explains it.
        let text = Column::new(spaced_column(column, 6.0))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .main_axis_size(MainAxisSize::Min);

        let row: Widget = match &self.action {
            Some(action) => Row::new(children![Expanded::new(text), action.clone()])
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .into_widget(),
            None => text.into_widget(),
        };
        Padding::new(EdgeInsets::symmetric(0.0, CARD_PADDING), row).into_widget()
    }
}

/// `<CardTitle />`: `leading-none font-semibold`.
pub struct CardTitle {
    text: String,
}

impl CardTitle {
    pub fn new(text: impl Into<String>) -> Self {
        CardTitle { text: text.into() }
    }
}

impl StatelessWidget for CardTitle {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        Semantics::new(
            Text::new(self.text.clone()).style(
                theme.font(TextStyle::new())
                    .font_size(theme.text.base)
                    .font_weight(FontWeight::W600)
                    .color(theme.colors.card_foreground)
                    .height(1.0),
            ),
        )
        .role(SemanticsRole::Header)
        .into_widget()
    }
}

/// `<CardDescription />`: `text-sm text-muted-foreground`.
pub struct CardDescription {
    text: String,
}

impl CardDescription {
    pub fn new(text: impl Into<String>) -> Self {
        CardDescription { text: text.into() }
    }
}

impl StatelessWidget for CardDescription {
    fn build(&self, context: &mut BuildContext) -> Widget {
        Text::new(self.text.clone()).style(Theme::of(context).muted()).into_widget()
    }
}

/// `<CardContent />`: the body, padded `px-6`.
pub struct CardContent {
    children: Vec<Widget>,
    gap: f32,
}

impl CardContent {
    pub fn new(children: Vec<Widget>) -> Self {
        // `grid gap-6` is what shadcn's form cards use inside the body.
        CardContent { children, gap: CARD_GAP }
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
}

impl StatelessWidget for CardContent {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        Padding::new(
            EdgeInsets::symmetric(0.0, CARD_PADDING),
            Column::new(spaced_column(self.children.clone(), self.gap))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .main_axis_size(MainAxisSize::Min),
        )
        .into_widget()
    }
}

/// `<CardFooter />`: `flex items-center px-6`.
pub struct CardFooter {
    children: Vec<Widget>,
    alignment: MainAxisAlignment,
    stretch: bool,
}

impl CardFooter {
    pub fn new(children: Vec<Widget>) -> Self {
        CardFooter { children, alignment: MainAxisAlignment::Start, stretch: false }
    }

    pub fn alignment(mut self, alignment: MainAxisAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// `justify-between`, for a cancel on the left and a confirm on the right.
    pub fn between(self) -> Self {
        self.alignment(MainAxisAlignment::SpaceBetween)
    }

    /// Shares the width between the children, so a single `w-full` button
    /// fills the footer the way it does in shadcn's login card.
    pub fn stretch(mut self) -> Self {
        self.stretch = true;
        self
    }
}

impl StatelessWidget for CardFooter {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let children: Vec<Widget> = if self.stretch {
            self.children.iter().map(|c| Expanded::new(c.clone()).into_widget()).collect()
        } else {
            self.children.clone()
        };
        Padding::new(
            EdgeInsets::symmetric(0.0, CARD_PADDING),
            Row::new(spaced_row(children, 8.0))
                .main_axis_alignment(self.alignment)
                .cross_axis_alignment(CrossAxisAlignment::Center),
        )
        .into_widget()
    }
}
