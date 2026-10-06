//! SwiftUI-style views and modifiers, rendered by Crust's engine.
//!
//! `use crust::swiftui::*;` gives you `VStack`, `HStack`, `ZStack`, `List`, `Section`,
//! `NavigationStack`, `NavigationLink`, `Button`, `Toggle`, `TextField`, `Image(systemName:)`,
//! `Label`, shapes, and the [`View`] modifiers (`.padding()`, `.font()`, `.frame()`, …).
//! Use them directly from Rust, or write real SwiftUI syntax with the `swift!` macro.

use std::cell::RefCell;
use std::rc::Rc;

use crate::material::{MaterialApp, MaterialPageRoute, Navigator, Theme, ThemeData};

pub use crate::widgets::*;

// ---------------------------------------------------------------------------
// Values: colors, fonts, alignment, edges
// ---------------------------------------------------------------------------

/// The iOS system palette (`Color.blue` in SwiftUI).
pub struct SwiftColors;

impl SwiftColors {
    pub const RED: Color = Color(0xFFFF_3B30);
    pub const ORANGE: Color = Color(0xFFFF_9500);
    pub const YELLOW: Color = Color(0xFFFF_CC00);
    pub const GREEN: Color = Color(0xFF34_C759);
    pub const MINT: Color = Color(0xFF00_C7BE);
    pub const TEAL: Color = Color(0xFF30_B0C7);
    pub const CYAN: Color = Color(0xFF32_ADE6);
    pub const BLUE: Color = Color(0xFF00_7AFF);
    pub const INDIGO: Color = Color(0xFF58_56D6);
    pub const PURPLE: Color = Color(0xFFAF_52DE);
    pub const PINK: Color = Color(0xFFFF_2D55);
    pub const BROWN: Color = Color(0xFFA2_845E);
    pub const GRAY: Color = Color(0xFF8E_8E93);
    pub const BLACK: Color = Color(0xFF00_0000);
    pub const WHITE: Color = Color(0xFFFF_FFFF);
    pub const CLEAR: Color = Color(0x0000_0000);
    pub const PRIMARY: Color = Color(0xFF00_0000);
    pub const SECONDARY: Color = Color(0x993C_3C43);
    pub const ACCENT_COLOR: Color = Color(0xFF00_7AFF);
    pub(crate) const SEPARATOR: Color = Color(0xFFC6_C6C8);
    pub(crate) const GROUPED_BACKGROUND: Color = Color(0xFFF2_F2F7);
}

/// A text style, like SwiftUI's `Font` (`.largeTitle`, `.headline`, `.system(size:)`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Font {
    pub size: f32,
    pub weight: FontWeight,
    pub family: Option<FontFamily>,
    pub italic: bool,
}

impl Font {
    pub const LARGE_TITLE: Font = Font::new(34.0, FontWeight::W400);
    pub const TITLE: Font = Font::new(28.0, FontWeight::W400);
    pub const TITLE2: Font = Font::new(22.0, FontWeight::W400);
    pub const TITLE3: Font = Font::new(20.0, FontWeight::W400);
    pub const HEADLINE: Font = Font::new(17.0, FontWeight::SEMIBOLD);
    pub const SUBHEADLINE: Font = Font::new(15.0, FontWeight::W400);
    pub const BODY: Font = Font::new(17.0, FontWeight::W400);
    pub const CALLOUT: Font = Font::new(16.0, FontWeight::W400);
    pub const FOOTNOTE: Font = Font::new(13.0, FontWeight::W400);
    pub const CAPTION: Font = Font::new(12.0, FontWeight::W400);
    pub const CAPTION2: Font = Font::new(11.0, FontWeight::W400);

    pub const fn new(size: f32, weight: FontWeight) -> Font {
        Font { size, weight, family: None, italic: false }
    }

    /// `.custom("Pacifico", size: 24)`: a family from `crust: fonts:` in crust.yaml.
    pub fn custom(family: &str) -> Font {
        let mut f = Font::new(17.0, FontWeight::W400);
        f.family = Some(FontFamily::new(family));
        f
    }

    pub const fn size(mut self, size: f32) -> Font {
        self.size = size;
        self
    }

    pub const fn italic(mut self) -> Font {
        self.italic = true;
        self
    }

    /// `.system(size: 20)`.
    pub const fn system(size: f32) -> Font {
        Font::new(size, FontWeight::W400)
    }

    pub const fn weight(mut self, weight: FontWeight) -> Font {
        self.weight = weight;
        self
    }

    pub const fn bold(self) -> Font {
        self.weight(FontWeight::BOLD)
    }

