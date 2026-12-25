//! O1, contrast: the text/ground pairs listed in [`pairs`] read, in every
//! built-in theme.
//!
//! The law is the HIG's contrast table (`accessibility § Vision`; the
//! plan's "Muted text" decision), by size class: text below 18 pt and not
//! bold ([`Need::Text`]) is at least 4.5:1, muted text included (dates,
//! hints, counts and labels are 9.5–12 pt); text at 18 pt or larger, or
//! bold at any size ([`Need::Large`]), is at least 3:1. That is the HIG's
//! table, not WCAG's, whose large text is 18 pt or 14 pt bold: a bold
//! label under 14 pt passes here at 3:1 and would need 4.5:1 under WCAG.
//! Each pair names the class it is drawn in; every pair listed today is
//! small regular text, so all are `Text` (a pair drawn large or bold takes
//! `Large`, never a lower hand-written minimum). Grounds that must stand
//! apart (a selected row, an active button, a swatch's edge) keep their
//! own minimums.
//!
//! What it covers: the palette's text tokens on the grounds they are drawn
//! on, the derived palettes and grounds (`on_side`, `on_sel`, `on_bar`,
//! `on_status`, `page_sel`, `panel`, `well`, `pick`, `hover`,
//! `focus_wash`, the badges), the status colours as text through their
//! helpers (`over_text`, `warn_text`, `amber_text`, `green_text`) on every
//! page ground (`status_text_tests.rs` keeps the raw tokens out of
//! `.text_color`), and the status colours as marks behind ink (`ins`,
//! `del`). The reader's page for Paper and Ink is the fallback stylesheet,
//! not the palette; `the_plain_readers_colours_are_the_palettes` holds the
//! two to the same colours, so the reader pairs measure what's drawn. A
//! translucent foreground is laid over its ground before measuring; every
//! ground must be opaque. What it doesn't: a colour dimmed where it is
//! drawn (`text_dimming_tests.rs` keeps those from growing), text on a
//! ground a theme can't name (a blyg's own stylesheet, an image).
//!
//! An inactive window's palette (`theme_inactive::quiet`, 03:M-G) is
//! measured beside each theme's own, as `<theme> (inactive)`, and must hold
//! every pair with no baseline.
//!
//! Increase Contrast (03:M-D) runs the same pairs over
//! `Theme::increased()`, and over an inactive window's quiet theme
//! increased (as `Themes::pick_for` picks it), at its own thresholds ([`ic_min`]: 7:1 for small
//! text, 4.5:1 for large or bold), adds the lines, control edges and the
//! solid selection ([`ic_pairs`], 3:1 for a line or edge), and has no
//! baseline: every built-in theme meets it.
//!
//! Misses are a shrink-only baseline (empty since 03:M-A). The pairs the
//! old test in `theme.rs` held (`text_reads_on_every_surface_of_every_builtin`,
//! which asked muted text and links for 3:1) keep that test's minimum as a
//! hard floor no baseline line can lower.

use std::collections::BTreeMap;

use gpui_kit::Hsla;

use crate::theme::{Palette, builtins, contrast, mix};

const BASELINE: &str = include_str!("../../fixtures/hig-contrast-baseline.txt");
const BASELINE_PATH: &str = "crates/blyg-app/fixtures/hig-contrast-baseline.txt";

/// Text below 18 pt regular (HIG accessibility, WCAG AA).
const TEXT: f32 = 4.5;
/// Text at 18 pt or larger, or bold at any size (the HIG's table).
const LARGE: f32 = 3.0;

#[derive(Clone, Copy)]
pub(super) enum Need {
    /// Text below 18 pt and not bold.
    Text,
    /// Text at 18 pt or larger, or bold.
    Large,
    /// Two grounds (or a hairline and its ground) that must stand apart.
    Apart(f32),
}

impl Need {
    pub(super) fn min(self) -> f32 {
        match self {
            Need::Text => TEXT,
            Need::Large => LARGE,
            Need::Apart(m) => m,
        }
    }
}

pub(super) struct Pair {
    pub(super) what: String,
    pub(super) fg: Hsla,
    pub(super) bg: Hsla,
    pub(super) need: Need,
    /// The old test's minimum for this pair: a floor the baseline can't
    /// lower. `None` for pairs it didn't hold.
    floor: Option<f32>,
}

