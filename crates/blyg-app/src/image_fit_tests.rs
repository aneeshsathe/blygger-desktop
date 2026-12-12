//! --- image resize --- Images shrink before they upload (studio 0.78,
//! `test-ui/image-shrink.test.ts` and `e2e/image-insert.spec.ts`).

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{DynamicImage, ImageEncoder, ImageReader, RgbImage, RgbaImage};

use crate::image_fit::{MAX_EDGE, UPLOAD_LIMIT, fit, plan};

/// A gradient with some texture, so it compresses like a picture.
fn picture(w: u32, h: u32) -> RgbImage {
    RgbImage::from_fn(w, h, |x, y| {
        let n = (x.wrapping_mul(7) ^ y.wrapping_mul(13)) % 23;
        image::Rgb([(x % 256) as u8, (y % 256) as u8, (n * 11) as u8])
    })
}

/// Noise: compresses to almost nothing, for files over the limit.
fn noise(w: u32, h: u32) -> RgbImage {
    let mut s: u32 = 0x2400;
    RgbImage::from_fn(w, h, |_, _| {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let b = s.to_le_bytes();
        image::Rgb([b[1], b[2], b[3]])
    })
}

fn jpeg(img: &RgbImage, quality: u8) -> Vec<u8> {
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, quality)
        .write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgb8,
        )
        .unwrap();
    out
}

fn png_rgba(img: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    PngEncoder::new(&mut out)
        .write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgba8,
        )
        .unwrap();
    out
}

fn dims(bytes: &[u8]) -> (u32, u32) {
    let img: DynamicImage = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .unwrap()
        .decode()
        .unwrap();
    (img.width(), img.height())
}

#[test]
fn the_plan_is_studios() {
    assert_eq!(plan(4032, 3024, 1000), Some((2400, 1800)));
    assert_eq!(plan(4800, 100, 1000), Some((2400, 50)));
    assert_eq!(
        plan(2400, 1000, UPLOAD_LIMIT),
        None,
        "at the limits: untouched"
    );
    assert_eq!(
        plan(2000, 1000, UPLOAD_LIMIT + 1),
        Some((2000, 1000)),
        "over 5 MB: encoded again at its size"
    );
    assert_eq!(plan(0, 10, UPLOAD_LIMIT + 1), None);
    assert_eq!((MAX_EDGE, UPLOAD_LIMIT), (2400, 5 * 1024 * 1024));
}

#[test]
fn a_big_photo_goes_up_at_2400_on_its_longest_side() {
    let original = jpeg(&picture(4000, 3000), 95);
    let (out, mime) = fit(original.clone(), "image/jpeg");
    assert_eq!(mime, "image/jpeg");
    assert_eq!(dims(&out), (2400, 1800));
    assert!(out.len() < original.len());
}

#[test]
fn a_small_photo_goes_up_as_it_was() {
    let original = jpeg(&picture(800, 600), 90);
    let (out, mime) = fit(original.clone(), "image/jpeg");
    assert_eq!((out, mime.as_str()), (original, "image/jpeg"));
}

#[test]
fn a_wide_png_stays_a_lossless_png() {
    let img = RgbaImage::from_fn(4800, 100, |x, y| {
        image::Rgba([
            (x % 256) as u8,
            (y * 2) as u8,
            40,
            if x % 2 == 0 { 255 } else { 128 },
        ])
    });
    let (out, mime) = fit(png_rgba(&img), "image/png");
    assert_eq!(mime, "image/png");
    assert_eq!(dims(&out), (2400, 50));
    let back = image::load_from_memory(&out).unwrap();
    assert!(back.color().has_alpha(), "transparency kept");
}

#[test]
fn a_heavy_photo_within_the_edge_is_encoded_again_at_its_size() {
    let original = jpeg(&noise(2000, 1600), 100);
    assert!(original.len() > UPLOAD_LIMIT, "{}", original.len());
    let (out, mime) = fit(original.clone(), "image/jpeg");
    assert_eq!(mime, "image/jpeg");
    assert_eq!(dims(&out), (2000, 1600));
    assert!(out.len() < original.len());
}

#[test]
fn gif_svg_and_the_unreadable_go_up_untouched() {
    for mime in ["image/gif", "image/svg+xml"] {
        let bytes = vec![1u8; UPLOAD_LIMIT + 10];
        assert_eq!(fit(bytes.clone(), mime), (bytes, mime.to_string()));
    }
    let junk = vec![0xffu8, 0xd8, 0xff, 0x00, 0x12];
    assert_eq!(
        fit(junk.clone(), "image/jpeg"),
        (junk, "image/jpeg".to_string())
    );
}

/// A JPEG's APP1 Exif segment: orientation 6 (turn 90° clockwise) and a
/// GPS block holding a position.
fn exif_segment() -> Vec<u8> {
    let mut tiff: Vec<u8> = b"II*\0".to_vec();
    tiff.extend(8u32.to_le_bytes()); // IFD0 at 8
    // IFD0: two entries.
    tiff.extend(2u16.to_le_bytes());
    // Orientation, SHORT, 1, value 6.
    tiff.extend(0x0112u16.to_le_bytes());
    tiff.extend(3u16.to_le_bytes());
    tiff.extend(1u32.to_le_bytes());
    tiff.extend(6u16.to_le_bytes());
    tiff.extend(0u16.to_le_bytes());
    // GPS IFD pointer, LONG, 1, at 38.
    tiff.extend(0x8825u16.to_le_bytes());
    tiff.extend(4u16.to_le_bytes());
    tiff.extend(1u32.to_le_bytes());
    tiff.extend(38u32.to_le_bytes());
    tiff.extend(0u32.to_le_bytes()); // no next IFD
    // GPS IFD at 38: one entry, GPSLatitudeRef "N".
    tiff.extend(1u16.to_le_bytes());
    tiff.extend(0x0001u16.to_le_bytes());
    tiff.extend(2u16.to_le_bytes());
    tiff.extend(2u32.to_le_bytes());
    tiff.extend(b"N\0\0\0");
    tiff.extend(0u32.to_le_bytes());
    let mut body = b"Exif\0\0".to_vec();
    body.extend(tiff);
    let mut seg = vec![0xff, 0xe1];
    seg.extend(((body.len() + 2) as u16).to_be_bytes());
    seg.extend(body);
    seg
}

#[test]
fn a_turned_photo_goes_up_upright_and_without_its_position() {
    let plain = jpeg(&picture(3000, 1000), 92);
    let mut original = plain[..2].to_vec(); // SOI
    original.extend(exif_segment());
    original.extend(&plain[2..]);
    let (out, mime) = fit(original, "image/jpeg");
    assert_eq!(mime, "image/jpeg");
    assert_eq!(dims(&out), (800, 2400), "turned upright, then fitted");
    let has = |needle: &[u8]| out.windows(needle.len()).any(|w| w == needle);
    assert!(!has(b"Exif\0\0"), "no EXIF left: no orientation, no GPS");
}
