//! O1, selections: a selected row or an active button shows, and shows no
//! less under Increase Contrast.
//!
//! Three laws. Under Increase Contrast every ground a selection draws
//! stands at least as far from the surface around it as in the theme's
//! ordinary look ([`fainter`]; Konkan's active view tab fell from 1.53:1 to
//! 1.13:1). It also has a cue at 3:1, the HIG's contrast for a thing that
//! isn't text: the ground itself, or the edge round it
//! (`Palette::selected_edge`), which must stand out from the ground it
//! outlines and from the surface around (Paper's and Ink's selected rows
//! were 1.17:1 with nothing round them). In the ordinary look there is no
//! edge. And every place that draws a selection takes the edge with the
//! ground, through `theme_ext::Selected` ([`bare`], a source scan).
//!
//! The first two hold in every built-in theme, in front and behind, with
//! the theme's own accent and with every listed one; the 3:1 cue in themes
//! of the user's own too.
//!
//! Limits of the scan: it reads text. It sees a `.when(…)` whose closure
//! sets `.bg(…)` to a selection's colour by name (`sel`, `pick()`,
//! `page_sel()`, `focus_sel()`, `focus_wash()`), not a ground chosen by an
//! `if` in the argument, or bound to another name first. A hover's ground
//! isn't a selection.

use gpui_kit::Hsla;
use proptest::prelude::*;

use super::accent_tests::{accents, look};
use super::contrast_tests::{IC_EDGE, over, user_themes};
use super::inactive_tests::user_theme_file;
use crate::hig_scan_tests::{Found, call_open, close_of, hits_in, method_calls, scan_crate};
use crate::theme::{Palette, builtins, contrast};

/// Every ground a selection draws, with the surface around it.
fn grounds(p: &Palette) -> Vec<(&'static str, Hsla, Hsla)> {
    let (bar, side, popover) = (p.on_bar(), p.on_side(), p.popover_ground());
    vec![
        ("active title-bar button", over(bar.sel, p.bar), p.bar),
        ("selected row on the sidebar", over(p.sel, p.side), p.side),
        ("focused sources row", side.focus_wash(), p.side),
        ("selected row on the page", over(p.page_sel(), p.bg), p.bg),
        ("focused row on the page", over(p.focus_sel(), p.bg), p.bg),
        ("chosen row on a sheet", over(p.pick(), p.bg), p.bg),
        ("chosen row in a menu", over(p.pick(), popover), popover),
    ]
}

/// The grounds fainter in `increased` than in `own`.
fn fainter(own: &Palette, increased: &Palette) -> Vec<String> {
    grounds(own)
        .into_iter()
        .zip(grounds(increased))
        .filter_map(|((what, g, around), (_, now, around_now))| {
            let (was, now) = (contrast(g, around), contrast(now, around_now));
            (now < was - 0.01).then(|| format!("{what}: {was:.2} → {now:.2}"))
        })
        .collect()
}