/// A translucent `c` laid over an opaque `ground`. (`Hsla::opacity`
/// scales alpha rather than setting it, so the opaque `c` is built here.)
pub(crate) fn over(c: Hsla, ground: Hsla) -> Hsla {
    mix(ground, Hsla { a: 1.0, ..c }, c.a)
}

/// The pairs a palette draws. `focus_wash`: the theme draws the focused
/// Sources row as an accent wash (it has no `row.selected` ornament).
pub(super) fn pairs(p: &Palette, focus_wash: bool) -> Vec<Pair> {
    use Need::*;
    let side = p.on_side();
    let sel = p.on_sel();
    let bar = p.on_bar();
    let st = p.on_status();
    let ps = p.page_sel();
    let (badge_fg, badge_bg) = p.badge();
    let (side_badge_fg, side_badge_bg) = side.badge();
    let (quiet_fg, quiet_bg) = p.quiet_badge();
    let (tip_bg, tip_ink) = p.tip();
    // The title bar's active or hovered button (the view tabs, the blyg
    // switcher), laid over the bar.
    let bar_active = over(bar.sel, p.bar);
    let side_hover = side.hover();
    let focused = over(p.focus_sel(), p.bg);
    // The toolbar's one prominent action (03:L-B): its label and symbol
    // on its accent ground.
    let (prominent_bg, prominent_ink) = crate::theme_ext::prominent(&bar);
    let pair = |what: &str, fg, bg, need, floor| Pair {
        what: what.to_string(),
        fg,
        bg,
        need,
        floor,
    };
    let (held, held_mark) = (Some(4.5), Some(3.0));
    let mut out = vec![
        pair("page ink", p.ink, p.bg, Text, held),
        // Dates, hints and counts on the page: absent from the old test.
        pair("page muted", p.muted, p.bg, Text, None),
        pair("sidebar ink", side.ink, side.bg, Text, held),
        pair("sidebar muted", side.muted, side.bg, Text, held_mark),
        pair("sidebar accent", side.accent, side.bg, Text, None),
        pair(
            "sidebar new badge",
            side_badge_fg,
            side_badge_bg,
            Text,
            None,
        ),
        // A Sources row under the pointer.
        pair("sidebar hover ink", side.ink, side_hover, Text, None),
        pair("sidebar hover muted", side.muted, side_hover, Text, None),
        pair("selected-row ink", sel.ink, sel.bg, Text, held),
        pair("selected-row muted", sel.muted, sel.bg, Text, None),
        pair("selected-row accent", sel.accent, sel.bg, Text, None),
        pair("title-bar ink", bar.ink, p.bar, Text, held),
        pair("title-bar labels", bar.muted, p.bar, Text, held_mark),
        // The active view tab's label, and the blyg switcher (drawn in
        // the raw `bar_ink`) open or hovered.
        pair("title-bar active ink", bar.ink, bar_active, Text, None),
        pair(
            "blyg switcher on its active ground",
            p.bar_ink,
            bar_active,
            Text,
            None,
        ),
        pair(
            "prominent action ink",
            prominent_ink,
            prominent_bg,
            Text,
            None,
        ),
        pair("status-bar ink", st.ink, p.status, Text, held),
        pair("status-bar labels", st.muted, p.status, Text, None),
        pair(
            "status-bar error",
            p.on_status_text(p.over),
            p.status,
            Text,
            None,
        ),
        pair(
            "status-bar warning",
            p.on_status_text(p.warn),
            p.status,
            Text,
            None,
        ),
        pair("panel ink", p.ink, p.panel(), Text, held),
        pair("panel muted", p.muted, p.panel(), Text, held_mark),
        // Lists on the page (the Reader's posts, the stream,
        // Subscriptions, versions, profiles): the selected ground.
        pair("page-selected ink", p.ink, ps, Text, held),
        pair("page-selected muted", p.muted, ps, Text, held_mark),
        pair("page-selected accent", p.accent, ps, Text, held_mark),
        // Menus, popups and the palette: the chosen and hovered rows.
        // The Reader's list with the keys, and the hopper picker.
        pair("ink on the focused list row", p.ink, focused, Text, None),
        pair(
            "muted on the focused list row",
            p.muted,
            focused,
            Text,
            None,
        ),
        pair("muted on a chosen row", p.muted, p.pick(), Text, None),
        pair("muted on a hovered row", p.muted, p.hover(), Text, None),
        pair("toggle trough muted", p.muted, p.well(), Text, held_mark),
        pair("links on the page", p.accent, p.bg, Text, held_mark),
        // The reader's WebView takes `--accent` on `--paper` for links…
        pair("reader links", p.accent, p.editor, Text, None),
        // …and inside a quote box, on `--quote-bg`.
        pair("reader links in a quote", p.accent, p.quote_bg, Text, None),
        // Diffs: ink on the insert and delete marks.
        pair(
            "ink on an insert mark",
            p.ink,
            over(p.ins_bg, p.bg),
            Text,
            None,
        ),
        pair(
            "ink on a delete mark",
            p.ink,
            over(p.del_bg, p.bg),
            Text,
            None,
        ),
        pair("new badge", badge_fg, badge_bg, Text, held_mark),
        pair("quiet badge", quiet_fg, quiet_bg, Text, held_mark),
        pair(
            "edited badge",
            p.edited,
            over(p.edited_bg, p.bg),
            Text,
            held_mark,
        ),
        pair(
            "notice banner",
            p.notice,
            over(p.notice_bg, p.bg),
            Text,
            held_mark,
        ),
        pair("pin label on the page", p.notice, p.bg, Text, held_mark),
        // Stream quote boxes: the quoted text and the footer.
        pair("quote ink", p.ink, p.quote_bg, Text, held),
        pair("quote footer", p.muted, p.quote_bg, Text, held_mark),
        pair("toast ink", p.toast_ink, p.toast, Text, held),
        // Tooltips draw `tip()`'s ink, made to read on the toast ground.
        pair("tooltip ink", tip_ink, tip_bg, Text, None),
        pair("reader ink", p.ink, p.editor, Text, held),
        pair("reader muted", p.muted, p.editor, Text, held_mark),
        // Grounds that must show against the surface around them.
        pair("focused list row vs page", focused, p.bg, Apart(1.1), None),
        pair(
            "page-selected ground vs page",
            ps,
            p.bg,
            Apart(1.03),
            Some(1.03),
        ),
        pair(
            "title-bar active ground",
            bar.sel,
            p.bar,
            Apart(1.1),
            Some(1.1),
        ),
        // A draft's chip in the posts list.
        pair(
            "chip edge on the sidebar",
            side.edge(),
            side.bg,
            Apart(1.5),
            None,
        ),
        pair(
            "chip edge on a selected row",
            sel.edge(),
            sel.bg,
            Apart(1.5),
            None,
        ),
        pair(
            "placeholder on the page",
            p.field().muted_foreground,
            p.bg,
            Text,
            None,
        ),
        pair(
            "placeholder on the sidebar",
            side.field().muted_foreground,
            side.bg,
            Text,
            None,
        ),
        pair(
            "swatch edge",
            crate::ornament::edge_on(p.bg),
            p.bg,
            Apart(1.5),
            Some(1.5),
        ),
    ];
    // Status text (errors, warnings, "waiting", "Saved") through its
    // helper, on every ground of the page a message or a row sits on.
    let grounds = [
        ("the page", p.bg),
        ("a panel", p.panel()),
        ("a page-selected row", ps),
        ("a hovered row", p.hover()),
        ("a chosen row", p.pick()),
    ];
    for (name, fg) in [
        ("error", p.over_text()),
        ("warning", p.warn_text()),
        ("amber", p.amber_text()),
        ("green", p.green_text()),
    ] {
        for (on, ground) in grounds {
            out.push(pair(
                &format!("{name} text on {on}"),
                fg,
                ground,
                Text,
                None,
            ));
        }
    }
    if focus_wash {
        // The focused Sources row: an accent wash on the sidebar, with
        // the sidebar's text.
        let wash = side.focus_wash();
        out.push(pair("focused sources row ink", side.ink, wash, Text, None));
        out.push(pair(
            "focused sources row muted",
            side.muted,
            wash,
            Text,
            None,
        ));
    }
    out
}

