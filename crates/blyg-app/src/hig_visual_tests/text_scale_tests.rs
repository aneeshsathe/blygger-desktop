//! What the interface does when its text grows (HIG `01:A17`): laws about
//! the laid-out demo scenes at 150% and 200%, each against the same scene at
//! 100%, at 1600×1000, 900×700 and the window's least size.
//!
//! | Law | A miss |
//! |---|---|
//! | T3 nothing shrinks | a control is narrower or lower than at 100%: its neighbours squeezed it, which cuts its words (what is as wide as its pane may give up what the side tabs' bar grew, [`gives_up`]) |
//! | T4 no new overlap | two controls meet that didn't at 100%, and neither is in the other |
//! | T5 no new escape | a control runs out of the side of its window or of what clips it, and didn't at 100% |
//! | T6 still 20 pt | a click target is under 20×20 pt |
//! | T7 a bar holds its line | a bar ([`BARS`]) is lower than a line of its text |
//! | T8 words stay in | a line of a control's own text runs out of the control, or is cut at the side by what clips it, further than it did at 100%; or a line that is in no control is cut so (named by the group, list or dialog it is in) |
//! | T9 nothing goes | a control that showed at 100% isn't drawn, or ([`BARS_OF`]) is laid out where it is clipped away |
//!
//! (T10, the writing text holds still, is [`writing_holds`], used where each
//! editor is; T11, the rows of a list, is `rows_of_a_list_hold_their_line`.
//! T1 and T2 are `type_scale_tests.rs`.)
//!
//! Today's misses are `fixtures/text-scale-baseline.txt`, which only
//! shrinks: `<law> <scene> | <element> | <where>`. An element is its source
//! file and its id, `*` for the part that is data; where is each window size
//! and scale it misses at.
//!
//! A scene takes a second, so the normal run plays [`SCENES`]: together they
//! showed every miss any scene did. `every_demo_scene_misses_only_whats_listed`
//! (ignored, minutes) plays them all and holds that.
//!
//! What these don't see:
//! - Text that isn't in a control and runs over another, uncut, shows only
//!   if it squeezes or pushes a control.
//! - A word broken over two lines: GPUI says where a line is, not its words.
//!   What breaks one is a column of a fixed width, which
//!   `type_scale_tests.rs` refuses.
//! - A box inside a control (a pill in a row) whose line height is fixed:
//!   T8 measures lines by their line height. `type_scale_tests.rs` refuses
//!   fixed ones, and icons that don't grow.
//! - A control below the foot of what clips it: that may scroll, unless it
//!   is in a bar ([`BARS_OF`]).
//! - Widths are the test platform's stand-in font's: close, not exact.
//! - Drawings (the lineage and Nearby canvases), web views, and the Windows
//!   menu panel.

use std::collections::{BTreeMap, BTreeSet};

use gpui_kit::base::input::TextareaState;
use gpui_kit::{Bounds, Entity, Pixels, Role, TestAppContext, VisualTestContext, px, size};

use super::hit_walk_tests::{
    CONNECTED, Site, Target, demo, drawn, drawn_everywhere, init, source_sites, window,
};
use crate::a11y::RING_W;
use crate::a11y::hit_probe;
use crate::app::side::TAB_BAR_W;
use crate::hig_ratchet_tests::{Baseline, Finding, Measure};
use crate::scenes::Scene;
use crate::test_wait::settle;
use crate::type_scale::UiScale;
use crate::window_frame::MIN_SIZE;

/// The scenes the normal run plays, a test each group: the fewest that
/// between them showed every miss any scene did (a greedy cover of the full
/// run's misses, before the panes were fixed).
const SCENES: [&[&str]; 4] = [
    &[
        "ai-checkpoint-details",
        "ai-tk-read",
        "edit",
        "notes-over-browser",
        "rd-browse-history",
        "rd-gen-read",
        "rd-responses-keys",
        "side-writing",
        "site-extensions",
        "tb-capture",
        "tut-conflict",
        "tut-browser",
        "tut-generated+",
        "tut-switcher+",
        "tut-thicket+",
        "tut-tours",
        "upkeep-housekeeping",
    ],
    &[
        "about",
        "ct-sent",
        "disconnect",
        "pf-reading",
        "preview",
        "rd-browse-peek",
        "rd-burst",
        "rd-mentions-feed",
        "tb-format-row",
        "tut-agentic-edition+",
        "tut-consent",
        "tut-discover+",
        "tut-focus+",
        "tut-parts",
        "tut-publish-note",
        "tut-reader",
        "tut-ring+",
        "tut-tour-extensions-end",
        "upkeep-diff",
    ],
    &[
        "connect",
        "ct-book",
        "pf-own",
        "publish",
        "site-home",
        "site-links",
        "tut-discard+",
        "tut-hopper-several+",
        "tut-opml+",
        "tut-own-post+",
        "tut-quotes+",
        "tut-raw-tab+",
        "tut-tour-extensions",
        "tut-trash+",
        "tut-write-view",
    ],
    &[
        "ai-palette",
        "br-block",
        "ct-author",
        "ob-ai",
        "rd-background",
        "rd-stream-fetch",
        "rd-stream-lineage",
        "tut-capture",
        "tut-catch-up+",
        "tut-history+",
        "tut-more-menu+",
        "tut-notes-library+",
        "tut-quick-done",
        "tut-stream+",
        "tut-tour-lineage-end",
        "upkeep-signals",
        "update",
    ],
];

