//! Reading SVG path data into a [`Path`].
//!
//! Icon sets publish their shapes as the `d` attribute of an SVG `<path>`.
//! Being able to read that directly means any of them can be used — Simple
//! Icons, Lucide, Material Symbols — without an SVG renderer, a build step, or
//! a conversion by hand.
//!
//! ```no_run
//! use crust::widgets::*;
//!
//! // Simple Icons' Windows mark, on its own 24x24 grid.
//! const WINDOWS: IconData = IconData::svg("M0 0h11.377v11.372H0Zm12.623 0H24v11.372H12.623Z");
//! ```
//!
//! Every command in the specification is supported: `M L H V C S Q T A Z`, in
//! both absolute and relative forms, including the elliptical arcs that circles
//! and rounded shapes are drawn with.
//!
//! Malformed data yields whatever was understood up to the problem rather than
//! an error. An icon is decoration: half a shape is a better failure than a
//! panic in the middle of a frame.

use crate::canvas::Path;

/// Parses SVG path data, in the coordinate space it was written in.
pub fn parse(data: &str) -> Path {
    let mut path = Path::new();
    let mut p = Parser { bytes: data.as_bytes(), at: 0 };

    // Where the pen is, where the current subpath began, and the control point
    // a smooth curve reflects. The last is what `S` and `T` need.
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let (mut start_x, mut start_y) = (0.0f32, 0.0f32);
    let mut last_cubic: Option<(f32, f32)> = None;
    let mut last_quad: Option<(f32, f32)> = None;
    let mut command = 0u8;

    loop {
        p.skip_separators();
        let next = match p.peek() {
            Some(c) => c,
            None => break,
        };
        if next.is_ascii_alphabetic() {
            command = next;
            p.at += 1;
        } else if command == 0 {
            // Numbers before any command: nothing to do with them.
            break;
        } else if command == b'M' {
            // "A moveto is followed by implicit lineto commands."
            command = b'L';
        } else if command == b'm' {
            command = b'l';
        }

        let relative = command.is_ascii_lowercase();
        let (dx, dy) = if relative { (x, y) } else { (0.0, 0.0) };

        match command.to_ascii_uppercase() {
            b'M' => {
                let Some((px, py)) = p.pair() else { break };
                x = px + dx;
                y = py + dy;
                start_x = x;
                start_y = y;
                path.move_to(x, y);
                last_cubic = None;
                last_quad = None;
            }
            b'L' => {
                let Some((px, py)) = p.pair() else { break };
                x = px + dx;
                y = py + dy;
                path.line_to(x, y);
                last_cubic = None;
                last_quad = None;
            }
            b'H' => {
                let Some(px) = p.number() else { break };
                x = px + dx;
                path.line_to(x, y);
                last_cubic = None;
                last_quad = None;
            }
            b'V' => {
                let Some(py) = p.number() else { break };
                y = py + dy;
                path.line_to(x, y);
                last_cubic = None;
                last_quad = None;
            }
            b'C' => {
                let (Some((x1, y1)), Some((x2, y2)), Some((px, py))) = (p.pair(), p.pair(), p.pair()) else { break };
                let (x1, y1) = (x1 + dx, y1 + dy);
                let (x2, y2) = (x2 + dx, y2 + dy);
                x = px + dx;
                y = py + dy;
                path.cubic_to(x1, y1, x2, y2, x, y);
                last_cubic = Some((x2, y2));
                last_quad = None;
            }
            b'S' => {
                let (Some((x2, y2)), Some((px, py))) = (p.pair(), p.pair()) else { break };
                // The first control point mirrors the previous one.
                let (x1, y1) = match last_cubic {
                    Some((cx, cy)) => (2.0 * x - cx, 2.0 * y - cy),
                    None => (x, y),
                };
                let (x2, y2) = (x2 + dx, y2 + dy);
                x = px + dx;
                y = py + dy;
                path.cubic_to(x1, y1, x2, y2, x, y);
                last_cubic = Some((x2, y2));
                last_quad = None;
            }
            b'Q' => {
                let (Some((x1, y1)), Some((px, py))) = (p.pair(), p.pair()) else { break };
                let (x1, y1) = (x1 + dx, y1 + dy);
                x = px + dx;
                y = py + dy;
                path.quad_to(x1, y1, x, y);
                last_quad = Some((x1, y1));
                last_cubic = None;
            }
            b'T' => {
                let Some((px, py)) = p.pair() else { break };
                let (x1, y1) = match last_quad {
                    Some((cx, cy)) => (2.0 * x - cx, 2.0 * y - cy),
                    None => (x, y),
                };
                x = px + dx;
                y = py + dy;
                path.quad_to(x1, y1, x, y);
                last_quad = Some((x1, y1));
                last_cubic = None;
            }
            b'A' => {
                let (Some(rx), Some(ry), Some(rotation), Some(large), Some(sweep), Some((px, py))) =
                    (p.number(), p.number(), p.number(), p.flag(), p.flag(), p.pair())
                else {
                    break;
                };
                let (to_x, to_y) = (px + dx, py + dy);
                arc(&mut path, x, y, rx, ry, rotation, large, sweep, to_x, to_y);
                x = to_x;
                y = to_y;
                last_cubic = None;
                last_quad = None;
            }
            b'Z' => {
                path.close();
                x = start_x;
                y = start_y;
                last_cubic = None;
                last_quad = None;
            }
            _ => break,
        }
    }
    path
}

