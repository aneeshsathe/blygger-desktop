//! --- trash --- The unsubscribe trash on the Subscriptions screen (studio
//! 0.78): unsubscribing says where the source goes, the Trash group at the
//! end lists it, *restore* brings it back with its marks, *delete now* asks
//! first, and a blyg without a trash keeps today's wording and shows none.

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore, SubId};
use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext};

use super::{RSheet, View};
use crate::app::MainView;
use crate::fake::reading_seed::*;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::test_wait::settle;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

fn setup(
    cx: &mut TestAppContext,
    trash: bool,
) -> (Entity<MainView>, Arc<FakeBackend>, &mut VisualTestContext) {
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
    fake.set_trash_offered(trash);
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
    view.update_in(cx, |v, window, cx| {
        v.show_view(View::Subscriptions, window, cx)
    });
    settle(cx);
    (view, fake, cx)
}

fn click(cx: &mut VisualTestContext, selector: &str) {
    let b = cx
        .debug_bounds(Box::leak(selector.to_string().into_boxed_str()))
        .unwrap_or_else(|| panic!("{selector} isn't on screen"));
    cx.simulate_click(b.center(), Modifiers::none());
    settle(cx);
}

fn on_screen(cx: &mut VisualTestContext, selector: &str) -> bool {
    cx.debug_bounds(Box::leak(selector.to_string().into_boxed_str()))
        .is_some()
}

fn toast(view: &Entity<MainView>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, _| {
        v.toast
            .as_ref()
            .map(|t| t.text.to_string())
            .unwrap_or_default()
    })
}

/// The row index of `id` on the Subscriptions screen.
fn row_of(view: &Entity<MainView>, id: &str, cx: &mut VisualTestContext) -> usize {
    view.read_with(cx, |v, _| {
        v.reading
            .subs
            .iter()
            .position(|s| s.id == id)
            .expect("listed")
    })
}

fn rows_of(fake: &FakeBackend, id: &str) -> Vec<blyg_core::ReadingItem> {
    fake.reading()
        .into_iter()
        .filter(|r| r.subscription_id == id)
        .collect()
}

fn unsubscribe(view: &Entity<MainView>, id: &str, cx: &mut VisualTestContext) {
    let i = row_of(view, id, cx);
    click(cx, &format!("unsub-{i}"));
    click(cx, &format!("unsub-{i}"));
}

#[gpui_kit::test]
fn unsubscribing_says_the_trash_and_lists_it_at_the_end(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx, true);
    assert!(!on_screen(cx, "trash-group"), "an empty trash isn't shown");
    let marks: Vec<_> = rows_of(&fake, "sub-rue")
        .iter()
        .map(|r| (r.remote_id.clone(), r.read_version, r.thumb))
        .collect();
    assert!(!marks.is_empty());

    // The first click asks, and says where it goes.
    let i = row_of(&view, "sub-rue", cx);
    click(cx, &format!("unsub-{i}"));
    assert_eq!(
        view.read_with(cx, |v, _| v.reading.unsub_confirm.clone()),
        Some(SubId::from("sub-rue"))
    );
    assert_eq!(
        super::trash::unsubscribe_label(true, true),
        blyg_core::trash::UNSUBSCRIBE_CONFIRM
    );
    click(cx, &format!("unsub-{i}"));
    assert_eq!(toast(&view, cx), blyg_core::trash::UNSUBSCRIBED_TO_TRASH);
    assert!(
        rows_of(&fake, "sub-rue").is_empty(),
        "its posts leave Reading"
    );
    view.read_with(cx, |v, _| {
        assert!(!v.reading.subs.iter().any(|s| s.id == "sub-rue"));
        let t = v.reading.trash.as_ref().expect("a trash");
        assert_eq!(t.entries.len(), 1);
        assert_eq!(t.entries[0].id, "sub-rue");
    });
    assert!(on_screen(cx, "trash-group"));
    assert!(on_screen(cx, "trash-row-0"));

    // Restore: back in the list, its posts back with their marks.
    click(cx, "trash-restore-0");
    assert!(
        toast(&view, cx).starts_with("Restored Rue"),
        "{}",
        toast(&view, cx)
    );
    view.read_with(cx, |v, _| {
        assert!(v.reading.subs.iter().any(|s| s.id == "sub-rue"));
        assert!(v.reading.trash.as_ref().unwrap().entries.is_empty());
    });
    let back: Vec<_> = rows_of(&fake, "sub-rue")
        .iter()
        .map(|r| (r.remote_id.clone(), r.read_version, r.thumb))
        .collect();
    assert_eq!(back.len(), marks.len());
    for m in &marks {
        assert!(back.contains(m), "{m:?} came back as it was");
    }
    assert!(!on_screen(cx, "trash-group"));
}

#[gpui_kit::test]
fn delete_now_asks_first(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx, true);
    unsubscribe(&view, "sub-lin", cx);
    click(cx, "trash-purge-0");
    assert_eq!(
        view.read_with(cx, |v, _| v.reading.purge_confirm.clone()),
        Some(SubId::from("sub-lin")),
        "the first click asks"
    );
    assert_eq!(
        Backend::subscription_trash(&*fake).unwrap().entries.len(),
        1,
        "nothing deleted yet"
    );
    click(cx, "trash-purge-0");
    assert_eq!(toast(&view, cx), "Deleted for good");
    assert!(
        Backend::subscription_trash(&*fake)
            .unwrap()
            .entries
            .is_empty()
    );
    assert!(!on_screen(cx, "trash-group"));
    assert!(!fake.subscriptions().iter().any(|s| s.id == "sub-lin"));
}

