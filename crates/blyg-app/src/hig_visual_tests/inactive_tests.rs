//! 03:M-G, the palette half: what an inactive window's quiet theme
//! (`theme_inactive::quiet`, [`Palette::unemphasized`]) changes, in every
//! built-in theme and in generated themes of the user's own (HIG *color*,
//! *windows*: an inactive window is subdued, its selection unemphasized).
//!
//! The laws: the selection, the sidebar's accent marks and the title-bar
//! ink go quiet; links keep their colour; no selection ground ends further
//! from the surface it sits on than the theme's own; every text pair the
//! contrast oracle lists that reads in a theme's own palette still reads in
//! its quiet one. `contrast_tests.rs` also holds each built-in's quiet
//! palette to every pair outright; the window half (the main window swaps
//! the quiet palette in and out) is `app/inactive_window_tests.rs`.

use std::sync::Arc;

use gpui_kit::Hsla;
use proptest::prelude::*;

use super::contrast_tests::{ic_misses, ic_violations, measure, over, pairs, user_themes, washes};
use crate::a11y_display::Display;
use crate::theme::{Palette, Theme, Themes, builtins, contrast};
use crate::theme_inactive::quiet;

/// Themes whose title-bar ink can't be muted at all: Paper's is already its
/// muted grey (5.13:1), and any lighter no longer reads on the active view
/// tab's ground, which the oracle holds 1.1:1 from the bar. Shrink only:
/// `papers_title_ink_is_refused_its_first_step` fails once it isn't.
const TITLE_INK_EXEMPT: &[&str] = &["light"];

/// Every built-in theme, by id.
fn every_builtin() -> Vec<(String, Arc<Theme>)> {
    let t = builtins();
    t.registry
        .ids()
        .into_iter()
        .map(|id| {
            let th = t.get(&id);
            (id, th)
        })
        .collect()
}

/// Theme `id` as the app picks it for a window, with Increase Contrast on
/// or off, in front or behind.
pub(super) fn look(themes: &Themes, id: &str, increase: bool, active: bool) -> Arc<Theme> {
    let prefs = crate::prefs::Prefs {
        theme: id.into(),
        ..crate::prefs::Prefs::default()
    };
    let display = Display {
        increase_contrast: increase,
        ..Display::default()
    };
    themes.pick_for(&prefs, gpui_kit::WindowAppearance::Light, display, active)
}

/// HSL saturation, for the "lost most of its colour" laws.
fn saturation(c: Hsla) -> f32 {
    c.s
}

/// The grounds a selection draws, each with the surface it sits on, laid
/// over that surface (a translucent `sel` is drawn over the sidebar).
fn selection_grounds(p: &Palette) -> Vec<(&'static str, Hsla, Hsla)> {
    let bar = p.on_bar();
    let raised = p.raised();
    let side = p.on_side();
    vec![
        ("selected row on the sidebar", over(p.sel, p.side), p.side),
        ("selected row on the page", over(p.page_sel(), p.bg), p.bg),
        ("chosen menu row", over(p.pick(), raised), raised),
        ("active title-bar button", over(bar.sel, p.bar), p.bar),
        (
            "focused sources row",
            over(side.focus_wash(), p.side),
            p.side,
        ),
    ]
}

/// What gets louder between a theme in front (`p`) and behind (`u`): a
/// selection ground further from its surface, or the title ink further
/// from the bar.
pub(super) fn louder(id: &str, p: &Palette, u: &Palette) -> Vec<String> {
    let mut bad = Vec::new();
    let (was, now) = (contrast(p.bar_ink, p.bar), contrast(u.bar_ink, u.bar));
    if now > was + 0.01 {
        bad.push(format!(
            "{id}: the title ink went louder ({was:.3} → {now:.3})"
        ));
    }
    for ((what, was, under), (_, now, under_now)) in
        selection_grounds(p).into_iter().zip(selection_grounds(u))
    {
        let (was, now) = (contrast(was, under), contrast(now, under_now));
        if now > was + 0.01 {
            bad.push(format!(
                "{id}: {what} went further from its surface ({was:.3} → {now:.3})"
            ));
        }
    }
    bad
}

