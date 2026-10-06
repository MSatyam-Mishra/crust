//! Platform marks, drawn rather than downloaded.
//!
//! Crust's icons are vectors painted on a 24×24 grid — `IconData::custom`
//! hands you a canvas and a grid and you draw. So these are not image files:
//! they scale to any size, take the colour they are given, cost nothing to
//! download, and cannot go missing from a deploy.
//!
//! They are *marks*, not logos. A simplified window, a rounded phone, a globe:
//! enough to tell six platforms apart at a glance, and deliberately not any
//! company's trademark — those belong to their owners and have no place being
//! redrawn approximately.

use crust::widgets::*;

/// A desktop window: a frame with a title bar.
pub const DESKTOP: IconData = IconData::custom(|c, g, col| {
    g.polyline(c, &[(3.0, 5.0), (21.0, 5.0), (21.0, 17.0), (3.0, 17.0), (3.0, 5.0)], col);
    g.line(c, 3.0, 8.5, 21.0, 8.5, col);
    g.line(c, 8.0, 21.0, 16.0, 21.0, col);
    g.line(c, 12.0, 17.0, 12.0, 21.0, col);
});

/// A phone: a tall rounded body with a speaker slot.
pub const PHONE: IconData = IconData::custom(|c, g, col| {
    g.polyline(c, &[(7.0, 2.5), (17.0, 2.5), (17.0, 21.5), (7.0, 21.5), (7.0, 2.5)], col);
    g.line(c, 10.5, 5.5, 13.5, 5.5, col);
    g.line(c, 10.0, 18.8, 14.0, 18.8, col);
});

/// A tablet, for the larger end of the same family.
pub const TABLET: IconData = IconData::custom(|c, g, col| {
    g.polyline(c, &[(5.0, 2.5), (19.0, 2.5), (19.0, 21.5), (5.0, 21.5), (5.0, 2.5)], col);
    g.line(c, 10.0, 19.0, 14.0, 19.0, col);
});

/// A globe: a circle with a meridian and two parallels.
pub const WEB: IconData = IconData::custom(|c, g, col| {
    let r = 9.0;
    let circle = |t: f32| (12.0 + r * t.cos(), 12.0 + r * t.sin());
    let ring: Vec<(f32, f32)> =
        (0..=48).map(|i| circle(i as f32 / 48.0 * std::f32::consts::TAU)).collect();
    g.polyline(c, &ring, col);
    g.line(c, 3.0, 12.0, 21.0, 12.0, col);
    // Two meridians, as flattened ellipses.
    for squash in [0.45f32, -0.45] {
        let pts: Vec<(f32, f32)> = (0..=36)
            .map(|i| {
                let t = -std::f32::consts::FRAC_PI_2 + i as f32 / 36.0 * std::f32::consts::PI;
                (12.0 + r * squash * t.cos(), 12.0 + r * t.sin())
            })
            .collect();
        g.polyline(c, &pts, col);
    }
});

/// A penguin-ish mark for Linux: a body and two feet, no trademark.
pub const LINUX: IconData = IconData::custom(|c, g, col| {
    let pts: Vec<(f32, f32)> = (0..=36)
        .map(|i| {
            let t = i as f32 / 36.0 * std::f32::consts::TAU;
            (12.0 + 5.5 * t.cos(), 11.0 + 7.5 * t.sin())
        })
        .collect();
    g.polyline(c, &pts, col);
    g.line(c, 9.0, 19.5, 7.0, 21.5, col);
    g.line(c, 15.0, 19.5, 17.0, 21.5, col);
    g.line(c, 10.5, 8.0, 10.5, 9.5, col);
    g.line(c, 13.5, 8.0, 13.5, 9.5, col);
});

/// An apple-ish mark: a rounded body with a leaf. Again a shape, not a logo.
pub const APPLE: IconData = IconData::custom(|c, g, col| {
    let pts: Vec<(f32, f32)> = (0..=36)
        .map(|i| {
            let t = i as f32 / 36.0 * std::f32::consts::TAU;
            (12.0 + 7.0 * t.cos(), 13.5 + 7.5 * t.sin())
        })
        .collect();
    g.polyline(c, &pts, col);
    g.line(c, 12.0, 6.0, 12.0, 3.5, col);
    g.polyline(c, &[(12.0, 5.0), (15.5, 3.0), (14.5, 6.0), (12.0, 5.5)], col);
});