#[gpui_kit::test]
fn subscribing_again_restores_from_the_trash(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx, true);
    let before = rows_of(&fake, "sub-rue").len();
    unsubscribe(&view, "sub-rue", cx);
    view.update_in(cx, |v, window, cx| v.open_subscribe(window, cx));
    let input = view.read_with(cx, |v, _| match &v.reading.sheet {
        Some(RSheet::Subscribe { input, .. }) => input.clone(),
        _ => panic!("no subscribe sheet"),
    });
    view.update_in(cx, |_, window, cx| {
        input.update(cx, |s, cx| s.set_value(RUE, window, cx))
    });
    view.update_in(cx, |v, window, cx| v.subscribe_enter(window, cx));
    settle(cx);
    view.update_in(cx, |v, window, cx| v.subscribe_enter(window, cx));
    settle(cx);
    let subs = fake.subscriptions();
    assert!(
        subs.iter().any(|s| s.id == "sub-rue"),
        "the same subscription"
    );
    assert_eq!(rows_of(&fake, "sub-rue").len(), before);
    view.read_with(cx, |v, _| {
        assert!(v.reading.trash.as_ref().unwrap().entries.is_empty())
    });
}

/// A studio before 0.78: no trash, and unsubscribing reads as it always did.
#[gpui_kit::test]
fn without_a_trash_unsubscribing_is_as_before(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx, false);
    assert_eq!(
        super::trash::unsubscribe_label(true, false),
        "Unsubscribe? click again"
    );
    unsubscribe(&view, "sub-rue", cx);
    assert_eq!(toast(&view, cx), "Unsubscribed");
    assert!(view.read_with(cx, |v, _| v.reading.trash.is_none()));
    assert!(!on_screen(cx, "trash-group"));
    assert!(Backend::subscription_trash(&*fake).is_none());
    assert!(rows_of(&fake, "sub-rue").is_empty());
}

/// The same blyg under a second address: the preview shows the studio's
/// refusal, which names the subscription that already follows it.
#[gpui_kit::test]
fn the_same_blyg_under_another_address_says_which(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx, true);
    view.update_in(cx, |v, window, cx| v.open_subscribe(window, cx));
    let input = view.read_with(cx, |v, _| match &v.reading.sheet {
        Some(RSheet::Subscribe { input, .. }) => input.clone(),
        _ => panic!("no subscribe sheet"),
    });
    view.update_in(cx, |_, window, cx| {
        input.update(cx, |s, cx| {
            s.set_value("https://rue.workers.example.com/", window, cx)
        })
    });
    view.update_in(cx, |v, window, cx| v.subscribe_enter(window, cx));
    settle(cx);
    let error = view.read_with(cx, |v, _| match &v.reading.sheet {
        Some(RSheet::Subscribe { error, .. }) => error.clone(),
        _ => panic!("no subscribe sheet"),
    });
    let error = error.expect("refused");
    assert!(error.contains("same blyg as Rue"), "{error}");
    assert!(error.contains(RUE.trim_end_matches('/')), "{error}");
}

/// A source the studio's daily check flagged `same-blyg` says so beneath
/// its row, in full.
#[gpui_kit::test]
fn a_same_blyg_flag_shows_on_its_row(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx, true);
    let i = row_of(&view, "sub-ada", cx);
    assert!(!on_screen(cx, &format!("sub-same-blyg-{i}")));
    fake.flag_same_blyg(
        "sub-ada",
        "the same blyg as Ada (https://ada.workers.example.com/): its items have the same ids",
    );
    view.update_in(cx, |v, window, cx| {
        v.show_view(View::Posts, window, cx);
        v.show_view(View::Subscriptions, window, cx);
    });
    settle(cx);
    let i = row_of(&view, "sub-ada", cx);
    assert!(on_screen(cx, &format!("sub-same-blyg-{i}")));
}

/// Daily reader: what Reading shows follows the trash, not only the
/// blyg. Unsubscribed, the source's posts leave the app's own rows;
/// restored, they're back there, with no restart. (Their read marks are
/// held by `unsubscribing_says_the_trash_and_lists_it_at_the_end` on the
/// blyg's side; the app's copy of a hoppered, withdrawn one can differ
/// after a restore, a 0.33.0 user-testing follow-up.)
#[gpui_kit::test]
fn reading_shows_a_restored_sources_posts_again(cx: &mut TestAppContext) {
    let (view, _fake, cx) = setup(cx, true);
    let shown = |view: &Entity<MainView>, cx: &mut VisualTestContext| {
        let mut ids: Vec<_> = view.read_with(cx, |v, _| {
            v.reading
                .rows
                .iter()
                .filter(|r| r.subscription_id == "sub-rue")
                .map(|r| r.remote_id.clone())
                .collect()
        });
        ids.sort();
        ids
    };
    let before = shown(&view, cx);
    assert!(!before.is_empty());
    unsubscribe(&view, "sub-rue", cx);
    assert!(shown(&view, cx).is_empty(), "gone from Reading");
    click(cx, "trash-restore-0");
    assert_eq!(shown(&view, cx), before, "back in Reading");
}