/// The thresholds the look behind (`behind`) misses under Increase Contrast
/// that the look in front meets. A user theme whose colours pull against
/// each other (a mid-tone page with a wash on it, say) misses some in front
/// already: that is `Palette::increased`'s limit, not the inactive window's,
/// and `a_user_theme_reads_under_increase_contrast` says how far it goes.
pub(super) fn newly_under(front: &Theme, behind: &Theme) -> Vec<String> {
    let pair = |v: &String| {
        v.rsplit_once(": ")
            .map_or(v.clone(), |(p, _)| p.to_string())
    };
    let already: Vec<String> = ic_violations(front).iter().map(pair).collect();
    let mut bad = ic_violations(behind);
    bad.retain(|v| !already.contains(&pair(v)));
    bad
}

/// What went wrong between a theme's own palette and its quiet one: what
/// got [`louder`], and a text pair that read and no longer does.
pub(super) fn regressions(id: &str, own: &Theme, quiet: &Theme) -> Vec<String> {
    let (p, u) = (own.palette, quiet.palette);
    let mut bad = louder(id, &p, &u);
    let quiet_pairs = pairs(&u, washes(quiet));
    for pr in pairs(&p, washes(own)) {
        let min = pr.need.min();
        if measure(&pr) < min {
            continue; // the theme's own doesn't read either: the oracle's job
        }
        let Some(q) = quiet_pairs.iter().find(|q| q.what == pr.what) else {
            bad.push(format!("{id}: no quiet pair {}", pr.what));
            continue;
        };
        if pr.bg.a < 1.0 || q.bg.a < 1.0 {
            // A translucent ground (a user's `#rrggbbaa` sel): the oracle
            // measures its colour without the surface under it, which isn't
            // what's drawn. `a_translucent_selection_stays_quiet` lays it
            // over the sidebar.
            continue;
        }
        if measure(q) < min {
            bad.push(format!(
                "{id}: {} read at {:.2} and reads at {:.2} when inactive",
                pr.what,
                measure(&pr),
                measure(q)
            ));
        }
    }
    bad
}