/// A bar that holds one line: the scene it is measured in, its
/// `debug_selector`, and the line's height at 100%.
const BARS: &[(&str, &str, f32)] = &[
    // 11.5 pt at GPUI's own line height (φ).
    ("tut-conflict", "titlebar", 19.),
    ("tut-conflict", "view-switcher", 19.),
    ("tut-conflict", "toolbar", 19.),
    ("tut-conflict", "status", 19.),
    // The search field's 18 pt.
    ("tut-conflict", "omnibar", 29.),
    // 14 pt; its hints, 12 pt at their own 18 pt line.
    ("pf-reading", "screen-header", 23.),
    ("pf-reading", "screen-hint", 18.),
    ("notes-over-browser", "chrome-bar", 19.),
    // 10.5 pt.
    ("tut-focus+", "focus-bar", 17.),
];

/// Controls that take the room their row has left, so they may be narrower
/// when the rest of it grows (T6 still holds them): the start of the id.
const FLUID: &[&str] = &[
    "browser.address", // the page's address, cut with "…"
    "browse.crumb-",   // a post's title on the trail, the same
    "lineage.glyph",   // in a narrow list, its counts without its drawing
    "responses.post",  // a post's title, the same
    "stream.quote-",   // a passage, which wraps
];

/// What floats over whatever is there, by the first part of its controls'
/// ids: it meets other controls by design, so T4 looks only inside it.
const FLOATS: &[&str] = &["tutorial", "tour", "toast", "mention", "picker", "macro"];

/// What lies over the screen below the title row: it may cover the screen,
/// but not the title row. (Dialogs and menus say so by their role.)
const COVERS: &[&str] = &["browser", "pf"];

/// The title row's controls.
const TITLE_ROW: &[&str] = &["view", "toolbar", "titlebar"];

/// What covers the window from the title bar down, so it is as high as the
/// taller title bar leaves it: T3 holds its width alone.
const VEILS: &[&str] = &["pf.scrim"];

/// The title row's tools, which drop their labels for their icons, and then
/// leave the row for "»", where the window has no room for them
/// (`chrome_scale_tests` holds that each is somewhere). Anything else that
/// is narrower at a larger size has been squeezed (T3).
const TO_ICONS: &str = "toolbar.";

/// The controls of the bars that don't scroll: one that is clipped away is as
/// gone as one that isn't drawn (T9).
const BARS_OF: &[&str] = &["compose.", "titlebar.", "browser."];

/// What may go as the text grows, by the start of its id, and why (T9).
const MAY_GO: &[(&str, &str)] = &[
    ("posts.row", "a list draws the rows that fit"),
    ("stream.post", "the same: the stream's posts"),
    ("stream.author", "in one of them"),
    ("stream.date", "the same"),
    ("stream.quote", "the same"),
    ("stream.read-more", "the same"),
    ("stream.lineage", "the same"),
    ("stream.act-", "the same"),
    ("stream.thumb-", "the same"),
    (
        "sources.heading",
        "the Reader's sources make way for the open post",
    ),
    ("sources.disclose", "the same: a row of them"),
    ("sources.smart", "the same"),
    ("sources.mentions", "the same"),
    ("sources.own", "the same"),
    ("sources.private", "the same"),
    ("sources.folder", "the same"),
    ("sources.sub", "the same"),
    ("sources.hopper", "the same"),
    ("sources.trail", "the same"),
    ("reading.row", "the same"),
    ("lineage.glyph", "the same: one a row"),
    ("catchup.entry", "the same"),
    ("reading.irt-", "the same: what a post answers"),
    ("background.burst", "the same: a post's parts"),
    ("toolbar.", "to the \"»\" menu (`chrome_scale_tests`)"),
    ("view.", "into the views' one button (`chrome_scale_tests`)"),
    (
        "titlebar.switcher",
        "the title makes way for the tools (the same)",
    ),
    (
        "update.link",
        "the action stays, and About has the release notes",
    ),
];

/// Rows as wide as their pane that [`gives_up`] can't tell are, and why.
const PANE_WIDE: &[(&str, &str)] = &[(
    "lineage.strip",
    "along the editor's foot, which only the window clips",
)];

/// The widest margins a pane has, both sides.
const MARGINS: f32 = 2. * (32. + RING_W);

/// How much narrower than at 100% a control `w` points wide may be, in a
/// pane that shows `pane` of it. The side tabs' bar grows with its names, up
/// to twice its width, and the panes give that up between them: what is
/// about as wide as its pane, or fills it but for its margins, loses at most
/// as much, if that is a small part of it. (That its words still fit is
/// T8's.) Anything narrower that gives way has been squeezed.
fn gives_up(w: f32, pane: f32) -> f32 {
    match w >= 0.8 * pane || w >= (pane - MARGINS).max(0.7 * pane) {
        true => TAB_BAR_W.min(w / 6.),
        false => 0.,
    }
}

const SCALES: [u16; 2] = [150, 200];

const PATH: &str = "crates/blyg-app/fixtures/text-scale-baseline.txt";
const BASELINE: &str = include_str!("../../fixtures/text-scale-baseline.txt");

