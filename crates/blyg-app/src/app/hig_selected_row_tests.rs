//! O1, selected rows as they are drawn: every text on the selected row of a
//! sheet reads on the row's ground, in every built-in theme, in the ordinary
//! look and under Increase Contrast, in front and behind.
//!
//! These sheets draw their selected row on the theme's raw `sel`, the colour
//! of the sidebar's selected row, which can be nothing like the page: in
//! Konkan it is a dark lantern, and the page's ink on it is 1.36:1. So all
//! the text in such a row takes the row's palette (`Palette::in_row`). The
//! rows are drawn and measured here, not read in the source, so a colour
//! that comes from a helper (a key cap, a chip), or that nothing sets (a
//! title that inherits the sheet's ink), is seen too.
//!
//! How a text's colour is read: GPUI gives a test the quads and underlines
//! it painted, not the glyphs. The window is drawn inside an element with
//! `.underline()` and no colour of its own, which every text inherits, and
//! such an underline is painted in its text's colour. The ground is the
//! quads under it, laid over each other.
//!
//! What it doesn't see: a text at less than full opacity (a disabled
//! control, which no contrast is asked of); shadows and images; a row no
//! sheet here reaches. For the last, [`every_raw_selected_row_is_drawn_here`]
//! holds the files that draw one to [`SHEETS`] and [`ELSEWHERE`].

use std::sync::Arc;

use blyg_core::{Backend as _, LocalId};
use gpui_kit::{
    AppContext as _, Context, Entity, Hsla, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px, size,
};

use crate::a11y_display::{Changed, Display, force};
use crate::app::MainView;
use crate::fake::FakeBackend;
use crate::hig_scan_tests::{Found, call_open, close_of, method_calls, scan_crate};
use crate::hig_visual_tests::contrast_tests::over;
use crate::hig_visual_tests::hit_walk_tests::{CONNECTED, demo, init};
use crate::hig_visual_tests::selection_tests::reads_on_its_sel;
use crate::test_wait::settle;
use crate::theme::{builtins, contrast};

type Main = Entity<MainView>;

/// A sheet whose rows lie on the raw `sel` when selected.
struct Sheet {
    /// The file that draws its rows.
    file: &'static str,
    /// Its rows' debug selector, less the number at its end.
    rows: &'static str,
    open: fn(&Main, &Arc<FakeBackend>, &mut VisualTestContext),
    /// Selects row `i`.
    select: fn(&mut MainView, usize),
}

macro_rules! select {
    ($sheet:ty) => {
        |v, i| v.sheet.get_mut::<$sheet>().expect("the sheet is open").sel = i
    };
}

const SHEETS: &[Sheet] = &[
    Sheet {
        file: "switcher.rs",
        rows: "blyg-row",
        open: |v, _, cx| demo(v, "switcher", cx),
        select: select!(crate::app::switcher::BlygSheet),
    },
    Sheet {
        file: "switcher.rs",
        rows: "blyg-row",
        open: |v, _, cx| demo(v, "switcher-manage", cx),
        select: select!(crate::app::switcher::BlygSheet),
    },
    Sheet {
        file: "shelf.rs",
        rows: "shelf-row",
        open: |v, fake, cx| {
            fake.set_on_shelf(&LocalId("01J9PX1".into()), true)
                .expect("a sample post goes on the shelf");
            demo(v, "saved-sheet", cx);
        },
        select: select!(crate::app::shelf::ShelfSheet),
    },
    Sheet {
        file: "access.rs",
        rows: "access-row",
        open: |v, _, cx| demo(v, "aa-access", cx),
        select: select!(crate::app::access::ClientAccessSheet),
    },
    Sheet {
        file: "server_ai.rs",
        rows: "server-ai-row",
        open: |v, _, cx| demo(v, "aa-ai", cx),
        select: select!(crate::app::server_ai::ServerAiSheet),
    },
    Sheet {
        file: "dictionary.rs",
        rows: "dictionary-word",
        open: dictionary,
        select: select!(crate::app::server_ai::dictionary::DictionarySheet),
    },
    Sheet {
        file: "upkeep/signals.rs",
        rows: "signal-row",
        open: |v, _, cx| demo(v, "upkeep-signals", cx),
        select: select!(crate::app::upkeep::signals::SignalsSheet),
    },
    Sheet {
        file: "upkeep/stale.rs",
        rows: "stale-row",
        open: stale,
        select: select!(crate::app::upkeep::stale::StaleSheet),
    },
    Sheet {
        file: "extensions/reading_slots.rs",
        rows: "slot-row",
        open: slots,
        select: |v, i| v.ext.slots.sheet.as_mut().expect("open").selected = i,
    },
];

