//! O1, the sidebar's ornaments under its text: the posts list and the
//! Reader's sources run over the theme's moss, waves, contour lines, roots,
//! grain and specks.
//!
//! - Ink and secondary text read at 4.5:1 on every ornament they can cross,
//!   where it piles up most, in each built-in theme, in front and behind.
//! - What the law takes as one shape is: cushions, salt grains and the
//!   specks of one family never overlap at any size a pane has.
//! - Below the last row an ornament is as strong as its theme says. The
//!   pane knows where its rows end from the frame's own layout.
//! - Mist (`scroll.edge`) lies over the rows while there are more below, and
//!   is gone once the last one is up.
//! - No row lies over the grass along the top of Cutaway's soil.
//!
//! Increase Contrast puts the ornaments away (`accent_tests`).

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::config::theme::{Kind, Slot};
use blyg_core::{Backend, ConfigStore};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Entity, Render, ScrollHandle, TestAppContext, UniformListScrollHandle,
    VisualTestContext, Window, div, point, px, size, uniform_list,
};

use super::contrast_tests::over;
use crate::app::MainView;
use crate::app::reading::stream_vm::ReadMode;
use crate::fake::{FakeBackend, Timing};
use crate::ornament::{cushions, dots, grains, mist, piles, sidebar_inset};
use crate::prefs::Prefs;
use crate::test_wait::settle;
use crate::theme::{Theme, builtins, contrast};
use crate::under_rows::{FADE, RowsEnd, Strength, quiet};

/// Every built-in theme, in front and behind.
fn looks() -> Vec<(String, Theme)> {
    let t = builtins();
    t.registry
        .ids()
        .iter()
        .flat_map(|id| {
            let own = t.get(id);
            [
                (id.to_string(), (*own).clone()),
                (format!("{id} behind"), crate::theme_inactive::quiet(&own)),
            ]
        })
        .collect()
}

