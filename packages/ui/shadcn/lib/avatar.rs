//! `<Avatar />`: `relative flex size-8 shrink-0 overflow-hidden rounded-full`,
//! with a `bg-muted` fallback behind whatever image is still loading.

use crust::widgets::*;

use crate::theme::Theme;

/// `size-8`.
pub const AVATAR_SIZE: f32 = 32.0;

/// A round picture of someone, with initials behind it.
///
/// ```no_run
/// use shadcn_ui::*;
///
/// # fn demo() -> Avatar {
/// Avatar::new("AM").image("https://github.com/shadcn.png")
/// # }
/// ```
///
/// The fallback is what shows while the image loads and if it never does, so
/// an avatar with no image is simply initials in a circle.
pub struct Avatar {
    fallback: String,
    image: Option<Widget>,
    size: f32,
}

impl Avatar {
    /// The initials to show when there is no picture.
    pub fn new(fallback: impl Into<String>) -> Self {
        Avatar { fallback: fallback.into(), image: None, size: AVATAR_SIZE }
    }

    /// `<AvatarImage src="..." />`.
    pub fn image(mut self, url: impl Into<String>) -> Self {
        self.image = Some(Image::network(url.into()).fit(BoxFit::Cover).into_widget());
        self
    }

    /// An image from somewhere other than the network — an asset, a file.
    pub fn with<M>(mut self, image: impl IntoWidget<M>) -> Self {
        self.image = Some(image.into_widget());
        self
    }

    /// `size-8` by default; `size-12` and the rest are just numbers here.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

impl StatelessWidget for Avatar {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let theme = Theme::of(context);
        let c = theme.colors;
        // The initials sit behind the image, so they show through until it
        // arrives and stay if it never does.
        let initials = Text::new(self.fallback.clone()).style(
            theme.font(TextStyle::new())
                .font_size(self.size * 0.4)
                .font_weight(FontWeight::W500)
                .color(c.muted_foreground)
                .height(1.0),
        );
        let mut layers: Vec<Widget> = vec![Center::new(initials).into_widget()];
        if let Some(image) = &self.image {
            layers.push(SizedBox::expand().child(image.clone()).into_widget());
        }

        Semantics::new(
            ClipRRect::new(
                Container::new()
                    .width(self.size)
                    .height(self.size)
                    .decoration(
                        BoxDecoration::new().color(c.muted).border_radius(BorderRadius::circular(self.size / 2.0)),
                    )
                    .child(Stack::new(layers).fit(StackFit::Expand)),
            )
            .border_radius(BorderRadius::circular(self.size / 2.0)),
        )
        .role(SemanticsRole::Image)
        .label(self.fallback.clone())
        .into_widget()
    }
}