/// Files with a selected row on a `sel` the scan can't place, and why its
/// text reads there.
const ELSEWHERE: &[(&str, &str)] = &[(
    "site/view.rs",
    "handed the `on_page()` palette `render_site_overlay` binds",
)];

/// Stale Refs with a blocked row, each row with everything it can say.
fn stale(v: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    use crate::app::upkeep::refs::Outcome;
    demo(v, "upkeep-stale-refs", cx);
    v.update_in(cx, |v, _, _| {
        let s = v
            .sheet
            .get_mut::<crate::app::upkeep::stale::StaleSheet>()
            .expect("the sheet is open");
        let rows = s.list.ready().expect("loaded");
        assert!(rows.iter().any(|r| r.report.needs_you()), "a blocked row");
        let ids: Vec<String> = rows.iter().map(|r| r.report.id.clone()).collect();
        for id in ids {
            let said = Outcome {
                title: "Tides".into(),
                text: "Needs your judgment.".into(),
                judgment: true,
            };
            s.said.insert(id.to_ascii_lowercase(), said);
            s.hk.acted.insert(id.clone(), "Marked for editing.".into());
            s.done.insert(id, Err("offline".into()));
        }
    });
}

/// The dictionary with words of the author's own.
fn dictionary(v: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    use blyg_core::dictionary::{Dictionary, OWNER, Source};
    demo(v, "aa-dictionary", cx);
    crate::test_wait::until(cx, "the blyg's dictionary read", |cx| {
        v.read_with(cx, |v, _| {
            let s = v
                .sheet
                .get::<crate::app::server_ai::dictionary::DictionarySheet>();
            !matches!(
                s.expect("the sheet is open").load,
                crate::app::server_ai::dictionary::DictLoad::Loading
            )
        })
    });
    v.update_in(cx, |v, _, _| {
        let s = v
            .sheet
            .get_mut::<crate::app::server_ai::dictionary::DictionarySheet>()
            .expect("the sheet is open");
        s.load = crate::app::server_ai::dictionary::DictLoad::Ready(Dictionary {
            sources: vec![Source {
                source: OWNER.into(),
                words: vec!["tidepool".into(), "harbourside".into()],
            }],
            revision: 1,
            writable: true,
        });
    });
}

/// The ⋯ sheet over a reading post, with two extensions' rows.
fn slots(v: &Main, _: &Arc<FakeBackend>, cx: &mut VisualTestContext) {
    use crate::app::extensions::reading_slots::{Phase, SlotSheet};
    demo(v, "rd-stream", cx);
    v.update_in(cx, |v, _, cx| {
        let row = |id: &str| {
            let action = blyg_ext::reading::EntryActionSpec {
                id: id.into(),
                title: format!("{id} it"),
                detail: "ids, versions, references".into(),
                icon: Some("{ }".into()),
            };
            ("inspector".to_string(), action)
        };
        v.ext.slots.sheet = Some(SlotSheet {
            item: v.reading.rows.first().expect("a reading post").clone(),
            rows: vec![row("inspect"), row("copy")],
            selected: 0,
            phase: Phase::Choose,
            focus: cx.focus_handle(),
        });
        cx.notify();
    });
}

/// The main window, every text in it underlined in its own colour.
struct Underlined(Main);

impl Render for Underlined {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().underline().child(self.0.clone())
    }
}

fn window(cx: &mut TestAppContext) -> (Main, Arc<FakeBackend>, &mut VisualTestContext) {
    let (fake, prefs) = init(CONNECTED, cx);
    let (backend, f2) = (fake.clone(), fake.clone());
    let (root, cx) = cx.add_window_view(move |window, cx| {
        let now = std::time::Instant::now();
        Underlined(cx.new(|cx| MainView::new(backend, Some(f2), prefs, now, window, cx)))
    });
    // Tall enough that no sheet scrolls a row out of sight.
    cx.simulate_resize(size(px(1600.), px(3000.)));
    settle(cx);
    let view = root.read_with(cx, |r, _| r.0.clone());
    (view, fake, cx)
}

/// One text on a row: where from the row's corner, its colour and its
/// contrast with what it lies on.
struct Text {
    at: (i32, i32),
    colour: Hsla,
    contrast: f32,
}

/// The texts at full opacity on the `i`th row of `rows`, as the window draws
/// it now (`None`: no such row; none of them for one its list has scrolled
/// out of sight).
fn texts(rows: &str, i: usize, cx: &mut VisualTestContext) -> Option<Vec<Text>> {
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    texts_in(format!("{rows}-{i}").leak(), cx)
}

