//! HIG 03:L-C, the glass-in-spirit material (`theme_ext::material`): one
//! "regular" material for floating chrome (toolbar groups, sheets and
//! cards, popovers, toasts, the capture panel), never for content.
//!
//! - Rule 7 of the plan's section 2: text on the material reads against the
//!   composite of its tint over the darkest and the lightest thing that can
//!   lie beneath it, not against the tint alone. What lies beneath is
//!   content (an image can be black or white) or, under the capture panel,
//!   the desktop, so the backdrops are black and white; and as nothing here
//!   says whether a frame blends in sRGB or in linear light, both blends
//!   are measured. Every built-in theme (as the registry lists them), in
//!   front and behind, plain and under Increase Contrast.
//! - Reduce Transparency: the tint at alpha 1, the highlight kept.
//! - Increase Contrast: opaque, with an edge 3:1 from its tint and from the
//!   page around it.
//! - An inactive window: flat (no highlight, no shadow) and opaque.
//! - O5: the material can't be made outside `theme_ext` (a private type and
//!   constructor), and the helpers that draw it are called only from the
//!   reviewed chrome files below, never from a content module.

use std::path::Path;

use gpui_kit::{Hsla, Rgba, black, white};

use super::material::{MOST_SEE_THROUGH, Material, Surface};
use crate::a11y_display::{Display, force};
use crate::theme::{Palette, builtins, contrast, mix};
use crate::theme_inactive::{quiet, quiet_increased};

/// `fill` laid over the opaque `back`, blended in sRGB (as `theme::mix`).
fn over_srgb(fill: Hsla, back: Hsla) -> Hsla {
    mix(back, Hsla { a: 1.0, ..fill }, fill.a)
}

fn linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn encoded(l: f32) -> f32 {
    let v = if l <= 0.0031308 {
        l * 12.92
    } else {
        1.055 * l.powf(1. / 2.4) - 0.055
    };
    v.clamp(0., 1.)
}

/// `fill` laid over the opaque `back`, blended in linear light.
fn over_linear(fill: Hsla, back: Hsla) -> Hsla {
    let (f, b) = (fill.to_rgb(), back.to_rgb());
    let a = fill.a;
    let ch = |x: f32, y: f32| encoded(linear(x) * a + linear(y) * (1. - a));
    Rgba {
        r: ch(f.r, b.r),
        g: ch(f.g, b.g),
        b: ch(f.b, b.b),
        a: 1.,
    }
    .into()
}