// ------------------------------------------------------------- what is drawn

/// A control as a frame laid it out.
#[derive(Clone, Debug)]
struct Ctl {
    id: String,
    /// As the baseline names it.
    name: String,
    splitter: bool,
    at: Bounds<Pixels>,
    clip: Bounds<Pixels>,
    inside: Vec<String>,
    layer: Layer,
    /// How far its text runs out of it (T8).
    spill: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Layer {
    Screen,
    /// Over the screen, under the title row.
    Over(String),
    /// Over anything.
    Float(String),
}

impl Ctl {
    fn of(t: Target, viewport: Bounds<Pixels>, sites: &BTreeMap<Site, String>) -> Self {
        let area = t.id.split('.').next().unwrap_or_default().to_string();
        let over = t.place.inside.iter().rev();
        let over = over
            .filter(|(_, role)| matches!(role, Role::Dialog | Role::Menu))
            .map(|(id, _)| id.clone())
            .next();
        let layer = if FLOATS.contains(&&*area) {
            Layer::Float(area)
        } else if let Some(id) = over {
            Layer::Over(id)
        } else if COVERS.contains(&&*area) {
            Layer::Over(area)
        } else {
            Layer::Screen
        };
        Ctl {
            name: name(sites.get(&t.site).map_or("", |s| s), &t.id),
            splitter: t.role == Role::Splitter,
            at: t.at,
            clip: t.place.clip.intersect(&viewport),
            inside: t.place.inside.into_iter().map(|(id, _)| id).collect(),
            layer,
            spill: 0.,
            id: t.id,
        }
    }

    fn size(&self) -> (f32, f32) {
        (
            f32::from(self.at.size.width),
            f32::from(self.at.size.height),
        )
    }

    /// Runs out of its side of the window, or of what clips it.
    fn escapes(&self) -> bool {
        let (a, c) = (&self.at, &self.clip);
        let rows = a.bottom().min(c.bottom()) - a.top().max(c.top());
        rows > px(1.) && self.too_wide()
    }

    /// The same, scrolled into view or not.
    fn too_wide(&self) -> bool {
        let (a, c) = (&self.at, &self.clip);
        a.left() < c.left() - px(0.6) || a.right() > c.right() + px(0.6)
    }

    fn in_title_row(&self) -> bool {
        TITLE_ROW
            .iter()
            .any(|a| self.id.strip_prefix(a).is_some_and(|r| r.starts_with('.')))
    }

    /// Their overlap would be a fault.
    fn apart_from(&self, other: &Ctl) -> bool {
        let nested = self.inside.contains(&other.id) || other.inside.contains(&self.id);
        if nested || self.splitter || other.splitter || self.id == other.id {
            return false;
        }
        match (&self.layer, &other.layer) {
            (a, b) if a == b => true,
            (Layer::Float(_), _) | (_, Layer::Float(_)) => false,
            _ => self.in_title_row() || other.in_title_row(),
        }
    }

