//! (macOS) The real thing: the helper `build.rs` compiled from
//! `packaging/ocr/burrow-ocr.swift`, found the way the app finds it, run on
//! a PNG of known text drawn here (in Inter, the app's own font, through
//! resvg), with Vision reading it. The first run on a machine loads
//! Vision's model, which takes seconds; later runs take a fraction of one.

use std::path::Path;

use super::super::{Refusal, scan, system_reader};

/// `lines` drawn black on white, 40 px Inter, one per row, a blank row
/// where a line is empty: a page with a paragraph break.
fn draw(lines: &[&str], path: &Path) {
    use resvg::{tiny_skia, usvg};
    let (w, h) = (1400u32, 120 + 70 * lines.len() as u32);
    let mut rows = String::new();
    for (i, l) in lines.iter().enumerate() {
        if !l.is_empty() {
            rows.push_str(&format!(
                r#"<tspan x="60" y="{}">{l}</tspan>"#,
                100 + 70 * i
            ));
        }
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><rect width="100%" height="100%" fill="white"/><text font-family="Inter" font-size="40" fill="black">{rows}</text></svg>"#
    );
    let mut opt = usvg::Options::default();
    opt.fontdb_mut()
        .load_font_data(include_bytes!("../../assets/fonts/inter/Inter-Regular.ttf").to_vec());
    let tree = usvg::Tree::from_str(&svg, &opt).expect("the page's SVG");
    let mut pixmap = tiny_skia::Pixmap::new(w, h).expect("a pixmap");
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
    // Opaque everywhere, so its premultiplied pixels are plain RGBA.
    image::RgbaImage::from_raw(w, h, pixmap.data().to_vec())
        .expect("the pixels")
        .save(path)
        .expect("the PNG");
}

/// The build put the helper where the app looks, and it reads a page:
/// the broken word joined, the lines of a paragraph joined, the blank
/// line kept.
#[test]
fn the_helper_reads_a_page_of_known_text() {
    let dir = tempfile::tempdir().unwrap();
    let page = dir.path().join("notice.png");
    draw(
        &[
            "The east slipway is closed for re-",
            "pairs until the spring tide.",
            "",
            "Ask at the office for a key.",
        ],
        &page,
    );
    let text = scan(&*system_reader(), &page).unwrap_or_else(|r| panic!("{r:?}"));
    assert_eq!(
        text,
        "The east slipway is closed for repairs until the spring tide.\n\nAsk at the \
         office for a key."
    );
}

/// A file named as an image that isn't one is the helper's refusal, by
/// name, not text and not a crash.
#[test]
fn the_helper_refuses_a_file_that_isnt_an_image() {
    let dir = tempfile::tempdir().unwrap();
    let fake = dir.path().join("torn.png");
    std::fs::write(&fake, b"not a picture").unwrap();
    assert_eq!(
        scan(&*system_reader(), &fake),
        Err(Refusal::Unreadable {
            name: "torn.png".into()
        })
    );
}

/// A blank page has no text.
#[test]
fn the_helper_finds_no_text_on_a_blank_page() {
    let dir = tempfile::tempdir().unwrap();
    let page = dir.path().join("blank.png");
    draw(&[""], &page);
    assert_eq!(scan(&*system_reader(), &page), Err(Refusal::NoText));
}

/// A helper that never answers is stopped at its limit, and only it: the
/// read comes back as [`Refusal::TimedOut`] once the child it started has
/// been killed and reaped (`read_with` waits for it), not when the child
/// would have finished. The stand-in is a script that `exec`s a long sleep,
/// so the process the runner started is the one that hangs.
#[test]
fn a_helper_that_never_answers_is_stopped_at_its_limit() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let hang = dir.path().join("burrow-ocr");
    std::fs::write(&hang, "#!/bin/sh\nexec /bin/sleep 30\n").unwrap();
    std::fs::set_permissions(&hang, std::fs::Permissions::from_mode(0o755)).unwrap();
    let page = dir.path().join("notice.png");
    assert_eq!(
        super::super::helper::read_with(&hang, &page, std::time::Duration::from_millis(300)),
        Err(Refusal::TimedOut)
    );
}
