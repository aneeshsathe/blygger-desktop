//! O1, the sidebar's ornaments under its text: the posts list and the
//! Reader's sources run over the theme's moss, waves, contour lines, roots,
//! grain and specks.
//!
//! - Ink and secondary text read on every ornament they can cross, where it
//!   piles up most, in each built-in theme, in front and behind: at 4.5:1 on
//!   a filled shape, 3:1 on a thin line or speck (`under_rows::needed` has
//!   the rule and its reason). Each ornament is quieted for itself alone.
//! - What the law takes as one shape is: cushions, salt grains and the
//!   specks of one family never overlap at any size a pane has.
//! - Below the last row an ornament is as strong as its theme says. The
//!   pane knows where its rows end from the frame's own layout.
//! - Mist (`scroll.edge`) lies over the rows while there are more below, is
//!   gone while the last one rests in it, and stays under a short list.
//! - A draft chip's outline stands out of whatever it crosses.
//! - No row lies over the grass along the top of Cutaway's soil.
//!
//! Increase Contrast puts the ornaments away (`accent_tests`).

use crate::a11y::Scrolls as _;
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
use super::hit_walk_tests::{CONNECTED, drawn, init, window};
use crate::app::MainView;
use crate::app::reading::stream_vm::ReadMode;
use crate::fake::{FakeBackend, Timing};
use crate::ornament::{cushions, dots, grains, lattice_lines, mist, sidebar_inset, stacks};
use crate::prefs::Prefs;
use crate::test_wait::settle;
use crate::theme::{Theme, builtins, contrast};
use crate::under_rows::{FADE, Ink, RowsEnd, Strength, laid, shares};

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
        let p = th.palette;
        let shares = shares(&th);
        for stack in stacks(&th) {
            // The whole pile, each ornament at its own share.
            let pile: Vec<(Ink, f32)> = stack
                .inks
                .iter()
                .zip(shares)
                .flat_map(|(inks, share)| inks.iter().map(move |i| (*i, share)))
                .collect();
            // Whichever of them lie there: a dark speck over a light
            // cushion makes it easier to read, not harder.
            for some in 0..1u32 << pile.len() {
                let here: Vec<Ink> = pile
                    .iter()
                    .enumerate()
                    .filter(|(n, _)| some >> n & 1 == 1)
                    .map(|(_, (ink, share))| Ink {
                        color: ink.color.opacity(*share),
                        ..*ink
                    })
                    .collect();
                // The rule, said again here: one thin mark (2.5 pt at the
                // most) needs 3:1; a shape, or marks that meet in one, 4.5:1.
                let thin: f32 = here.iter().map(|i| i.width).filter(|w| *w <= 2.5).sum();
                let least = if thin > 0. && thin <= 2.5 { 3. } else { 4.5 };
                let under = laid(stack.ground, &here);
                for (what, text) in [("ink", p.side_ink), ("muted", p.side_muted)] {
                    let c = contrast(text, under);
                    if c < least {
                        bad.push(format!("{id}: {what} {c:.2}, under {least}, on {here:?}"));
                    }
                }
            }
            // Still an ornament: each shows among the rows.
            for (inks, share) in stack.inks.iter().zip(shares) {
                let inks: Vec<Ink> = inks
                    .iter()
                    .map(|i| Ink {
                        color: i.color.opacity(share),
                        ..*i
                    })
                    .collect();
                let shows = contrast(laid(stack.ground, &inks), stack.ground);
                if !inks.is_empty() && shows < 1.05 {
                    bad.push(format!("{id}: gone among the rows, {shows:.2}"));
                }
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

/// Every thin ornament was held to a filled shape's 4.5:1, and all of a
/// theme's to its neediest one's share: with a list that fills the pane,
/// Cutaway's roots were down to 0.225 of their strength, Saltspace's grains
/// to 0.25, Konkan's lines to 0.35, and Shola's specks to its moss's 0.525.
#[test]
fn a_line_or_a_speck_keeps_its_character_behind_the_rows() {
    let t = builtins();
    let of = |id| shares(&t.get(id));
    let [_, texture, _] = of("saltspace");
    assert_eq!(texture, 1., "a grain at 3.53:1 needs 3:1");
    let [ground, ..] = of("aizome");
    assert_eq!(ground, 1., "a wave at 3.73:1 needs 3:1");
    assert!(of("konkan")[0] >= 0.8, "{:?}", of("konkan"));
    assert!(of("cutaway")[2] >= 0.5, "{:?}", of("cutaway"));
    let [moss, specks, _] = of("shola");
    assert!(moss < 0.6, "a cushion is a ground: {moss}");
    assert_eq!(specks, 1., "the specks aren't held to the moss's");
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

/// A lattice under a list that ends inside the pane was stroked whole for
/// every band of the fade, ten times over.
#[test]
fn only_the_fade_is_drawn_in_bands() {
    let s = Strength {
        quiet: 0.4,
        end: Some(300.),
    };
    let pane = (260., 800.);
    let length = |range| -> f32 {
        lattice_lines(pane, true, range)
            .iter()
            .chain(&lattice_lines(pane, false, range))
            .map(|[a, b]| (a.0 - b.0).hypot(a.1 - b.1))
            .sum()
    };
    let bands = s.bands(0., pane.1);
    assert!(bands.len() > 5);
    let drawn: f32 = bands.iter().map(|b| length((b.0, b.1))).sum();
    let once = length((0., pane.1));
    assert!(drawn >= once, "nothing is left out");
    assert!(drawn < once * 1.1, "{:.2} times over", drawn / once);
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
                    .scrolls_y()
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
    for (n, scrolled, what) in [
        (40, 600., "at its end"),
        (10, 0., "that just fits"),
        (7, 0., "that reaches into it"),
    ] {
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
    // A list that ends well above the mist has nothing in it to hide: there
    // it is atmosphere, at the theme's own strength.
    for c in mists(1, 0.) {
        assert_eq!(c.a, full, "a short list");
    }
    // Rows added one by one take it down by degrees, and it is gone before
    // one of them lies in it (the panes end at 207, the mist starts at 137).
    let mut was = full;
    for n in 1..=10 {
        for c in mists(n, 0.) {
            let end = 7. + 20. * n as f32;
            assert!(end <= 137. || c.a == 0., "{n} rows: {}", c.a);
            assert!(
                c.a <= was && was - c.a <= full * 0.3,
                "{n} rows: {was} → {}",
                c.a
            );
        }
        was = mists(n, 0.)[0].a;
    }
    assert!(mist(&builtins().get("konkan"), &RowsEnd::probe().0, foot).is_none());
}

/// Aizome's waves were as strong as the outline of the `draft` chip they
/// cross, which the contrast oracle measures on the plain ground. As the
/// posts list draws it, the outline stands apart from the ground with every
/// ornament that can lie there on it, too.
#[gpui_kit::test]
fn a_draft_chips_outline_stands_out_of_the_ornament_under_it(cx: &mut TestAppContext) {
    let mut bad = Vec::new();
    for id in builtins().registry.ids() {
        let config = format!("{CONNECTED}theme = {id}\n");
        let (fake, prefs) = init(&config, cx);
        let (_, cx) = window(fake.clone(), Some(fake), prefs, cx);
        for front in [true, false] {
            if front {
                cx.update(|w, _| w.activate_window());
            } else {
                cx.deactivate_window();
            }
            cx.run_until_parked();
            let rows: Vec<_> = drawn(cx)
                .into_iter()
                .filter(|t| t.id.starts_with("posts.row"))
                .map(|t| t.at)
                .collect();
            let (quads, scale) = cx.update(|w, _| (w.painted_quads(), w.scale_factor()));
            let own = builtins().get(&id);
            let th = if front {
                (*own).clone()
            } else {
                crate::theme_inactive::quiet(&own)
            };
            let p = th.palette.on_side();
            // The first row is selected, on a ground of its own.
            let chips: Vec<_> = quads
                .iter()
                .filter(|q| q.border_widths.left.as_f32() > 0. && q.border_color != p.accent)
                .filter(|q| {
                    rows[1..]
                        .iter()
                        .any(|r| r.scale(scale).contains(&q.bounds.center()))
                })
                .collect();
            assert!(!chips.is_empty(), "{id}: an unselected draft");
            let shares = shares(&th);
            for stack in stacks(&th) {
                let pile: Vec<Ink> = stack
                    .inks
                    .iter()
                    .zip(shares)
                    .flat_map(|(inks, share)| {
                        inks.iter().map(move |i| Ink {
                            color: i.color.opacity(share),
                            ..*i
                        })
                    })
                    .collect();
                for some in 0..1u32 << pile.len() {
                    let here: Vec<Ink> = pile
                        .iter()
                        .enumerate()
                        .filter(|(n, _)| some >> n & 1 == 1)
                        .map(|(_, i)| *i)
                        .collect();
                    let under = laid(stack.ground, &here);
                    for c in &chips {
                        let edge = contrast(over(c.border_color, under), under);
                        let w: Vec<f32> = here.iter().map(|i| i.width).collect();
                        if edge < 1.5 - 0.005 {
                            bad.push(format!("{id}, in front {front}: {edge:.2} over {w:?}"));
                        }
                    }
                }
            }
        }
    }
    bad.sort();
    bad.dedup();
    assert!(
        bad.is_empty(),
        "a draft chip's outline is lost in the ornament under it:\n{}",
        bad.join("\n")
    );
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