/// An elliptical arc, as cubic segments.
///
/// SVG describes an arc by where it ends and which of the four possible
/// ellipses to take; the renderer wants curves. This is the conversion from
/// the specification's implementation notes, then each 90-degree slice as a
/// cubic — which is accurate to about one part in a thousand, far finer than
/// an icon is ever drawn.
#[allow(clippy::too_many_arguments)]
fn arc(path: &mut Path, x0: f32, y0: f32, rx: f32, ry: f32, rotation: f32, large: bool, sweep: bool, x: f32, y: f32) {
    // Degenerate radii mean a straight line, which is what the spec says.
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 || (x0 - x).abs() < f32::EPSILON && (y0 - y).abs() < f32::EPSILON {
        path.line_to(x, y);
        return;
    }

    let phi = rotation.to_radians();
    let (cos, sin) = (phi.cos(), phi.sin());

    // Into the ellipse's own frame.
    let dx2 = (x0 - x) / 2.0;
    let dy2 = (y0 - y) / 2.0;
    let x1 = cos * dx2 + sin * dy2;
    let y1 = -sin * dx2 + cos * dy2;

    // Radii too small to reach are scaled up until they just do.
    let lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if lambda > 1.0 {
        let scale = lambda.sqrt();
        rx *= scale;
        ry *= scale;
    }

    let sign = if large == sweep { -1.0 } else { 1.0 };
    let numerator = (rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1).max(0.0);
    let denominator = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let coefficient = if denominator == 0.0 { 0.0 } else { sign * (numerator / denominator).sqrt() };
    let cx1 = coefficient * rx * y1 / ry;
    let cy1 = -coefficient * ry * x1 / rx;

    // Back out to the page.
    let cx = cos * cx1 - sin * cy1 + (x0 + x) / 2.0;
    let cy = sin * cx1 + cos * cy1 + (y0 + y) / 2.0;

    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| {
        let dot = ux * vx + uy * vy;
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt();
        let mut a = if len == 0.0 { 0.0 } else { (dot / len).clamp(-1.0, 1.0).acos() };
        if ux * vy - uy * vx < 0.0 {
            a = -a;
        }
        a
    };

    let start = angle(1.0, 0.0, (x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut sweep_angle = angle((x1 - cx1) / rx, (y1 - cy1) / ry, (-x1 - cx1) / rx, (-y1 - cy1) / ry);
    if !sweep && sweep_angle > 0.0 {
        sweep_angle -= std::f32::consts::TAU;
    } else if sweep && sweep_angle < 0.0 {
        sweep_angle += std::f32::consts::TAU;
    }

    // One cubic per quarter turn or less: the error of the standard
    // approximation grows with the angle covered.
    let segments = (sweep_angle.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let each = sweep_angle / segments as f32;
    // The magic number that makes a cubic follow a circular arc.
    let alpha = 4.0 / 3.0 * (each / 4.0).tan();

    let mut theta = start;
    for _ in 0..segments {
        let next = theta + each;
        let point = |t: f32| {
            let (ct, st) = (t.cos(), t.sin());
            (cx + rx * ct * cos - ry * st * sin, cy + rx * ct * sin + ry * st * cos)
        };
        let derivative = |t: f32| {
            let (ct, st) = (t.cos(), t.sin());
            (-rx * st * cos - ry * ct * sin, -rx * st * sin + ry * ct * cos)
        };
        let (px, py) = point(theta);
        let (nx, ny) = point(next);
        let (dpx, dpy) = derivative(theta);
        let (dnx, dny) = derivative(next);
        path.cubic_to(px + alpha * dpx, py + alpha * dpy, nx - alpha * dnx, ny - alpha * dny, nx, ny);
        theta = next;
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    /// Commas and whitespace separate numbers and mean nothing else.
    fn skip_separators(&mut self) {
        while let Some(c) = self.peek() {
            if c == b',' || c.is_ascii_whitespace() {
                self.at += 1;
            } else {
                break;
            }
        }
    }

    fn number(&mut self) -> Option<f32> {
        self.skip_separators();
        let start = self.at;
        if matches!(self.peek(), Some(b'+') | Some(b'-')) {
            self.at += 1;
        }
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.at += 1;
        }
        if self.peek() == Some(b'.') {
            self.at += 1;
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.at += 1;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            let exponent = self.at;
            self.at += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.at += 1;
            }
            if matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    self.at += 1;
                }
            } else {
                // Not an exponent after all — "1e" is a 1 followed by a letter.
                self.at = exponent;
            }
        }
        if self.at == start {
            return None;
        }
        std::str::from_utf8(&self.bytes[start..self.at]).ok()?.parse().ok()
    }

    /// An arc's two flags are single digits and may run straight into the next
    /// number, so they cannot be read as ordinary numbers.
    fn flag(&mut self) -> Option<bool> {
        self.skip_separators();
        match self.peek() {
            Some(b'0') => {
                self.at += 1;
                Some(false)
            }
            Some(b'1') => {
                self.at += 1;
                Some(true)
            }
            _ => None,
        }
    }

    fn pair(&mut self) -> Option<(f32, f32)> {
        Some((self.number()?, self.number()?))
    }
}
