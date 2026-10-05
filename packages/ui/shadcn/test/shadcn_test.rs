//! What this package promises is that a Crust app looks like shadcn/ui, so
//! the tests check the numbers and the colours a shadcn user would recognise:
//! a default button 36 pixels tall filled with `#171717`, an input with a
//! `#E5E5E5` border, a header cell 40 tall, and a row that tints on hover.
//!
//! Run them with `crust test`.

use std::cell::RefCell;
use std::rc::Rc;

use crust::geometry::Rect;
use crust::testing::WidgetTester;
use crust::widgets::TextSelection;
use shadcn_ui::*;

/// A page with the light theme around whatever is being tested, centred so the
/// widget is its natural size rather than the window's.
fn page<M>(child: impl IntoWidget<M>) -> Shadcn {
    Shadcn::light(Center::new(child))
}

fn dark_page<M>(child: impl IntoWidget<M>) -> Shadcn {
    Shadcn::dark(Center::new(child))
}

/// Close enough for a colour that went through a blend.
fn near(a: Color, b: Color) -> bool {
    let d = |x: u8, y: u8| (x as i32 - y as i32).abs();
    d(a.red(), b.red()) <= 2 && d(a.green(), b.green()) <= 2 && d(a.blue(), b.blue()) <= 2
}

/// The darkest pixel within a few rows of `y`, for finding a hairline that
/// landed between two of them. A one-pixel line at a fractional position is
/// split across both, so the exact row it lands on is not something to test.
fn darkest_row(tester: &WidgetTester, x: f32, y: f32, radius: i32) -> Color {
    (-radius..=radius)
        .map(|dy| tester.pixel(Offset::new(x, y + dy as f32)))
        .min_by_key(|c| c.red() as u32 + c.green() as u32 + c.blue() as u32)
        .expect("a row to look at")
}

/// The first row from `y` going in `step`s that is not the page colour — the
/// edge of a box whose height is the thing being tested, found rather than
/// worked out. A hairline lands between two rows as often as on one, so this
/// looks for anything clearly darker instead of an exact colour. On a focused
/// control the ring is the first thing it meets, three pixels out.
fn edge_row(tester: &WidgetTester, x: f32, y: f32, step: f32, page: Color) -> f32 {
    let mut at = y;
    for _ in 0..400 {
        if (tester.pixel(Offset::new(x, at)).red() as i32) < page.red() as i32 - 8 {
            return at;
        }
        at += step;
    }
    panic!("nothing but the page from y={y} going {step}");
}

/// Asserts there is a line here: darker than the page, no darker than the
/// border colour it is drawn in.
fn assert_hairline(tester: &WidgetTester, x: f32, y: f32, page: Color, line: Color) {
    let found = darkest_row(tester, x, y, 2);
    assert!(
        found.red() < page.red() - 4 && found.red() >= line.red() - 2,
        "expected a {line:?} hairline near y={y}, found {found:?}"
    );
}

// ---------------------------------------------------------------------------
// The tokens
// ---------------------------------------------------------------------------

#[test]
fn the_palette_is_shadcns_own() {
    let light = Theme::light();
    // `oklch(0.205 0 0)` and `oklch(0.985 0 0)`, converted once.
    assert_eq!(light.colors.primary, hex(0x171717));
    assert_eq!(light.colors.primary_foreground, hex(0xFAFAFA));
    assert_eq!(light.colors.muted_foreground, hex(0x737373));
    assert_eq!(light.colors.border, hex(0xE5E5E5));
    assert_eq!(light.colors.destructive, hex(0xE7000B));

    let dark = Theme::dark();
    assert_eq!(dark.colors.background, hex(0x0A0A0A));
    assert_eq!(dark.colors.primary, hex(0xE5E5E5));
    assert_eq!(dark.colors.destructive, hex(0xFF6467));
    // `oklch(1 0 0 / 10%)`: white, barely there.
    assert_eq!(dark.colors.border.alpha(), 26);
}

#[test]
fn the_radii_come_from_one_number() {
    // --radius: 0.625rem, and the rest derived from it.
    let theme = Theme::light();
    assert_eq!(theme.radius.lg, 10.0);
    assert_eq!(theme.radius.md, 8.0);
    assert_eq!(theme.radius.sm, 6.0);
    assert_eq!(theme.radius.xl, 14.0);

    // Changing it moves all four, the way editing the variable does.
    let rounder = Theme::light().with_radius(16.0);
    assert_eq!(rounder.radius.md, 14.0);
    assert_eq!(rounder.radius.xl, 20.0);
}

#[test]
fn a_component_outside_a_theme_still_looks_like_shadcn() {
    // No `Shadcn` in the tree: the light theme is the fallback, so nothing
    // renders as unstyled.
    let mut tester = WidgetTester::new(Center::new(Button::new("Continue").on_pressed(|| ())));
    tester.pump();
    let button = tester.find_text("Continue").expect("the label is painted");
    assert!(near(tester.pixel(Offset::new(button.left - 8.0, button.center().dy)), hex(0x171717)));
}

// ---------------------------------------------------------------------------
// Button
// ---------------------------------------------------------------------------

#[test]
fn the_default_button_is_h9_px4_and_filled_with_the_primary_colour() {
    let mut tester = WidgetTester::new(page(Button::new("Continue").on_pressed(|| ())));
    tester.pump();
    let label = tester.find_text("Continue").expect("the label is painted");
    let middle = label.center().dy;

    // `h-9`: 36 tall, so the fill reaches 18 above and below the middle.
    assert!(near(tester.pixel(Offset::new(label.center().dx, middle - 16.0)), hex(0x171717)), "top of the fill");
    assert!(near(tester.pixel(Offset::new(label.center().dx, middle + 16.0)), hex(0x171717)), "bottom of the fill");
    assert!(
        near(tester.pixel(Offset::new(label.center().dx, middle - 20.0)), hex(0xFFFFFF)),
        "and the page above it"
    );

    // `px-4`: 16 either side of the label.
    assert!(near(tester.pixel(Offset::new(label.left - 8.0, middle)), hex(0x171717)), "padding left of the label");
    assert!(near(tester.pixel(Offset::new(label.left - 20.0, middle)), hex(0xFFFFFF)), "and the page past it");
}