#[test]
fn the_lists_text_reads_on_every_ornament_it_crosses() {
    let mut bad = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (id, th) in looks() {
        for slot in [Slot::SidebarGround, Slot::SidebarTop, Slot::Texture] {
            seen.insert(format!("{:?}", th.slot(slot).kind));
        }
        let (p, s) = (th.palette, quiet(&th));
        for pile in piles(&th) {
            // Whichever of them lie there: a dark speck over a light
            // cushion makes it easier to read, not harder.
            for some in 0..1u32 << pile.layers.len() {
                let mut part = pile.clone();
                let mut bits = (0..).map(|i| some >> i & 1 == 1);
                part.layers.retain(|_| bits.next().unwrap_or(false));
                for (what, text) in [("ink", p.side_ink), ("muted", p.side_muted)] {
                    let c = contrast(text, part.at(s));
                    if c < 4.5 {
                        bad.push(format!("{id}: {what} {c:.2} on {part:?}"));
                    }
                }
            }
            // Still an ornament: it shows among the rows.
            let shows = contrast(pile.at(s), pile.ground);
            if !pile.layers.is_empty() && shows < 1.05 {
                bad.push(format!("{id}: gone among the rows, {shows:.2}"));
            }
        }
    }
    for kind in [
        Kind::Moss,
        Kind::Seigaiha,
        Kind::Contours,
        Kind::Strata,
        Kind::Roots,
        Kind::Woodgrain,
        Kind::StoneSpeckle,
        Kind::LateriteSpeckle,
        Kind::SaltGrain,
    ] {
        assert!(seen.contains(&format!("{kind:?}")), "no theme has {kind:?}");
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The sidebars and lists a window can have, and more.
fn panes() -> impl Iterator<Item = (f32, f32)> {
    (140..=700)
        .step_by(35)
        .flat_map(|w| (120..=1500).step_by(60).map(move |h| (w as f32, h as f32)))
}

/// Two of Shola's cushions piled up under a title took a date to 2.41:1.
#[test]
fn moss_cushions_lie_side_by_side() {
    for (w, h) in panes() {
        let all = cushions(w, h);
        assert!(
            all.iter().filter(|c| c.2 >= 4.).count() >= 3,
            "bare at {w}x{h}"
        );
        for (i, a) in all.iter().enumerate() {
            for b in &all[..i] {
                let apart = (a.0 - b.0).hypot(a.1 - b.1);
                let room = a.2 + b.2 - 0.01;
                assert!(
                    a.2 <= 0. || b.2 <= 0. || apart >= room,
                    "{w}x{h}: {a:?} {b:?}"
                );
            }
        }
    }
}

#[test]
fn grains_and_specks_dont_pile_up() {
    for (w, h) in [(140., 120.), (260., 800.), (700., 1500.)] {
        let g = grains(w, h);
        assert!(g.len() > 100, "{w}x{h}: {} grains", g.len());
        for (i, a) in g.iter().enumerate() {
            for b in &g[..i] {
                let over =
                    |p: f32, ps: f32, q: f32, qs: f32| (p + ps).min(q + qs) - p.max(q) > 0.01;
                let pile = over(a.0, a.2, b.0, b.2) && over(a.1, a.2, b.1, b.2);
                assert!(!pile, "{w}x{h}: {a:?} {b:?}");
            }
        }
        for (step, offset, r) in [
            ((7., 9.), (0., 0.), 0.9),
            ((11., 6.), (3., 4.), 0.8),
            ((9., 11.), (0., 0.), 1.1),
            ((13., 7.), (4., 6.), 1.0),
        ] {
            let d: Vec<_> = dots(w, h, step, offset);
            for (i, a) in d.iter().enumerate() {
                for b in &d[..i] {
                    let apart = (a.0 - b.0).hypot(a.1 - b.1);
                    assert!(apart >= 2. * r, "{step:?}: {a:?} {b:?}");
                }
            }
        }
    }
}

/// Konkan's lines were made faint down the whole pane for the sake of the
/// rows at its top.
#[test]
fn an_ornament_is_at_full_strength_below_the_last_row() {
    let s = Strength {
        quiet: 0.2,
        end: Some(300.),
    };
    assert_eq!(s.at(0.), 0.2);
    assert_eq!(s.at(300.), 0.2);
    assert_eq!(s.at(300. + FADE), 1.);
    assert_eq!(s.at(900.), 1.);
    // No edge to see: the bands' strength goes up in small steps, meets,
    // and never outdoes the quiet over a row.
    let bands = s.bands(250., 400.);
    assert_eq!((bands[0].0, bands[bands.len() - 1].1), (250., 400.));
    for w in bands.windows(2) {
        assert_eq!(w[0].1, w[1].0);
        let up = w[1].2 - w[0].2;
        assert!((0. ..=0.11).contains(&up), "{bands:?}");
    }
    for (_, bottom, strength) in &bands {
        assert!(*bottom > 300. || *strength == 0.2, "{bands:?}");
    }
    assert_eq!(s.bands(0., 100.), [(0., 100., 0.2)]);
    assert_eq!(s.bands(400., 500.), [(400., 500., 1.)]);
    // Rows that go on past the pane's foot, and a pane that hasn't said.
    let all = Strength { end: None, ..s };
    assert_eq!(all.bands(0., 900.), [(0., 900., 0.2)]);
}

/// A list of `n` rows 20 high, one scroller of `n` rows, and a message, as
/// the sidebars have them.
struct Panes {
    n: usize,
    list: UniformListScrollHandle,
    rows: ScrollHandle,
    message: Option<RowsEnd>,
}

impl Render for Panes {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (message, probe) = RowsEnd::probe();
        self.message = Some(message);
        let last = self.n - 1;
        let row = move |ix: usize, name: &'static str| {
            div()
                .h(px(20.))
                .when(ix == last, |d| d.debug_selector(move || name.into()))
        };
        div()
            .flex()
            .size_full()
            .pt(px(7.))
            .child(
                uniform_list("list", self.n, move |range, _, _| {
                    range.map(|ix| row(ix, "last-item")).collect::<Vec<_>>()
                })
                .track_scroll(&self.list)
                .w(px(100.))
                .h(px(200.)),
            )
            .child(
                div()
                    .id("rows")
                    .w(px(100.))
                    .h(px(200.))
                    .overflow_y_scroll()
                    .track_scroll(&self.rows)
                    .children((0..self.n).map(|ix| row(ix, "last-row").flex_none())),
            )
            .child(
                div()
                    .relative()
                    .w(px(100.))
                    .h(px(33.))
                    .debug_selector(|| "message".into())
                    .child(probe),
            )
    }
}