/// [`texts`], of what has the debug selector `what`, as last drawn.
fn texts_in(what: &'static str, cx: &mut VisualTestContext) -> Option<Vec<Text>> {
    let row = cx.debug_bounds(what)?;
    let (quads, lines, scale) =
        cx.update(|w, _| (w.painted_quads(), w.painted_underlines(), w.scale_factor()));
    let row = row.scale(scale);
    let mut out = Vec::new();
    for l in lines {
        let shown = l.bounds.intersect(&l.content_mask.bounds);
        let c = shown.center();
        if shown.is_empty() || !row.contains(&c) {
            continue;
        }
        if l.color.a < 0.999 {
            continue;
        }
        let ground = quads
            .iter()
            .filter(|q| q.bounds.contains(&c) && q.content_mask.bounds.contains(&c))
            .filter_map(|q| q.background.as_solid())
            .fold(gpui_kit::white(), |under, q| over(q, under));
        out.push(Text {
            at: (
                (shown.origin.x - row.origin.x).as_f32() as i32,
                (shown.origin.y - row.origin.y).as_f32() as i32,
            ),
            colour: l.color,
            contrast: contrast(l.color, ground),
        });
    }
    Some(out)
}

/// Every text on the sheet's selected rows that doesn't read, over every
/// built-in and look.
fn misses(sheet: &Sheet, cx: &mut TestAppContext) -> Vec<String> {
    let _plain = force(Display::default());
    let (view, fake, cx) = window(cx);
    (sheet.open)(&view, &fake, cx);
    // Past the sheet's entrance, which fades it in.
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    let mut bad = Vec::new();
    for id in builtins().registry.ids() {
        for increase_contrast in [false, true] {
            let _look = force(Display {
                increase_contrast,
                ..Display::default()
            });
            for front in [true, false] {
                if front {
                    cx.update(|w, _| w.activate_window());
                } else {
                    cx.deactivate_window();
                }
                view.update_in(cx, |v, window, cx| {
                    v.prefs.theme = id.clone();
                    v.apply_prefs_live(window, cx);
                    cx.set_global(Changed);
                });
                cx.run_until_parked();
                let look = format!(
                    "{id}, {}, {}",
                    ["ordinary", "increased"][usize::from(increase_contrast)],
                    ["behind", "in front"][usize::from(front)]
                );
                let mut read = 0;
                for i in 0.. {
                    view.update(cx, |v, cx| {
                        (sheet.select)(v, i);
                        cx.notify();
                    });
                    cx.run_until_parked();
                    let Some(texts) = texts(sheet.rows, i, cx) else {
                        break;
                    };
                    let p = view.read_with(cx, |v, _| v.palette);
                    assert_eq!(p.increased, increase_contrast);
                    read += texts.len();
                    for t in texts {
                        let line = format!(
                            "{look} | {} {i} at {:?}: {:.2} (#{:08x})",
                            sheet.rows,
                            t.at,
                            t.contrast,
                            u32::from(gpui_kit::Rgba::from(t.colour)),
                        );
                        if t.contrast < p.text_min() - 0.005 {
                            bad.push(line);
                        }
                    }
                }
                assert!(read > 0, "{look}: no {} text measured", sheet.rows);
            }
        }
    }
    bad
}

