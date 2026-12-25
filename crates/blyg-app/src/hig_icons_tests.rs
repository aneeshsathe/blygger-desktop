//! The icons (HIG plan 03:L-E, G7): the toolbar's standard actions draw the
//! HIG's standard metaphors, every bundled icon is one the licence notice
//! names, and a disclosure is drawn with the chevron icon, never a text
//! triangle.

use crate::app::toolbar::{ICONS, icon_svg};
use crate::platform_text::scan;

/// The toolbar actions the HIG's standard-icons table (*Icons*, "Standard
/// icons") has a metaphor for, and the Lucide icon that draws it. New Post
/// is Compose (a pencil over a square), not Add (a plus, for adding an
/// item to a collection); Delete is a trash can.
const STANDARD: &[(&str, &str, &str)] = &[
    ("NewDraft", "square-pen", "Compose"),
    ("DeleteDraft", "trash-2", "Delete"),
    ("FocusSearch", "search", "Search"),
];

#[test]
fn standard_actions_draw_the_standard_icons() {
    let table = crate::keymap::table();
    for (action, icon, hig) in STANDARD {
        let row = table
            .iter()
            .find(|k| k.action == *action)
            .unwrap_or_else(|| panic!("no {action} row"));
        assert_eq!(row.icon, Some(*icon), "{action} is the HIG's {hig}");
        assert!(icon_svg(icon).is_some(), "{icon} is bundled");
    }
}

/// A disclosure's two chevrons are bundled icons.
#[test]
fn the_disclosure_chevrons_are_bundled() {
    for name in ["chevron-right", "chevron-down"] {
        let svg = icon_svg(name).unwrap_or_else(|| panic!("{name} isn't bundled"));
        let text = std::str::from_utf8(svg).expect("an SVG is text");
        assert!(text.contains("currentColor"), "{name} takes its colour");
    }
}

/// `packaging/THIRD_PARTY.md` names every bundled icon (the licence notice
/// is per icon), and nothing that isn't bundled.
#[test]
fn the_licence_notice_names_the_bundled_icons() {
    let notice = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../packaging/THIRD_PARTY.md"
    ));
    let row = notice
        .lines()
        .find(|l| l.starts_with("| Lucide ("))
        .expect("the Lucide row");
    let names = row
        .split_once('(')
        .and_then(|(_, r)| r.split_once(')'))
        .map(|(n, _)| n)
        .expect("(names)");
    let mut listed: Vec<&str> = names.split(',').map(str::trim).collect();
    let mut bundled: Vec<&str> = ICONS.iter().map(|(n, _)| *n).collect();
    listed.sort_unstable();
    bundled.sort_unstable();
    assert_eq!(listed, bundled);
}

/// The text triangles a disclosure used to be drawn with (not ▶, which
/// says "play" on a video's placeholder).
const TRIANGLES: [char; 8] = ['▸', '▾', '▿', '▹', '▴', '▵', '◂', '▼'];

/// A literal that draws a disclosure's triangle as text: the triangle
/// alone, or leading its label ("▸ Details"). A triangle after words (a
/// pop-up's "v5 · current ▾", a submenu's "Folder ▸") isn't one.
fn is_text_disclosure(text: &str) -> bool {
    let mut c = text.trim_start().chars();
    c.next().is_some_and(|first| TRIANGLES.contains(&first))
        && c.next().is_none_or(char::is_whitespace)
}

fn text_disclosures(src: &str) -> Vec<String> {
    scan::literals(src)
        .into_iter()
        .filter(|l| is_text_disclosure(&l.text))
        .map(|l| format!("{}: {:?}", l.line, l.text))
        .collect()
}

/// A disclosure's triangle is the chevron icon (`toolbar::chevron`): a
/// text glyph sits on the font's baseline, takes the font's weight and
/// size, and isn't the shape the HIG's disclosure controls draw.
#[test]
fn no_disclosure_is_drawn_with_a_text_triangle() {
    let mut bad = Vec::new();
    for (path, src) in scan::crate_sources() {
        bad.extend(
            text_disclosures(&src)
                .into_iter()
                .map(|l| format!("{path}:{l}")),
        );
    }
    assert!(
        bad.is_empty(),
        "draw a disclosure with toolbar::chevron(open, ..), not a text triangle:\n{}",
        bad.join("\n")
    );
}

/// The scan catches the sources pane's folder triangle and the checkpoint
/// sheet's "▸ Details" as they were, and lets a pop-up's or a submenu's
/// trailing triangle, and a video's play mark, through.
#[test]
fn the_scan_catches_the_old_triangles() {
    let old = r#"fn f() {
        d.child(if expanded { "▾" } else { "▸" });
        d.child(if many { "▾" } else { "▿" });
        d.child(if open { "▾ Details" } else { "▸ Details" });
        let label = format!("{name} ▸");
        let pill = "v5 · current ▾";
        let video = format!("▶ video · {host}");
    }"#;
    assert_eq!(
        text_disclosures(old),
        [
            "2: \"▾\"",
            "2: \"▸\"",
            "3: \"▾\"",
            "3: \"▿\"",
            "4: \"▾ Details\"",
            "4: \"▸ Details\""
        ]
    );
}
