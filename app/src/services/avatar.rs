//! The account's picture: `cloud_avatar` answers a `data:` URL (the bytes
//! sniffed by the back end); it is decoded to pixels here, on a worker, once
//! per sign-in — never by the renderer while drawing (ewe Files' gotcha: a PNG
//! handle is decoded again whenever the raster cache lets it go).

use base64::Engine as _;
use ewe::iced::widget::image;

/// The side the picture is drawn at most (the account row's 40px avatar at
/// scale 2, with room for a larger screen scale).
const SIDE: u32 = 160; // ewe-lint: allow (pixels of a decoded picture, not a layout size)

/// A `data:` URL → pixels, or None (not an image, unreadable).
pub fn decode(url: &str) -> Option<image::Handle> {
    let rest = url.strip_prefix("data:")?;
    let (meta, payload) = rest.split_once(',')?;
    let bytes = if meta.ends_with(";base64") {
        base64::engine::general_purpose::STANDARD
            .decode(payload)
            .ok()?
    } else {
        percent_decode(payload).into_bytes()
    };
    if meta.starts_with("image/svg+xml") {
        return svg(&bytes);
    }
    let img = ::image::load_from_memory(&bytes)
        .ok()?
        .thumbnail(SIDE, SIDE)
        .to_rgba8();
    let (w, h) = img.dimensions();
    Some(image::Handle::from_rgba(w, h, img.into_raw()))
}

fn svg(bytes: &[u8]) -> Option<image::Handle> {
    let mut opt = resvg::usvg::Options::default();
    // the faces libewe embeds (Geist), never a scan of every system font: an
    // avatar's letter needs one face, and the scan took ~500 ms
    {
        let db = opt.fontdb_mut();
        for face in ewe::font::FILES {
            db.load_font_data(face.to_vec());
        }
        db.set_sans_serif_family("Geist");
    }
    let tree = resvg::usvg::Tree::from_data(bytes, &opt).ok()?;
    let size = tree.size();
    let scale = SIDE as f32 / size.width().max(size.height()).max(1.0);
    let mut pix = resvg::tiny_skia::Pixmap::new(SIDE, SIDE)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pix.as_mut(),
    );
    // tiny-skia keeps premultiplied pixels; the handle wants straight RGBA
    let mut rgba = pix.take();
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        if a > 0 && a < 255 {
            for c in &mut px[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    Some(image::Handle::from_rgba(SIDE, SIDE, rgba))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) =
                u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or(""), 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mocks_svg_and_a_png_decode() {
        let svg = format!(
            "data:image/svg+xml;utf8,{}",
            crate::services::mock::AVATAR_SVG
        );
        assert!(decode(&svg).is_some());
        // a 1×1 PNG
        let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
        assert!(decode(png).is_some());
        assert!(decode("data:text/html;base64,PGh0bWw+").is_none());
        assert!(decode("https://example.net/a.png").is_none());
    }
}