    fn meets(&self, other: &Ctl) -> bool {
        let shown = |c: &Ctl| c.at.intersect(&c.clip);
        let both = shown(self).intersect(&shown(other)).size;
        both.width > px(1.) && both.height > px(1.)
    }
}

/// A control's name in the baseline: its file, then its id with `*` for
/// what is data (the id as the source writes it; as drawn, less its data,
/// when the source has only an expression).
fn name(site: &str, id: &str) -> String {
    let file = site.split(' ').next().unwrap_or_default();
    let literal = site.split('"').nth(1).filter(|l| {
        let mut parts = l.split('.');
        parts
            .next()
            .is_some_and(|p| !p.is_empty() && !p.contains('{'))
            && parts.next().is_some_and(|p| !p.is_empty())
    });
    let id = match literal {
        Some(l) => {
            let mut out = String::new();
            let mut data = false;
            for c in l.chars() {
                match c {
                    '{' => data = true,
                    '}' => {
                        data = false;
                        out.push('*');
                    }
                    c if !data => out.push(c),
                    _ => {}
                }
            }
            out
        }
        None => {
            let end = id
                .find(|c: char| !(c.is_ascii_alphabetic() || ".-".contains(c)))
                .unwrap_or(id.len());
            let id = id[..end]
                .trim_end_matches("-https")
                .trim_end_matches("-http");
            id.trim_end_matches('-').to_string()
        }
    };
    format!("{file} {id}")
}

/// Where a frame was laid out: the window ("wide", "middle", "least", or "panel" for
/// About and quick capture, whose sizes are fixed) and the scale.
type Where = (&'static str, u16);

/// A line of text's box, and what clips it.
type Line = (Bounds<Pixels>, Bounds<Pixels>);

/// The lines of text the window of `cx` has just painted, by the control
/// whose own text they are: each line's box, and what clips it.
fn words(cx: &mut VisualTestContext) -> BTreeMap<String, Vec<Line>> {
    let (quads, scale) = cx.update(|window, _| (window.painted_quads(), window.scale_factor()));
    let mut out = BTreeMap::<_, Vec<_>>::new();
    for q in quads {
        let Some(id) = q.background.as_solid().and_then(hit_probe::words_of) else {
            continue;
        };
        let pt = |b: Bounds<gpui_kit::ScaledPixels>| b.map(|v| px(v.0 / scale));
        out.entry(id)
            .or_default()
            .push((pt(q.bounds), pt(q.content_mask.bounds)));
    }
    out
}

/// How far `line` runs out of its control `c`, or out of the sides of what
/// clips it.
fn spill(c: &Bounds<Pixels>, line: &Bounds<Pixels>, clip: &Bounds<Pixels>) -> f32 {
    let out = [
        c.left() - line.left(),
        line.right() - c.right(),
        c.top() - line.top(),
        line.bottom() - c.bottom(),
        clip.left() - line.left(),
        line.right() - clip.right(),
    ];
    out.into_iter().map(f32::from).fold(0., f32::max)
}

/// What cuts the lines that are in no control, at its sides: how far, by what
/// they are in (its id).
fn cut(ctls: &[Ctl], lines: &BTreeMap<String, Vec<Line>>) -> BTreeMap<String, f32> {
    (lines.iter())
        .filter(|(id, _)| !ctls.iter().any(|c| c.id == **id))
        .map(|(id, l)| {
            // Clipped to less than a letter, it gave way to its neighbours.
            let shown = (l.iter()).filter(|(line, clip)| clip.size.width > line.size.height / 2.);
            let most = shown.map(|(line, clip)| spill(line, line, clip));
            (id.clone(), most.fold(0., f32::max))
        })
        .collect()
}

/// Each line of `lines` to its control. A post drawn twice (in the list and
/// open beside it) has two controls of one id: a line is the nearer one's.
fn give_lines(ctls: &mut [Ctl], lines: &BTreeMap<String, Vec<Line>>) {
    for (id, (line, clip)) in lines
        .iter()
        .flat_map(|(id, l)| l.iter().map(move |l| (id, l)))
    {
        let nearest = (ctls.iter_mut().filter(|c| &c.id == id))
            .map(|c| (spill(&c.at, line, clip), c))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((out, c)) = nearest {
            c.spill = c.spill.max(out);
        }
    }
}

/// The controls of a frame, and [`cut`].
type Frame = (Vec<Ctl>, BTreeMap<String, f32>);

/// A scene's frames, and its bars' heights.
#[derive(Default)]
struct Played {
    frames: BTreeMap<(Where, usize), Frame>,
    bars: Vec<(&'static str, f32, Where, Option<f32>)>,
}

fn play(scene: &str, sites: &BTreeMap<Site, String>, cx: &mut TestAppContext) -> Played {
    let mut out = Played::default();
    let (fake, prefs) = init(CONNECTED, cx);
    let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
    demo(&view, scene, cx);
    let main = cx.update(|window, _| window.window_handle());
    let windows = [
        ("wide", 1600., 1000.),
        ("middle", 900., 700.),
        ("least", MIN_SIZE.0, MIN_SIZE.1),
    ];
    for (named, w, h) in windows {
        cx.simulate_resize(size(px(w), px(h)));
        settle(cx);
        for percent in [100].into_iter().chain(SCALES) {
            let scale = UiScale::from_percent(percent.into());
            view.update_in(cx, |v, window, cx| v.set_ui_scale(scale, window, cx));
            settle(cx);
            for &(_, bar, line) in BARS.iter().filter(|(s, ..)| *s == scene && named == "wide") {
                let height = cx.debug_bounds(bar).map(|b| b.size.height.into());
                out.bars.push((bar, line, (named, percent), height));
            }
            for (n, w) in cx.update(|_, cx| cx.windows()).into_iter().enumerate() {
                let named = match w == main {
                    true => named,
                    false if named == "wide" => "panel",
                    false => continue,
                };
                let cx = &mut VisualTestContext::from_window(w, cx);
                // A window that resized itself for the text (Settings, HIG
                // 02:T10): the test platform keeps the size but tells no one,
                // as the OS would.
                let (asked, has) = cx.update(|w, _| (w.bounds().size, w.viewport_size()));
                if asked != has {
                    cx.simulate_resize(asked);
                    settle(cx);
                }
                let (rem, viewport) = cx.update(|w, _| (w.rem_size(), w.viewport_size()));
                assert_eq!(
                    rem,
                    px(16.) * scale.get(),
                    "{scene}: the {named} window's text isn't at {percent}%"
                );
                let viewport = Bounds::new(Default::default(), viewport);
                let ctls = drawn(cx).into_iter();
                let mut ctls: Vec<_> = ctls.map(|t| Ctl::of(t, viewport, sites)).collect();
                let lines = words(cx);
                give_lines(&mut ctls, &lines);
                let cut = cut(&ctls, &lines);
                out.frames.insert(((named, percent), n), (ctls, cut));
            }
        }
    }
    drop(view);
    drawn_everywhere(cx);
    out
}

// ------------------------------------------------------------------ the laws

/// `<law>`, `<element>` and where: a scene's misses.
type Misses = BTreeMap<(&'static str, String), BTreeSet<Where>>;

fn misses(played: &Played) -> Misses {
    let mut out = Misses::new();
    for (&((named, percent), n), (now, cut)) in &played.frames {
        if percent == 100 {
            continue;
        }
        let (was, was_cut) = &played.frames[&((named, 100), n)];
        let found = broken(was, now, f32::from(percent) / 100.).into_iter();
        for (law, element) in found.chain(gone(was, now)).chain(newly_cut(was_cut, cut)) {
            out.entry((law, element))
                .or_default()
                .insert((named, percent));
        }
    }
    for (bar, line, (named, percent), height) in &played.bars {
        let height = height.unwrap_or_else(|| panic!("no bar {bar}"));
        let line = (line * f32::from(*percent) / 100.).round();
        if height < line {
            assert_ne!(
                *percent, 100,
                "{bar} is {height} at 100%, for a line of {line}"
            );
            out.entry(("T7", bar.to_string()))
                .or_default()
                .insert((named, *percent));
        }
    }
    out
}

/// T9, in one window.
fn gone(was: &[Ctl], now: &[Ctl]) -> Vec<(&'static str, String)> {
    let starts = |c: &Ctl, with: &[&str]| with.iter().any(|w| c.id.starts_with(w));
    let shows = |c: &Ctl| {
        let shown = c.at.intersect(&c.clip).size;
        shown.width > px(1.) && shown.height > px(1.)
    };
    (was.iter().filter(|b| shows(b)))
        .filter(|b| !MAY_GO.iter().any(|(id, _)| b.id.starts_with(id)))
        .filter(|b| {
            let mut still = now.iter().filter(|c| c.id == b.id);
            !still.any(|c| shows(c) || !starts(c, BARS_OF))
        })
        .map(|b| ("T9", b.name.clone()))
        .collect()
}

/// T8, for the lines that are in no control.
fn newly_cut(
    was: &BTreeMap<String, f32>,
    now: &BTreeMap<String, f32>,
) -> Vec<(&'static str, String)> {
    (now.iter())
        .filter(|(id, cut)| **cut > was.get(*id).copied().unwrap_or(0.) + 2.)
        .map(|(id, _)| {
            (
                "T8",
                format!("words in {}", id.trim_end_matches(char::is_numeric)),
            )
        })
        .collect()
}

/// T3 to T6 and T8, in one window: `was` at 100%, `now` at `scale`.
fn broken(was: &[Ctl], now: &[Ctl], scale: f32) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    let before: BTreeMap<&str, &Ctl> = was.iter().map(|c| (&*c.id, c)).collect();
    for c in now.iter().filter(|c| !c.splitter) {
        let b = before.get(&*c.id);
        let (w, h) = c.size();
        let fluid = FLUID.iter().any(|f| c.id.starts_with(f));
        // Half a point is the layout's rounding.
        let veil = VEILS.contains(&&*c.id);
        // One that ran out of its pane at 100% was never that wide to see:
        // it may be brought back inside.
        let was_cut = b.is_some_and(|b| b.too_wide());
        let wide = PANE_WIDE.iter().any(|(id, _)| c.id.starts_with(id));
        let pane = b.map_or(0., |b| if wide { 0. } else { b.clip.size.width.into() });
        if let Some((bw, bh)) = b.map(|b| b.size())
            && ((h < bh - 0.51 && !veil)
                || (w < bw - gives_up(bw, pane) - 0.51
                    && !fluid
                    && !was_cut
                    && !c.id.starts_with(TO_ICONS)))
        {
            out.push(("T3", c.name.clone()));
        }
        if c.escapes() && !b.is_some_and(|b| b.escapes()) {
            out.push(("T5", c.name.clone()));
        }
        if w < 19.99 || h < 19.99 {
            out.push(("T6", c.name.clone()));
        }
        // A line box a control is drawn tighter than may stay so.
        if c.spill > b.map_or(0., |b| b.spill) * scale + 1.01 {
            out.push(("T8", c.name.clone()));
        }
    }
    for (n, a) in now.iter().enumerate() {
        for b in &now[..n] {
            if !a.apart_from(b) || !a.meets(b) {
                continue;
            }
            let met = match (before.get(&*a.id), before.get(&*b.id)) {
                (Some(a), Some(b)) => a.meets(b),
                _ => false,
            };
            if !met {
                let (x, y) = (a.name.clone().min(b.name.clone()), (&a.name).max(&b.name));
                out.push(("T4", format!("{x} × {y}")));
            }
        }
    }
    out
}

/// "wide 150% 200%, least 200%".
fn places(at: &BTreeSet<Where>) -> String {
    let mut out: Vec<String> = Vec::new();
    for named in ["wide", "middle", "least", "panel"] {
        let scales: Vec<_> = at
            .iter()
            .filter(|w| w.0 == named)
            .map(|w| format!("{}%", w.1))
            .collect();
        if !scales.is_empty() {
            out.push(format!("{named} {}", scales.join(" ")));
        }
    }
    out.join(", ")
}

/// Fewer places is better.
fn score(places: &str) -> f32 {
    -(places.matches('%').count() as f32)
}

// ------------------------------------------------------------------ the walk

fn findings(scenes: &[&str], cx: &mut TestAppContext) -> Vec<Finding> {
    let sites = source_sites();
    let mut out = Vec::new();
    for scene in scenes {
        for ((law, element), at) in misses(&play(scene, &sites, cx)) {
            out.push(Finding::scored(
                format!("{law} {scene} | {element}"),
                places(&at),
            ));
        }
    }
    out
}

/// The baseline's lines for `scenes`.
fn lines_for(scenes: &[&str]) -> String {
    let of = |l: &&str| {
        let scene = l.split(' ').nth(1);
        scene.is_some_and(|s| scenes.contains(&s))
    };
    BASELINE
        .lines()
        .filter(of)
        .map(|l| format!("{l}\n"))
        .collect()
}

fn part(scenes: &[&str], cx: &mut TestAppContext) {
    // Windows draws its own title bar and menu button: the list is macOS's.
    if !cfg!(target_os = "macos") {
        return;
    }
    Baseline {
        oracle: "the interface at 150% and 200% (01:A17)",
        path: PATH,
        text: &lines_for(scenes),
        measure: Measure::Score(score),
    }
    .assert(
        &findings(scenes, cx),
        "A box that holds a line of text grows with it: `type_scale::len`, `grown`. Padding, \
         gaps and pane widths stay. (Line numbers count only these scenes' lines.)",
    );
}

#[gpui_kit::test]
fn larger_text_fits_in_the_first_scenes(cx: &mut TestAppContext) {
    part(SCENES[0], cx);
}

#[gpui_kit::test]
fn larger_text_fits_in_the_second_scenes(cx: &mut TestAppContext) {
    part(SCENES[1], cx);
}

#[gpui_kit::test]
fn larger_text_fits_in_the_third_scenes(cx: &mut TestAppContext) {
    part(SCENES[2], cx);
}

#[gpui_kit::test]
fn larger_text_fits_in_the_fourth_scenes(cx: &mut TestAppContext) {
    part(SCENES[3], cx);
}

/// What a baseline line or a finding is about, whatever the scene.
fn about(key: &str) -> (String, String) {
    let (head, element) = key.split_once(" | ").expect("<law> <scene> | <element>");
    let law = head.split(' ').next().expect("a law");
    (law.to_string(), element.to_string())
}

/// Every demo scene that needs no real blyg.
#[gpui_kit::test]
#[ignore = "plays all 370 scenes at six sizes, minutes: run by hand after changing the baseline"]
fn every_demo_scene_misses_only_whats_listed(cx: &mut TestAppContext) {
    let all = Scene::all();
    let real = |n: &&str| *n == "connect-check" || n.starts_with("live-");
    // The update notice outlives its window here, so its scene is last.
    let scenes: Vec<&str> = all
        .iter()
        .map(String::as_str)
        .filter(|n| *n != "update" && !real(n))
        .chain(["update"])
        .collect();
    let listed: BTreeSet<_> = BASELINE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| about(l.rsplit_once(" | ").expect("a figure").0))
        .collect();
    let found = findings(&scenes, cx);
    // `--nocapture` gives the whole list, every scene's.
    for f in &found {
        println!("{} | {}", f.key, f.figure);
    }
    let missed: Vec<_> = found
        .iter()
        .filter(|f| !listed.contains(&about(&f.key)))
        .map(|f| format!("{} | {}", f.key, f.figure))
        .collect();
    assert!(
        missed.is_empty(),
        "no scene of SCENES shows these misses; add one that does:\n{}",
        missed.join("\n")
    );
}

/// The baseline has lines only for scenes the normal run plays.
#[test]
fn every_line_is_of_a_scene_that_is_played() {
    let played: BTreeSet<&str> = SCENES.iter().flat_map(|g| g.iter().copied()).collect();
    for l in BASELINE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let scene = l.split(' ').nth(1).expect("a scene");
        assert!(played.contains(scene), "{scene} isn't played: {l}");
    }
    for (scene, bar, _) in BARS {
        assert!(played.contains(scene), "{scene} isn't played, for {bar}");
    }
}

// --------------------------------------------------------------------- lists

/// T11: a list's rows don't meet, and each is as high as its title's line.
#[gpui_kit::test]
fn rows_of_a_list_hold_their_line(cx: &mut TestAppContext) {
    let sites = source_sites();
    // The posts list's titles are 15 pt with the default writing size, the
    // reading list's too (`Prefs::list_size`).
    for (scene, row) in [
        ("tut-conflict", "posts.row"),
        ("rd-background", "reading.row"),
    ] {
        let played = play(scene, &sites, cx);
        for (((named, percent), _), (ctls, _)) in &played.frames {
            let rows = || ctls.iter().filter(|c| c.id.starts_with(row));
            // (The least window may hide the list, or show a row of it.)
            assert!(
                *named != "wide" || rows().count() > 2,
                "{scene}: {row} at {percent}%"
            );
            let line = 15. * 1.2 * f32::from(*percent) / 100.;
            for (n, r) in rows().enumerate() {
                assert!(r.size().1 >= line, "{}: {:?} at {percent}%", r.id, r.size());
                for other in rows().take(n) {
                    assert!(!r.meets(other), "{} meets {} at {percent}%", r.id, other.id);
                }
            }
        }
    }
}

// ------------------------------------------------------------------- writing

/// The text [`writing_holds`] puts in an editor: a long line, so a wider
/// gutter or inset would show in how it wraps.
const WRITING: &str = "Two doors\n\nEvery burrow has two doors, and the tide came in early. \
                       The harbour log says the same, and says it at greater length than the \
                       harbour master would like, so the line wraps.\nThe end";

/// An editor as laid out: its line height, and each row of text as (top from
/// the first, left, height, width of its first words).
type Laid = (Pixels, Vec<(Pixels, Pixels, Pixels, Pixels)>);

/// T10: the writing in `editor`, in the window of `cx`, is laid out the same
/// whatever size the interface's text is (`rescale` sets it).
pub(crate) fn writing_holds(
    editor: &Entity<TextareaState>,
    line: f32,
    mut rescale: impl FnMut(UiScale, &mut VisualTestContext),
    cx: &mut VisualTestContext,
) {
    cx.update(|window, cx| editor.update(cx, |e, cx| e.set_value(WRITING.to_string(), window, cx)));
    settle(cx);
    let mut laid = |percent: f32| -> Laid {
        let scale = UiScale::from_percent(percent);
        rescale(scale, cx);
        settle(cx);
        let rem = cx.update(|window, _| window.rem_size());
        assert_eq!(rem, px(16.) * scale.get(), "the window isn't at {percent}%");
        editor.read_with(cx, |e, _| {
            let top = e.row_bounds(0).expect("the first row").top();
            let mut start = 0;
            let rows = WRITING.split('\n').enumerate().map(|(n, text)| {
                let words = start..start + text.len().min(9);
                start += text.len() + 1;
                let at = e.row_bounds(n).expect("the row is drawn");
                let words = e.range_to_bounds(&words).expect("its words are drawn");
                let left = words.left() - at.left();
                (at.top() - top, left, at.size.height, words.size.width)
            });
            let rows = rows.collect();
            (e.line_height().expect("laid out"), rows)
        })
    };
    let at_100 = laid(100.);
    assert_eq!(at_100.0, px(line));
    assert!(at_100.1[2].2 > at_100.0, "the long line wraps: {at_100:?}");
    for percent in [150., 200., 100.] {
        assert_eq!(laid(percent), at_100, "at {percent}%");
    }
}

// ---------------------------------------------------------------- self-tests

fn ctl(id: &str, x: f32, y: f32, w: f32, h: f32) -> Ctl {
    let window = Bounds::new(Default::default(), size(px(640.), px(360.)));
    Ctl {
        id: id.into(),
        name: format!("a.rs {id}"),
        splitter: false,
        at: Bounds::new(gpui_kit::point(px(x), px(y)), size(px(w), px(h))),
        clip: window,
        inside: Vec::new(),
        layer: Layer::Screen,
        spill: 0.,
    }
}

#[test]
fn each_law_catches_its_miss() {
    let was = [
        ctl("a.one", 10., 10., 60., 22.),
        ctl("a.two", 80., 10., 60., 22.),
    ];
    let found = |now: &[Ctl]| broken(&was, now, 2.);
    assert_eq!(found(&was), []);
    let two = |x, w, h| [was[0].clone(), ctl("a.two", x, 10., w, h)];
    // It may grow and move.
    assert_eq!(found(&two(90., 120., 44.)), []);
    assert_eq!(found(&two(80., 40., 22.)), [("T3", "a.rs a.two".into())]);
    // What the tabs' bar grew is given up, and no more: 40 of a wide row, a
    // sixth of one in a narrow pane.
    let row = |x, w| [ctl("a.row", x, 40., w, 22.)];
    let found_row = |was: &[Ctl], now: &[Ctl]| broken(was, now, 2.);
    let short = [("T3", "a.rs a.row".to_string())];
    assert_eq!(found_row(&row(0., 600.), &row(0., 560.)), []);
    assert_eq!(found_row(&row(0., 600.), &row(0., 558.)), short);
    let narrow = |w, pane| {
        let mut row = row(0., w);
        row[0].clip.size.width = px(pane);
        row
    };
    assert_eq!(found_row(&narrow(60., 64.), &narrow(50., 64.)), []);
    assert_eq!(found_row(&narrow(60., 64.), &narrow(48., 64.)), short);
    // A row but for its pane's margins; not one that only half fills it, nor
    // a button in a wide pane.
    assert_eq!(found_row(&narrow(185., 250.), &narrow(160., 250.)), []);
    assert_eq!(found_row(&narrow(60., 110.), &narrow(58., 110.)), short);
    assert_eq!(found_row(&narrow(60., 640.), &narrow(52., 640.)), short);
    // One that ran out of the window at 100% may come back inside.
    assert_eq!(found_row(&row(300., 600.), &row(300., 300.)), []);
    assert_eq!(
        found(&two(60., 120., 44.)),
        [("T4", "a.rs a.one × a.rs a.two".into())]
    );
    assert_eq!(found(&two(600., 60., 22.)), [("T5", "a.rs a.two".into())]);
    // Pushed right out of the window, not only across its edge.
    assert_eq!(found(&two(700., 60., 22.)), [("T5", "a.rs a.two".into())]);
    assert_eq!(
        broken(&[], &[ctl("a.new", 0., 0., 30., 18.)], 2.),
        [("T6", "a.rs a.new".into())]
    );
}

/// T9: a button left out, one wrapped out of its bar, and a row a list
/// scrolled.
#[test]
fn a_control_that_goes_is_caught() {
    let was = [
        ctl("compose.post", 500., 300., 60., 26.),
        ctl("subscriptions.add", 20., 300., 60., 26.),
        ctl("posts.row-x", 20., 40., 200., 40.),
    ];
    let below = |n: usize| {
        let mut now = was.clone();
        now[n].at.origin.y = px(400.);
        now
    };
    let post = [("T9", "a.rs compose.post".to_string())];
    assert_eq!(gone(&was, &was), []);
    assert_eq!(gone(&was, &was[1..]), post);
    assert_eq!(gone(&was, &below(0)), post);
    assert_eq!(gone(&was, &below(1)), [], "it may scroll");
    assert_eq!(gone(&was, &was[..2]), []);
}

/// T8: words of no control, cut at the side of the pane they are in.
#[test]
fn loose_words_that_are_cut_are_caught() {
    let pane = Bounds::new(Default::default(), size(px(200.), px(360.)));
    let of = |w| {
        let line = Bounds::new(gpui_kit::point(px(14.), px(0.)), size(px(w), px(20.)));
        cut(
            &[],
            &BTreeMap::from([("a.side".to_string(), vec![(line, pane)])]),
        )
    };
    assert_eq!(newly_cut(&of(186.), &of(186.)), []);
    assert_eq!(
        newly_cut(&of(186.), &of(230.)),
        [("T8", "words in a.side".to_string())]
    );
    // As far out as it was.
    assert_eq!(newly_cut(&of(230.), &of(230.)), []);
}

/// T8: a label wider than its tab (the side rail's "Nearby" over the rail's
/// line), and one taller than its chip.
#[test]
fn words_that_run_out_of_their_control_are_caught() {
    let window = Bounds::new(Default::default(), size(px(640.), px(360.)));
    let tab = ctl("side.nearby", 600., 40., 40., 47.);
    let line = |x: f32, y, w, h| Bounds::new(gpui_kit::point(px(x), px(y)), size(px(w), px(h)));
    let of = |at| Ctl {
        spill: spill(&tab.at, &at, &window),
        ..tab.clone()
    };
    let was = [of(line(604., 60., 32., 16.))];
    assert_eq!(was[0].spill, 0.);
    let t8 = [("T8", "a.rs side.nearby".to_string())];
    // Drawn twice: each has its own line, and neither has the other's.
    let at = |x| ctl("a.twice", x, 40., 40., 47.);
    let of_both = |second| {
        let mut both = [at(0.), at(300.)];
        let lines = [line(0., 40., 40., 18.), line(300., 40., second, 18.)];
        let lines = lines.map(|l| (l, window)).to_vec();
        give_lines(&mut both, &BTreeMap::from([("a.twice".to_string(), lines)]));
        both.map(|c| c.spill)
    };
    assert_eq!(of_both(40.), [0., 0.]);
    assert_eq!(of_both(70.), [0., 30.]);
    assert_eq!(broken(&was, &[of(line(592., 50., 64., 32.))], 2.), t8);
    assert_eq!(broken(&was, &[of(line(604., 30., 32., 64.))], 2.), t8);
    // Cut at the side by what clips it.
    let mut cut = window;
    cut.size.width = px(630.);
    let at = line(604., 60., 32., 16.);
    assert_eq!(spill(&tab.at, &at, &cut), 6.);
    // A box drawn tighter than its line at 100% may stay so.
    let tight = [of(line(604., 39., 32., 49.))];
    assert_eq!(broken(&tight, &[of(line(604., 38., 32., 51.))], 2.), []);
}

/// What T4 lets meet: a control and what it is in, what is clipped away, and
/// a layer over another, but for the title row.
#[test]
fn an_overlap_by_design_is_let_through() {
    let bar = ctl("view.posts", 10., 0., 60., 34.);
    let under = ctl("posts.row", 10., 20., 60., 40.);
    let met = |a: &Ctl, b: &Ctl| broken(&[], &[a.clone(), b.clone()], 2.).len();
    assert_eq!(met(&bar, &under), 1);
    let mut nested = under.clone();
    nested.inside.push("view.posts".into());
    assert_eq!(met(&bar, &nested), 0);
    let mut clipped = under.clone();
    clipped.clip.origin.y = px(34.);
    assert_eq!(met(&bar, &clipped), 0);
    let mut sheet = under.clone();
    sheet.layer = Layer::Over("sheet".into());
    assert_eq!(met(&ctl("posts.new", 10., 20., 60., 40.), &sheet), 0);
    assert_eq!(met(&bar, &sheet), 1, "a sheet over the title row");
    let mut card = under;
    card.layer = Layer::Float("tutorial".into());
    assert_eq!(met(&bar, &card), 0);
}

#[test]
fn a_control_is_named_by_its_file_and_its_id_less_data() {
    for (site, id, want) in [
        ("a.rs bar \"a.open\"", "a.open", "a.rs a.open"),
        ("a.rs bar format!(\"a.{x}\")", "a.New", "a.rs a.*"),
        ("a.rs row keyed(\"a.row\",id)", "a.row-01J9", "a.rs a.row"),
        ("a.rs chip id", "a.sign-out", "a.rs a.sign-out"),
        (
            "a.rs glyph ax_id",
            "a.glyph-https://lin.blyg.example.com/-01k",
            "a.rs a.glyph",
        ),
    ] {
        assert_eq!(name(site, id), want, "{site}");
    }
}

#[test]
fn more_places_is_worse() {
    let wide = BTreeSet::from([("wide", 200)]);
    let both = BTreeSet::from([("wide", 150), ("wide", 200), ("least", 200)]);
    assert_eq!(places(&both), "wide 150% 200%, least 200%");
    assert!(score(&places(&both)) < score(&places(&wide)));
}