    fn style(self) -> TextStyle {
        let mut s = TextStyle::new().font_size(self.size).font_weight(self.weight);
        if let Some(f) = self.family {
            s = s.font_family(f);
        }
        if self.italic {
            s = s.font_style(FontStyle::Italic);
        }
        s
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HorizontalAlignment {
    Leading,
    #[default]
    Center,
    Trailing,
}

impl HorizontalAlignment {
    pub const LEADING: Self = Self::Leading;
    pub const CENTER: Self = Self::Center;
    pub const TRAILING: Self = Self::Trailing;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VerticalAlignment {
    Top,
    #[default]
    Center,
    Bottom,
}

impl VerticalAlignment {
    pub const TOP: Self = Self::Top;
    pub const CENTER: Self = Self::Center;
    pub const BOTTOM: Self = Self::Bottom;
    pub const FIRST_TEXT_BASELINE: Self = Self::Center;
    pub const LAST_TEXT_BASELINE: Self = Self::Center;
}

/// A set of edges for `.padding(.horizontal, 8)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub top: bool,
    pub leading: bool,
    pub bottom: bool,
    pub trailing: bool,
}

impl Edge {
    pub const ALL: Edge = Edge { top: true, leading: true, bottom: true, trailing: true };
    pub const HORIZONTAL: Edge = Edge { top: false, leading: true, bottom: false, trailing: true };
    pub const VERTICAL: Edge = Edge { top: true, leading: false, bottom: true, trailing: false };
    pub const TOP: Edge = Edge { top: true, leading: false, bottom: false, trailing: false };
    pub const BOTTOM: Edge = Edge { top: false, leading: false, bottom: true, trailing: false };
    pub const LEADING: Edge = Edge { top: false, leading: true, bottom: false, trailing: false };
    pub const TRAILING: Edge = Edge { top: false, leading: false, bottom: false, trailing: true };

    fn insets(self, amount: f32) -> EdgeInsets {
        let v = |on: bool| if on { amount } else { 0.0 };
        EdgeInsets::from_ltrb(v(self.leading), v(self.top), v(self.trailing), v(self.bottom))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwiftButtonStyle {
    #[default]
    Automatic,
    Bordered,
    BorderedProminent,
    Borderless,
    Plain,
}

impl SwiftButtonStyle {
    pub const AUTOMATIC: Self = Self::Automatic;
    pub const BORDERED: Self = Self::Bordered;
    pub const BORDERED_PROMINENT: Self = Self::BorderedProminent;
    pub const BORDERLESS: Self = Self::Borderless;
    pub const PLAIN: Self = Self::Plain;
}

/// `.frame(width:height:minWidth:maxWidth:...alignment:)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    width: Option<f32>,
    height: Option<f32>,
    min_width: Option<f32>,
    max_width: Option<f32>,
    min_height: Option<f32>,
    max_height: Option<f32>,
    alignment: Alignment,
}

impl Frame {
    pub fn new() -> Self {
        Frame {
            width: None,
            height: None,
            min_width: None,
            max_width: None,
            min_height: None,
            max_height: None,
            alignment: Alignment::CENTER,
        }
    }
    pub fn width(mut self, v: f32) -> Self {
        self.width = Some(v);
        self
    }
    pub fn height(mut self, v: f32) -> Self {
        self.height = Some(v);
        self
    }
    pub fn min_width(mut self, v: f32) -> Self {
        self.min_width = Some(v);
        self
    }
    pub fn max_width(mut self, v: f32) -> Self {
        self.max_width = Some(v);
        self
    }
    pub fn min_height(mut self, v: f32) -> Self {
        self.min_height = Some(v);
        self
    }
    pub fn max_height(mut self, v: f32) -> Self {
        self.max_height = Some(v);
        self
    }
    pub fn alignment(mut self, a: Alignment) -> Self {
        self.alignment = a;
        self
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
    }
}

/// A two-way connection to a piece of state (`$self.name` in `swift!`).
pub struct Binding<T> {
    value: T,
    set: Rc<dyn Fn(T)>,
}

impl<T: Clone> Clone for Binding<T> {
    fn clone(&self) -> Self {
        Binding { value: self.value.clone(), set: self.set.clone() }
    }
}

impl<T: Clone + 'static> Binding<T> {
    pub fn new(value: T, set: impl Fn(T) + 'static) -> Self {
        Binding { value, set: Rc::new(set) }
    }

    /// A binding that ignores writes.
    pub fn constant(value: T) -> Self {
        Binding { value, set: Rc::new(|_| {}) }
    }

    pub fn get(&self) -> T {
        self.value.clone()
    }

    pub fn set(&self, value: T) {
        (self.set)(value)
    }
}

/// Swift's `Bool.toggle()`.
pub trait SwiftBoolExt {
    fn toggle(&mut self);
}

impl SwiftBoolExt for bool {
    fn toggle(&mut self) {
        *self = !*self;
    }
}

// ---------------------------------------------------------------------------
// Modifiers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct ButtonStyleEnv(SwiftButtonStyle);
struct InList;

/// SwiftUI view modifiers, available on every widget.
pub trait View<M>: IntoWidget<M> + Sized {
    /// `.padding(16)` on all edges.
    fn padding(self, amount: f32) -> Widget {
        Padding::new(EdgeInsets::all(amount), self).into_widget()
    }

    /// `.padding(.horizontal, 8)`.
    fn padding_edges(self, edges: Edge, amount: f32) -> Widget {
        Padding::new(edges.insets(amount), self).into_widget()
    }

    fn frame(self, frame: Frame) -> Widget {
        let wide = frame.width.is_some() || frame.max_width.is_some() || frame.min_width.is_some();
        let tall = frame.height.is_some() || frame.max_height.is_some() || frame.min_height.is_some();
        let constraints = BoxConstraints::new(
            frame.width.or(frame.min_width).unwrap_or(0.0),
            frame.width.or(frame.max_width).unwrap_or(f32::INFINITY),
            frame.height.or(frame.min_height).unwrap_or(0.0),
            frame.height.or(frame.max_height).unwrap_or(f32::INFINITY),
        );
        let mut align = Align::new(frame.alignment, self);
        if !wide {
            align = align.width_factor(1.0);
        }
        if !tall {
            align = align.height_factor(1.0);
        }
        ConstrainedBox::new(constraints, align).into_widget()
    }

    fn font(self, font: Font) -> Widget {
        let style = font.style();
        IconTheme::new(IconThemeData { color: None, size: Some(font.size * 1.1) }, DefaultTextStyle::new(style, self))
            .into_widget()
    }

    fn font_weight(self, weight: FontWeight) -> Widget {
        DefaultTextStyle::new(TextStyle::new().font_weight(weight), self).into_widget()
    }

    fn bold(self) -> Widget {
        self.font_weight(FontWeight::BOLD)
    }

    fn italic(self) -> Widget {
        DefaultTextStyle::new(TextStyle::new().font_style(FontStyle::Italic), self).into_widget()
    }

    fn underline(self) -> Widget {
        DefaultTextStyle::new(TextStyle::new().decoration(TextDecoration::UNDERLINE), self).into_widget()
    }

    fn strikethrough(self) -> Widget {
        DefaultTextStyle::new(TextStyle::new().decoration(TextDecoration::LINE_THROUGH), self).into_widget()
    }

    /// Extra space between letters (`.kerning(2)` / `.tracking(2)`).
    fn kerning(self, amount: f32) -> Widget {
        DefaultTextStyle::new(TextStyle::new().letter_spacing(amount), self).into_widget()
    }

    fn tracking(self, amount: f32) -> Widget {
        self.kerning(amount)
    }

    fn foreground_color(self, color: Color) -> Widget {
        IconTheme::new(IconThemeData { color: Some(color), size: None }, DefaultTextStyle::new(TextStyle::new().color(color), self))
            .into_widget()
    }

    fn foreground_style(self, color: Color) -> Widget {
        self.foreground_color(color)
    }

    fn background(self, color: Color) -> Widget {
        ColoredBox::new(color, self).into_widget()
    }

    fn corner_radius(self, radius: f32) -> Widget {
        ClipRRect::new(self).border_radius(BorderRadius::circular(radius)).into_widget()
    }

    fn border(self, color: Color, width: f32) -> Widget {
        DecoratedBox::new(BoxDecoration::new().border(Border::all(color, width)), self)
            .position(crate::widgets::DecorationPosition::Foreground)
            .into_widget()
    }

    fn shadow(self, radius: f32) -> Widget {
        DecoratedBox::new(BoxDecoration::new().box_shadow(vec![BoxShadow::new(Color(0x33000000), radius)]), self)
            .into_widget()
    }

    fn opacity(self, opacity: f32) -> Widget {
        Opacity::new(opacity, self).into_widget()
    }

    fn on_tap_gesture(self, action: impl Fn() + 'static) -> Widget {
        let g = GestureDetector::new(self).behavior(HitTestBehavior::Opaque).on_tap(action);
        MouseRegion::new(g).cursor(MouseCursor::Click).into_widget()
    }

    fn disabled(self, disabled: bool) -> Widget {
        if disabled {
            Opacity::new(0.4, IgnorePointer::new(self)).into_widget()
        } else {
            self.into_widget()
        }
    }

    /// Sets the title shown by the enclosing [`NavigationStack`].
    fn navigation_title(self, title: impl Into<String>) -> Widget {
        NavTitle { title: title.into(), child: self.into_widget() }.into_widget()
    }

    /// Changes the accent color for this subtree.
    fn tint(self, color: Color) -> Widget {
        let child = self.into_widget();
        crate::widgets::Builder::new(move |context| {
            let mut theme = (*Theme::of(context)).clone();
            theme.color_scheme.primary = color;
            theme.primary_color = color;
            Theme::new(theme, child.clone())
        })
        .into_widget()
    }

    fn button_style(self, style: SwiftButtonStyle) -> Widget {
        Provider::new(ButtonStyleEnv(style), self).into_widget()
    }
}

impl<M, T: IntoWidget<M>> View<M> for T {}

// ---------------------------------------------------------------------------
// Stacks and containers
// ---------------------------------------------------------------------------

/// A vertical stack: `VStack::new(children![...]).spacing(12.0)`.
pub struct VStack {
    alignment: HorizontalAlignment,
    spacing: f32,
    children: Vec<Widget>,
}

impl VStack {
    pub fn new(children: Vec<Widget>) -> Self {
        VStack { alignment: HorizontalAlignment::Center, spacing: 8.0, children }
    }
    pub fn alignment(mut self, a: HorizontalAlignment) -> Self {
        self.alignment = a;
        self
    }
    pub fn spacing(mut self, s: f32) -> Self {
        self.spacing = s;
        self
    }
}

impl StatelessWidget for VStack {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let cross = match self.alignment {
            HorizontalAlignment::Leading => CrossAxisAlignment::Start,
            HorizontalAlignment::Center => CrossAxisAlignment::Center,
            HorizontalAlignment::Trailing => CrossAxisAlignment::End,
        };
        Column::new(self.children.clone())
            .cross_axis_alignment(cross)
            .main_axis_size(MainAxisSize::Min)
            .spacing(self.spacing)
            .into_widget()
    }
}

/// A horizontal stack.
pub struct HStack {
    alignment: VerticalAlignment,
    spacing: f32,
    children: Vec<Widget>,
}

impl HStack {
    pub fn new(children: Vec<Widget>) -> Self {
        HStack { alignment: VerticalAlignment::Center, spacing: 8.0, children }
    }
    pub fn alignment(mut self, a: VerticalAlignment) -> Self {
        self.alignment = a;
        self
    }
    pub fn spacing(mut self, s: f32) -> Self {
        self.spacing = s;
        self
    }
}

impl StatelessWidget for HStack {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let cross = match self.alignment {
            VerticalAlignment::Top => CrossAxisAlignment::Start,
            VerticalAlignment::Center => CrossAxisAlignment::Center,
            VerticalAlignment::Bottom => CrossAxisAlignment::End,
        };
        Row::new(self.children.clone())
            .cross_axis_alignment(cross)
            .main_axis_size(MainAxisSize::Min)
            .spacing(self.spacing)
            .into_widget()
    }
}