#[test]
fn every_size_is_the_height_its_class_says() {
    assert_eq!(ButtonSize::Default.height(), 36.0); // h-9
    assert_eq!(ButtonSize::Sm.height(), 32.0); // h-8
    assert_eq!(ButtonSize::Lg.height(), 40.0); // h-10
    assert_eq!(ButtonSize::Icon.height(), 36.0); // size-9
    assert_eq!(ButtonSize::Default.padding_x(), 16.0); // px-4
    assert_eq!(ButtonSize::Sm.padding_x(), 12.0); // px-3
    assert_eq!(ButtonSize::Lg.padding_x(), 24.0); // px-6
}

#[test]
fn the_variants_are_filled_the_way_shadcn_fills_them() {
    let cases: Vec<(&str, Button, Color)> = vec![
        ("Secondary", Button::new("Secondary").secondary().on_pressed(|| ()), hex(0xF5F5F5)),
        ("Destructive", Button::new("Destructive").destructive().on_pressed(|| ()), hex(0xE7000B)),
        // `bg-background`, with only a border to show where it is.
        ("Outline", Button::new("Outline").outline().on_pressed(|| ()), hex(0xFFFFFF)),
        ("Ghost", Button::new("Ghost").ghost().on_pressed(|| ()), hex(0xFFFFFF)),
    ];
    for (label, button, fill) in cases {
        let mut tester = WidgetTester::new(page(button));
        tester.pump();
        let text = tester.find_text(label).unwrap_or_else(|| panic!("{label} is painted"));
        let behind = tester.pixel(Offset::new(text.left - 8.0, text.center().dy));
        assert!(near(behind, fill), "{label}: expected {fill:?} behind the label, found {behind:?}");
    }
}

#[test]
fn the_outline_variant_draws_its_border() {
    let mut tester = WidgetTester::new(page(Button::new("Outline").outline().on_pressed(|| ())));
    tester.pump();
    let label = tester.find_text("Outline").expect("the label is painted");
    // The line is 18 above the middle of a 36-tall button.
    assert_hairline(&tester, label.center().dx, label.center().dy - 18.0, hex(0xFFFFFF), hex(0xE5E5E5));
}

#[test]
fn pressing_a_button_calls_its_handler_and_a_disabled_one_does_not() {
    let pressed = Rc::new(RefCell::new(0));
    let counter = pressed.clone();
    let mut tester = WidgetTester::new(page(Button::new("Press me").on_pressed(move || *counter.borrow_mut() += 1)));
    tester.pump();
    tester.tap_text("Press me");
    assert_eq!(*pressed.borrow(), 1);

    // No handler at all: shadcn's `disabled`.
    let mut tester = WidgetTester::new(page(Button::new("Press me")));
    tester.pump();
    tester.tap_text("Press me");
    assert_eq!(*pressed.borrow(), 1, "a disabled button does nothing");
}

#[test]
fn hovering_a_button_lightens_it_the_way_bg_primary_90_does() {
    let mut tester = WidgetTester::new(page(Button::new("Hover me").on_pressed(|| ())));
    tester.pump();
    let label = tester.find_text("Hover me").expect("the label is painted");
    let spot = Offset::new(label.left - 8.0, label.center().dy);
    let resting = tester.pixel(spot);

    tester.hover(spot);
    tester.pump();
    let hovered = tester.pixel(spot);
    assert_ne!(resting, hovered, "the fill should change on hover");
    // `bg-primary/90` over white is lighter than the primary, never darker.
    assert!(hovered.red() > resting.red(), "{hovered:?} should be lighter than {resting:?}");
}

#[test]
fn the_dark_theme_swaps_the_button_round() {
    let mut tester = WidgetTester::new(dark_page(Button::new("Continue").on_pressed(|| ())));
    tester.pump();
    let label = tester.find_text("Continue").expect("the label is painted");
    // In the dark theme the primary is the light colour, not the dark one.
    let fill = tester.pixel(Offset::new(label.left - 8.0, label.center().dy));
    assert!(near(fill, hex(0xE5E5E5)), "dark primary, found {fill:?}");
}

// ---------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------

#[test]
fn an_input_is_h9_with_the_input_border_and_a_muted_placeholder() {
    let mut tester = WidgetTester::new(page(Input::new().placeholder("m@example.com").width(240.0)));
    tester.pump();
    let hint = tester.find_text("m@example.com").expect("the placeholder is painted");
    let middle = hint.center().dy;

    // `px-3`: the text starts 12 in from the border.
    let border_x = hint.left - 11.5;
    assert!(near(tester.pixel(Offset::new(border_x, middle)), hex(0xE5E5E5)), "border-input down the left");
    // `h-9`: the top border is 18 above the middle.
    assert_hairline(&tester, hint.left + 4.0, middle - 18.0, hex(0xFFFFFF), hex(0xE5E5E5));
}

#[test]
fn typing_in_an_input_reaches_the_controller() {
    let controller = TextEditingController::new();
    let mut tester = WidgetTester::new(page(Input::new().controller(controller.clone()).width(240.0)));
    tester.pump();
    // Clicking the padding, not the glyphs, still focuses the field.
    tester.tap_at(Offset::new(tester.size().width / 2.0, tester.size().height / 2.0));
    tester.enter_text("ada@example.com");
    assert_eq!(controller.text(), "ada@example.com");
    assert!(tester.has_text("ada@example.com"), "and it is on screen: {:?}", tester.texts());
}

#[test]
fn an_invalid_input_turns_destructive() {
    let mut tester = WidgetTester::new(page(Input::new().placeholder("Email").invalid().width(240.0)));
    tester.pump();
    let hint = tester.find_text("Email").expect("the placeholder is painted");
    let border = tester.pixel(Offset::new(hint.left - 11.5, hint.center().dy));
    assert!(near(border, hex(0xE7000B)), "aria-invalid border, found {border:?}");
}