/// `law` over every built-in, in front and behind, with its own accent and
/// every listed one.
fn sweep(law: impl Fn(&Palette, &Palette) -> Vec<String>) {
    let t = builtins();
    let mut bad = Vec::new();
    for id in t.registry.ids() {
        for a in std::iter::once(None).chain(accents().into_iter().map(Some)) {
            for active in [true, false] {
                let own = look(t, &id, a, false, active).palette;
                let increased = look(t, &id, a, true, active).palette;
                for miss in law(&own, &increased) {
                    let a = a.map_or("its own".into(), |a| a.light.hex());
                    bad.push(format!("{id} (accent {a}, in front {active}) | {miss}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} misses:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn a_selection_is_never_fainter_under_increase_contrast() {
    sweep(fainter);
}

/// The instance: Konkan's active view tab under Increase Contrast,
/// #10272f on #0c222a, as it was drawn (written out here).
#[test]
fn the_law_catches_konkans_fainter_tab() {
    let own = builtins().get("konkan").palette;
    let shown = own.on_bar();
    let (was, now) = (
        contrast(shown.sel, own.bar),
        contrast(
            crate::theme::hsla(blyg_core::config::theme::Rgba(0x192e36ff)),
            own.bar,
        ),
    );
    assert!(was > 1.5 && now < 1.2, "{was:.2} → {now:.2}");
}

/// The mark of unpublished edits is 3:1 from a row's ground, selected or
/// not (Konkan's blue was 1.6:1 on its selected row).
#[test]
fn the_edited_mark_shows_on_every_row() {
    sweep(|own, increased| {
        let mut bad = Vec::new();
        for p in [own, increased] {
            for (what, mark, ground) in [
                ("a row", p.on_side().edited, p.side),
                ("the selected row", p.on_sel().edited, over(p.sel, p.side)),
            ] {
                let shows = contrast(mark, ground);
                if shows < 3. - 0.005 {
                    bad.push(format!("{what}: {shows:.2}"));
                }
            }
        }
        bad
    });
}

/// The selections in an increased palette without a cue at 3:1: neither the
/// ground itself nor an edge that stands out from it and from around it.
fn cueless(p: &Palette) -> Vec<String> {
    grounds(p)
        .into_iter()
        .filter_map(|(what, ground, around)| {
            let stands = contrast(ground, around);
            if stands >= IC_EDGE {
                return None;
            }
            let Some(edge) = p.selected_edge(around, ground) else {
                return Some(format!("{what}: {stands:.2} and no edge"));
            };
            let (inner, outer) = (contrast(edge, ground), contrast(edge, around));
            (inner < IC_EDGE || outer < IC_EDGE || edge.a < 1.0)
                .then(|| format!("{what}: its edge is {inner:.2} on it, {outer:.2} around it"))
        })
        .collect()
}

#[test]
fn a_selection_has_a_cue_at_three_to_one_under_increase_contrast() {
    sweep(|_, p| cueless(p));
}

/// A page whose selected row has the page's own lightness (1.00:1) is
/// marked by the edge alone.
#[test]
fn a_selected_row_as_light_as_its_page_has_an_edge() {
    let text = "base = light\ncolor-bg = #319acb\ncolor-accent = #b59312\n\
                color-sel = #fc3e0d\ncolor-bar = #1179d6\n";
    let themes = user_themes(&[("mine", text)]);
    let p = look(&themes, "mine", None, true, true).palette;
    let stands = contrast(p.page_sel(), p.bg);
    assert!(stands < 1.03, "the ground alone: {stands:.2}");
    assert!(p.selected_edge(p.bg, p.page_sel()).is_some());
    assert_eq!(cueless(&p), Vec::<String>::new());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    /// The same in a theme of the user's own, in front and behind.
    #[test]
    fn a_user_themes_selection_has_a_cue_under_increase_contrast(text in user_theme_file()) {
        let themes = user_themes(&[("mine", &text)]);
        prop_assume!(themes.get("mine").id == "mine");
        for active in [true, false] {
            let bad = cueless(&look(&themes, "mine", None, true, active).palette);
            prop_assert!(bad.is_empty(), "{}in front {}:\n{}", text, active, bad.join("\n"));
        }
    }
}

/// The ordinary look has no edge: only Increase Contrast asks for one.
#[test]
fn a_selection_has_no_edge_in_the_ordinary_look() {
    sweep(|p, _| {
        grounds(p)
            .into_iter()
            .filter(|(_, ground, around)| p.selected_edge(*around, *ground).is_some())
            .map(|(what, ..)| format!("{what}: an edge"))
            .collect()
    });
}

/// Where a chosen row (`pick()`) is drawn, as `(file, the ground it names as
/// the one around it, how many)`: a sheet, a drawer and a bar are `p.bg`, a
/// popup is `popover_ground()`, and the picker's rows, in both, are told.
const PICKS: &[(&str, &str, usize)] = &[
    ("ai/view.rs", "p.bg", 1),
    ("browser/view.rs", "p.bg", 1),
    ("composer/assist.rs", "p.popover_ground()", 2),
    ("composer/picker.rs", "around", 2),
    ("extensions/library.rs", "p.bg", 3),
    ("extensions/sheets.rs", "p.bg", 2),
    ("palette.rs", "p.bg", 1),
    ("reading/opml.rs", "p.bg", 1),
    ("side.rs", "p.bg", 1),
];

/// Each chosen row drawn through `Selected`, keyed by the ground around it.
fn picks(_: &[char], code: &[char]) -> Vec<Found> {
    let mut out = Vec::new();
    for m in ["selected_on", "selected_over"] {
        for pos in method_calls(code, m) {
            let open = call_open(code, pos);
            let args: String = code[open + 1..close_of(code, open)]
                .iter()
                .filter(|c| !c.is_whitespace())
                .collect();
            let args: Vec<&str> = args.trim_end_matches(',').split(',').collect();
            if args.last() != Some(&"p.pick()") {
                continue;
            }
            let around = if m == "selected_on" { "p.bg" } else { args[1] };
            out.push(Found {
                pos,
                key: around.into(),
                what: format!("{m}: around it {around}"),
            });
        }
    }
    out
}

/// The spelling menu's and the mention popup's chosen rows measured their
/// edge from the page, not from the raised ground they lie on.
#[test]
fn a_chosen_row_names_the_ground_it_lies_on() {
    let mut seen = std::collections::BTreeMap::new();
    for h in scan_crate(picks) {
        *seen.entry((h.file, h.key)).or_insert(0) += 1;
    }
    let listed = PICKS
        .iter()
        .map(|(f, g, n)| ((f.to_string(), g.to_string()), *n))
        .collect();
    assert_eq!(
        seen, listed,
        "a chosen row in a popup is .selected_over(&p, p.popover_ground(), p.pick()); \
         list a new one in PICKS once its ground is checked"
    );
}

/// What names a selection's ground in a `.bg(…)`.
const SELECTION: &[&str] = &[
    "sel",
    "sel_bg",
    "pick()",
    "page_sel()",
    "focus_sel()",
    "focus_wash()",
];

/// Each `.bg(<a selection's ground>)` set in a `.when(…)`'s closure: on the
/// element the closure is given, not on a child it adds nor in a hover.
fn bare(_: &[char], code: &[char]) -> Vec<Found> {
    let inner: Vec<(usize, usize)> = ["hover", "child", "children", "group_hover"]
        .iter()
        .flat_map(|m| method_calls(code, m))
        .map(|at| (at, close_of(code, call_open(code, at))))
        .collect();
    let mut out: Vec<Found> = Vec::new();
    for when in method_calls(code, "when") {
        let end = close_of(code, call_open(code, when));
        for bg in method_calls(&code[..end], "bg") {
            let nested = inner.iter().any(|(a, b)| when < *a && *a < bg && bg < *b);
            if bg < when || nested {
                continue;
            }
            let open = call_open(code, bg);
            let arg: String = code[open + 1..close_of(code, open)]
                .iter()
                .filter(|c| !c.is_whitespace())
                .collect();
            let last = arg.rsplit('.').next().unwrap_or_default();
            if SELECTION.contains(&last) && !out.iter().any(|f| f.pos == bg) {
                out.push(Found {
                    pos: bg,
                    key: String::new(),
                    what: format!(".bg({arg})"),
                });
            }
        }
    }
    out
}

#[test]
fn every_selected_ground_takes_its_edge() {
    let bad: Vec<String> = scan_crate(bare)
        .iter()
        .map(|h| format!("{}:{} ({}): {}", h.file, h.line, h.func, h.what))
        .collect();
    assert!(
        bad.is_empty(),
        "{} selected grounds drawn without their edge under Increase Contrast; \
         call .selected_on(&p, ground) (theme_ext::Selected) in place of .bg(ground):\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn the_scan_sees_a_selection_and_not_a_hover() {
    let n = |src: &str| hits_in("x.rs", src, bare).len();
    // The view tabs and the sidebar's drawers, as they were.
    assert_eq!(
        n("fn f() { d.when(on, |d| d.bg(p.sel).text_color(p.ink)) }"),
        1
    );
    assert_eq!(n("fn f() { d.when(on, |d| d.bg(p.pick())) }"), 1);
    assert_eq!(
        n("fn f() { d.when(selected, |d| {\n d.id(\"x\").bg(p.sel)\n }) }"),
        1
    );
    assert_eq!(n("fn f() { d.when(on, |d| d.selected_on(&p, p.sel)) }"), 0);
    assert_eq!(
        n("fn f() { d.when(ok, |d| d.hover(|s| s.bg(p.sel))) }"),
        0,
        "a hover"
    );
    assert_eq!(
        n("fn f() { d.when(new, |d| d.child(div().bg(p.pick()))) }"),
        0,
        "a badge inside it"
    );
}

/// Each `.hover(…)` whose ground is a theme's raw `sel`. That colour is
/// chosen for the sidebar's selected row and its own ink, and a hovered row
/// keeps the page's: Konkan's dark lantern put ink at 1.36:1. A palette bound
/// in the same function by `on_page()` or `on_bar()` has a `sel` its text
/// reads on, so one of those passes. Anything else, a palette handed in among
/// them, is reported.
fn hovered_on_sel(_: &[char], code: &[char]) -> Vec<Found> {
    let mut out = Vec::new();
    for hover in method_calls(code, "hover") {
        let end = close_of(code, call_open(code, hover));
        for bg in method_calls(&code[..end], "bg") {
            if bg < hover {
                continue;
            }
            let open = call_open(code, bg);
            let arg: String = code[open + 1..close_of(code, open)]
                .iter()
                .filter(|c| !c.is_whitespace())
                .collect();
            let Some(of) = arg.strip_suffix(".sel") else {
                continue;
            };
            if !reads_on_its_sel(&code[..hover], of) {
                out.push(Found {
                    pos: bg,
                    key: String::new(),
                    what: format!(".hover(… .bg({arg}))"),
                });
            }
        }
    }
    out
}

/// Whether the palette `name` was last bound, in the function `before` ends
/// in, by `on_page()` or `on_bar()`.
pub(crate) fn reads_on_its_sel(before: &[char], name: &str) -> bool {
    let before: String = before.iter().collect();
    let Some((_, bound)) = before.rsplit_once(&format!("let {name} = ")) else {
        return false;
    };
    let value = bound.split(';').next().unwrap_or_default();
    let same_fn = !bound.contains("\nfn ") && !bound.contains(" fn ");
    same_fn && (value.contains(".on_page()") || value.contains(".on_bar()"))
}

#[test]
fn no_hover_takes_the_selected_rows_ground() {
    let bad: Vec<String> = scan_crate(hovered_on_sel)
        .iter()
        .map(|h| format!("{}:{} ({}): {}", h.file, h.line, h.func, h.what))
        .collect();
    assert!(
        bad.is_empty(),
        "{} hovered rows on the raw `sel`, where the page's text may not read; \
         use `.bg(p.hover())`, under `.when(!selected, …)` on a row that can be \
         selected (its own ink may not read on the hover ground):\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn the_scan_sees_a_hover_on_sel() {
    let n = |src: &str| hits_in("x.rs", src, hovered_on_sel).len();
    // Saved's rows, as they were.
    let raw = "fn f(&self) { let p = self.palette; d.hover(|d| d.bg(p.sel)) }";
    assert_eq!(n(raw), 1);
    // A palette handed in, after another function's page palette.
    let passed = "fn a() { let p = q.on_page(); }\nfn f(p: Palette) { d.hover(|d| d.bg(p.sel)) }";
    assert_eq!(n(passed), 1);
    let page = "fn f(&self) { let p = self.palette.on_page(); d.hover(|d| d.bg(p.sel)) }";
    assert_eq!(n(page), 0, "the page's own");
    assert_eq!(n("fn f() { d.hover(|d| d.bg(p.hover())) }"), 0);
    assert_eq!(
        n("fn f() { d.when(on, |d| d.bg(p.sel)) }"),
        0,
        "a selection"
    );
}

/// What a hovered row on a sheet holds reads on the hover ground, in every
/// built-in and look.
#[test]
fn page_text_reads_on_a_hovered_row() {
    let law = |p: &Palette| {
        let texts = [
            ("ink", p.ink),
            ("muted", p.muted),
            ("accent", p.accent_text()),
            ("error", p.over_text()),
            ("warning", p.warn_text()),
        ];
        texts
            .into_iter()
            .map(|(what, c)| (what, contrast(c, p.hover())))
            .filter(|(_, c)| *c < p.text_min())
            .map(|(what, c)| format!("{what} on a hovered row: {c:.2}"))
            .collect::<Vec<_>>()
    };
    sweep(|own, increased| [law(own), law(increased)].concat());
}