#[gpui_kit::test]
fn a_pane_knows_where_its_rows_end(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, _| Panes {
        n: 4,
        list: UniformListScrollHandle::new(),
        rows: ScrollHandle::new(),
        message: None,
    });
    let ends = |view: &Entity<Panes>, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            [
                RowsEnd::list(&v.list).get(),
                RowsEnd::children(&v.rows, v.n).get(),
                v.message.as_ref().and_then(RowsEnd::get),
            ]
        })
    };
    let drawn = |cx: &mut VisualTestContext| {
        ["last-item", "last-row", "message"].map(|s| cx.debug_bounds(s).map(|b| b.bottom()))
    };
    cx.run_until_parked();
    let seen = drawn(cx);
    assert_eq!(seen[0], Some(px(87.)), "four rows of 20 under the 7");
    assert_eq!(ends(&view, cx), seen);
    // Scrolled to the foot of a long list, its last row ends at the pane's.
    view.update(cx, |v, cx| {
        v.n = 40;
        v.list
            .0
            .borrow()
            .base_handle
            .set_offset(point(px(0.), px(-600.)));
        v.rows.set_offset(point(px(0.), px(-600.)));
        cx.notify();
    });
    cx.run_until_parked();
    let seen = drawn(cx);
    assert_eq!(seen[0], Some(px(207.)));
    assert_eq!(ends(&view, cx), seen);
}

/// Shola's mist dimmed the last row of a full list to 2.1:1, with nowhere
/// left to scroll to read it.
#[gpui_kit::test]
fn the_last_row_is_clear_of_the_mist(cx: &mut TestAppContext) {
    let shola = builtins().get("shola");
    let p = shola.palette;
    let (view, cx) = cx.add_window_view(|_, _| Panes {
        n: 40,
        list: UniformListScrollHandle::new(),
        rows: ScrollHandle::new(),
        message: None,
    });
    // Both kinds of pane end at 207, 600 short of their rows.
    let foot = px(207.);
    let mut mists = |n: usize, scrolled: f32| {
        view.update(cx, |v, cx| {
            v.n = n;
            let to = point(px(0.), px(-scrolled));
            v.list.0.borrow().base_handle.set_offset(to);
            v.rows.set_offset(to);
            cx.notify();
        });
        cx.run_until_parked();
        view.read_with(cx, |v, _| {
            [RowsEnd::list(&v.list), RowsEnd::children(&v.rows, v.n)]
                .map(|rows| mist(&shola, &rows, foot).expect("Shola has mist"))
        })
    };
    for (n, scrolled, what) in [(40, 600., "at its end"), (4, 0., "with room to spare")] {
        for c in mists(n, scrolled) {
            let reads = contrast(over(c, p.side_muted), over(c, p.side));
            assert!(reads >= 4.5, "a list {what}: {reads:.2}");
            assert_eq!(c.a, 0., "a list {what}");
        }
    }
    // With rows still to come it is the theme's own, and it goes by degrees.
    let full = mists(40, 0.)[0].a;
    assert_eq!(full, 0.5);
    for (scrolled, share) in [(530., 1.), (565., 0.5), (593., 0.1)] {
        for c in mists(40, scrolled) {
            assert!((c.a - full * share).abs() < 0.001, "{scrolled}: {}", c.a);
        }
    }
    assert!(mist(&builtins().get("konkan"), &RowsEnd::probe().0, foot).is_none());
}

/// Dates over the grass read at 2.38:1.
#[gpui_kit::test]
fn no_row_lies_on_cutaways_grass(cx: &mut TestAppContext) {
    const CONFIG: &str = "blyg-url = https://blyg.example.com\ntheme = cutaway\n";
    let grass = sidebar_inset(&builtins().get("cutaway"));
    assert!(grass > px(0.));
    assert_eq!(sidebar_inset(&builtins().get("shola")), px(0.));
    let prefs = Prefs::from_config(ConfigStore::in_memory(CONFIG).config());
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::settings::init(
            ConfigStore::in_memory(CONFIG),
            Arc::new(MemoryTokenStore::default()),
            None,
            cx,
        );
    });
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
    let backend: Arc<dyn Backend> = fake.clone();
    let (view, cx) = cx.add_window_view(move |window, cx| {
        MainView::new(
            backend,
            Some(fake),
            prefs,
            std::time::Instant::now(),
            window,
            cx,
        )
    });
    cx.simulate_resize(size(px(1600.), px(1000.)));
    settle(cx);
    let starts = |cx: &mut VisualTestContext, pane: &'static str, rows: &'static str| {
        let [pane, rows] = [pane, rows].map(|s| {
            cx.debug_bounds(s)
                .unwrap_or_else(|| panic!("{s} isn't drawn"))
        });
        rows.top() - pane.top()
    };
    assert_eq!(starts(cx, "posts-pane", "loose-ends"), grass);
    view.update_in(cx, |v, window, cx| {
        v.set_read_mode(ReadMode::Reader, window, cx)
    });
    settle(cx);
    assert_eq!(starts(cx, "sources-pane", "sources-rows"), grass);
}