#[test]
fn focusing_an_input_turns_the_border_to_the_ring_and_draws_the_halo() {
    let mut tester = WidgetTester::new(page(Input::new().placeholder("Email").width(200.0)));
    tester.pump();
    let hint = tester.find_text("Email").expect("the placeholder is painted");
    let middle = hint.center().dy;
    assert!(near(tester.pixel(Offset::new(hint.left - 13.5, middle)), hex(0xFFFFFF)), "nothing outside it yet");

    tester.tap_at(Offset::new(tester.size().width / 2.0, tester.size().height / 2.0));
    tester.pump();
    // `focus-visible:border-ring`.
    let border = tester.pixel(Offset::new(hint.left - 11.5, middle));
    assert!(near(border, hex(0xA1A1A1)), "border-ring, found {border:?}");
    // `ring-ring/50 ring-[3px]`, outside the border and outside the layout.
    let halo = tester.pixel(Offset::new(hint.left - 13.5, middle));
    assert!(near(halo, hex(0xD0D0D0)), "the ring at half opacity over the page, found {halo:?}");
}

#[test]
fn a_labelled_input_puts_the_label_above_it() {
    let mut tester = WidgetTester::new(page(Input::new().label("Email").placeholder("m@example.com").width(240.0)));
    tester.pump();
    let label = tester.find_text("Email").expect("the label is painted");
    let hint = tester.find_text("m@example.com").expect("the placeholder is painted");
    assert!(label.top < hint.top, "the label sits above the field");
}

// ---------------------------------------------------------------------------
// Textarea
// ---------------------------------------------------------------------------

#[test]
fn a_textarea_starts_at_min_h_16_and_wears_the_same_border_as_an_input() {
    let mut tester = WidgetTester::new(page(Textarea::new().placeholder("Type your message here.").width(280.0)));
    tester.pump();
    let hint = tester.find_text("Type your message here.").expect("the placeholder is painted");

    // `px-3`: the text starts 12 in from the border down the side.
    assert!(near(tester.pixel(Offset::new(hint.left - 11.5, hint.center().dy)), hex(0xE5E5E5)), "border-input");

    // `min-h-16`: 64 tall with one line in it, which is more than twice what
    // an `h-9` input would be.
    let x = hint.left + 4.0;
    let top = edge_row(&tester, x, hint.top, -1.0, hex(0xFFFFFF));
    let bottom = edge_row(&tester, x, hint.bottom(), 1.0, hex(0xFFFFFF));
    let height = bottom - top;
    assert!(
        (TEXTAREA_MIN_HEIGHT - 3.0..=TEXTAREA_MIN_HEIGHT + 3.0).contains(&height),
        "min-h-16 is {TEXTAREA_MIN_HEIGHT}, found {height}"
    );
    // The text sits at the top of it, not in the middle: `py-2` and no more.
    assert!(hint.top - top < 16.0, "the placeholder starts near the top, {} below it", hint.top - top);
}

#[test]
fn a_textarea_takes_a_newline_from_the_enter_key() {
    let controller = TextEditingController::new();
    let mut tester = WidgetTester::new(page(Textarea::new().controller(controller.clone()).width(280.0)));
    tester.pump();
    tester.tap_at(Offset::new(tester.size().width / 2.0, tester.size().height / 2.0));

    tester.enter_text("first");
    tester.send_key(LogicalKey::Enter);
    tester.enter_text("second");
    assert_eq!(controller.text(), "first\nsecond");
    assert!(tester.has_text("first") && tester.has_text("second"), "both lines: {:?}", tester.texts());
}

#[test]
fn an_input_beside_it_still_submits_on_enter() {
    let submitted = Rc::new(RefCell::new(None));
    let sink = submitted.clone();
    let controller = TextEditingController::new();
    let mut tester = WidgetTester::new(page(
        Input::new().controller(controller.clone()).width(280.0).on_submitted(move |t| *sink.borrow_mut() = Some(t)),
    ));
    tester.pump();
    tester.tap_at(Offset::new(tester.size().width / 2.0, tester.size().height / 2.0));
    tester.enter_text("hello");
    tester.send_key(LogicalKey::Enter);
    assert_eq!(controller.text(), "hello", "an input takes no newline");
    assert_eq!(submitted.borrow().as_deref(), Some("hello"));
}

#[test]
fn a_textarea_grows_with_what_is_typed_in_it() {
    let controller = TextEditingController::with_text("one");
    let mut tester = WidgetTester::new(page(Textarea::new().controller(controller.clone()).width(280.0)));
    tester.pump();
    let first = tester.find_text("one").expect("the first line");

    tester.tap_at(first.center());
    controller.set_selection(TextSelection::collapsed(3));
    tester.pump();
    for line in ["two", "three", "four"] {
        tester.send_key(LogicalKey::Enter);
        tester.enter_text(line);
    }
    let last = tester.find_text("four").expect("the fourth line");
    // The box is centred, so it grew in both directions: ask where the first
    // line is now rather than where it was.
    let first = tester.find_text("one").expect("the first line");
    assert!(last.top > first.top, "the box grew downwards");
    // `field-sizing-content`: the box now holds all four lines, and its
    // bottom edge is under the last of them rather than through it.
    let x = first.left + 4.0;
    let top = edge_row(&tester, x, first.top, -1.0, hex(0xFFFFFF));
    let bottom = edge_row(&tester, x, last.bottom(), 1.0, hex(0xFFFFFF));
    let line = tester.find_text("two").expect("the second line").top - first.top;
    assert!(bottom - top >= line * 4.0, "four lines of room, found {} for {line}-tall lines", bottom - top);
    assert!(bottom > last.bottom(), "and the edge is under the last line");
}