/// A droid-ish mark: a dome with two antennae.
pub const ANDROID: IconData = IconData::custom(|c, g, col| {
    let dome: Vec<(f32, f32)> = (0..=24)
        .map(|i| {
            let t = std::f32::consts::PI + i as f32 / 24.0 * std::f32::consts::PI;
            (12.0 + 8.0 * t.cos(), 15.0 + 8.0 * t.sin())
        })
        .collect();
    g.polyline(c, &dome, col);
    g.line(c, 4.0, 15.0, 20.0, 15.0, col);
    g.line(c, 7.0, 7.0, 9.0, 10.0, col);
    g.line(c, 17.0, 7.0, 15.0, 10.0, col);
    g.line(c, 9.5, 12.0, 9.5, 12.5, col);
    g.line(c, 14.5, 12.0, 14.5, 12.5, col);
});

/// Stacked layers, for anything about the engine or the widget tree.
pub const LAYERS: IconData = IconData::custom(|c, g, col| {
    g.polyline(c, &[(12.0, 3.0), (21.0, 8.0), (12.0, 13.0), (3.0, 8.0), (12.0, 3.0)], col);
    g.polyline(c, &[(3.0, 12.5), (12.0, 17.5), (21.0, 12.5)], col);
    g.polyline(c, &[(3.0, 16.5), (12.0, 21.5), (21.0, 16.5)], col);
});

/// A lightning bolt, for anything about speed.
pub const BOLT: IconData = IconData::custom(|c, g, col| {
    g.polyline(c, &[(13.0, 2.0), (6.0, 13.5), (11.5, 13.5), (10.5, 22.0), (18.0, 10.0), (12.5, 10.0), (13.0, 2.0)], col);
});

/// A box, for a package.
pub const PACKAGE: IconData = IconData::custom(|c, g, col| {
    g.polyline(c, &[(12.0, 2.5), (21.0, 7.0), (21.0, 17.0), (12.0, 21.5), (3.0, 17.0), (3.0, 7.0), (12.0, 2.5)], col);
    g.polyline(c, &[(3.0, 7.0), (12.0, 11.5), (21.0, 7.0)], col);
    g.line(c, 12.0, 11.5, 12.0, 21.5, col);
});

/// A paintbrush, for anything about the design system.
pub const BRUSH: IconData = IconData::custom(|c, g, col| {
    g.polyline(c, &[(7.0, 14.0), (14.5, 3.0), (19.5, 6.5), (12.0, 17.5), (7.0, 14.0)], col);
    g.polyline(c, &[(7.0, 14.0), (4.5, 19.0), (9.5, 21.0), (12.0, 17.5)], col);
});

/// Every mark, for the gallery in the docs.
pub const ALL: &[(&str, IconData)] = &[
    ("DESKTOP", DESKTOP),
    ("PHONE", PHONE),
    ("TABLET", TABLET),
    ("WEB", WEB),
    ("LINUX", LINUX),
    ("APPLE", APPLE),
    ("ANDROID", ANDROID),
    ("LAYERS", LAYERS),
    ("BOLT", BOLT),
    ("PACKAGE", PACKAGE),
    ("BRUSH", BRUSH),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crust::geometry::Size;
    use crust::testing::WidgetTester;

    #[test]
    fn every_mark_draws_something() {
        // A mark that draws nothing is an empty square on the page, and
        // nothing about the code says which one is broken — so each is
        // rendered and the pixels counted.
        for (name, data) in ALL {
            let mut tester = WidgetTester::with_size(
                ColoredBox::new(
                    Color(0xFF00_0000),
                    Center::new(Icon::new(*data).size(48.0).color(Color(0xFFFF_FFFF))),
                ),
                Size::new(80.0, 80.0),
            );
            tester.pump();
            let mut lit = 0;
            for y in 0..80 {
                for x in 0..80 {
                    if tester.pixel(Offset::new(x as f32, y as f32)).0 != 0xFF00_0000 {
                        lit += 1;
                    }
                }
            }
            assert!(lit > 40, "{name} drew only {lit} pixels — it is effectively blank");
        }
    }

    #[test]
    fn a_mark_takes_the_colour_it_is_given() {
        // Icons are vectors, not a font: the colour comes from the call site.
        let draw = |colour: Color| {
            let mut tester = WidgetTester::with_size(
                ColoredBox::new(Color(0xFF00_0000), Center::new(Icon::new(WEB).size(48.0).color(colour))),
                Size::new(80.0, 80.0),
            );
            tester.pump();
            (0..80)
                .flat_map(|y| (0..80).map(move |x| (x, y)))
                .map(|(x, y)| tester.pixel(Offset::new(x as f32, y as f32)))
                .find(|p| p.0 != 0xFF00_0000)
                .map(|p| p.0)
        };
        let orange = draw(Color(0xFFEA_580C));
        let blue = draw(Color(0xFF1E_90FF));
        assert!(orange.is_some() && blue.is_some(), "the mark drew nothing");
        assert_ne!(orange, blue, "the mark ignored the colour it was given");
    }
}