/// Overlays children, centered by default.
pub struct ZStack {
    alignment: Alignment,
    children: Vec<Widget>,
}

impl ZStack {
    pub fn new(children: Vec<Widget>) -> Self {
        ZStack { alignment: Alignment::CENTER, children }
    }
    pub fn alignment(mut self, a: Alignment) -> Self {
        self.alignment = a;
        self
    }
}

impl StatelessWidget for ZStack {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        Stack::new(self.children.clone()).alignment(self.alignment).into_widget()
    }
}

/// Groups views without adding layout (they are stacked vertically).
pub struct Group {
    children: Vec<Widget>,
}

impl Group {
    pub fn new(children: Vec<Widget>) -> Self {
        Group { children }
    }
}

impl StatelessWidget for Group {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        Column::new(self.children.clone()).main_axis_size(MainAxisSize::Min).into_widget()
    }
}

/// A scrollable stack of views.
pub struct ScrollView {
    axis: Axis,
    children: Vec<Widget>,
}

impl ScrollView {
    pub fn new(children: Vec<Widget>) -> Self {
        ScrollView { axis: Axis::Vertical, children }
    }
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }
}

impl StatelessWidget for ScrollView {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let content = Flex::new(self.axis, self.children.clone()).main_axis_size(MainAxisSize::Min).spacing(8.0);
        SingleChildScrollView::new(content).scroll_direction(self.axis).into_widget()
    }
}