#[test]
fn max_rows_stops_it_growing() {
    let text = "one\ntwo\nthree\nfour\nfive\nsix";
    let capped = TextEditingController::with_text(text);
    let mut tester = WidgetTester::new(page(Textarea::new().controller(capped).max_rows(3).width(280.0)));
    tester.pump();
    // Only three lines fit, and the caret is at the end, so it is the last
    // three that show.
    assert!(tester.has_text("six"), "the caret's line is in view: {:?}", tester.texts());
    assert!(!tester.has_text("one"), "and the first has scrolled out: {:?}", tester.texts());
}

#[test]
fn rows_says_how_tall_it_starts() {
    let mut short = WidgetTester::new(page(Textarea::new().placeholder("x").width(280.0)));
    short.pump();
    let mut tall = WidgetTester::new(page(Textarea::new().placeholder("x").rows(6).width(280.0)));
    tall.pump();
    // Both are centred, so a taller box starts its text higher up the page.
    let short_top = short.find_text("x").expect("the placeholder").top;
    let tall_top = tall.find_text("x").expect("the placeholder").top;
    assert!(tall_top < short_top, "six rows is taller than the minimum: {tall_top} vs {short_top}");
}

#[test]
fn an_invalid_textarea_turns_destructive_like_an_invalid_input() {
    let mut tester = WidgetTester::new(page(Textarea::new().placeholder("Message").invalid().width(280.0)));
    tester.pump();
    let hint = tester.find_text("Message").expect("the placeholder");
    let border = tester.pixel(Offset::new(hint.left - 11.5, hint.center().dy));
    assert!(near(border, hex(0xE7000B)), "aria-invalid border, found {border:?}");
}

// ---------------------------------------------------------------------------
// Table
// ---------------------------------------------------------------------------

fn invoices() -> Table {
    Table::new()
        .caption("A list of your recent invoices.")
        .header(TableRow::new(children![
            TableHead::new("Invoice"),
            TableHead::new("Status"),
            TableHead::new("Amount").right(),
        ]))
        .rows(vec![
            TableRow::new(children![
                TableCell::new("INV001").medium(),
                TableCell::new("Paid"),
                TableCell::new("$250.00").right(),
            ]),
            TableRow::new(children![
                TableCell::new("INV002").medium(),
                TableCell::new("Pending"),
                TableCell::new("$150.00").right(),
            ]),
        ])
        .footer(TableRow::new(children![
            TableCell::new("Total").medium(),
            TableCell::new(""),
            TableCell::new("$400.00").right(),
        ]))
}

#[test]
fn a_table_paints_its_header_rows_footer_and_caption() {
    let mut tester = WidgetTester::new(page(invoices()));
    tester.pump();
    for text in ["Invoice", "Status", "Amount", "INV001", "Paid", "$250.00", "Total", "$400.00"] {
        assert!(tester.has_text(text), "{text} is missing: {:?}", tester.texts());
    }
    let header = tester.find_text("Invoice").expect("the header");
    let first = tester.find_text("INV001").expect("the first row");
    let caption = tester.find_text("A list of your recent invoices.").expect("the caption");
    assert!(header.top < first.top, "the header comes first");
    assert!(caption.top > first.top, "caption-bottom: the caption is under the table");
}

#[test]
fn the_header_is_h10_and_muted_and_the_rows_have_a_line_between_them() {
    let mut tester = WidgetTester::new(page(invoices()));
    tester.pump();
    let header = tester.find_text("Invoice").expect("the header");
    let first = tester.find_text("INV001").expect("the first row");

    // `h-10` on the header, `p-2` on a body cell: about 40 and 36, so the
    // baselines are roughly 38 apart.
    let gap = first.center().dy - header.center().dy;
    assert!((36.0..=42.0).contains(&gap), "rows should be a header apart, found {gap}");

    // `border-b`: a hairline between the header and the first row.
    let line_y = (header.center().dy + first.center().dy) / 2.0;
    assert_hairline(&tester, header.left + 4.0, line_y, hex(0xFFFFFF), hex(0xE5E5E5));
}

#[test]
fn hovering_a_row_tints_it() {
    let mut tester = WidgetTester::new(page(invoices()));
    tester.pump();
    let first = tester.find_text("INV001").expect("the first row");
    let second = tester.find_text("INV002").expect("the second row");
    let spot = Offset::new(first.center().dx, first.center().dy);
    let resting = tester.pixel(Offset::new(spot.dx + 40.0, spot.dy));

    tester.hover(spot);
    tester.pump();
    let hovered = tester.pixel(Offset::new(spot.dx + 40.0, spot.dy));
    assert_ne!(resting, hovered, "hover:bg-muted/50 should tint the row");
    // And only that row.
    let other = tester.pixel(Offset::new(spot.dx + 40.0, second.center().dy));
    assert!(near(other, resting), "the row below should be untouched");
}

#[test]
fn a_selected_row_keeps_the_muted_background() {
    let table = Table::new()
        .header(TableRow::new(children![TableHead::new("Name")]))
        .rows(vec![
            TableRow::new(children![TableCell::new("Ada")]).selected(true),
            TableRow::new(children![TableCell::new("Alan")]),
        ]);
    let mut tester = WidgetTester::new(page(table));
    tester.pump();
    let selected = tester.find_text("Ada").expect("the selected row");
    let plain = tester.find_text("Alan").expect("the other row");
    let on = tester.pixel(Offset::new(selected.right() + 4.0, selected.center().dy));
    let off = tester.pixel(Offset::new(plain.right() + 4.0, plain.center().dy));
    assert!(near(on, hex(0xF5F5F5)), "data-[state=selected]:bg-muted, found {on:?}");
    assert!(near(off, hex(0xFFFFFF)), "and the rest of the table is the page colour");
}

// ---------------------------------------------------------------------------
// DataTable
// ---------------------------------------------------------------------------

const PAYMENTS: &[(&str, &str, &str)] = &[
    ("Success", "ken99@example.com", "$316.00"),
    ("Processing", "monserrat44@example.com", "$837.00"),
    ("Failed", "carmella@example.com", "$721.00"),
];