/// The four worst grounds the material can make: over black and white, in
/// both blends.
fn worst_grounds(fill: Hsla) -> [(&'static str, Hsla); 4] {
    [
        ("over black (sRGB)", over_srgb(fill, black())),
        ("over white (sRGB)", over_srgb(fill, white())),
        ("over black (linear)", over_linear(fill, black())),
        ("over white (linear)", over_linear(fill, white())),
    ]
}

/// Each built-in theme's four looks, by name: in front and behind, plain
/// and increased (as `Themes::pick_for` builds them).
fn looks() -> Vec<(String, Palette)> {
    let themes = builtins();
    let mut out = Vec::new();
    for id in themes.registry.ids() {
        let own = themes.get(&id);
        let increased = own.increased();
        let behind = quiet(&own);
        let both = quiet_increased(&behind, &increased);
        out.push((id.clone(), own.palette));
        out.push((format!("{id} (inactive)"), behind.palette));
        out.push((format!("{id} (increased)"), increased.palette));
        out.push((format!("{id} (inactive, increased)"), both.palette));
    }
    out
}

/// Rule 7: every text each surface carries reads at the palette's text
/// minimum on the material laid over black and over white.
#[test]
fn text_on_the_material_reads_over_the_worst_backdrop() {
    let mut bad = Vec::new();
    let mut table = Vec::new();
    for (name, p) in looks() {
        for s in Surface::ALL {
            let m = Material::of(s, &p);
            let mut least = f32::MAX;
            for (what, text) in s.texts(&p) {
                for (back, ground) in worst_grounds(m.fill()) {
                    let c = contrast(text, ground);
                    least = least.min(c);
                    if c < p.text_min() {
                        bad.push(format!(
                            "{name}: {} {what} {back}: {c:.2} < {}",
                            s.name(),
                            p.text_min()
                        ));
                    }
                }
            }
            table.push(format!(
                "{name:32} {:8} alpha {:.2}  worst text {least:.2}",
                s.name(),
                m.alpha()
            ));
        }
    }
    eprintln!("{}", table.join("\n"));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The regular variant: never more see-through than its floor, and the
/// tint is the surface's own opaque ground.
#[test]
fn the_material_is_the_regular_variant() {
    for (name, p) in looks() {
        for s in Surface::ALL {
            let m = Material::of(s, &p);
            assert!(
                (MOST_SEE_THROUGH..=1.).contains(&m.alpha()),
                "{name}: {} alpha {}",
                s.name(),
                m.alpha()
            );
            assert_eq!(m.tint().a, 1., "{name}: {} tint", s.name());
            assert_eq!(
                m.fill(),
                Hsla {
                    a: m.alpha(),
                    ..m.tint()
                }
            );
        }
    }
}

/// It is glass in spirit somewhere: in the plain light and dark themes the
/// toolbar's groups let what is under them show (else the material is a
/// solid ground with extra steps).
#[test]
fn the_toolbar_groups_are_see_through_in_light_and_dark() {
    for id in ["light", "dark"] {
        let p = builtins().get(id).palette;
        let m = Material::of(Surface::Bar, &p);
        assert!(m.alpha() < 1., "{id}: {}", m.alpha());
        assert!(m.highlight().is_some(), "{id}: no highlight");
        assert!(m.shadow().is_some(), "{id}: no shadow");
    }
}

/// Reduce Transparency: the tint at alpha 1, with its highlight.
#[test]
fn reduce_transparency_makes_the_material_opaque() {
    let _rt = force(Display {
        reduce_transparency: true,
        ..Display::default()
    });
    for (name, p) in looks() {
        for s in Surface::ALL {
            let m = Material::of(s, &p);
            assert_eq!(m.alpha(), 1., "{name}: {}", s.name());
            assert_eq!(m.fill(), m.tint(), "{name}: {}", s.name());
            if !p.behind {
                assert!(m.highlight().is_some(), "{name}: {}", s.name());
            }
        }
    }
}

/// Increase Contrast: opaque, with an edge 3:1 from its own tint; and the
/// surface stands 3:1 from the page around it, by that edge or, where no
/// edge can be 3:1 from both (a mid-tone tint on a light page), by its
/// tint.
#[test]
fn increase_contrast_makes_it_opaque_with_an_edge() {
    for (name, p) in looks() {
        for s in Surface::ALL {
            let m = Material::of(s, &p);
            if !p.increased {
                assert_eq!(m.edge(), None, "{name}: {}", s.name());
                continue;
            }
            assert_eq!(m.alpha(), 1., "{name}: {}", s.name());
            let edge = m
                .edge()
                .unwrap_or_else(|| panic!("{name}: {} has no edge", s.name()));
            let inside = contrast(edge, m.tint());
            assert!(
                inside >= 3.,
                "{name}: {} edge on its tint: {inside:.2}",
                s.name()
            );
            let outside = contrast(edge, p.bg).max(contrast(m.tint(), p.bg));
            assert!(
                outside >= 3.,
                "{name}: {} on the page: {outside:.2}",
                s.name()
            );
        }
    }
}

/// An inactive window doesn't use materials (`windows § macOS window
/// states`): flat and opaque.
#[test]
fn an_inactive_window_draws_the_material_flat() {
    for (name, p) in looks() {
        assert_eq!(p.behind, name.contains("inactive"), "{name}");
        for s in Surface::ALL {
            let m = Material::of(s, &p);
            if p.behind {
                assert_eq!(m.alpha(), 1., "{name}: {}", s.name());
                assert_eq!(m.highlight(), None, "{name}: {}", s.name());
                assert!(m.shadow().is_none(), "{name}: {}", s.name());
            }
        }
    }
}

// ---------------------------------------------------------- where it goes

/// The helpers in `theme_ext` that draw the material.
const MATERIAL_HELPERS: &[&str] = &[
    "bar_group",
    "sheet",
    "card",
    "popover",
    "popover_with",
    "toast",
    "capture_card",
];

/// Content (rule 1 of section 2): the posts list's rows, the editor, the
/// reader, the stream, quote boxes and the theme's ornaments. A file or a
/// folder (ending in `/`) under `src/`.
const CONTENT: &[&str] = &[
    "app/posts.rs",
    "app/posts_render.rs",
    "app/posts_index.rs",
    "app/writing.rs",
    "app/edit.rs",
    "app/text_blocks.rs",
    "studio/",
    "reading/stream.rs",
    "reading/list.rs",
    "reading/lineage.rs",
    "reading/original.rs",
    "notes/quote.rs",
    "ornament.rs",
    "under_rows.rs",
];

/// The floating chrome that may draw it, each with what floats there.
const CHROME: &[(&str, &str)] = &[
    ("toolbar.rs", "the toolbar's groups"),
    ("title_menu.rs", "the title row's menus"),
    ("palette.rs", "the command palette's sheet"),
    ("sheet/mod.rs", "sheets"),
    ("extensions/sheets.rs", "an extension's sheet"),
    ("extensions/reading_slots.rs", "a reading slot's sheet"),
    ("ai/view.rs", "the AI sheet"),
    ("notes/drawer.rs", "the notes drawer's menu"),
    ("onboarding/mod.rs", "the welcome card"),
    ("onboarding/tutorial.rs", "the tour's cards"),
    ("app/chrome.rs", "toasts"),
    ("capture.rs", "the capture panel"),
    ("hover_card.rs", "the hover card"),
    (
        "composer/assist.rs",
        "the writing popups (mentions, spelling)",
    ),
];

fn is_content(rel: &str) -> bool {
    CONTENT
        .iter()
        .any(|c| rel == *c || (c.ends_with('/') && rel.starts_with(c)))
}

/// The material helpers `text` names through a `theme_ext::` path (a call,
/// or a name in a `use theme_ext::{…}`).
fn material_calls(text: &str) -> Vec<String> {
    let ident = |s: &str| -> String {
        s.trim()
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect()
    };
    let mut out = Vec::new();
    for (at, m) in text.match_indices("theme_ext::") {
        let rest = &text[at + m.len()..];
        let names: Vec<String> = match rest.strip_prefix('{') {
            Some(inner) => inner
                .split('}')
                .next()
                .unwrap_or("")
                .split(',')
                .map(ident)
                .collect(),
            None => vec![ident(rest)],
        };
        out.extend(
            names
                .into_iter()
                .filter(|n| MATERIAL_HELPERS.contains(&n.as_str())),
        );
    }
    out
}

fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, Vec<String>)>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("src is readable")
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for path in entries {
        let rel = path
            .strip_prefix(root)
            .expect("under src")
            .to_string_lossy()
            .replace('\\', "/");
        if path.is_dir() {
            walk(&path, root, out);
            continue;
        }
        let test_file = rel.ends_with("_tests.rs") || rel.ends_with("/tests.rs");
        if !rel.ends_with(".rs") || test_file || rel == "theme_ext.rs" {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("readable");
        let calls = material_calls(&text);
        if !calls.is_empty() {
            out.push((rel, calls));
        }
    }
}

/// O5: the material's helpers are called from the reviewed chrome files
/// alone, and no content module is ever one of them.
#[test]
fn the_material_stays_out_of_content() {
    for (file, _) in CHROME {
        assert!(!is_content(file), "{file} is content, not chrome");
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    walk(&root, &root, &mut found);
    let mut bad = Vec::new();
    for (rel, calls) in &found {
        if is_content(rel) {
            bad.push(format!("{rel}: content draws the material ({calls:?})"));
        } else if !CHROME.iter().any(|(f, _)| f == rel) {
            bad.push(format!(
                "{rel}: draws the material ({calls:?}) but isn't on the chrome list"
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert!(found.len() >= 10, "the scan finds the chrome: {found:?}");
}

/// The scan's instances: a popover drawn in the stream, a sheet imported by
/// name; and what it lets through: the palette's grounds, other helpers.
#[test]
fn the_scan_catches_the_material_in_content() {
    assert_eq!(
        material_calls(".map(|d| crate::theme_ext::popover(d, &self.theme))"),
        ["popover"]
    );
    assert_eq!(
        material_calls("use crate::theme_ext::{Round as _, sheet};"),
        ["sheet"]
    );
    assert!(is_content("reading/stream.rs") && is_content("studio/reader.rs"));
    for fine in [
        ".bg(p.sheet_ground())",
        "crate::theme_ext::chip(d, theme, on)",
        "crate::theme_ext::popover_ground",
        "use crate::theme_ext::{Round as _, Selected};",
    ] {
        assert!(material_calls(fine).is_empty(), "{fine}");
    }
}

/// Each floating surface draws the material: `theme_ext`'s helpers make it,
/// and the toast, the capture panel, the hover card and the writing popups
/// are drawn through them rather than on a ground of their own.
#[test]
fn every_floating_surface_draws_the_material() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let read = |f: &str| std::fs::read_to_string(src.join(f)).expect("readable");
    let ext = read("theme_ext.rs");
    for helper in MATERIAL_HELPERS {
        let start = ext
            .find(&format!("pub fn {helper}<"))
            .unwrap_or_else(|| panic!("no theme_ext::{helper}"));
        let body = &ext[start..];
        let body = &body[..body.find("\n}\n").expect("a body")];
        assert!(
            body.contains("Material::of("),
            "theme_ext::{helper} doesn't draw the material"
        );
    }
    for (file, helper) in [
        ("app/chrome.rs", "theme_ext::toast("),
        ("capture.rs", "theme_ext::capture_card("),
        ("hover_card.rs", "theme_ext::popover_with("),
        ("composer/assist.rs", "theme_ext::popover_with("),
    ] {
        assert!(read(file).contains(helper), "{file} doesn't call {helper}");
    }
}
