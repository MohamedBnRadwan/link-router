//! Turning raw icon pixels into an image the picker can show.

use std::path::Path;

use base64::Engine;

/// Far more than an icon or a profile picture needs.
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;

/// Encodes straight (non-premultiplied) RGBA pixels as a PNG `data:` URL.
///
/// Returns `None` if the size does not match the pixel buffer.
pub fn rgba_to_png_data_url(rgba: &[u8], width: u32, height: u32) -> Option<String> {
    if width == 0 || height == 0 || rgba.len() != (width * height * 4) as usize {
        return None;
    }
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    png_data_url(&bytes)
}

/// Reads an icon file, PNG or SVG, as a `data:` URL.
pub fn icon_file_data_url(path: &Path) -> Option<String> {
    if path.extension().is_none_or(|ext| ext != "svg") {
        return png_file_data_url(path);
    }
    if std::fs::metadata(path).ok()?.len() > MAX_FILE_BYTES {
        return None;
    }
    // Pages show this in an <img>, where an SVG can't run scripts.
    let encoded = base64::engine::general_purpose::STANDARD.encode(std::fs::read(path).ok()?);
    Some(format!("data:image/svg+xml;base64,{encoded}"))
}

/// Reads a PNG file as a `data:` URL. Returns `None` if it isn't a PNG.
pub fn png_file_data_url(path: &Path) -> Option<String> {
    if std::fs::metadata(path).ok()?.len() > MAX_FILE_BYTES {
        return None;
    }
    png_data_url(&std::fs::read(path).ok()?)
}

/// Turns the bytes of a PNG file into a `data:` URL.
pub fn png_data_url(png: &[u8]) -> Option<String> {
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(png);
    Some(format!("data:image/png;base64,{encoded}"))
}

/// Converts the BGRA rows a Windows bitmap gives (bottom-up when
/// `bottom_up`) into top-down RGBA. Icons with no alpha information at all
/// are made fully opaque so they don't come out invisible.
pub fn bgra_to_rgba(bgra: &[u8], width: u32, height: u32, bottom_up: bool) -> Vec<u8> {
    let row = (width * 4) as usize;
    let mut out = Vec::with_capacity(bgra.len());
    for y in 0..height as usize {
        let src_y = if bottom_up {
            height as usize - 1 - y
        } else {
            y
        };
        for &[b, g, r, a] in bgra[src_y * row..(src_y + 1) * row].as_chunks::<4>().0 {
            out.extend_from_slice(&[r, g, b, a]);
        }
    }
    if out.as_chunks::<4>().0.iter().all(|px| px[3] == 0) {
        out.as_chunks_mut::<4>()
            .0
            .iter_mut()
            .for_each(|px| px[3] = 255);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_png_data_url() {
        let url = rgba_to_png_data_url(&[255, 0, 0, 255], 1, 1).unwrap();
        assert!(url.starts_with("data:image/png;base64,iVBOR"));
        assert!(rgba_to_png_data_url(&[0, 0, 0], 1, 1).is_none());
    }

    #[test]
    fn reads_only_png_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("picture.png");
        assert_eq!(png_file_data_url(&path), None);
        std::fs::write(&path, "not a picture").unwrap();
        assert_eq!(png_file_data_url(&path), None);
        std::fs::write(&path, b"\x89PNG\r\n\x1a\n").unwrap();
        assert_eq!(
            png_file_data_url(&path).as_deref(),
            Some("data:image/png;base64,iVBORw0KGgo=")
        );
    }

    #[test]
    fn reads_svg_icons() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("icon.svg");
        assert_eq!(icon_file_data_url(&path), None);
        std::fs::write(&path, "<svg/>").unwrap();
        assert_eq!(
            icon_file_data_url(&path).as_deref(),
            Some("data:image/svg+xml;base64,PHN2Zy8+")
        );
    }

    #[test]
    fn converts_bgra_bottom_up() {
        // 1x2 image: bottom row blue, top row red (as stored bottom-up).
        let bgra = [255, 0, 0, 255, 0, 0, 255, 255];
        let rgba = bgra_to_rgba(&bgra, 1, 2, true);
        assert_eq!(rgba, vec![255, 0, 0, 255, 0, 0, 255, 255]);
    }

    #[test]
    fn fixes_icons_without_alpha() {
        let rgba = bgra_to_rgba(&[1, 2, 3, 0], 1, 1, false);
        assert_eq!(rgba, vec![3, 2, 1, 255]);
    }
}