/// Whether a theme draws the focused Sources row as an accent wash.
pub(super) fn washes(t: &crate::theme::Theme) -> bool {
    !crate::ornament::row_shaped(t)
}

/// The contrast a pair is drawn at.
pub(super) fn measure(pr: &Pair) -> f32 {
    contrast(over(pr.fg, pr.bg), pr.bg)
}

/// Every pair under its minimum, as `<theme> | <pair>` → `<ratio> <
/// <min>`, the ratio rounded down. Panics on a translucent ground, whose
/// contrast `contrast()` can't know, and on a pair under its hard floor.
fn violations() -> BTreeMap<String, String> {
    let t = builtins();
    let mut bad = BTreeMap::new();
    let mut floor_broken = Vec::new();
    for theme in t.registry.ids() {
        let th = t.get(&theme);
        // An inactive window's quiet palette (03:M-G) is held to the same
        // pairs, with no baseline of its own.
        let looks = [
            (theme.clone(), th.palette),
            (
                format!("{theme} (inactive)"),
                crate::theme_inactive::quiet(&th).palette,
            ),
        ];
        for (id, p) in looks {
            for pr in pairs(&p, washes(&th)) {
                assert!(
                    pr.bg.a >= 1.0,
                    "{id}: {}'s ground is translucent (alpha {})",
                    pr.what,
                    pr.bg.a
                );
                let c = measure(&pr);
                if let Some(f) = pr.floor
                    && c < f
                {
                    floor_broken.push(format!("{id} | {}: {c:.2} < {f}", pr.what));
                }
                let min = pr.need.min();
                if c < min {
                    let shown = (c * 100.).floor() / 100.;
                    bad.insert(format!("{id} | {}", pr.what), format!("{shown:.2} < {min}"));
                }
            }
        }
    }
    assert!(
        floor_broken.is_empty(),
        "under the old test's floor, which no baseline lowers:\n{}",
        floor_broken.join("\n")
    );
    bad
}

