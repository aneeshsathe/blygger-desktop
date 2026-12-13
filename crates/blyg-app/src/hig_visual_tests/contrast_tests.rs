//! O1, contrast: the text/ground pairs listed in [`pairs`] read, in every
//! built-in theme.
//!
//! The law (HIG `accessibility § Vision`, the WCAG AA table; the plan's
//! "Muted text" decision): text below 18 pt and not bold is at least 4.5:1,
//! muted text included (dates, hints, counts and labels are 9.5–12 pt).
//! Large or bold text may be 3:1, but no pair listed here is drawn that
//! way. Grounds that must stand apart (a selected row, an active button, a
//! swatch's edge) keep their own minimums.
//!
//! What it covers: the palette's text tokens on the grounds they are drawn
//! on, the derived palettes (`on_side`, `on_sel`, `on_bar`, `on_status`,
//! `page_sel`, `panel`, `well`, the badges), and the status colours drawn
//! raw as text on the page (`over`, `warn`, `amber`, `green`) or as marks
//! behind ink (`ins`, `del`). A translucent foreground is laid over its
//! ground before measuring; every ground must be opaque. What it doesn't:
//! a colour dimmed where it is drawn (`text_dimming_tests.rs` keeps those from
//! growing), text on a ground a theme can't name (a WebView page, an
//! image), and Increase Contrast, which Burrow doesn't read yet: 03:M-D
//! adds the variant palette and runs these pairs over it at its own
//! threshold, beside `violations`.
//!
//! Today's misses are a shrink-only baseline. The pairs the old test in
//! `theme.rs` held (`text_reads_on_every_surface_of_every_builtin`, which
//! asked muted text and links for 3:1) keep that test's minimum as a hard
//! floor no baseline line can lower.

use std::collections::BTreeMap;

use gpui_kit::Hsla;

use crate::theme::{Palette, builtins, contrast, mix};

const BASELINE: &str = include_str!("../../fixtures/hig-contrast-baseline.txt");
const BASELINE_PATH: &str = "crates/blyg-app/fixtures/hig-contrast-baseline.txt";

/// Text below 18 pt regular (HIG accessibility, WCAG AA).
const TEXT: f32 = 4.5;

#[derive(Clone, Copy)]
enum Need {
    /// Text below 18 pt and not bold.
    Text,
    /// Two grounds (or a hairline and its ground) that must stand apart.
    Apart(f32),
}

impl Need {
    fn min(self) -> f32 {
        match self {
            Need::Text => TEXT,
            Need::Apart(m) => m,
        }
    }
}

struct Pair {
    what: &'static str,
    fg: Hsla,
    bg: Hsla,
    need: Need,
    /// The old test's minimum for this pair: a floor the baseline can't
    /// lower. `None` for pairs it didn't hold.
    floor: Option<f32>,
}

/// A translucent `c` laid over an opaque `ground`. (`Hsla::opacity`
/// scales alpha rather than setting it, so the opaque `c` is built here.)
fn over(c: Hsla, ground: Hsla) -> Hsla {
    mix(ground, Hsla { a: 1.0, ..c }, c.a)
}

fn pairs(p: &Palette) -> Vec<Pair> {
    use Need::*;
    let side = p.on_side();
    let sel = p.on_sel();
    let bar = p.on_bar();
    let st = p.on_status();
    let ps = p.page_sel();
    let (badge_fg, badge_bg) = p.badge();
    let (side_badge_fg, side_badge_bg) = side.badge();
    let (quiet_fg, quiet_bg) = p.quiet_badge();
    let pair = |what, fg, bg, need, floor| Pair {
        what,
        fg,
        bg,
        need,
        floor,
    };
    let (held, held_mark) = (Some(4.5), Some(3.0));
    vec![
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
        pair("selected-row ink", sel.ink, sel.bg, Text, held),
        pair("selected-row muted", sel.muted, sel.bg, Text, None),
        pair("selected-row accent", sel.accent, sel.bg, Text, None),
        pair("title-bar ink", bar.ink, p.bar, Text, held),
        pair("title-bar labels", bar.muted, p.bar, Text, held_mark),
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
        pair("toggle trough muted", p.muted, p.well(), Text, held_mark),
        pair("links on the page", p.accent, p.bg, Text, held_mark),
        // The reader's WebView takes `--accent` on `--paper` for links.
        pair("reader links", p.accent, p.editor, Text, None),
        // Status colours drawn raw as text on the page and in sheets
        // (`.text_color(p.over)` for errors, `p.warn`, `p.amber`,
        // `p.green` for "Saved").
        pair("error text on the page", p.over, p.bg, Text, None),
        pair("warning text on the page", p.warn, p.bg, Text, None),
        pair("amber text on the page", p.amber, p.bg, Text, None),
        pair("green text on the page", p.green, p.bg, Text, None),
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
        pair("toast / tooltip ink", p.toast_ink, p.toast, Text, held),
        pair("reader ink", p.ink, p.editor, Text, held),
        pair("reader muted", p.muted, p.editor, Text, held_mark),
        // Grounds that must show against the surface around them.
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
        pair(
            "swatch edge",
            crate::ornament::edge_on(p.bg),
            p.bg,
            Apart(1.5),
            Some(1.5),
        ),
    ]
}

/// The contrast a pair is drawn at.
fn measure(pr: &Pair) -> f32 {
    contrast(over(pr.fg, pr.bg), pr.bg)
}

/// Every pair under its minimum, as `<theme> | <pair>` → `<ratio> <
/// <min>`, the ratio rounded down. Panics on a translucent ground, whose
/// contrast `contrast()` can't know, and on a pair under its hard floor.
fn violations() -> BTreeMap<String, String> {
    let t = builtins();
    let mut bad = BTreeMap::new();
    let mut floor_broken = Vec::new();
    for id in t.registry.ids() {
        let p = t.get(&id).palette;
        for pr in pairs(&p) {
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
/// after Paper's muted is retuned (03:M-A).
#[test]
fn the_oracle_catches_papers_muted_text() {
    use blyg_core::config::theme::Rgba as CoreRgba;
    let mut p = Palette::light();
    p.muted = crate::theme::hsla(CoreRgba(0x8a867cff));
    p.bg = crate::theme::hsla(CoreRgba(0xfffff8ff));
    let pr = pairs(&p)
        .into_iter()
        .find(|pr| pr.what == "page muted")
        .expect("the page-muted pair");
    let c = measure(&pr);
    assert_eq!(format!("{:.2}", (c * 100.).floor() / 100.), "3.61");
    assert!(c >= 3.0, "the old bar let it through");
    assert!(c < pr.need.min(), "the law lets {c:.2} through");
}
