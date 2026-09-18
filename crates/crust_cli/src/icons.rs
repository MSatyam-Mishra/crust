//! Generates every platform's app icons from one square image.

use std::path::Path;

use anyhow::{bail, Context, Result};
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

/// The default icon for new projects.
const DEFAULT_ICON: &[u8] = include_bytes!("templates/icon.png");

pub fn load(path: Option<&Path>) -> Result<Pixmap> {
    let bytes = match path {
        Some(p) => std::fs::read(p).with_context(|| format!("cannot read {}", p.display()))?,
        None => DEFAULT_ICON.to_vec(),
    };
    let icon = Pixmap::decode_png(&bytes).context("the icon must be a PNG image")?;
    if icon.width() != icon.height() {
        bail!("the icon must be square (got {}x{})", icon.width(), icon.height());
    }
    if icon.width() < 512 {
        eprintln!("warning: icon is {}px; 1024px is recommended", icon.width());
    }
    Ok(icon)
}

/// Scales `src` to `content` px, centered on a transparent `canvas` px square.
fn render(src: &Pixmap, canvas: u32, content: u32) -> Pixmap {
    // Halve repeatedly first so large downscales stay smooth.
    let mut current = src.clone();
    while current.width() / 2 >= content.max(1) {
        let half = current.width() / 2;
        let mut next = Pixmap::new(half, half).unwrap();
        let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
        next.draw_pixmap(0, 0, current.as_ref(), &paint, Transform::from_scale(0.5, 0.5), None);
        current = next;
    }
    let mut out = Pixmap::new(canvas, canvas).unwrap();
    let scale = content as f32 / current.width() as f32;
    let offset = (canvas - content) as f32 / 2.0;
    let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..PixmapPaint::default() };
    out.draw_pixmap(
        0,
        0,
        current.as_ref(),
        &paint,
        Transform::from_scale(scale, scale).post_translate(offset, offset),
        None,
    );
    out
}

fn png(src: &Pixmap, size: u32) -> Result<Vec<u8>> {
    Ok(render(src, size, size).encode_png()?)
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes).with_context(|| format!("cannot write {}", path.display()))
}

/// A Windows `.ico` with PNG-compressed images.
fn ico(src: &Pixmap) -> Result<Vec<u8>> {
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| png(src, s)).collect::<Result<_>>()?;
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (size, data) in sizes.iter().zip(&images) {
        let dim = if *size >= 256 { 0 } else { *size as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for data in images {
        out.extend_from_slice(&data);
    }
    Ok(out)
}

/// A macOS `.icns` with PNG images.
fn icns(src: &Pixmap) -> Result<Vec<u8>> {
    let entries = [(*b"ic07", 128u32), (*b"ic08", 256), (*b"ic09", 512), (*b"ic10", 1024)];
    let mut body = Vec::new();
    for (kind, size) in entries {
        let data = png(src, size)?;
        body.extend_from_slice(&kind);
        body.extend_from_slice(&(data.len() as u32 + 8).to_be_bytes());
        body.extend_from_slice(&data);
    }
    let mut out = b"icns".to_vec();
    out.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

/// Writes the icons of the given platforms (those whose folder exists under `root`).
/// Returns the platforms that were updated.
pub fn write_all(root: &Path, src: &Pixmap, platforms: &[&str]) -> Result<Vec<&'static str>> {
    let mut done = Vec::new();
    let wants = |p: &str| platforms.contains(&p) && root.join(p).exists();

    let res = root.join("android").join("app").join("src").join("main").join("res");
    if wants("android") {
        // Legacy icons plus the foreground layer of the adaptive icon
        // (108dp canvas, artwork within the 66dp safe zone).
        for (dir, legacy) in [("mdpi", 48u32), ("hdpi", 72), ("xhdpi", 96), ("xxhdpi", 144), ("xxxhdpi", 192)] {
            let folder = res.join(format!("mipmap-{dir}"));
            write(&folder.join("ic_launcher.png"), &png(src, legacy)?)?;
            let canvas = legacy * 108 / 48;
            let content = canvas * 62 / 100;
            write(&folder.join("ic_launcher_foreground.png"), &render(src, canvas, content).encode_png()?)?;
        }
        done.push("android");
    }

    let win = root.join("windows").join("runner").join("resources");
    if wants("windows") {
        write(&win.join("app_icon.ico"), &ico(src)?)?;
        done.push("windows");
    }

    if wants("linux") {
        write(&root.join("linux").join("icon.png"), &png(src, 512)?)?;
        done.push("linux");
    }

    if wants("macos") {
        write(&root.join("macos").join("Runner").join("AppIcon.icns"), &icns(src)?)?;
        done.push("macos");
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ico_and_icns_are_well_formed() {
        let icon = load(None).unwrap();
        let ico = ico(&icon).unwrap();
        assert_eq!(&ico[0..4], &[0, 0, 1, 0], "ICO header");
        assert_eq!(u16::from_le_bytes([ico[4], ico[5]]), 7, "7 sizes");
        // Every entry points at a PNG.
        for i in 0..7 {
            let e = 6 + i * 16;
            let offset = u32::from_le_bytes(ico[e + 12..e + 16].try_into().unwrap()) as usize;
            assert_eq!(&ico[offset + 1..offset + 4], b"PNG");
        }
        let icns = icns(&icon).unwrap();
        assert_eq!(&icns[0..4], b"icns");
        assert_eq!(u32::from_be_bytes(icns[4..8].try_into().unwrap()) as usize, icns.len());
    }

    #[test]
    fn rendered_sizes() {
        let icon = load(None).unwrap();
        let small = render(&icon, 48, 48);
        assert_eq!((small.width(), small.height()), (48, 48));
        let padded = render(&icon, 108, 66);
        assert_eq!(padded.pixel(0, 0).unwrap().alpha(), 0, "adaptive foreground keeps a transparent margin");
    }
}