#[test]
fn text_reads_on_every_surface_of_every_builtin() {
    crate::hig_ratchet_tests::Baseline {
        oracle: "O1 contrast",
        path: BASELINE_PATH,
        text: BASELINE,
        measure: crate::hig_ratchet_tests::Measure::Score(crate::hig_ratchet_tests::first_number),
    }
    .assert(&crate::hig_ratchet_tests::scored(violations()), "");
}

/// The instance the oracle landed on: Paper's muted text, #8a867c on
/// #fffff8 (3.61:1 rounded down), which the old test passed at its 3:1 bar
/// (it held muted text on the sidebar, which is Paper's page colour, and
/// never on the page itself). The values are written out, so this holds
/// after Paper's muted was retuned (03:M-A, to #6e6a61).
#[test]
fn the_oracle_catches_papers_muted_text() {
    use blyg_core::config::theme::Rgba as CoreRgba;
    let mut p = Palette::light();
    p.muted = crate::theme::hsla(CoreRgba(0x8a867cff));
    p.bg = crate::theme::hsla(CoreRgba(0xfffff8ff));
    let pr = pairs(&p, false)
        .into_iter()
        .find(|pr| pr.what == "page muted")
        .expect("the page-muted pair");
    let c = measure(&pr);
    assert_eq!(format!("{:.2}", (c * 100.).floor() / 100.), "3.61");
    assert!(c >= 3.0, "the old bar let it through");
    assert!(c < pr.need.min(), "the law lets {c:.2} through");
}

/// The size classes: 3.61:1 is a miss for small regular text and reads for
/// large or bold text, and a pair at exactly a class's minimum passes.
#[test]
fn a_pair_is_held_to_its_size_class() {
    use blyg_core::config::theme::Rgba as CoreRgba;
    let c = |v: u32| crate::theme::hsla(CoreRgba(v));
    let (muted, page) = (c(0x8a867cff), c(0xfffff8ff));
    let at = |need| Pair {
        what: String::new(),
        fg: muted,
        bg: page,
        need,
        floor: None,
    };
    let small = at(Need::Text);
    let large = at(Need::Large);
    assert!(measure(&small) < small.need.min(), "small regular text");
    assert!(measure(&large) >= large.need.min(), "large or bold text");
    assert_eq!((Need::Text.min(), Need::Large.min()), (4.5, 3.0));
}