/// `ForEach(items) { item in ... }` in plain Rust.
pub fn for_each<I, F, W, M>(items: I, f: F) -> Vec<Widget>
where
    I: IntoIterator,
    F: FnMut(I::Item) -> W,
    W: IntoWidget<M>,
{
    items.into_iter().map(f).map(IntoWidget::into_widget).collect()
}

// ---------------------------------------------------------------------------
// List / Section
// ---------------------------------------------------------------------------

/// An inset-grouped list, like iOS Settings.
pub struct List {
    children: Vec<Widget>,
}

impl List {
    pub fn new(children: Vec<Widget>) -> Self {
        List { children }
    }
}

/// A titled group of rows inside a [`List`].
pub struct Section {
    header: Option<String>,
    footer: Option<String>,
    children: Vec<Widget>,
}

impl Section {
    pub fn new(children: Vec<Widget>) -> Self {
        Section { header: None, footer: None, children }
    }
    pub fn header(mut self, header: impl Into<String>) -> Self {
        self.header = Some(header.into());
        self
    }
    pub fn footer(mut self, footer: impl Into<String>) -> Self {
        self.footer = Some(footer.into());
        self
    }
}

impl StatelessWidget for Section {
    /// Outside a `List`, a section just stacks its rows.
    fn build(&self, _context: &mut BuildContext) -> Widget {
        VStack::new(self.children.clone()).into_widget()
    }
}

fn list_card(rows: &[Widget]) -> Widget {
    let mut items = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        if i > 0 {
            items.push(
                Padding::new(EdgeInsets::only().left(16.0), SizedBox::new().height(0.5).child(ColoredBox::new(SwiftColors::SEPARATOR, SizedBox::expand())))
                    .into_widget(),
            );
        }
        items.push(
            ConstrainedBox::new(
                BoxConstraints::new(0.0, f32::INFINITY, 44.0, f32::INFINITY),
                Padding::new(EdgeInsets::symmetric(11.0, 16.0), Align::new(Alignment::CENTER_LEFT, row.clone()).height_factor(1.0)),
            )
            .into_widget(),
        );
    }
    DecoratedBox::new(
        BoxDecoration::new().color(SwiftColors::WHITE).border_radius(BorderRadius::circular(10.0)),
        ClipRRect::new(Column::new(items).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min))
            .border_radius(BorderRadius::circular(10.0)),
    )
    .into_widget()
}

fn caption(text: &str, top: f32) -> Widget {
    Padding::new(
        EdgeInsets::only().left(16.0).top(top).bottom(6.0),
        Text::new(text.to_uppercase()).style(TextStyle::new().font_size(13.0).color(SwiftColors::SECONDARY)),
    )
    .into_widget()
}

impl StatelessWidget for List {
    fn build(&self, context: &mut BuildContext) -> Widget {
        if let Some(slot) = context.read::<NavSlot>() {
            slot.grouped.set(true);
        }
        let mut blocks = Vec::new();
        let mut pending: Vec<Widget> = Vec::new();
        for child in &self.children {
            if let Some(section) = child.downcast_ref::<Section>() {
                if !pending.is_empty() {
                    blocks.push(list_card(&std::mem::take(&mut pending)));
                }
                if let Some(h) = &section.header {
                    blocks.push(caption(h, 16.0));
                }
                blocks.push(list_card(&section.children));
                if let Some(f) = &section.footer {
                    blocks.push(
                        Padding::new(
                            EdgeInsets::only().left(16.0).top(6.0),
                            Text::new(f.clone()).style(TextStyle::new().font_size(13.0).color(SwiftColors::SECONDARY)),
                        )
                        .into_widget(),
                    );
                }
            } else {
                pending.push(child.clone());
            }
        }
        if !pending.is_empty() {
            blocks.push(list_card(&pending));
        }
        let content = Padding::new(
            EdgeInsets::from_ltrb(16.0, 8.0, 16.0, 24.0),
            Column::new(blocks).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min).spacing(8.0),
        );
        Provider::new(
            InList,
            ColoredBox::new(SwiftColors::GROUPED_BACKGROUND, SizedBox::expand().child(SingleChildScrollView::new(content))),
        )
        .into_widget()
    }
}

// ---------------------------------------------------------------------------
// Buttons, links, toggles
// ---------------------------------------------------------------------------

/// Dims its child while pressed, like iOS buttons.
struct Pressable {
    child: Widget,
    on_tap: Option<VoidCallback>,
}

#[derive(Default)]
struct PressableState {
    pressed: bool,
}

impl StatefulWidget for Pressable {
    type State = PressableState;
    fn create_state(&self) -> PressableState {
        PressableState::default()
    }
}

impl State for PressableState {
    type Widget = Pressable;
    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        let Some(on_tap) = widget.on_tap.clone() else { return widget.child.clone() };
        let gesture = GestureDetector::new(Opacity::new(if self.pressed { 0.35 } else { 1.0 }, widget.child.clone()))
            .behavior(HitTestBehavior::Opaque)
            .on_tap_down(context.set_state(|s| s.pressed = true))
            .on_tap_up(context.set_state(|s| s.pressed = false))
            .on_tap_cancel(context.set_state(|s| s.pressed = false))
            .on_tap(move || on_tap());
        MouseRegion::new(gesture).cursor(MouseCursor::Click).into_widget()
    }
}

/// `Button("Title") { action }`.
pub struct Button {
    label: Widget,
    action: VoidCallback,
}