/// The x of a row's checkbox, worked out from where that row's first cell
/// starts: the checkbox column comes before it, and the box sits at the left
/// of that column behind its own padding.
fn checkbox_x(first_cell: Rect) -> f32 {
    first_cell.left - CHECKBOX_COLUMN + CHECKBOX_SIZE / 2.0
}

/// A data table on a desktop-sized surface. `WidgetTester::new` is a 420-wide
/// phone, which a table with five columns in it does not fit on — the columns
/// would be squeezed until the addresses wrapped.
fn wide(table: DataTable) -> WidgetTester {
    WidgetTester::with_size(
        page(SizedBox::new().width(720.0).child(table)),
        crust::geometry::Size::new(900.0, 600.0),
    )
}

fn payments(selected: Vec<bool>, sort: Sort) -> DataTable {
    DataTable::new()
        .column(DataColumn::new("Status"))
        .column(DataColumn::new("Email").sortable(sort))
        .column(DataColumn::new("Amount").right())
        .selectable(selected)
        .rows(
            PAYMENTS
                .iter()
                .map(|(status, email, amount)| {
                    DataRow::new(children![Text::new(*status), Text::new(*email), Text::new(*amount)])
                })
                .collect(),
        )
}

#[test]
fn a_data_table_has_a_checkbox_column_a_sort_header_and_a_row_actions_column() {
    let mut tester = wide(
        payments(vec![false; 3], Sort::None)
            .on_select(|_, _| ())
            .on_select_all(|_| ())
            .on_sort(|_| ())
            .on_action(|_| ()),
    );
    tester.pump();
    for text in ["Status", "Email", "Amount", "Success", "ken99@example.com", "$316.00"] {
        assert!(tester.has_text(text), "{text} is missing: {:?}", tester.texts());
    }
    // There is a column before the first heading and one after the last.
    let status = tester.find_text("Status").expect("the first header");
    let amount = tester.find_text("Amount").expect("the last header");
    let row = tester.find_text("Success").expect("the first row");
    assert!(status.left > CHECKBOX_COLUMN * 0.5, "room for the checkboxes before Status");
    assert!(amount.right() < tester.size().width - ACTIONS_COLUMN * 0.5, "and for the actions after Amount");
    assert!(row.top > status.top, "the rows are under the header");
}

#[test]
fn ticking_a_row_reports_the_row_and_what_it_would_become() {
    let picked = Rc::new(RefCell::new(None));
    let sink = picked.clone();
    let mut tester = wide(
        payments(vec![false, true, false], Sort::None)
            .on_select(move |row, now| *sink.borrow_mut() = Some((row, now))),
    );
    tester.pump();
    // A row's box sits to the left of that row's first cell.
    let second = tester.find_text("Processing").expect("the second row");
    tester.tap_at(Offset::new(checkbox_x(second), second.center().dy));
    assert_eq!(*picked.borrow(), Some((1, false)), "the second row was already ticked, so it would clear");
}

#[test]
fn the_header_box_ticks_when_every_row_is_and_asks_for_all_of_them() {
    let all = Rc::new(RefCell::new(None));
    let sink = all.clone();
    let mut tester = wide(
        payments(vec![true; 3], Sort::None).on_select_all(move |now| *sink.borrow_mut() = Some(now)),
    );
    tester.pump();
    let header = tester.find_text("Status").expect("the first header");
    tester.tap_at(Offset::new(checkbox_x(header), header.center().dy));
    assert_eq!(*all.borrow(), Some(false), "every row is ticked, so the header asks to clear them");
}

#[test]
fn a_selected_data_row_wears_the_muted_background() {
    let mut tester = wide(payments(vec![true, false, false], Sort::None));
    tester.pump();
    let selected = tester.find_text("Success").expect("the selected row");
    let plain = tester.find_text("Processing").expect("the row below it");
    let on = tester.pixel(Offset::new(selected.right() + 8.0, selected.center().dy));
    let off = tester.pixel(Offset::new(plain.right() + 8.0, plain.center().dy));
    assert!(near(on, hex(0xF5F5F5)), "data-[state=selected]:bg-muted, found {on:?}");
    assert!(near(off, hex(0xFFFFFF)), "and the rest is the page colour");
}

#[test]
fn clicking_a_sortable_header_says_which_column() {
    let sorted = Rc::new(RefCell::new(None));
    let sink = sorted.clone();
    let mut tester = wide(
        payments(vec![false; 3], Sort::None).on_sort(move |column| *sink.borrow_mut() = Some(column)),
    );
    tester.pump();
    tester.tap_text("Email");
    assert_eq!(*sorted.borrow(), Some(1), "Email is the second column");
}

#[test]
fn a_sortable_header_is_a_ghost_button_so_it_is_darker_than_the_headings_beside_it() {
    let mut tester = wide(payments(vec![false; 3], Sort::None).on_sort(|_| ()));
    tester.pump();
    let plain = tester.find_text("Status").expect("a plain heading");
    let sortable = tester.find_text("Email").expect("the sortable heading");
    // `text-muted-foreground` against a ghost button's `text-foreground`.
    let ink = |rect: Rect| darkest_row(&tester, rect.center().dx, rect.center().dy, 6).red();
    assert!(ink(sortable) < ink(plain), "the sort button should be darker: {} vs {}", ink(sortable), ink(plain));
}

#[test]
fn the_sort_direction_cycles_the_way_a_header_click_cycles() {
    assert_eq!(Sort::None.next(), Sort::Ascending);
    assert_eq!(Sort::Ascending.next(), Sort::Descending);
    assert_eq!(Sort::Descending.next(), Sort::Ascending);
}

#[test]
fn the_actions_button_says_which_row_was_pressed() {
    let pressed = Rc::new(RefCell::new(None));
    let sink = pressed.clone();
    let mut tester = wide(
        payments(vec![false; 3], Sort::None).on_action(move |row| *sink.borrow_mut() = Some(row)),
    );
    tester.pump();
    let third = tester.find_text("Failed").expect("the third row");
    let amount = tester.find_text("$721.00").expect("the third row's amount");
    tester.tap_at(Offset::new(amount.right() + ACTIONS_COLUMN / 2.0, third.center().dy));
    assert_eq!(*pressed.borrow(), Some(2));
}

