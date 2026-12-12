//! Images shrink before they upload (studio 0.78, `image-shrink.ts`).
//!
//! A JPEG, PNG or WebP whose longest side is over [`MAX_EDGE`] px, or whose
//! file is over [`UPLOAD_LIMIT`], is scaled to fit and encoded again:
//! photos as JPEG at quality 85 (the studio's 0.85), PNG lossless. GIF, SVG
//! and anything else go up untouched, and so does anything the re-encode
//! doesn't make smaller, or can't read.
//!
//! The pixels are turned upright first (EXIF orientation), and the new file
//! carries no EXIF at all: no orientation left to apply twice, and no GPS
//! position. The colour profile (ICC) is kept where the format holds one.
//!
//! Where the studio's browser encodes WebP lossy, this crate's encoder only
//! writes lossless WebP: a WebP is written lossless when that is smaller,
//! else as a JPEG at 85 when it has no transparency, else left as it was.
//! A PNG still over the limit after shrinking tries lossless WebP too (the
//! studio tries lossy WebP at 0.9).

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageReader};

/// The longest side an upload keeps, in pixels.
pub const MAX_EDGE: u32 = 2400;
/// Files over this many bytes are encoded again even when small enough.
pub const UPLOAD_LIMIT: usize = 5 * 1024 * 1024;
/// JPEG quality (the studio's 0.85).
pub const QUALITY: u8 = 85;

/// The new size for an image `w`×`h` taking `bytes`, when it needs one:
/// `None` leaves it as it is (`shrinkPlan`).
pub fn plan(w: u32, h: u32, bytes: usize) -> Option<(u32, u32)> {
    if w == 0 || h == 0 {
        return None;
    }
    let long = w.max(h);
    if long <= MAX_EDGE && bytes <= UPLOAD_LIMIT {
        return None;
    }
    if long <= MAX_EDGE {
        return Some((w, h));
    }
    let scale = f64::from(MAX_EDGE) / f64::from(long);
    let fit = |v: u32| ((f64::from(v) * scale).round() as u32).max(1);
    Some((fit(w), fit(h)))
}

/// `bytes` of type `mime`, made fit to upload: the new bytes and type, or
/// the originals when there's nothing to gain (or it can't be read).
pub fn fit(bytes: Vec<u8>, mime: &str) -> (Vec<u8>, String) {
    if !matches!(mime, "image/jpeg" | "image/png" | "image/webp") {
        return (bytes, mime.to_string());
    }
    match shrink(&bytes, mime) {
        Some((out, ty)) if out.len() < bytes.len() => (out, ty.to_string()),
        _ => (bytes, mime.to_string()),
    }
}

fn shrink(bytes: &[u8], mime: &str) -> Option<(Vec<u8>, &'static str)> {
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let orientation = decoder.orientation().ok()?;
    let icc = decoder.icc_profile().ok().flatten();
    let mut img = DynamicImage::from_decoder(decoder).ok()?;
    img.apply_orientation(orientation);
    let (w, h) = plan(img.width(), img.height(), bytes.len())?;
    if (w, h) != (img.width(), img.height()) {
        img = img.resize_exact(w, h, FilterType::Lanczos3);
    }
    let opaque = !img.color().has_alpha();
    match mime {
        "image/jpeg" => Some((jpeg(&img, icc)?, "image/jpeg")),
        "image/png" => {
            let png = png(&img, icc.clone())?;
            if png.len() <= UPLOAD_LIMIT {
                return Some((png, "image/png"));
            }
            let webp = webp(&img, icc)?;
            Some(if webp.len() < png.len() {
                (webp, "image/webp")
            } else {
                (png, "image/png")
            })
        }
        _ => {
            let lossless = webp(&img, icc.clone());
            if let Some(w) = lossless.filter(|w| w.len() < bytes.len()) {
                return Some((w, "image/webp"));
            }
            opaque
                .then(|| jpeg(&img, icc))
                .flatten()
                .map(|j| (j, "image/jpeg"))
        }
    }
}

fn encode<E: ImageEncoder>(mut enc: E, img: &DynamicImage, icc: Option<Vec<u8>>) -> Option<()> {
    if let Some(p) = icc {
        // A format that can't hold one simply goes without.
        let _ = enc.set_icc_profile(p);
    }
    enc.write_image(
        img.as_bytes(),
        img.width(),
        img.height(),
        img.color().into(),
    )
    .ok()
}

fn jpeg(img: &DynamicImage, icc: Option<Vec<u8>>) -> Option<Vec<u8>> {
    // JPEG holds 8-bit grey or RGB, and no alpha (only an opaque image
    // gets here).
    let flat = match img {
        DynamicImage::ImageLuma8(_) | DynamicImage::ImageRgb8(_) => img.clone(),
        _ => DynamicImage::ImageRgb8(img.to_rgb8()),
    };
    let mut out = Vec::new();
    encode(JpegEncoder::new_with_quality(&mut out, QUALITY), &flat, icc)?;
    Some(out)
}

fn png(img: &DynamicImage, icc: Option<Vec<u8>>) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    encode(PngEncoder::new(&mut out), img, icc)?;
    Some(out)
}

fn webp(img: &DynamicImage, icc: Option<Vec<u8>>) -> Option<Vec<u8>> {
    // The WebP encoder takes 8-bit RGB(A) only.
    let img = if img.color().has_alpha() {
        DynamicImage::ImageRgba8(img.to_rgba8())
    } else {
        DynamicImage::ImageRgb8(img.to_rgb8())
    };
    let mut out = Vec::new();
    encode(WebPEncoder::new_lossless(&mut out), &img, icc)?;
    Some(out)
}