impl Button {
    pub fn new<M>(label: impl IntoWidget<M>, action: impl Fn() + 'static) -> Self {
        Button { label: label.into_widget(), action: Rc::new(action) }
    }

    pub fn text(title: impl Into<String>, action: impl Fn() + 'static) -> Self {
        Self::new(Text::new(title), action)
    }
}

impl StatelessWidget for Button {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let accent = Theme::of(context).color_scheme.primary;
        let style = context.read::<ButtonStyleEnv>().map(|s| s.0).unwrap_or_default();
        let (fg, bg) = match style {
            SwiftButtonStyle::Automatic | SwiftButtonStyle::Borderless => (accent, None),
            SwiftButtonStyle::Plain => (SwiftColors::PRIMARY, None),
            SwiftButtonStyle::Bordered => (accent, Some(accent.with_opacity(0.15))),
            SwiftButtonStyle::BorderedProminent => (SwiftColors::WHITE, Some(accent)),
        };
        let mut content = self.label.clone().foreground_color(fg);
        if let Some(bg) = bg {
            content = DecoratedBox::new(
                BoxDecoration::new().color(bg).border_radius(BorderRadius::circular(8.0)),
                Padding::new(EdgeInsets::symmetric(7.0, 14.0), content),
            )
            .into_widget();
        }
        let action = self.action.clone();
        Pressable { child: content, on_tap: Some(action) }.into_widget()
    }
}

/// Pushes `destination` when tapped (inside a `NavigationStack`).
pub struct NavigationLink {
    label: Widget,
    destination: Widget,
}

impl NavigationLink {
    pub fn new<M1, M2>(label: impl IntoWidget<M1>, destination: impl IntoWidget<M2>) -> Self {
        NavigationLink { label: label.into_widget(), destination: destination.into_widget() }
    }

    pub fn text<M>(title: impl Into<String>, destination: impl IntoWidget<M>) -> Self {
        Self::new(Text::new(title), destination)
    }
}

impl StatelessWidget for NavigationLink {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let in_list = context.read::<InList>().is_some();
        let accent = Theme::of(context).color_scheme.primary;
        let content = if in_list {
            Row::new(vec![
                Expanded::new(self.label.clone()).into_widget(),
                Icon::new(Icons::CHEVRON_RIGHT).size(18.0).color(SwiftColors::GRAY).into_widget(),
            ])
            .into_widget()
        } else {
            self.label.clone().foreground_color(accent)
        };
        let navigator = Navigator::maybe_of(context);
        let destination = self.destination.clone();
        let on_tap: Option<VoidCallback> = navigator.map(|nav| {
            Rc::new(move || {
                let dest = destination.clone();
                nav.push(MaterialPageRoute::new(move |_| NavigationStack::new(dest.clone())));
            }) as VoidCallback
        });
        Pressable { child: content, on_tap }.into_widget()
    }
}

/// An iOS-style switch with a label: `Toggle("Wi-Fi", isOn: $self.wifi)`.
pub struct Toggle {
    label: Widget,
    is_on: Binding<bool>,
}

impl Toggle {
    pub fn new(title: impl Into<String>, is_on: Binding<bool>) -> Self {
        Toggle { label: Text::new(title).into_widget(), is_on }
    }

    pub fn with_label<M>(label: impl IntoWidget<M>, is_on: Binding<bool>) -> Self {
        Toggle { label: label.into_widget(), is_on }
    }
}

impl StatelessWidget for Toggle {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let on = self.is_on.get();
        let painter = move |canvas: &mut Canvas, rect: Rect| {
            let track = Rect::from_ltwh(rect.right() - 51.0, rect.center().dy - 15.5, 51.0, 31.0);
            canvas.draw_rrect(track, 15.5, if on { SwiftColors::GREEN } else { Color(0xFFE9_E9EA) });
            let cx = if on { track.right() - 15.5 } else { track.left + 15.5 };
            let c = Offset::new(cx, track.center().dy);
            canvas.draw_circle(c + Offset::new(0.0, 1.0), 13.8, Color(0x22000000));
            canvas.draw_circle(c, 13.5, SwiftColors::WHITE);
        };
        let binding = self.is_on.clone();
        let switch = Pressable {
            child: SizedBox::from_size(51.0, 31.0).child(CustomPaint::new(painter)).into_widget(),
            on_tap: Some(Rc::new(move || binding.set(!binding.get()))),
        };
        Row::new(vec![Expanded::new(self.label.clone()).into_widget(), switch.into_widget()]).into_widget()
    }
}

/// A text input bound to a `String`: `TextField("Name", text: $self.name)`.
pub struct TextField {
    placeholder: String,
    text: Binding<String>,
    secure: bool,
    /// `.vertical` lets the field grow downwards, as SwiftUI's `axis:` does.
    axis: Axis,
    /// `.lineLimit(n)`: how far it may grow before it scrolls inside itself.
    line_limit: Option<usize>,
    min_lines: usize,
}

impl TextField {
    pub fn new(placeholder: impl Into<String>, text: Binding<String>) -> Self {
        TextField {
            placeholder: placeholder.into(),
            text,
            secure: false,
            axis: Axis::Horizontal,
            line_limit: None,
            min_lines: 1,
        }
    }

    /// Hides the input (`SecureField`).
    pub fn secure(mut self, secure: bool) -> Self {
        self.secure = secure;
        self
    }

    /// `TextField("Notes", text: $notes, axis: .vertical)`: the field wraps
    /// and grows downwards instead of scrolling sideways.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// `.lineLimit(6)`: stop growing at this many lines and scroll inside.
    pub fn line_limit(mut self, lines: usize) -> Self {
        self.line_limit = Some(lines.max(1));
        self
    }

    /// How tall it starts, in lines — the lower end of SwiftUI's `3...6`.
    pub fn min_lines(mut self, lines: usize) -> Self {
        self.min_lines = lines.max(1);
        self
    }
}

