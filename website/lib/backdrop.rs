//! What is behind the words.
//!
//! All of it is painted by the engine — a `CustomPaint` gets a canvas and the
//! rectangle it owns, and draws. There are no background images here, which
//! means nothing to download, nothing to go missing from a deploy, and
//! everything takes its colour from the theme.
//!
//! Each of these is painted **once per frame at most, and only while the page
//! is otherwise idle**. They are deliberately made of cheap primitives — flat
//! rectangles and circles — because this renderer is software: a backdrop that
//! needed a blur would cost more than everything on top of it.

use crust::widgets::*;

use super::theme::Palette;

/// `a` at `t = 0`, `b` at `t = 1`, straight down each channel.
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let channel = |shift: u32| {
        let from = ((a.0 >> shift) & 0xFF) as f32;
        let to = ((b.0 >> shift) & 0xFF) as f32;
        ((from + (to - from) * t).round() as u32) << shift
    };
    Color(0xFF000000 | channel(16) | channel(8) | channel(0))
}

/// How far apart the dots sit, in logical pixels.
const DOT_SPACING: f32 = 34.0;

/// A grid of dots, fading out towards the bottom.
///
/// The pattern every developer-tool site has, and for a good reason: it gives
/// a flat colour somewhere to be without competing with the text. The fade
/// matters more than the dots — a grid that runs to the bottom edge looks like
/// a texture, one that dissolves looks like depth.
pub fn dots(color: Color, background: Color) -> Widget {
    CustomPaint::new(move |canvas, rect| {
        let columns = (rect.width / DOT_SPACING).ceil() as i32;
        let rows = (rect.height / DOT_SPACING).ceil() as i32;
        for row in 0..rows {
            let y = rect.top + row as f32 * DOT_SPACING;
            // Fade with depth, so the grid dissolves rather than stopping.
            let t = (row as f32 / rows.max(1) as f32).clamp(0.0, 1.0);
            let faded = mix(color, background, t * t);
            for column in 0..columns {
                let x = rect.left + column as f32 * DOT_SPACING;
                canvas.draw_circle(Offset::new(x, y), 1.0, faded);
            }
        }
    })
    .into_widget()
}

/// A soft pool of colour, brightest at `at` and gone by `radius`.
///
/// There is no blur in the renderer, so this is concentric rings — and that is
/// why the site does not use it. Each ring is a filled circle laid over the
/// last, so a 300px pool writes millions of pixels a frame however small the
/// box around it. Measured at 4.5 ms a frame on its own at full size, and
/// around 10 ms inside the real page.
///
/// Kept because it is the right shape for the GPU backend, where overdraw is
/// what the hardware is for. On the software renderer, use [`wash`].
#[cfg(test)]
pub fn glow(color: Color, background: Color, at: Alignment, radius: f32) -> Widget {
    const RINGS: usize = 22;
    CustomPaint::new(move |canvas, rect| {
        let centre = Offset::new(
            rect.left + rect.width * (at.x + 1.0) / 2.0,
            rect.top + rect.height * (at.y + 1.0) / 2.0,
        );
        // Outermost first, so the brighter rings land on top.
        for ring in (0..RINGS).rev() {
            let t = ring as f32 / RINGS as f32;
            // Squared, so the centre stays tight and the edge is a long fade.
            canvas.draw_circle(centre, radius * (1.0 - t), mix(background, color, (1.0 - t).powi(2) * 0.9));
        }
    })
    .into_widget()
}

/// Two faint diagonals crossing the band, like a drawn-on grid.
///
/// Used where a section needs something behind it but dots would be too busy —
/// behind the numbers, for instance, where the figures are already the
/// pattern.
pub fn rules(color: Color) -> Widget {
    CustomPaint::new(move |canvas, rect| {
        let step = 64.0;
        let count = ((rect.width + rect.height) / step).ceil() as i32;
        for i in 0..count {
            let x = rect.left + i as f32 * step - rect.height;
            canvas.draw_line(
                Offset::new(x, rect.bottom()),
                Offset::new(x + rect.height, rect.top),
                color,
                1.0,
            );
        }
    })
    .into_widget()
}

/// The hero's backdrop: a wash, a pool of accent light, and the dot grid.
///
/// Three cheap layers rather than one expensive one.
pub fn hero(palette: &Palette) -> Widget {
    let dot = mix(palette.border, palette.background, if palette.dark { 0.16 } else { 0.42 });
    Stack::new(children![
        // Full width, and free: one flat rectangle per row, each written once.
        Positioned::fill(wash(palette.hero_top, palette.hero_bottom)),
        // A panel of dots, not a full-screen grid. Measured in this page:
        // full-bleed dots and a pool of light together cost 22 ms a frame
        // against 2 ms for everything else on it. A panel is a fraction of
        // that, and the pattern reads the same.
        Positioned::new(SizedBox::new().width(380.0).height(230.0).child(dots(dot, palette.hero_bottom)))
            .right(-30.0)
            .top(16.0),
    ])
    .into_widget()
}

/// How many strips the wash is painted in.
const WASH_STRIPS: usize = 64;