/// The selected row goes quiet: greyer than the theme's own, and no
/// further from the sidebar it sits on (`regressions` holds the other
/// grounds).
#[test]
fn the_selection_is_unemphasized_in_every_builtin() {
    let mut bad = Vec::new();
    for (id, th) in every_builtin() {
        let (p, u) = (th.palette, quiet(&th).palette);
        if u.sel == p.sel {
            bad.push(format!("{id}: sel unchanged"));
        }
        if saturation(p.sel) > 0.02 && saturation(u.sel) > saturation(p.sel) * 0.5 + 0.01 {
            bad.push(format!(
                "{id}: sel saturation {:.2} → {:.2}",
                saturation(p.sel),
                saturation(u.sel)
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// No selection ground of a built-in ends further from its surface, and
/// every text pair still reads (Shola's page selection went louder when its
/// quiet `sel` fell under `page_sel`'s threshold and switched branch).
#[test]
fn no_builtin_gets_louder_or_harder_to_read_when_inactive() {
    let mut bad = Vec::new();
    for (id, th) in every_builtin() {
        bad.extend(regressions(&id, &th, &quiet(&th)));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Links keep their colour: the HIG's *color* page unemphasizes selection,
/// not links, and grey links are hard to find in a window someone reads
/// beside the active one. The sidebar's accent marks go quiet.
#[test]
fn links_keep_their_colour_and_the_sidebar_marks_go_quiet() {
    let mut bad = Vec::new();
    for (id, th) in every_builtin() {
        let (p, u) = (th.palette, quiet(&th).palette);
        if u.accent != p.accent {
            bad.push(format!("{id}: the page accent (links) changed"));
        }
        let (was, now) = (saturation(p.side_accent), saturation(u.side_accent));
        if was > 0.1 && now > was * 0.5 {
            bad.push(format!("{id}: side accent saturation {was:.2} → {now:.2}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The title-bar ink is muted, by at least a tenth of its contrast on the
/// bar, in every built-in but the named exemptions.
#[test]
fn the_title_bar_ink_is_muted_in_every_builtin() {
    let mut bad = Vec::new();
    for (id, th) in every_builtin() {
        let (p, u) = (th.palette, quiet(&th).palette);
        let (was, now) = (contrast(p.bar_ink, p.bar), contrast(u.bar_ink, p.bar));
        let exempt = TITLE_INK_EXEMPT.contains(&id.as_str());
        if (!exempt && now > was * 0.9) || now > was + 0.01 {
            bad.push(format!("{id}: title-bar ink {was:.2} → {now:.2}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The exemption is real: Paper's first, smallest mute step is refused.
#[test]
fn papers_title_ink_is_refused_its_first_step() {
    for id in TITLE_INK_EXEMPT {
        let p = builtins().get(id).palette;
        assert_eq!(
            p.title_ink_at(0.05),
            None,
            "{id}'s title ink can be muted now: drop it from TITLE_INK_EXEMPT"
        );
    }
}

/// The quiet palette changes nothing else: the page, its ink, links, the
/// bars' grounds and the status colours are the theme's own.
#[test]
fn the_rest_of_the_palette_is_the_themes_own() {
    for (id, th) in every_builtin() {
        let (p, u) = (th.palette, quiet(&th).palette);
        let restored = Palette {
            sel: p.sel,
            sel_ink: p.sel_ink,
            sel_muted: p.sel_muted,
            text_selection: p.text_selection,
            side_accent: p.side_accent,
            bar_ink: p.bar_ink,
            ..u
        };
        // And it says it is behind, for the material (03:L-C).
        assert!(u.behind && !p.behind, "{id}");
        let restored = Palette {
            behind: false,
            ..restored
        };
        assert_eq!(restored, p, "{id}");
    }
}

/// A translucent `sel` (`#rrggbbaa`, THEMES.md) stays quiet: it was drawn
/// louder and its text unreadable when the mix moved its alpha toward the
/// opaque page.
#[test]
fn a_translucent_selection_stays_quiet() {
    let files = [
        ("faint-sel-light", "base = light\ncolor-sel = #00000010\n"),
        ("faint-sel-dark", "base = dark\ncolor-sel = #ffffff14\n"),
    ];
    let themes = user_themes(&files);
    let mut bad = Vec::new();
    for (id, _) in files {
        let th = themes.get(id);
        assert_eq!(th.id, id);
        let q = quiet(&th);
        let (p, u) = (th.palette, q.palette);
        let (was, now) = (
            contrast(over(p.sel, p.side), p.side),
            contrast(over(u.sel, p.side), p.side),
        );
        if now > was + 0.01 {
            bad.push(format!("{id}: the row went louder ({was:.2} → {now:.2})"));
        }
        let ink = contrast(u.sel_ink, over(u.sel, p.side));
        if ink < 4.5 {
            bad.push(format!("{id}: selected-row ink at {ink:.2}"));
        }
        bad.extend(regressions(id, &th, &q));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The four looks of a theme: its own, quiet behind another window,
/// increased under Increase Contrast, and both, quieted first and increased
/// after (from the links' colour in front, which they keep).
#[test]
fn pick_for_composes_quiet_then_increased() {
    let themes = user_themes(&[("mine", "base = dark\ncolor-sel = #7a5cff\n")]);
    for id in themes.registry.ids() {
        let own = themes.get(&id);
        let pick = |increase, active| look(&themes, &id, increase, active).palette;
        assert_eq!(pick(false, true), own.palette, "{id}: in front");
        assert_eq!(
            pick(false, false),
            own.palette.unemphasized(),
            "{id}: behind"
        );
        assert_eq!(pick(true, true), own.palette.increased(), "{id}: increased");
        let both = Palette {
            accent: own.palette.increased().accent,
            ..own.palette.unemphasized()
        }
        .increased();
        // Where increasing the quiet palette overshot the look in front, it
        // is drawn back toward that: the `louder` laws' matter, not this one's.
        if louder(&id, &pick(true, true), &both).is_empty() {
            assert_eq!(pick(true, false), both, "{id}: behind and increased");
        }
    }
}

/// `Themes` builds each look once: a window picking its theme every frame
/// (About, the capture panel) gets the same one back, not a fresh palette.
#[test]
fn each_look_is_built_once() {
    let themes = user_themes(&[("mine", "base = dark\n")]);
    for id in ["light", "konkan", "mine"] {
        for (increase, active) in [(false, true), (false, false), (true, true), (true, false)] {
            let pick = || look(&themes, id, increase, active);
            assert!(
                Arc::ptr_eq(&pick(), &pick()),
                "{id}: increased {increase}, active {active}: built again"
            );
        }
    }
}

/// Nor under Increase Contrast, whose grounds and title ink are moved
/// again after the quieting: behind is never louder than in front.
#[test]
fn no_builtin_gets_louder_behind_under_increase_contrast() {
    let t = builtins();
    let mut bad = Vec::new();
    for id in t.registry.ids() {
        let front = look(t, &id, true, true).palette;
        let behind = look(t, &id, true, false).palette;
        bad.extend(louder(&id, &front, &behind));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Behind another window under Increase Contrast: links keep the colour
/// they have in front, and the sidebar's marks are still the quieter ones.
#[test]
fn links_keep_their_colour_behind_under_increase_contrast() {
    let t = builtins();
    let mut bad = Vec::new();
    for id in t.registry.ids() {
        let front = look(t, &id, true, true).palette;
        let behind = look(t, &id, true, false).palette;
        if behind.accent != front.accent {
            bad.push(format!("{id}: the page accent (links) changed"));
        }
        let (was, now) = (
            saturation(front.side_accent),
            saturation(behind.side_accent),
        );
        if was > 0.1 && now > was * 0.6 {
            bad.push(format!("{id}: side accent saturation {was:.2} → {now:.2}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// `#rrggbb` (or `#rrggbbaa`) for a theme file.
fn hex(rgb: u32, alpha: Option<u8>) -> String {
    match alpha {
        Some(a) => format!("#{:06x}{a:02x}", rgb & 0xff_ffff),
        None => format!("#{:06x}", rgb & 0xff_ffff),
    }
}

/// A theme file of the user's own: a light or dark base, and any of a page,
/// ink, muted, accent, selected row (sometimes translucent), title bar and
/// its ink, and a sidebar of its own with its text.
pub(super) fn user_theme_file() -> impl Strategy<Value = String> {
    let colour = any::<u32>();
    (
        any::<bool>(),
        prop::collection::vec(proptest::option::weighted(0.6, colour), 10),
        proptest::option::weighted(0.2, 0x08u8..0xc0),
    )
        .prop_map(|(dark, cs, sel_alpha)| {
            let keys = [
                "bg",
                "ink",
                "muted",
                "accent",
                "sel",
                "bar",
                "bar-ink",
                "side",
                "side-ink",
                "side-accent",
            ];
            let mut text = format!("base = {}\n", if dark { "dark" } else { "light" });
            for (key, c) in keys.iter().zip(cs) {
                if let Some(c) = c {
                    let alpha = if *key == "sel" { sel_alpha } else { None };
                    text.push_str(&format!("color-{key} = {}\n", hex(c, alpha)));
                }
            }
            text
        })
}

/// A bright page whose quote box is the selected row's dark blue. Text that
/// reads on one of the two can't read on the other, and Increase Contrast
/// left the page's ink reading in the quote box alone: 1.4:1 on the page.
const DARK_QUOTE: &str = "base = light\ncolor-bg = #4be2bf\ncolor-ink = #4e88d2\n\
    color-sel = #464c69\ncolor-bar = #687500\n";

/// Both windows meet every one of Increase Contrast's thresholds there: the
/// page keeps its ink, and the quote box comes to the page's side.
#[test]
fn a_dark_quote_box_doesnt_take_the_pages_ink() {
    let themes = user_themes(&[("mine", DARK_QUOTE)]);
    assert_eq!(themes.get("mine").id, "mine");
    let mut bad = Vec::new();
    for active in [true, false] {
        for v in ic_violations(&look(&themes, "mine", true, active)) {
            bad.push(format!("in front {active}: {v}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Themes found by running the law below over thousands: each lost a
/// threshold behind under Increase Contrast that it met in front, when the
/// quiet palette was only increased.
#[test]
fn themes_that_lost_a_threshold_behind_keep_it() {
    let mut bad = Vec::new();
    for text in [
        // Muted text on a toggle's trough: 6.16.
        "base = dark\ncolor-bg = #576643\ncolor-accent = #9ac853\ncolor-bar = #e97d66\n\
         color-side = #d4f384\n",
        // Text on a chosen row (6.24) and on a page-selected one (6.78).
        "base = dark\ncolor-bg = #845d88\ncolor-accent = #5cfd5e\ncolor-bar = #3300f2\n\
         color-bar-ink = #558478\ncolor-side = #b673de\ncolor-side-ink = #f0d459\n\
         color-side-accent = #739245\n",
        // The page's selected ground gone into the page: 1.00.
        "base = dark\ncolor-bg = #bc74af\ncolor-ink = #644f8f\ncolor-muted = #d89d3b\n\
         color-accent = #36a20a\ncolor-sel = #3dce0c\ncolor-bar = #240d89\n\
         color-side-ink = #95e9ef\ncolor-side-accent = #96d1e1\n",
        // The page's line and control edges gone with its ink: 1.59.
        DARK_QUOTE,
    ] {
        let themes = user_themes(&[("mine", text)]);
        assert_eq!(themes.get("mine").id, "mine", "{text}");
        let (front, behind) = (
            look(&themes, "mine", true, true),
            look(&themes, "mine", true, false),
        );
        let lost = newly_under(&front, &behind);
        if !lost.is_empty() {
            bad.push(format!("{text}{}", lost.join("\n")));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n\n"));
}

/// What of theme `mine`'s active view tab and derived quote box doesn't
/// read, in each look (under Increase Contrast, where the page moves, the
/// quote box is `a_user_theme_reads_under_increase_contrast`'s).
fn unread_tabs_and_quotes(themes: &Themes) -> Vec<String> {
    let mut bad = Vec::new();
    for (increase, active) in [(false, true), (false, false), (true, true), (true, false)] {
        let p = look(themes, "mine", increase, active).palette;
        let bar = p.on_bar();
        let tab = over(bar.sel, p.bar);
        let mut held = vec![
            ("the active tab's label", contrast(bar.ink, tab), 4.5),
            ("the blyg switcher", contrast(p.bar_ink, tab), 4.5),
        ];
        // A wash of ink that shows (1.12:1) takes that much off the ink's own
        // contrast, so page ink with no more than that to spare on a bar near
        // white or black leaves no ground that does both. It keeps the text.
        if contrast(bar.ink, p.bar) >= p.text_min() * 1.15 {
            held.push(("the active tab's ground", contrast(tab, p.bar), 1.1));
        }
        if !increase && contrast(p.ink, p.bg) >= 4.5 {
            let quote = contrast(p.ink, over(p.quote_bg, p.bg));
            held.push(("quote ink", quote, 4.5));
        }
        for (what, c, min) in held {
            if c < min {
                bad.push(format!(
                    "increased {increase}, in front {active}: {what} at {c:.2} < {min}"
                ));
            }
        }
    }
    bad
}

/// A pale selected row in a dark theme: the active view tab's ground is
/// `sel` only where the bar's text reads on it.
#[test]
fn a_pale_selection_doesnt_hide_the_active_tab() {
    let text = "base = dark\ncolor-bg = #2d2705\ncolor-sel = #c8fd98\n";
    let bad = unread_tabs_and_quotes(&user_themes(&[("mine", text)]));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A title ink that only just reads on Paper's near-white bar is darkened
/// until the active tab's ground can show behind it (1.04:1, it was).
#[test]
fn a_faint_title_ink_leaves_the_active_tab_a_ground() {
    let text = "base = light\ncolor-bar-ink = #15708a\n";
    let bad = unread_tabs_and_quotes(&user_themes(&[("mine", text)]));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A light theme with only a dark selected row: its quote boxes take that
/// colour by default, and the page's ink didn't read there. One the file
/// writes is kept as written, the selected row's colour too.
#[test]
fn a_derived_quote_box_reads_and_a_written_one_is_kept() {
    let dark_sel = "base = light\ncolor-sel = #8d0000\n";
    let bad = unread_tabs_and_quotes(&user_themes(&[("mine", dark_sel)]));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    let written = format!("{dark_sel}color-quote-bg = #8d0000\n");
    let p = user_themes(&[("mine", &written)]).get("mine").palette;
    assert_eq!(p.quote_bg, p.sel, "as the file wrote it");
    // A derived one that reads is the selected row's colour, as documented.
    let pale = "base = light\ncolor-sel = #f0e0c0\n";
    let p = user_themes(&[("mine", pale)]).get("mine").palette;
    assert_eq!(p.quote_bg, p.sel, "it reads there");
}

/// The text and marks of theme `mine` (its file is `text`) that take a
/// colour by default and are drawn on a ground other than the one it was
/// chosen for, and don't read there, in front and behind: the sidebar's, the
/// selected row's and a toast's. Colours the file writes are its own.
fn unread_defaults(themes: &Themes, text: &str) -> Vec<String> {
    let writes = |key: &str| text.contains(&format!("color-{key} = "));
    let mut bad = Vec::new();
    for active in [true, false] {
        let p = look(themes, "mine", false, active).palette;
        let (side, sel) = (p.on_side(), p.on_sel());
        let row = over(p.sel, p.side);
        let mut held = vec![
            ("an edited mark in the sidebar", p.side, side.edited, 3.0),
            ("an edited mark in the selected row", row, sel.edited, 3.0),
            ("the selected row's accent", row, sel.accent, 4.5),
            ("its published chip", row, sel.accent_text(), 4.5),
            ("its draft chip's edge", row, sel.edge(), 1.5),
            ("its secondary text", row, p.sel_muted, 4.5),
        ];
        if !writes("sel-ink") {
            held.push(("the selected row's text", row, p.sel_ink, 4.5));
        }
        if !writes("toast-ink") {
            held.push(("a toast's text", over(p.toast, p.bg), p.toast_ink, 4.5));
        }
        // A sidebar that is the page's colour takes the page's text as the
        // file has it.
        if writes("side") {
            let wash = side.focus_wash();
            if !writes("side-ink") {
                held.push(("the sidebar's text", p.side, side.ink, 4.5));
                // Where its text can: a tint of a mid-tone sidebar can leave
                // black or white itself, whichever the sidebar wants, short
                // of 4.5:1, and then no colour reads on both.
                let (white, black) = (gpui_kit::white(), gpui_kit::black());
                let light = contrast(white, p.side) >= contrast(black, p.side);
                let end = if light { white } else { black };
                for (what, ground) in [
                    ("it on a hovered row", side.hover()),
                    ("it on the focused source", wash),
                ] {
                    if contrast(end, ground) >= 4.5 {
                        held.push((what, ground, side.ink, 4.5));
                    }
                }
            }
            if !writes("side-accent") {
                held.push(("the sidebar's accent", p.side, side.accent, 4.5));
            }
        }
        // The Reader's focused row, a wash on the page.
        let focused = over(p.focus_sel(), p.bg);
        if contrast(p.ink, p.bg) >= 4.5 {
            held.push(("the Reader's focused row", focused, p.ink, 4.5));
            held.push(("its secondary text", focused, p.muted, 4.5));
        }
        for (what, ground, fg, min) in held {
            let c = contrast(fg, ground);
            if c < min {
                bad.push(format!("in front {active}: {what} at {c:.2} < {min}"));
            }
        }
    }
    bad
}

/// A light theme with only a dark selected row: the row's text, its
/// secondary text, its marks and its chip, all light-page colours by
/// default, read on it. Text the file writes for the row is kept.
#[test]
fn a_selected_rows_default_text_reads_and_written_text_is_kept() {
    let text = "base = light\ncolor-sel = #8d0000\n";
    let bad = unread_defaults(&user_themes(&[("mine", text)]), text);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    let written = format!("{text}color-sel-ink = #444444\n");
    let p = user_themes(&[("mine", &written)]).get("mine").palette;
    let grey = crate::theme::hsla(blyg_core::config::theme::Rgba(0x444444ff));
    assert_eq!(p.sel_ink, grey, "as the file wrote it");
}

/// The other defaults drawn on a ground of their own: a dark sidebar in a
/// light theme takes the page's dark ink, a dark toast that ink's page.
#[test]
fn a_sidebars_and_a_toasts_default_text_reads() {
    for text in [
        "base = light\ncolor-side = #2f1a3a\n",
        "base = light\ncolor-toast = #fff4d0\n",
        // A translucent row, measured as it lies on the sidebar.
        "base = light\ncolor-sel = #00000010\n",
    ] {
        let bad = unread_defaults(&user_themes(&[("mine", text)]), text);
        assert!(bad.is_empty(), "{text}{}", bad.join("\n"));
    }
}

/// Status text on a mid-tone page, where a panel or a hovered row could pull
/// it to the other end from the page: green read there in front at 4.6:1 and
/// at 2.0:1 behind, since the quieter selected row changed which ground came
/// last. It reads on the page itself in both.
#[test]
fn status_text_on_a_mid_tone_page_reads_behind_too() {
    let text = "base = light\ncolor-bg = #c85758\ncolor-sel = #9ac05d\n\
                color-bar = #140000\ncolor-side = #09d791\n";
    let themes = user_themes(&[("mine", text)]);
    let th = themes.get("mine");
    let behind = quiet(&th);
    assert_eq!(regressions("mine", &th, &behind), Vec::<String>::new());
    for p in [th.palette, behind.palette] {
        for c in [p.over_text(), p.warn_text(), p.amber_text(), p.green_text()] {
            let on_page = contrast(c, p.bg);
            assert!(on_page >= 4.5, "on the page at {on_page:.2}");
        }
    }
}

/// A selected source's count and Mentions dot are drawn on the selected
/// row, so in a user's theme they take that row's colours.
#[test]
fn a_selected_sources_count_takes_the_rows_colours() {
    let src = include_str!("../reading/sources.rs");
    assert!(src.contains(".text_color(on_row.muted)"), "the count");
    assert!(src.contains(".bg(on_row.accent)"), "the Mentions dot");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    /// A theme of the user's own: what read still reads when the window is
    /// behind, and no selection ground or title ink ends further from its
    /// surface; under Increase Contrast it meets every threshold behind
    /// that it meets in front, and is no louder than in front.
    #[test]
    fn a_user_theme_stays_readable_and_no_louder_when_inactive(text in user_theme_file()) {
        let themes = user_themes(&[("mine", &text)]);
        let th = themes.get("mine");
        prop_assume!(th.id == "mine");
        let mut bad = regressions("mine", &th, &quiet(&th));
        let front = look(&themes, "mine", true, true);
        let behind = look(&themes, "mine", true, false);
        bad.extend(newly_under(&front, &behind));
        bad.extend(louder("increased", &front.palette, &behind.palette));
        prop_assert!(bad.is_empty(), "{}\n{}", text, bad.join("\n"));
    }

    /// Under Increase Contrast every text pair of a user theme still reads
    /// as small text must without it (4.5:1), and every line and edge shows
    /// (3:1), in front and behind. Not 7:1: on a mid-tone page a wash (the
    /// focused row, a badge) can leave black or white itself short of that.
    #[test]
    fn a_user_theme_reads_under_increase_contrast(text in user_theme_file()) {
        let themes = user_themes(&[("mine", &text)]);
        prop_assume!(themes.get("mine").id == "mine");
        let mut bad = Vec::new();
        for active in [true, false] {
            for (what, c, min) in ic_misses(&look(&themes, "mine", true, active)) {
                let held = if min >= 4.5 { 4.5 } else { min };
                // Grounds that only stand apart have minimums under 3:1.
                if held >= 3.0 && c < held {
                    bad.push(format!("in front {active}: {what} at {c:.2} < {held}"));
                }
            }
        }
        prop_assert!(bad.is_empty(), "{}\n{}", text, bad.join("\n"));
    }

    /// In every look a user theme's active view tab reads and stands apart
    /// from the bar; and in the ordinary one, its page's ink reads in a
    /// quote box the file sets no colour for, where it reads on the page.
    #[test]
    fn a_user_themes_active_tab_and_quotes_read(text in user_theme_file()) {
        let themes = user_themes(&[("mine", &text)]);
        prop_assume!(themes.get("mine").id == "mine");
        let bad = unread_tabs_and_quotes(&themes);
        prop_assert!(bad.is_empty(), "{}\n{}", text, bad.join("\n"));
    }

    /// No text of a user theme that is drawn in a default on a ground that
    /// default wasn't chosen for goes unread.
    #[test]
    fn a_user_themes_default_text_reads_on_its_own_ground(text in user_theme_file()) {
        let themes = user_themes(&[("mine", &text)]);
        prop_assume!(themes.get("mine").id == "mine");
        let bad = unread_defaults(&themes, &text);
        prop_assert!(bad.is_empty(), "{}\n{}", text, bad.join("\n"));
    }
}