/// `TextEditor(text: $notes)`: a plain box of editable text, as tall as it is
/// given and scrolling inside once the text is longer.
pub struct TextEditor {
    text: Binding<String>,
    min_lines: usize,
    line_limit: Option<usize>,
}

impl TextEditor {
    pub fn new(text: Binding<String>) -> Self {
        TextEditor { text, min_lines: 3, line_limit: None }
    }

    pub fn min_lines(mut self, lines: usize) -> Self {
        self.min_lines = lines.max(1);
        self
    }

    pub fn line_limit(mut self, lines: usize) -> Self {
        self.line_limit = Some(lines.max(1));
        self
    }
}

impl StatelessWidget for TextEditor {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let mut field = TextField::new("", self.text.clone()).axis(Axis::Vertical).min_lines(self.min_lines);
        if let Some(limit) = self.line_limit {
            field = field.line_limit(limit);
        }
        field.into_widget()
    }
}

pub struct TextFieldState {
    controller: TextEditingController,
}

impl StatefulWidget for TextField {
    type State = TextFieldState;
    fn create_state(&self) -> TextFieldState {
        TextFieldState { controller: TextEditingController::with_text(self.text.get()) }
    }
}

impl State for TextFieldState {
    type Widget = TextField;
    fn build(&self, context: &mut StateContext<'_, Self>) -> Widget {
        let widget = context.widget();
        if self.controller.text() != widget.text.get() {
            self.controller.set_text(widget.text.get());
        }
        let accent = Theme::of(context).color_scheme.primary;
        let binding = widget.text.clone();
        let base = DefaultTextStyle::of(context);
        let editable = EditableText {
            read_only: false,
            controller: self.controller.clone(),
            style: base,
            cursor_color: accent,
            hint_text: Some(widget.placeholder.clone()),
            hint_style: base.color(Color(0x4C3C_3C43)),
            obscure_text: widget.secure,
            on_changed: Some(Rc::new(move |text: String| binding.set(text))),
            on_submitted: None,
            focus_id: None,
            selection_color: accent.with_opacity(0.35),
            // A secure field is a password, which is one line whatever the
            // axis says.
            max_lines: if widget.secure || widget.axis == Axis::Horizontal {
                Some(1)
            } else {
                widget.line_limit
            },
            min_lines: widget.min_lines,
        };
        MouseRegion::new(Align::new(Alignment::CENTER_LEFT, editable).height_factor(1.0))
            .cursor(MouseCursor::Text)
            .into_widget()
    }
}

/// Wraps a text field in the `.roundedBorder` style.
pub fn rounded_border<M>(field: impl IntoWidget<M>) -> Widget {
    DecoratedBox::new(
        BoxDecoration::new().color(SwiftColors::WHITE).border(Border::all(Color(0xFFD1_D1D6), 1.0)).border_radius(BorderRadius::circular(6.0)),
        Padding::new(EdgeInsets::symmetric(7.0, 8.0), field),
    )
    .into_widget()
}

// ---------------------------------------------------------------------------
// Images, labels, shapes, dividers
// ---------------------------------------------------------------------------

/// Maps a few SF Symbol names to Crust's vector icons.
fn system_icon(name: &str) -> IconData {
    match name.trim_end_matches(".fill").trim_end_matches(".circle") {
        "plus" => Icons::ADD,
        "minus" => Icons::REMOVE,
        "xmark" => Icons::CLOSE,
        "checkmark" => Icons::CHECK,
        "trash" => Icons::DELETE,
        "star" => Icons::STAR,
        "heart" => {
            if name.ends_with(".fill") {
                Icons::FAVORITE
            } else {
                Icons::FAVORITE_BORDER
            }
        }
        "house" => Icons::HOME,
        "gear" | "gearshape" => Icons::SETTINGS,
        "person" => Icons::PERSON,
        "info" => Icons::INFO,
        "magnifyingglass" => Icons::SEARCH,
        "pencil" | "square.and.pencil" => Icons::EDIT,
        "chevron.right" => Icons::CHEVRON_RIGHT,
        "chevron.left" => Icons::CHEVRON_LEFT,
        "arrow.left" => Icons::ARROW_BACK,
        "arrow.right" => Icons::ARROW_FORWARD,
        "line.3.horizontal" => Icons::MENU,
        "ellipsis" => Icons::MORE_VERT,
        _ => Icons::CIRCLE,
    }
}

/// `Image(systemName: "star.fill")`: sized and colored by the current font.
pub struct Image {
    kind: ImageKind,
    resizable: bool,
}

enum ImageKind {
    System(IconData),
    Asset(String),
}

impl Image {
    pub fn system_name(name: &str) -> Self {
        Image { kind: ImageKind::System(system_icon(name)), resizable: false }
    }

    /// An image asset declared in `crust.yaml`.
    pub fn new(name: impl Into<String>) -> Self {
        Image { kind: ImageKind::Asset(name.into()), resizable: false }
    }

    pub fn resizable(mut self) -> Self {
        self.resizable = true;
        self
    }
}

impl StatelessWidget for Image {
    fn build(&self, context: &mut BuildContext) -> Widget {
        match &self.kind {
            ImageKind::Asset(name) => crate::widgets::Image::asset(name).into_widget(),
            ImageKind::System(icon) => {
                let style = DefaultTextStyle::of(context);
                let theme = IconTheme::of(context);
                let size = theme.size.unwrap_or(style.font_size.unwrap_or(17.0) * 1.2);
                let color = theme.color.or(style.color).unwrap_or(SwiftColors::PRIMARY);
                let icon = Icon::new(*icon).color(color);
                if self.resizable {
                    SizedBox::expand().child(icon.size(f32::INFINITY)).into_widget()
                } else {
                    icon.size(size).into_widget()
                }
            }
        }
    }
}

/// `Label("Favorites", systemImage: "star")`.
pub struct Label {
    title: String,
    system_image: String,
}