#[test]
fn the_pagination_bar_counts_what_is_selected() {
    let mut tester =
        wide(payments(vec![true, false, true], Sort::None).pagination().on_next(|| ()));
    tester.pump();
    assert!(tester.has_text("2 of 3 row(s) selected."), "{:?}", tester.texts());
    assert!(tester.has_text("Previous") && tester.has_text("Next"));
}

#[test]
fn a_paging_button_with_nowhere_to_go_is_disabled() {
    let moved = Rc::new(RefCell::new(0));
    let sink = moved.clone();
    // Only `on_next` is given, so Previous is the end of the paging.
    let mut tester = wide(
        payments(vec![false; 3], Sort::None).pagination().on_next(move || *sink.borrow_mut() += 1),
    );
    tester.pump();
    tester.tap_text("Previous");
    assert_eq!(*moved.borrow(), 0, "Previous does nothing on the first page");
    tester.tap_text("Next");
    assert_eq!(*moved.borrow(), 1);
}

#[test]
fn a_data_table_without_selection_or_actions_is_just_a_table() {
    let mut tester = WidgetTester::new(page(
        DataTable::new()
            .column(DataColumn::new("Name"))
            .column(DataColumn::new("Total").right())
            .rows(vec![DataRow::new(children![Text::new("Ada"), Text::new("$10.00")])]),
    ));
    tester.pump();
    let name = tester.find_text("Name").expect("the header");
    assert!(name.left < CHECKBOX_COLUMN, "no checkbox column, found the heading at {}", name.left);
    assert!(tester.has_text("Ada") && tester.has_text("$10.00"));
}

// ---------------------------------------------------------------------------
// Dialog
// ---------------------------------------------------------------------------

/// A page with a button that opens whatever dialog the test asks for.
///
/// `context.handle()` is the long-lived context a callback needs: a
/// `BuildContext` only lives for the build it was handed to.
fn with_dialog(open: impl Fn(&ContextHandle) + 'static) -> WidgetTester {
    let open = Rc::new(open);
    let mut tester = WidgetTester::with_size(
        Shadcn::light(Builder::new(move |context| {
            let here = context.handle();
            let open = open.clone();
            Center::new(
                Column::new(children![
                    Text::new("the page underneath"),
                    Button::new("Open").on_pressed(move || open(&here)),
                ])
                .main_axis_size(MainAxisSize::Min),
            )
        })),
        crust::geometry::Size::new(600.0, 600.0),
    );
    tester.pump();
    tester
}

#[test]
fn a_dialog_goes_over_the_page_and_dims_it() {
    let mut tester = with_dialog(|cx| {
        Dialog::new().title("Are you sure?").description("This cannot be undone.").show(cx);
    });
    assert!(tester.has_text("the page underneath"));

    tester.tap_text("Open");
    assert!(tester.has_text("Are you sure?"), "the dialog is showing: {:?}", tester.texts());
    assert!(tester.has_text("This cannot be undone."));
    // `bg-black/50` over the page: the corner is dimmed, not white.
    let corner = tester.pixel(Offset::new(10.0, 10.0));
    assert!(corner.red() < 200, "the page behind should be dimmed, found {corner:?}");
}

#[test]
fn a_button_in_a_dialog_runs_its_handler_and_closes_it() {
    let pressed = Rc::new(RefCell::new(0));
    let counter = pressed.clone();
    let mut tester = with_dialog(move |cx| {
        let counter = counter.clone();
        Dialog::new()
            .title("Delete this?")
            .action(Button::new("Cancel").outline().on_pressed(|| ()))
            .action(Button::new("Delete").destructive().on_pressed(move || *counter.borrow_mut() += 1))
            .show(cx);
    });
    tester.tap_text("Open");
    assert!(tester.has_text("Delete this?"));

    tester.tap_text("Delete");
    assert_eq!(*pressed.borrow(), 1, "the handler ran");
    assert!(!tester.has_text("Delete this?"), "and it closed: {:?}", tester.texts());
}

#[test]
fn clicking_the_dimmed_page_closes_a_dialog_and_says_it_was_dismissed() {
    let dismissed = Rc::new(RefCell::new(0));
    let sink = dismissed.clone();
    let mut tester = with_dialog(move |cx| {
        let sink = sink.clone();
        Dialog::new().title("Pick one").on_dismissed(move || *sink.borrow_mut() += 1).show(cx);
    });
    tester.tap_text("Open");
    assert!(tester.has_text("Pick one"));

    // Far from the card, which is centred.
    tester.tap_at(Offset::new(20.0, 20.0));
    assert!(!tester.has_text("Pick one"), "{:?}", tester.texts());
    assert_eq!(*dismissed.borrow(), 1);
}

#[test]
fn clicking_the_dialog_itself_does_not_close_it() {
    let mut tester = with_dialog(|cx| {
        Dialog::new().title("Still here").description("Clicking me changes nothing.").show(cx);
    });
    tester.tap_text("Open");
    tester.tap_text("Still here");
    assert!(tester.has_text("Still here"), "it stayed: {:?}", tester.texts());
}

#[test]
fn an_alert_dialog_cannot_be_dismissed_by_clicking_past_it() {
    let mut tester = with_dialog(|cx| {
        AlertDialog::new("Are you absolutely sure?")
            .description("This permanently deletes your account.")
            .cancel("Cancel")
            .confirm(Button::new("Continue").destructive().on_pressed(|| ()))
            .show(cx);
    });
    tester.tap_text("Open");
    tester.tap_at(Offset::new(20.0, 20.0));
    assert!(tester.has_text("Are you absolutely sure?"), "it has to be answered: {:?}", tester.texts());

    tester.tap_text("Cancel");
    assert!(!tester.has_text("Are you absolutely sure?"), "and Cancel answers it");
}

