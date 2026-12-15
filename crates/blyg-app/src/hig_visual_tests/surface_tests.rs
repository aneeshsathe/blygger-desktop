//! O1, what lies on and round a surface that the pairs in
//! `contrast_tests.rs` can't name: the text fields' own colours, an
//! ornament's lines under a list's text, and the capture panel's edge where
//! the window cuts its corners.
//!
//! - A text field takes its colours from the theme. A field nothing styles
//!   draws its placeholder, caret and selection in gpui-base's own colours
//!   (its light palette's #737373, whatever the theme: 3.84:1 on Ink), so
//!   every field is drawn through `theme_ext::input` or `theme_ext::area`,
//!   or its file sets the style itself ([`AREAS`]). A source scan.
//! - A contour line behind a list is faint enough that the list's
//!   secondary text reads on it at 4.5:1.
//! - The capture panel's corner is no tighter than its window's on macOS.

use blyg_core::config::theme::{Kind, Slot};

use super::contrast_tests::over;
use crate::hig_scan_tests::{Found, hits_in, scan_crate};
use crate::key_handlers_tests::is_ident;
use crate::theme::{builtins, contrast, hsla};

/// The files that style their own text area (a ground, margins or ink that
/// isn't the page's), as `(file, areas drawn)`; each calls
/// `set_editor_style` before it draws.
const AREAS: &[(&str, usize)] = &[
    ("app/writing.rs", 1),
    ("browser/automation/mod.rs", 1),
    ("capture.rs", 1),
    ("extensions/library.rs", 1),
    ("notes/drawer.rs", 1),
    ("reading/compose.rs", 1),
    ("split.rs", 1),
];

/// Every text field or area drawn straight from gpui-base.
fn drawn(_: &[char], code: &[char]) -> Vec<Found> {
    let mut out = Vec::new();
    for name in ["Input::new(", "Textarea::new("] {
        let pat: Vec<char> = name.chars().collect();
        for pos in 0..code.len().saturating_sub(pat.len()) {
            if code[pos..pos + pat.len()] == pat[..] && (pos == 0 || !is_ident(code[pos - 1])) {
                out.push(Found {
                    pos,
                    key: name.trim_end_matches("::new(").into(),
                    what: format!("{name}…)"),
                });
            }
        }
    }
    out
}

#[test]
fn every_text_field_takes_the_themes_colours() {
    let mut hits = scan_crate(drawn);
    hits.retain(|h| h.file != "theme_ext.rs");
    for (file, n) in AREAS {
        let here = hits
            .iter()
            .filter(|h| h.file == *file && h.key == "Textarea")
            .count();
        assert_eq!(here, *n, "AREAS lists {n} in {file}");
        let src = format!("{}/src/{file}", env!("CARGO_MANIFEST_DIR"));
        // The main editor is styled where the window draws, in app.rs.
        let src = src.replace("app/writing.rs", "app.rs");
        let text = std::fs::read_to_string(&src).unwrap_or_else(|e| panic!("{src}: {e}"));
        assert!(
            text.contains(".set_editor_style("),
            "{file} styles its area"
        );
    }
    let bad: Vec<String> = hits
        .iter()
        .filter(|h| h.key == "Input" || !AREAS.iter().any(|(f, _)| *f == h.file))
        .map(|h| format!("{}:{} ({}): {}", h.file, h.line, h.func, h.what))
        .collect();
    assert!(
        bad.is_empty(),
        "{} fields that can draw in gpui-base's colours, not the theme's; draw them with \
         theme_ext::input(&state, &p) or theme_ext::area:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// The instance: Reading's search as it was drawn, and the same field
/// through the helper.
#[test]
fn the_scan_catches_readings_search() {
    let n = |src: &str| hits_in("x.rs", src, drawn).len();
    assert_eq!(n("fn f() { div().child(Input::new(search)) }"), 1);
    assert_eq!(
        n("fn f() { div().child(gpui_kit::base::input::Textarea::new(e)) }"),
        1
    );
    assert_eq!(
        n("fn f() { div().child(crate::theme_ext::input(search, &p)) }"),
        0
    );
    // The colour it drew in: gpui-base's, 3.84:1 on Ink's page.
    let grey = gpui_kit::base::Theme::default()
        .tokens
        .colors
        .muted_foreground;
    let ink = builtins().get("dark").palette;
    let c = contrast(grey, ink.bg);
    assert!((c - 3.84).abs() < 0.02, "{c:.2}");
    assert!(contrast(ink.field().muted_foreground, ink.bg) >= 4.5);
}

/// A draft's chip in the posts list is outlined in `edge()`, which the
/// contrast oracle measures on the sidebar and on a selected row; in the
/// raw `line` it vanished on Paper's and Ink's selected row and on Konkan's
/// and Cutaway's sidebar.
#[test]
fn a_drafts_chip_takes_the_edge_the_oracle_measures() {
    let src = include_str!("../app/posts_render.rs");
    let chip = &src[src.find("(\"row-pill\", ix)").expect("the chip")..];
    let at = chip.find(".border_color(").expect("its outline");
    let line = chip[at..].lines().next().unwrap_or_default();
    assert!(
        line.contains("p.edge()") && !line.contains("p.line"),
        "{line}"
    );
}

/// Konkan's contour lines ran through its titles and dates at 2.77:1
/// against the dates. Every text of the list reads on the line.
#[test]
fn a_contour_line_stays_under_the_text_it_crosses() {
    let t = builtins();
    let mut seen = 0;
    let mut bad = Vec::new();
    for id in t.registry.ids() {
        let th = t.get(&id);
        let Some(line) = crate::ornament::contour_line(&th) else {
            continue;
        };
        seen += 1;
        let o = th.slot(Slot::SidebarGround);
        assert_eq!(o.kind, Kind::Contours);
        let p = th.palette;
        for ground in o.colors.iter().skip(1).map(|c| hsla(*c)).chain([p.side]) {
            let under = over(line, ground);
            for (what, text) in [("ink", p.side_ink), ("muted", p.side_muted)] {
                let c = contrast(text, under);
                if c < 4.5 {
                    bad.push(format!("{id}: {what} on a line {c:.2}"));
                }
            }
            // Still an ornament: the line shows.
            let c = contrast(under, ground);
            if c < 1.15 {
                bad.push(format!("{id}: the line is gone, {c:.2}"));
            }
        }
    }
    assert!(seen >= 1, "Konkan has contours");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// macOS cuts every titled window's corners, and the capture panel's is
/// one: measured at 16 pt, easing into the sides a little further out
/// (macOS 27). A tighter card lost its edge in all four corners.
#[test]
fn the_capture_panels_edge_clears_the_windows_corner() {
    let t = builtins();
    for id in t.registry.ids() {
        let sheet = t.get(&id).sheet_radius;
        let r = crate::capture::panel_radius(sheet, true);
        assert!(r >= 18., "{id}: a {r} pt card in a 16 pt window corner");
        assert!(r >= sheet, "{id}: a rounder theme keeps its corner");
        let windows = crate::capture::panel_radius(sheet, false);
        assert_eq!(windows, sheet, "{id}: the theme's own elsewhere");
    }
}