impl Label {
    pub fn new(title: impl Into<String>, system_image: impl Into<String>) -> Self {
        Label { title: title.into(), system_image: system_image.into() }
    }
}

impl StatelessWidget for Label {
    fn build(&self, context: &mut BuildContext) -> Widget {
        let accent = Theme::of(context).color_scheme.primary;
        HStack::new(vec![
            Image::system_name(&self.system_image).foreground_color(accent),
            Text::new(self.title.clone()).into_widget(),
        ])
        .spacing(12.0)
        .into_widget()
    }
}

/// A thin separator line.
pub struct Divider;

impl Divider {
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> Widget {
        SizedBox::new().height(0.5).child(ColoredBox::new(SwiftColors::SEPARATOR, SizedBox::expand())).into_widget()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum ShapeKind {
    Rectangle,
    RoundedRectangle(f32),
    Circle,
    Capsule,
    Ellipse,
}

/// A shape that fills the space it is offered: `Circle().fill(.blue).frame(width: 40, height: 40)`.
pub struct Shape {
    kind: ShapeKind,
    fill: Color,
    stroke: Option<(Color, f32)>,
}

#[allow(non_snake_case)]
impl Shape {
    fn of(kind: ShapeKind) -> Self {
        Shape { kind, fill: SwiftColors::PRIMARY, stroke: None }
    }
    pub fn fill(mut self, color: Color) -> Self {
        self.fill = color;
        self
    }
    /// Outlines the shape instead of filling it.
    pub fn stroke(mut self, color: Color, line_width: f32) -> Self {
        self.stroke = Some((color, line_width));
        self
    }
}

pub struct Circle;
pub struct Rectangle;
pub struct Capsule;
pub struct Ellipse;
pub struct RoundedRectangle;

macro_rules! shape_ctor {
    ($($name:ident => $kind:expr),*) => {
        $(impl $name {
            #[allow(clippy::new_ret_no_self)]
            pub fn new() -> Shape { Shape::of($kind) }
        })*
    };
}

shape_ctor!(Circle => ShapeKind::Circle, Rectangle => ShapeKind::Rectangle, Capsule => ShapeKind::Capsule, Ellipse => ShapeKind::Ellipse);

impl RoundedRectangle {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(corner_radius: f32) -> Shape {
        Shape::of(ShapeKind::RoundedRectangle(corner_radius))
    }
}

/// `Color.red` used as a view: fills its space with the color.
pub struct ColorView;

impl ColorView {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(color: Color) -> Shape {
        Shape::of(ShapeKind::Rectangle).fill(color)
    }
}

impl StatelessWidget for Shape {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        let (kind, fill, stroke) = (self.kind, self.fill, self.stroke);
        let painter = move |canvas: &mut Canvas, rect: Rect| {
            let mut path = Path::new();
            match kind {
                ShapeKind::Rectangle => {
                    path.add_rect(rect);
                }
                ShapeKind::RoundedRectangle(r) => {
                    path.add_rrect(rect, r);
                }
                ShapeKind::Capsule => {
                    path.add_rrect(rect, rect.width.min(rect.height) / 2.0);
                }
                ShapeKind::Circle => {
                    path.add_circle(rect.center(), rect.width.min(rect.height) / 2.0);
                }
                ShapeKind::Ellipse => {
                    let k = 0.552_284_8;
                    let (cx, cy, rx, ry) = (rect.center().dx, rect.center().dy, rect.width / 2.0, rect.height / 2.0);
                    path.move_to(cx + rx, cy)
                        .cubic_to(cx + rx, cy + ry * k, cx + rx * k, cy + ry, cx, cy + ry)
                        .cubic_to(cx - rx * k, cy + ry, cx - rx, cy + ry * k, cx - rx, cy)
                        .cubic_to(cx - rx, cy - ry * k, cx - rx * k, cy - ry, cx, cy - ry)
                        .cubic_to(cx + rx * k, cy - ry, cx + rx, cy - ry * k, cx + rx, cy)
                        .close();
                }
            }
            match stroke {
                Some((color, width)) => canvas.stroke_path(&path, color, width),
                None => canvas.fill_path(&path, fill),
            }
        };
        SizedBox::expand().child(CustomPaint::new(painter)).into_widget()
    }
}

// ---------------------------------------------------------------------------
// Navigation
// ---------------------------------------------------------------------------

/// Collects the title (and background style) announced by the stack's content.
struct NavSlot {
    title: RefCell<Option<String>>,
    grouped: std::cell::Cell<bool>,
}

struct NavTitle {
    title: String,
    child: Widget,
}

impl RenderObjectWidget for NavTitle {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        if let Some(slot) = cx.read::<NavSlot>() {
            slot.title.borrow_mut().get_or_insert_with(|| self.title.clone());
        }
        cx.build_child(0, &self.child)
    }
}

/// A page with an iOS-style navigation bar and large title.
pub struct NavigationStack {
    content: Widget,
}

impl NavigationStack {
    pub fn new<M>(content: impl IntoWidget<M>) -> Self {
        NavigationStack { content: content.into_widget() }
    }
}

impl RenderObjectWidget for NavigationStack {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        // The bar handles the top inset itself.
        if let Some(claim) = cx.read::<SafeAreaClaim>() {
            claim.0.set(true);
        }
        // Build the content first so it can announce its title.
        let slot = Rc::new(NavSlot { title: RefCell::new(None), grouped: std::cell::Cell::new(false) });
        let content = SafeArea::new(Center::new(self.content.clone())).top(false).into_widget();
        let body = cx.provide(slot.clone(), |cx| cx.build_child(1, &content));
        let title = slot.title.borrow().clone();
        let background = if slot.grouped.get() { SwiftColors::GROUPED_BACKGROUND } else { SwiftColors::WHITE };