#[test]
fn a_dialog_can_be_closed_by_whatever_opened_it() {
    let handle: Rc<RefCell<Option<OverlayEntry>>> = Default::default();
    let slot = handle.clone();
    let mut tester = with_dialog(move |cx| {
        *slot.borrow_mut() = Some(Dialog::new().title("Working…").not_dismissible().show(cx));
    });
    tester.tap_text("Open");
    assert!(tester.has_text("Working…"));

    handle.borrow().as_ref().expect("the entry").remove();
    tester.pump();
    assert!(!tester.has_text("Working…"), "{:?}", tester.texts());
}

#[test]
fn the_back_button_closes_a_dialog_before_the_page_under_it() {
    let mut tester = with_dialog(|cx| {
        Dialog::new().title("Close me").show(cx);
    });
    tester.tap_text("Open");
    assert!(tester.has_text("Close me"));
    assert!(tester.press_back(), "the back button was taken");
    assert!(!tester.has_text("Close me"), "{:?}", tester.texts());
    assert!(tester.has_text("the page underneath"), "and the page is still there");
}

#[test]
fn two_dialogs_stack_and_close_newest_first() {
    let mut tester = with_dialog(|cx| {
        Dialog::new().title("First").show(cx);
        Dialog::new().title("Second").show(cx);
    });
    tester.tap_text("Open");
    assert!(tester.has_text("First") && tester.has_text("Second"));

    tester.press_back();
    assert!(!tester.has_text("Second"), "the newest closed first: {:?}", tester.texts());
    assert!(tester.has_text("First"));
}

#[test]
fn a_dialog_needs_an_overlay_and_says_so_when_there_is_none() {
    // `Shadcn` and `MaterialApp` both provide one; a bare tree does not, and
    // a caller who wanted a dialog should hear about that.
    let mut tester = WidgetTester::new(Builder::new(|context| {
        let has = Overlay::maybe_of(context).is_some();
        Text::new(format!("overlay: {has}"))
    }));
    tester.pump();
    assert!(tester.has_text("overlay: false"));

    let mut tester = WidgetTester::new(Shadcn::light(Builder::new(|context| {
        let has = Overlay::maybe_of(context).is_some();
        Text::new(format!("overlay: {has}"))
    })));
    tester.pump();
    assert!(tester.has_text("overlay: true"), "Shadcn provides one: {:?}", tester.texts());
}

// ---------------------------------------------------------------------------
// Card
// ---------------------------------------------------------------------------

#[test]
fn a_card_is_a_bordered_box_with_its_sections_in_order() {
    let card = Card::new(children![
        CardHeader::new().title("Login").description("Enter your email to sign in."),
        CardContent::new(children![Input::new().label("Email").placeholder("m@example.com")]),
        CardFooter::new(children![Button::new("Sign in").block().on_pressed(|| ())]).stretch(),
    ])
    .width(360.0);
    let mut tester = WidgetTester::new(page(card));
    tester.pump();

    let title = tester.find_text("Login").expect("the title");
    let description = tester.find_text("Enter your email to sign in.").expect("the description");
    let field = tester.find_text("m@example.com").expect("the field");
    let button = tester.find_text("Sign in").expect("the button");
    assert!(title.top < description.top);
    assert!(description.top < field.top);
    assert!(field.top < button.top);

    // `px-6`: the header text starts 24 in from the card's edge.
    let border = tester.pixel(Offset::new(title.left - 23.5, title.center().dy));
    assert!(near(border, hex(0xE5E5E5)), "the card's border, found {border:?}");
}

// ---------------------------------------------------------------------------
// The rest
// ---------------------------------------------------------------------------

#[test]
fn a_badge_is_small_and_filled_by_its_variant() {
    let mut tester = WidgetTester::new(page(Row::new(children![
        Badge::new("Default"),
        SizedBox::new().width(8.0),
        Badge::new("Secondary").secondary(),
    ])
    .main_axis_size(MainAxisSize::Min)));
    tester.pump();
    let default = tester.find_text("Default").expect("the default badge");
    let secondary = tester.find_text("Secondary").expect("the secondary badge");
    // `px-2`: 8 either side.
    assert!(near(tester.pixel(Offset::new(default.left - 4.0, default.center().dy)), hex(0x171717)));
    assert!(near(tester.pixel(Offset::new(secondary.left - 4.0, secondary.center().dy)), hex(0xF5F5F5)));
    // `text-xs`, so a badge is shorter than a button.
    assert!(default.height < 24.0, "a badge should be small, found {}", default.height);
}

#[test]
fn a_checkbox_fills_when_it_is_checked_and_reports_the_flip() {
    let flipped = Rc::new(RefCell::new(None));
    let sink = flipped.clone();
    let mut tester = WidgetTester::new(page(
        Checkbox::new(false).label("Accept the terms").on_changed(move |now| *sink.borrow_mut() = Some(now)),
    ));
    tester.pump();
    let label = tester.find_text("Accept the terms").expect("the label");
    // `size-4` box, `gap-2` from the label: its middle is 16 to the left.
    let box_middle = Offset::new(label.left - 16.0, label.center().dy);
    assert!(near(tester.pixel(box_middle), hex(0xFFFFFF)), "an unchecked box is empty");

    tester.tap_at(box_middle);
    assert_eq!(*flipped.borrow(), Some(true), "it reports what it would become");

    let mut tester = WidgetTester::new(page(Checkbox::new(true).label("Accept").on_changed(|_| ())));
    tester.pump();
    let label = tester.find_text("Accept").expect("the label");
    // The tick is drawn across the middle, so the fill is read off a corner.
    let fill = tester.pixel(Offset::new(label.left - 21.0, label.center().dy - 5.0));
    assert!(near(fill, hex(0x171717)), "bg-primary once it is checked, found {fill:?}");
}