/// User themes, from their files, as the app loads them.
pub(super) fn user_themes(files: &[(&str, &str)]) -> crate::theme::Themes {
    let mut r = blyg_core::config::theme::Registry::builtin();
    for (id, text) in files {
        r.add_user(id, text, std::path::Path::new(id));
    }
    crate::theme::Themes::new(r)
}

/// A theme of the user's own gets its secondary text made to read
/// wherever it is drawn as text (03:M-A: `readable()`, as accent and
/// status text already were), however faint the file sets it: a pale grey
/// on a light base, a near-black on a dark one, a sidebar and selected row
/// of its own, and a dark title and status bar whose ink is set too dark.
/// Every pair naming muted text or labels is held.
#[test]
fn a_user_themes_muted_text_is_made_to_read() {
    let files = [
        ("faint-light", "base = light\ncolor-muted = #d8d4ca\n"),
        ("faint-dark", "base = dark\ncolor-muted = #3a3732\n"),
        (
            "faint-side",
            "base = light\ncolor-side = #2f4a2a\ncolor-side-ink = #e9f1dc\n\
             color-side-muted = #4a6a44\ncolor-sel = #fff8e8\n\
             color-sel-ink = #1f2a1c\ncolor-sel-muted = #e8e0cc\n",
        ),
        (
            "faint-chrome",
            "base = light\ncolor-bar = #26356b\ncolor-bar-ink = #3a4a80\n\
             color-status = #1a2550\ncolor-status-ink = #2a3560\n",
        ),
    ];
    let themes = user_themes(&files);
    let mut bad = Vec::new();
    for (id, _) in files {
        let t = themes.get(id);
        assert_eq!(t.id, id, "the user theme resolved");
        for pr in pairs(&t.palette, washes(&t)) {
            let secondary = pr.what.contains("muted")
                || pr.what.contains("labels")
                || pr.what == "quote footer";
            if secondary && measure(&pr) < pr.need.min() {
                bad.push(format!("{id} | {}: {:.2}", pr.what, measure(&pr)));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "secondary text under 4.5:1:\n{}",
        bad.join("\n")
    );
}

/// The page wins: a user theme whose muted already reads on its light page
/// keeps it, though its quote box is dark (muted there would have to go
/// light, and then the page's dates would vanish).
#[test]
fn a_user_themes_passing_muted_is_kept_over_a_dark_quote_box() {
    let themes = user_themes(&[("dark-quotes", "base = light\ncolor-quote-bg = #2a2622\n")]);
    let light = builtins().get("light").palette;
    let t = themes.get("dark-quotes");
    assert_eq!(t.id, "dark-quotes");
    assert!(
        contrast(light.muted, t.palette.bg) >= TEXT,
        "it reads on the page"
    );
    assert_eq!(t.palette.muted, light.muted, "kept as the file left it");
}

/// The reader's page for Paper and Ink is the fallback stylesheet
/// (`style_cache::builtin_scheme_css`), not the palette: its colours must
/// be the palette's, or the reader pairs above measure what isn't drawn.
#[test]
fn the_plain_readers_colours_are_the_palettes() {
    let hex = |c: Hsla| {
        let r = c.to_rgb();
        let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{:02x}{:02x}{:02x}", b(r.r), b(r.g), b(r.b))
    };
    for (dark, p) in [(false, Palette::light()), (true, Palette::dark())] {
        let css = crate::app::studio::style_cache::builtin_scheme_css(dark);
        for (var, c) in [
            ("--paper", p.editor),
            ("--muted", p.muted),
            ("--accent", p.accent),
        ] {
            let want = format!("{var}: {}", hex(c));
            assert!(css.contains(&want), "dark {dark}: {want} not in {css}");
        }
    }
}

// ---- Increase Contrast (03:M-D) ----

/// Small text under Increase Contrast (WCAG AAA, the plan's O1 under IC).
const IC_TEXT: f32 = 7.0;
/// Large or bold text under Increase Contrast.
const IC_LARGE: f32 = 4.5;
/// A line or a control's edge against its ground under Increase Contrast.
pub(crate) const IC_EDGE: f32 = 3.0;

/// A pair's minimum under Increase Contrast.
pub(super) fn ic_min(need: Need) -> f32 {
    match need {
        Need::Text => IC_TEXT,
        Need::Large => IC_LARGE,
        Need::Apart(m) => m,
    }
}

/// What Increase Contrast adds to [`pairs`]: lines and control edges that
/// show (3:1), and a selection that is solid, with text that reads on it.
fn ic_pairs(p: &Palette) -> Vec<Pair> {
    use Need::*;
    let side = p.on_side();
    let bar = p.on_bar();
    let pair = |what: &str, fg, bg, need| Pair {
        what: what.to_string(),
        fg,
        bg,
        need,
        floor: None,
    };
    let selection = over(p.text_selection, p.editor);
    vec![
        pair("line on the page", p.line, p.bg, Apart(IC_EDGE)),
        pair("divider on the page", p.divider, p.bg, Apart(IC_EDGE)),
        pair("divider on the editor", p.divider, p.editor, Apart(IC_EDGE)),
        pair("sidebar line", side.line, side.bg, Apart(IC_EDGE)),
        pair("control edge", p.edge(), p.bg, Apart(IC_EDGE)),
        pair(
            "control edge in a popover",
            p.edge(),
            p.raised(),
            Apart(IC_EDGE),
        ),
        pair("title-bar edge", p.bar_line, p.bar, Apart(IC_EDGE)),
        pair(
            "title-bar separator",
            over(bar.line, p.bar),
            p.bar,
            Apart(IC_EDGE),
        ),
        pair("status-bar edge", p.status_line, p.status, Apart(IC_EDGE)),
        pair("quote rule", p.quote_rule, p.quote_bg, Apart(IC_EDGE)),
        pair("ink on the text selection", p.ink, selection, Text),
    ]
}

/// Every pair under its Increase Contrast minimum, for `theme`'s palette
/// as it is drawn (callers pass the increased theme).
pub(super) fn ic_violations(th: &crate::theme::Theme) -> Vec<String> {
    let name = |(what, c, min)| format!("{} | {what}: {c:.2} < {min}", th.id);
    ic_misses(th).into_iter().map(name).collect()
}

/// [`ic_violations`], each as the pair, its contrast and its minimum.
pub(super) fn ic_misses(th: &crate::theme::Theme) -> Vec<(String, f32, f32)> {
    let p = &th.palette;
    let mut bad = Vec::new();
    for pr in pairs(p, washes(th)).into_iter().chain(ic_pairs(p)) {
        assert!(
            pr.bg.a >= 1.0,
            "{}: {}'s ground is translucent (alpha {})",
            th.id,
            pr.what,
            pr.bg.a
        );
        let (c, min) = (measure(&pr), ic_min(pr.need));
        if c < min {
            bad.push((pr.what, c, min));
        }
    }
    if p.text_selection.a < 1.0 {
        bad.push((
            "the text selection isn't solid".into(),
            p.text_selection.a,
            1.0,
        ));
    }
    if p.focus_sel().a < 1.0 {
        bad.push((
            "the focused list row isn't solid".into(),
            p.focus_sel().a,
            1.0,
        ));
    }
    bad
}

/// O1 under Increase Contrast: every built-in theme's increased palette
/// reads at 7:1 (small text) and 4.5:1 (large), its lines and edges show
/// at 3:1, its selection is solid, and its ornaments are off. No baseline.
#[test]
fn every_builtin_meets_increase_contrast() {
    use blyg_core::config::theme::Slot;
    let t = builtins();
    let mut bad = Vec::new();
    for id in t.registry.ids() {
        let th = t.get(&id).increased();
        assert!(th.palette.increased, "{id}: marked increased");
        for slot in Slot::ALL {
            assert!(!th.has(slot), "{id}: ornament {slot:?} is still on");
        }
        bad.extend(ic_violations(&th));
    }
    assert!(
        bad.is_empty(),
        "under Increase Contrast's thresholds:\n{}",
        bad.join("\n")
    );
}

/// A theme of the user's own meets Increase Contrast too, however faint
/// its file sets things.
#[test]
fn a_user_theme_meets_increase_contrast() {
    let files = [
        (
            "faint-light",
            "base = light\ncolor-muted = #d8d4ca\ncolor-line = #f4f2ea\n",
        ),
        ("faint-dark", "base = dark\ncolor-muted = #3a3732\n"),
        (
            "faint-side",
            "base = light\ncolor-side = #2f4a2a\ncolor-side-ink = #e9f1dc\n\
             color-side-muted = #4a6a44\ncolor-sel = #fff8e8\n\
             color-sel-ink = #1f2a1c\ncolor-sel-muted = #e8e0cc\n",
        ),
        (
            "faint-chrome",
            "base = light\ncolor-bar = #26356b\ncolor-bar-ink = #3a4a80\n\
             color-status = #1a2550\ncolor-status-ink = #2a3560\n",
        ),
    ];
    let themes = user_themes(&files);
    let mut bad = Vec::new();
    for (id, _) in files {
        let t = themes.get(id);
        assert_eq!(t.id, id, "the user theme resolved");
        bad.extend(ic_violations(&t.increased()));
        // And behind another window.
        let behind = super::inactive_tests::look(&themes, id, true, false);
        bad.extend(ic_violations(&behind));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// An inactive window under Increase Contrast (03:M-G with M-D) meets the
/// same thresholds in every built-in, as the app picks it: the theme is
/// quieted first and increased after, so 7:1 has the last word. (Quieted
/// after, the muted title ink fell back under it.)
#[test]
fn every_inactive_builtin_meets_increase_contrast() {
    use blyg_core::config::theme::Slot;
    let t = builtins();
    let mut bad = Vec::new();
    for id in t.registry.ids() {
        let th = super::inactive_tests::look(t, &id, true, false);
        assert_eq!(th.id, id);
        assert!(th.palette.increased, "{id}: marked increased");
        for slot in Slot::ALL {
            assert!(!th.has(slot), "{id}: ornament {slot:?} is still on");
        }
        bad.extend(ic_violations(&th));
    }
    assert!(
        bad.is_empty(),
        "inactive, under Increase Contrast's thresholds:\n{}",
        bad.join("\n")
    );
}

/// The instance Increase Contrast's oracle lands on: Paper's divider,
/// #ebe6d6 on #fffff8, 1.24:1, which the normal law never asked about.
/// Its text selection is translucent too.
#[test]
fn the_ic_oracle_catches_papers_faint_divider() {
    let th = builtins().get("light");
    let p = th.palette;
    let pr = ic_pairs(&p)
        .into_iter()
        .find(|pr| pr.what == "line on the page")
        .expect("the line pair");
    let c = measure(&pr);
    assert_eq!(format!("{:.2}", (c * 100.).floor() / 100.), "1.24");
    let bad = ic_violations(&th);
    assert!(
        bad.iter().any(|b| b.contains("line on the page")),
        "{bad:?}"
    );
    assert!(bad.iter().any(|b| b.contains("isn't solid")), "{bad:?}");
}

/// The palette the app draws with is the increased one while Increase
/// Contrast is on (built-in and user themes alike), and the theme's own
/// otherwise.
#[test]
fn increase_contrast_picks_the_increased_theme() {
    use crate::a11y_display::Display;
    use gpui_kit::WindowAppearance;
    let themes = user_themes(&[("mine", "base = dark\ncolor-accent = #7a5cff\n")]);
    for id in ["light", "kumiko", "mine"] {
        let prefs = crate::prefs::Prefs {
            theme: id.into(),
            ..crate::prefs::Prefs::default()
        };
        let plain = themes.pick_for(&prefs, WindowAppearance::Light, Display::default(), true);
        assert_eq!(plain.palette, themes.get(id).palette, "{id}: as drawn");
        let ic = Display {
            increase_contrast: true,
            ..Display::default()
        };
        let got = themes.pick_for(&prefs, WindowAppearance::Light, ic, true);
        assert_eq!(got.id, id);
        assert_eq!(got.palette, themes.get(id).increased().palette, "{id}");
        assert!(got.palette.increased);
    }
}