        let accent = Theme::of(cx).color_scheme.primary;
        let mut bar_rows = Vec::new();
        if let Some(nav) = Navigator::maybe_of(cx).filter(|n| n.can_pop()) {
            let back = Pressable {
                child: HStack::new(vec![
                    Icon::new(Icons::CHEVRON_LEFT).size(26.0).color(accent).into_widget(),
                    Text::new("Back").style(TextStyle::new().font_size(17.0).color(accent)).into_widget(),
                ])
                .spacing(0.0)
                .into_widget(),
                on_tap: Some(Rc::new(move || {
                    nav.pop();
                })),
            };
            bar_rows.push(
                SizedBox::new().height(44.0).child(Align::new(Alignment::CENTER_LEFT, Padding::new(EdgeInsets::only().left(4.0), back))).into_widget(),
            );
        } else {
            bar_rows.push(SizedBox::new().height(12.0).into_widget());
        }
        // The bar extends under the status bar.
        bar_rows.insert(0, SizedBox::new().height(MediaQuery::padding_of(cx).top).into_widget());
        if let Some(t) = title {
            bar_rows.push(
                Padding::new(
                    EdgeInsets::from_ltrb(16.0, 0.0, 16.0, 8.0),
                    Text::new(t).style(TextStyle::new().font_size(34.0).font_weight(FontWeight::BOLD).color(SwiftColors::PRIMARY)),
                )
                .into_widget(),
            );
        }
        let bar = Column::new(bar_rows).cross_axis_alignment(CrossAxisAlignment::Stretch).main_axis_size(MainAxisSize::Min);
        let bar = cx.build_child(0, &bar.into_widget());
        Box::new(RenderNavStack { bar, body, background, size: Size::ZERO })
    }
}

struct RenderNavStack {
    bar: Box<dyn RenderObject>,
    body: Box<dyn RenderObject>,
    background: Color,
    size: Size,
}

impl RenderObject for RenderNavStack {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        let size = c.biggest();
        let size = if size.width.is_finite() && size.height.is_finite() { size } else { c.smallest() };
        let bar = self.bar.layout(BoxConstraints::new(size.width, size.width, 0.0, size.height));
        self.body.layout(BoxConstraints::tight(Size::new(size.width, (size.height - bar.height).max(0.0))));
        self.size = size;
        size
    }
    fn size(&self) -> Size {
        self.size
    }
    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        canvas.draw_rect(Rect::from_offset_size(offset, self.size), self.background);
        let bar_h = self.bar.size().height;
        canvas.push_clip(Rect::from_ltwh(offset.dx, offset.dy + bar_h, self.size.width, self.size.height - bar_h));
        self.body.paint(canvas, offset + Offset::new(0.0, bar_h));
        canvas.pop_clip();
        self.bar.paint(canvas, offset);
    }
    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        let bar_h = self.bar.size().height;
        if position.dy < bar_h {
            self.bar.hit_test(position, result)
        } else {
            self.body.hit_test(position - Offset::new(0.0, bar_h), result)
        }
    }
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

/// Set by a `NavigationStack` that draws under the status bar itself.
struct SafeAreaClaim(std::cell::Cell<bool>);

/// Pads its child by the safe area, unless a `NavigationStack` inside claimed it.
struct AutoSafeArea {
    child: Widget,
}

impl RenderObjectWidget for AutoSafeArea {
    fn create_render_object(&self, cx: &mut BuildContext) -> Box<dyn RenderObject> {
        let claim = Rc::new(SafeAreaClaim(std::cell::Cell::new(false)));
        let child = cx.provide(claim.clone(), |cx| cx.build_child(0, &self.child));
        let padding = if claim.0.get() { EdgeInsets::ZERO } else { MediaQuery::padding_of(cx) };
        Box::new(RenderInset { padding, child, size: Size::ZERO })
    }
}

struct RenderInset {
    padding: EdgeInsets,
    child: Box<dyn RenderObject>,
    size: Size,
}

impl RenderObject for RenderInset {
    fn layout(&mut self, c: BoxConstraints) -> Size {
        let cs = self.child.layout(c.deflate(self.padding));
        self.size = c.constrain(Size::new(cs.width + self.padding.horizontal(), cs.height + self.padding.vertical()));
        self.size
    }
    fn size(&self) -> Size {
        self.size
    }
    fn paint(&self, canvas: &mut Canvas, offset: Offset) {
        self.child.paint(canvas, offset + self.padding.top_left());
    }
    fn hit_test(&self, position: Offset, result: &mut HitTestResult) -> bool {
        self.child.hit_test(position - self.padding.top_left(), result)
    }
}

/// The root of a SwiftUI-style app: `run_app(WindowGroup::new(ContentView))`.
pub struct WindowGroup {
    content: Widget,
    title: String,
    tint: Color,
}

impl WindowGroup {
    pub fn new<M>(content: impl IntoWidget<M>) -> Self {
        WindowGroup { content: content.into_widget(), title: String::new(), tint: SwiftColors::BLUE }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub fn tint(mut self, color: Color) -> Self {
        self.tint = color;
        self
    }
}

/// An iOS-flavored theme: system blue accent, 17pt body text, white background.
pub fn ios_theme(tint: Color) -> ThemeData {
    let mut theme = ThemeData::new().color_scheme(crate::material::ColorScheme::from_seed(tint));
    theme.color_scheme.primary = tint;
    theme.color_scheme.surface = SwiftColors::WHITE;
    theme.color_scheme.on_surface = SwiftColors::PRIMARY;
    theme.primary_color = tint;
    theme.scaffold_background_color = SwiftColors::WHITE;
    theme.text_theme.body_medium = TextStyle::new().font_size(17.0).color(SwiftColors::PRIMARY).font_weight(FontWeight::W400);
    theme
}

impl StatelessWidget for WindowGroup {
    fn build(&self, _context: &mut BuildContext) -> Widget {
        MaterialApp::new()
            .title(self.title.clone())
            .theme(ios_theme(self.tint))
            .home(ColoredBox::new(SwiftColors::WHITE, AutoSafeArea { child: Center::new(self.content.clone()).into_widget() }))
            .into_widget()
    }
}