#[test]
fn a_switch_moves_its_thumb_to_the_end_that_is_on() {
    let mut off = WidgetTester::new(page(Switch::new(false).on_changed(|_| ())));
    off.pump();
    let mut on = WidgetTester::new(page(Switch::new(true).on_changed(|_| ())));
    on.pump();
    on.pump_and_settle();

    let middle = Offset::new(on.size().width / 2.0, on.size().height / 2.0);
    // `w-8`: a 32-wide track with a 14-wide thumb at one end of it.
    let left = Offset::new(middle.dx - 9.0, middle.dy);
    let right = Offset::new(middle.dx + 9.0, middle.dy);
    assert!(near(off.pixel(left), hex(0xFFFFFF)), "the thumb starts on the left");
    assert!(near(off.pixel(right), hex(0xE5E5E5)), "with `bg-input` track showing beside it");
    assert!(near(on.pixel(right), hex(0xFAFAFA)), "switched on, the thumb is at the other end");
    assert!(near(on.pixel(left), hex(0x171717)), "and the track behind it is the primary colour");
}

#[test]
fn a_separator_is_one_pixel_of_border_colour() {
    let mut tester = WidgetTester::new(page(SizedBox::new().width(200.0).child(Separator::new())));
    tester.pump();
    let middle = Offset::new(tester.size().width / 2.0, tester.size().height / 2.0);
    assert_hairline(&tester, middle.dx, middle.dy, hex(0xFFFFFF), hex(0xE5E5E5));
    assert!(near(tester.pixel(Offset::new(middle.dx, middle.dy - 6.0)), hex(0xFFFFFF)), "and nothing above it");
}

#[test]
fn a_separator_spans_a_column_that_does_not_stretch_its_children() {
    // A `CrossAxisAlignment::Start` column hands its children loose
    // constraints, so a line that only sets its thickness comes out a pixel
    // wide as well as a pixel tall — which is to say invisible.
    let mut tester = WidgetTester::new(page(
        Column::new(children![Text::new("above"), Separator::new(), Text::new("below")])
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .main_axis_size(MainAxisSize::Min),
    ));
    tester.pump();
    let above = tester.find_text("above").expect("the text above it");
    let below = tester.find_text("below").expect("the text below it");
    let line_y = (above.bottom() + below.top) / 2.0;
    assert_hairline(&tester, above.left + 4.0, line_y, hex(0xFFFFFF), hex(0xE5E5E5));
    // And it reaches well past the widest text in the column.
    assert_hairline(&tester, above.left + 200.0, line_y, hex(0xFFFFFF), hex(0xE5E5E5));
}

#[test]
fn a_progress_bar_fills_the_share_it_was_given() {
    let mut tester = WidgetTester::new(page(SizedBox::new().width(200.0).child(Progress::new(0.5))));
    tester.pump();
    let middle = Offset::new(tester.size().width / 2.0, tester.size().height / 2.0);
    // Half of a 200-wide bar: filled to the left of the middle, empty to the right.
    assert!(near(tester.pixel(Offset::new(middle.dx - 40.0, middle.dy)), hex(0x171717)), "the filled half");
    let empty = tester.pixel(Offset::new(middle.dx + 40.0, middle.dy));
    assert!(!near(empty, hex(0x171717)), "and the track, found {empty:?}");
}

#[test]
fn an_alert_shows_its_title_and_description() {
    let mut tester = WidgetTester::new(page(
        Alert::new().title("Your session has expired").description("Sign in again to carry on.").destructive(),
    ));
    tester.pump();
    assert!(tester.has_text("Your session has expired"));
    assert!(tester.has_text("Sign in again to carry on."));
}

#[test]
fn tabs_show_the_selected_tabs_content_and_report_a_click() {
    let picked = Rc::new(RefCell::new(None));
    let sink = picked.clone();
    let tabs = Tabs::new(0)
        .tab(Tab::new("Account").content(Text::new("Your account.")))
        .tab(Tab::new("Password").content(Text::new("Change it here.")))
        .on_changed(move |index| *sink.borrow_mut() = Some(index));
    let mut tester = WidgetTester::new(page(tabs));
    tester.pump();
    assert!(tester.has_text("Your account."));
    assert!(!tester.has_text("Change it here."), "only the selected tab's content shows");

    tester.tap_text("Password");
    assert_eq!(*picked.borrow(), Some(1));
}

#[test]
fn an_avatar_falls_back_to_initials() {
    let mut tester = WidgetTester::new(page(Avatar::new("AM")));
    tester.pump();
    assert!(tester.has_text("AM"), "the fallback is what shows with no image");
}

#[test]
fn a_skeleton_pulses() {
    let mut tester = WidgetTester::new(page(Skeleton::new().width(240.0).height(16.0)));
    tester.pump();
    assert!(tester.is_animating(), "animate-pulse keeps running");
}

// ---------------------------------------------------------------------------
// Semantics
// ---------------------------------------------------------------------------

#[test]
fn the_controls_describe_themselves_to_a_screen_reader() {
    let mut tester = WidgetTester::new(page(Column::new(children![
        Button::new("Save").on_pressed(|| ()),
        Checkbox::new(true).label("Remember me").on_changed(|_| ()),
        Switch::new(false).label("Airplane mode").on_changed(|_| ()),
    ])
    .main_axis_size(MainAxisSize::Min)));
    tester.pump();

    let tree = tester.semantics();
    let mut roles = Vec::new();
    collect(&tree, &mut roles);
    assert!(roles.contains(&(crust::semantics::Role::Button, Some("Save".to_string()))), "roles: {roles:?}");
    assert!(
        roles.iter().any(|(role, label)| *role == crust::semantics::Role::CheckBox
            && label.as_deref() == Some("Remember me")),
        "roles: {roles:?}"
    );
    assert!(
        roles
            .iter()
            .any(|(role, label)| *role == crust::semantics::Role::Switch && label.as_deref() == Some("Airplane mode")),
        "roles: {roles:?}"
    );
}

fn collect(node: &crust::semantics::Node, out: &mut Vec<(crust::semantics::Role, Option<String>)>) {
    out.push((node.properties.role, node.properties.label.clone()));
    for child in &node.children {
        collect(child, out);
    }
}
