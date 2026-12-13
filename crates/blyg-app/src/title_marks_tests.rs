//! --- title marks --- Studio 0.80 keeps a title's formatting where it
//! shows a post's title: struck words struck, `x^2^` raised, `H~2~O`
//! lowered, `==noon==` highlighted. The posts list, the Reader's rows,
//! the Stream's headings, hover cards and the pickers draw a title's marks
//! as styles instead of showing `~~`, `^`, `~` and `==`; what a post is
//! written with keeps them as typed.

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore, Kind};
use blyg_render::Span;
use gpui_kit::{Entity, HighlightStyle, TestAppContext, VisualTestContext};

use crate::app::MainView;
use crate::app::reading::vm as rvm;
use crate::fake::title_marks_seed::{ADA_MARKS, OWN_MARKS};
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::scenes::Scene;
use crate::test_wait::{settle, settle_drawn};
use crate::theme::Palette;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

fn setup(cx: &mut TestAppContext) -> (Entity<MainView>, Arc<FakeBackend>, &mut VisualTestContext) {
    let prefs = Prefs::from_config(ConfigStore::in_memory(CONNECTED).config());
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::settings::init(
            ConfigStore::in_memory(CONNECTED),
            Arc::new(MemoryTokenStore::default()),
            None,
            cx,
        );
    });
    let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
    let backend: Arc<dyn Backend> = fake.clone();
    let f2 = fake.clone();
    let (view, cx) = cx.add_window_view(move |window, cx| {
        MainView::new(
            backend,
            Some(f2),
            prefs,
            std::time::Instant::now(),
            window,
            cx,
        )
    });
    cx.run_until_parked();
    (view, fake, cx)
}

/// The text a title draws and the style over each of its words.
fn drawn(spans: &[Span]) -> (String, Vec<(std::ops::Range<usize>, HighlightStyle)>) {
    let p = Palette::light();
    crate::excerpt::runs(spans, &crate::excerpt::look(p, 13., 1., p.ink))
}

/// The style drawn over `word` in a drawn title.
fn style_of(
    d: &(String, Vec<(std::ops::Range<usize>, HighlightStyle)>),
    word: &str,
) -> HighlightStyle {
    let at =
        d.0.find(word)
            .unwrap_or_else(|| panic!("{word} in {:?}", d.0));
    d.1.iter()
        .find(|(r, _)| r.start <= at && at + word.len() <= r.end)
        .map(|(_, s)| *s)
        .unwrap_or_else(|| panic!("no style over {word}: {:?}", d.1))
}

fn assert_marks_drawn(spans: &[Span]) {
    let d = drawn(spans);
    assert_eq!(d.0, "Low tide water: H₂O at noon, x²", "{spans:?}");
    assert!(style_of(&d, "tide").strikethrough.is_some(), "struck");
    assert!(
        style_of(&d, "noon").background_color.is_some(),
        "highlighted"
    );
    // The words around them are plain.
    assert!(
        d.1.iter().all(|(r, _)| !d.0[r.clone()].contains("Low")),
        "{:?}",
        d.1
    );
}

#[gpui_kit::test]
fn a_reader_rows_title_draws_its_marks(cx: &mut TestAppContext) {
    let (_, fake, _) = setup(cx);
    fake.add_title_marks_sample();
    let r = fake
        .reading()
        .into_iter()
        .find(|r| r.remote_id == ADA_MARKS)
        .expect("the marks sample");
    assert_marks_drawn(&crate::title_marks::row(&r));
    // A quote of it is written with the marks as typed.
    assert!(rvm::quote_label(&r).contains("~~tide~~"));
}

#[gpui_kit::test]
fn a_posts_list_title_draws_its_marks(cx: &mut TestAppContext) {
    let (_, fake, _) = setup(cx);
    fake.add_title_marks_sample();
    let item = fake
        .items()
        .into_iter()
        .find(|i| i.content_md.starts_with(OWN_MARKS))
        .expect("the own marks sample");
    assert_marks_drawn(&crate::title_marks::item(&item));
    // Its label, as a link to it writes it, keeps the marks as typed.
    assert!(crate::vm::item_title(&item).contains("~~tide~~"));
}

/// A title without a line of its own still reads as before.
#[test]
fn a_title_with_no_words_of_its_own_falls_back() {
    let p = Palette::light();
    let spans = crate::title_marks::plain("In response to blyg.example.com");
    let (text, hl) = crate::excerpt::runs(&spans, &crate::excerpt::look(p, 13., 1., p.ink));
    assert_eq!(text, "In response to blyg.example.com");
    assert!(hl.is_empty());
}

/// The Stream's heading is the title; the block it came from isn't drawn
/// again under it, marks or not.
#[test]
fn a_marked_title_is_not_drawn_twice() {
    let md = "Low ~~tide~~ water\n\nThe boats sat on the mud.";
    let blocks = blyg_render::native_blocks(md, blyg_render::Kind::Thread);
    let title = blyg_core::plain_title(md).unwrap();
    let rest = crate::app::reading::stream_vm::without_title(&blocks, &title);
    assert_eq!(rest.len(), 1, "{rest:?}");
    // The pickers' and hover cards' openings, after their title.
    let rest = crate::excerpt::after_title(crate::excerpt::blocks(md, "", Kind::Thread), &title);
    assert_eq!(rest.len(), 1, "{rest:?}");
}

/// Rows are drawn every frame and the Reading list holds thousands: a
/// title is parsed once, not once a frame (the count is the parse's own,
/// `blyg_core::title_parses`).
#[gpui_kit::test]
fn a_titles_marks_are_parsed_once_not_every_frame(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    for n in 0..2 {
        view.update_in(cx, |v, window, cx| {
            v.demo_step(Scene::RdTitleMarks, n, window, cx)
        });
        settle(cx);
    }
    settle_drawn(cx);
    let first = blyg_core::title_parses();
    assert!(first > 0, "the rows' titles were parsed");
    for _ in 0..3 {
        settle_drawn(cx);
    }
    assert_eq!(
        blyg_core::title_parses(),
        first,
        "drawing the same rows again parsed their titles again"
    );
}
