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
//! the theme's own accent and with every listed one.
//!
//! Limits of the scan: it reads text. It sees a `.when(…)` whose closure
//! sets `.bg(…)` to a selection's colour by name (`sel`, `pick()`,
//! `page_sel()`, `focus_sel()`, `focus_wash()`), not a ground chosen by an
//! `if` in the argument, or bound to another name first. A hover's ground
//! isn't a selection.

use gpui_kit::Hsla;

use super::accent_tests::{accents, look};
use super::contrast_tests::{IC_EDGE, over};
use crate::hig_scan_tests::{Found, call_open, close_of, hits_in, method_calls, scan_crate};
use crate::theme::{Palette, builtins, contrast};

/// Every ground a selection draws, with the surface around it.
fn grounds(p: &Palette) -> Vec<(&'static str, Hsla, Hsla)> {
    let (bar, side, raised) = (p.on_bar(), p.on_side(), p.raised());
    vec![
        ("active title-bar button", over(bar.sel, p.bar), p.bar),
        ("selected row on the sidebar", over(p.sel, p.side), p.side),
        ("focused sources row", side.focus_wash(), p.side),
        ("selected row on the page", over(p.page_sel(), p.bg), p.bg),
        ("focused row on the page", over(p.focus_sel(), p.bg), p.bg),
        ("chosen row in a menu", over(p.pick(), raised), raised),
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

#[test]
fn a_selection_has_a_cue_at_three_to_one_under_increase_contrast() {
    sweep(|_, p| {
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
    });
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