/// A vertical fade from `top` to `bottom`.
///
/// Crust has no gradients, so this paints one: horizontal strips, each a
/// little further along the fade, rounded to whole pixels and overlapping by
/// one so rounding can never leave a seam showing.
pub fn wash(top: Color, bottom: Color) -> Widget {
    CustomPaint::new(move |canvas, rect| {
        for i in 0..WASH_STRIPS {
            let t = i as f32 / (WASH_STRIPS - 1) as f32;
            let y = (rect.top + rect.height * (i as f32 / WASH_STRIPS as f32)).floor();
            let next = rect.top + rect.height * ((i + 1) as f32 / WASH_STRIPS as f32);
            canvas.draw_rect(Rect::from_ltwh(rect.left, y, rect.width, (next.ceil() - y) + 1.0), mix(top, bottom, t));
        }
    })
    .into_widget()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crust::geometry::Size;
    use crust::testing::WidgetTester;

    fn painted(widget: Widget, background: Color) -> usize {
        let mut tester = WidgetTester::with_size(
            ColoredBox::new(background, SizedBox::expand().child(widget)),
            Size::new(200.0, 200.0),
        );
        tester.pump();
        // Every pixel, not every other one: the dots are a pixel across and a
        // coarse sample walks straight past them.
        let mut different = 0;
        for y in 0..200 {
            for x in 0..200 {
                if tester.pixel(Offset::new(x as f32, y as f32)) != background {
                    different += 1;
                }
            }
        }
        different
    }

    #[test]
    fn the_wash_starts_and_ends_where_it_says() {
        assert_eq!(mix(Color(0xFF000000), Color(0xFFFFFFFF), 0.0), Color(0xFF000000));
        assert_eq!(mix(Color(0xFF000000), Color(0xFFFFFFFF), 1.0), Color(0xFFFFFFFF));
        let middle = mix(Color(0xFF000000), Color(0xFFFFFFFF), 0.5);
        assert!((((middle.0 >> 16) & 0xFF) as i32 - 128).abs() <= 1, "{middle:?}");
    }

    #[test]
    fn every_backdrop_actually_paints() {
        // A backdrop that draws nothing is invisible in exactly the way a
        // backdrop is meant to be, so nothing would ever report it broken.
        let bg = Color(0xFF05_1416);
        assert!(painted(dots(Color(0xFF40_90C0), bg), bg) > 50, "the dot grid drew nothing");
        assert!(
            painted(glow(Color(0xFFEA_580C), bg, Alignment::CENTER, 120.0), bg) > 200,
            "the glow drew nothing"
        );
        assert!(painted(rules(Color(0xFF30_4050)), bg) > 50, "the rules drew nothing");
        assert!(painted(wash(Color(0xFF0E_2733), bg), bg) > 200, "the wash drew nothing");
    }

    #[test]
    fn the_dot_grid_fades_towards_the_bottom() {
        // The fade is what makes it read as depth instead of wallpaper.
        let bg = Color(0xFF05_1416);
        let mut tester = WidgetTester::with_size(
            ColoredBox::new(bg, SizedBox::expand().child(dots(Color(0xFF80_A0C0), bg))),
            Size::new(200.0, 400.0),
        );
        tester.pump();
        // How far the dots are from the background, not how many there are —
        // a faded dot still differs, it just differs less, so counting them
        // measures nothing.
        let contrast = |from: i32, to: i32| {
            let mut total = 0i64;
            for y in from..to {
                for x in 0..200 {
                    let p = tester.pixel(Offset::new(x as f32, y as f32));
                    for shift in [16, 8, 0] {
                        let a = ((p.0 >> shift) & 0xFF) as i64;
                        let b = ((bg.0 >> shift) & 0xFF) as i64;
                        total += (a - b).abs();
                    }
                }
            }
            total
        };
        let near = contrast(0, 100);
        let far = contrast(300, 400);
        assert!(near > far * 2, "the grid should fade going down: {near} at the top, {far} at the bottom");
    }
}

#[cfg(test)]
mod cost {
    //! Which backdrop is affordable? A full-screen effect is painted every
    //! frame, so one that is expensive is expensive forever.
    //!
    //!     cargo test --release -- --ignored --nocapture backdrop_cost
    use super::*;
    use crust::geometry::Size;
    use crust::testing::WidgetTester;
    use std::time::Instant;

    fn time(label: &str, widget: Widget) {
        let size = Size::new(1280.0, 900.0);
        let mut tester = WidgetTester::with_size(ColoredBox::new(Color(0xFF05_1416), widget), size);
        tester.pump();
        let started = Instant::now();
        for _ in 0..30 {
            tester.pump_for(std::time::Duration::from_secs_f32(1.0 / 60.0));
        }
        println!("  {label:26} {:6.2} ms/frame", started.elapsed().as_secs_f64() * 1000.0 / 30.0);
    }

    #[test]
    #[ignore = "a measurement, not a test"]
    fn backdrop_cost() {
        let bg = Color(0xFF05_1416);
        println!();
        time("nothing", SizedBox::expand().into_widget());
        time("wash", wash(Color(0xFF0E_2733), bg));
        time("dots", dots(Color(0xFF1A_3A48), bg));
        time("rules", rules(Color(0xFF1A_2A38)));
        time("glow r=620", glow(Color(0xFF2A_1A10), bg, Alignment::new(-0.45, -0.7), 620.0));
    }
}