/// The sheets of `file`, drawn and measured.
fn holds(file: &str, cx: &mut TestAppContext) {
    let mut bad = Vec::new();
    for s in SHEETS.iter().filter(|s| s.file == file) {
        bad.extend(misses(s, cx));
    }
    assert!(
        bad.is_empty(),
        "{} texts on a selected row don't read on it. Colour everything in the \
         row from `let r = p.in_row(selected)` (key caps and chips too):\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[gpui_kit::test]
fn the_switchers_selected_row_reads(cx: &mut TestAppContext) {
    holds("switcher.rs", cx);
}

#[gpui_kit::test]
fn saveds_selected_row_reads(cx: &mut TestAppContext) {
    holds("shelf.rs", cx);
}

#[gpui_kit::test]
fn client_accesss_selected_row_reads(cx: &mut TestAppContext) {
    holds("access.rs", cx);
}

#[gpui_kit::test]
fn the_ai_settings_selected_row_reads(cx: &mut TestAppContext) {
    holds("server_ai.rs", cx);
}

#[gpui_kit::test]
fn the_dictionarys_selected_row_reads(cx: &mut TestAppContext) {
    holds("dictionary.rs", cx);
}

#[gpui_kit::test]
fn the_signals_selected_row_reads(cx: &mut TestAppContext) {
    holds("upkeep/signals.rs", cx);
}

#[gpui_kit::test]
fn the_stale_lists_selected_row_reads(cx: &mut TestAppContext) {
    holds("upkeep/stale.rs", cx);
}

#[gpui_kit::test]
fn the_extension_actions_selected_row_reads(cx: &mut TestAppContext) {
    holds("extensions/reading_slots.rs", cx);
}

/// The publish sheet's ⏎ is its prominent choice, and the other one isn't:
/// "Publish privately" was the only accented word beside a muted "publish".
#[gpui_kit::test]
fn the_publish_sheets_return_key_is_the_prominent_one(cx: &mut TestAppContext) {
    let _plain = force(Display::default());
    let (view, _, cx) = window(cx);
    demo(&view, "publish", cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let accent = view.read_with(cx, |v, _| v.palette.accent_text());
    let mut accented = |what| {
        let texts = texts_in(what, cx).unwrap_or_else(|| panic!("no {what}"));
        assert!(!texts.is_empty(), "{what} has words");
        texts.iter().any(|t| t.colour == accent)
    };
    assert!(accented("publish-confirm"), "⏎ is the prominent one");
    assert!(!accented("publish-privately"), "the other is plain");
}

/// A menu that opens under a pointer at rest has a hovered row nothing has
/// moved over yet: GPUI gives it the hover's ground and not its text
/// colour, so every word must read on that ground in its own colour.
#[gpui_kit::test]
fn a_menu_row_under_a_still_pointer_reads(cx: &mut TestAppContext) {
    use crate::app::reading::sources::MenuTarget;
    let _plain = force(Display::default());
    let (view, _, cx) = window(cx);
    demo(&view, "rd-more-menu", cx);
    let mut bad = Vec::new();
    for id in builtins().registry.ids() {
        view.update_in(cx, |v, window, cx| {
            v.prefs.theme = id.clone();
            v.apply_prefs_live(window, cx);
        });
        for (i, keyed) in [(0, false), (2, true)] {
            // Where the row is, then the menu again, under the pointer.
            let open = |v: &mut MainView, cx: &mut Context<MainView>| {
                let at = gpui_kit::point(px(500.), px(500.));
                v.open_source_menu(MenuTarget::PostMore, at, false, cx);
            };
            view.update(cx, open);
            cx.run_until_parked();
            let row: &'static str = format!("src-menu-{i}").leak();
            let at = cx.debug_bounds(row).expect("the row").center();
            view.update(cx, |v, cx| {
                v.reading.src_menu = None;
                cx.notify();
            });
            cx.run_until_parked();
            cx.simulate_mouse_move(at, None, gpui_kit::Modifiers::none());
            view.update(cx, open);
            cx.run_until_parked();
            let p = view.read_with(cx, |v, _| v.palette);
            let texts = texts_in(row, cx).expect("the row again");
            assert!(texts.len() > usize::from(keyed), "{id}: row {i}'s words");
            for t in texts.iter().filter(|t| t.contrast < p.text_min() - 0.005) {
                bad.push(format!("{id}: row {i} at {:?}: {:.2}", t.at, t.contrast));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Each selected row on a `p.sel` whose palette isn't bound in the same
/// function by `on_page()` or `on_bar()`.
fn raw_rows(_: &[char], code: &[char]) -> Vec<Found> {
    let mut out = Vec::new();
    for m in ["selected_on", "selected_over"] {
        for pos in method_calls(code, m) {
            let open = call_open(code, pos);
            let args: String = code[open + 1..close_of(code, open)]
                .iter()
                .filter(|c| !c.is_whitespace())
                .collect();
            let last = args.trim_end_matches(',').rsplit(',').next().unwrap_or("");
            if last
                .strip_suffix(".sel")
                .is_some_and(|of| !reads_on_its_sel(&code[..pos], of))
            {
                out.push(Found {
                    pos,
                    key: String::new(),
                    what: args,
                });
            }
        }
    }
    out
}

#[test]
fn every_raw_selected_row_is_drawn_here() {
    let seen: std::collections::BTreeSet<String> =
        scan_crate(raw_rows).into_iter().map(|h| h.file).collect();
    let listed = SHEETS
        .iter()
        .map(|s| s.file)
        .chain(ELSEWHERE.iter().map(|(f, _)| *f))
        .map(String::from)
        .collect();
    assert_eq!(
        seen, listed,
        "a file with a selected row on the raw `sel` is drawn in SHEETS, so its \
         text is measured there (or bind the palette with `.on_page()`)"
    );
}
