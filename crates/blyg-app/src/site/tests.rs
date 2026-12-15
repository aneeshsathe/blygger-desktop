//! --- site --- Headless GPUI tests of Blyg › Site… on a zero-latency
//! FakeBackend (whose "server" refuses what Studio refuses).

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::{Load, Section, ShowSite};
use crate::app::MainView;
use crate::fake::{FakeBackend, Timing};
use crate::platform_text::Platform;
use crate::prefs::Prefs;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";

fn setup(cx: &mut TestAppContext) -> (Entity<MainView>, Arc<FakeBackend>, &mut VisualTestContext) {
    setup_keys(None, cx)
}

/// [`setup`] with a platform's key table bound (`None`: the app's own).
fn setup_keys(
    keys: Option<Platform>,
    cx: &mut TestAppContext,
) -> (Entity<MainView>, Arc<FakeBackend>, &mut VisualTestContext) {
    let prefs = Prefs::from_config(ConfigStore::in_memory(CONNECTED).config());
    cx.update(|cx| {
        gpui_kit::init(cx);
        match keys {
            Some(p) => crate::windows_keys_tests::bind_keys_as(p, cx),
            None => crate::app::bind_keys(cx),
        }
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

use crate::test_wait::settle;

fn open(view: &Entity<MainView>, cx: &mut VisualTestContext) {
    cx.dispatch_action(ShowSite);
    settle(cx);
    assert!(view.read_with(cx, |v, _| {
        v.site.sheet.as_ref().is_some_and(|s| s.load == Load::Ready)
    }));
}

#[gpui_kit::test]
fn every_section_draws(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    open(&view, cx);
    for s in Section::ALL {
        view.update(cx, |v, cx| {
            v.site.sheet.as_mut().unwrap().section = s;
            cx.notify();
        });
        cx.run_until_parked();
    }
    // A custom theme with a dark companion draws its editor and preview.
    view.update_in(cx, |v, window, cx| {
        v.site.sheet.as_mut().unwrap().section = Section::Appearance;
        v.site_choose_theme("custom", window, cx);
        v.site_toggle_dark_companion(window, cx);
    });
    cx.run_until_parked();
    // Esc closes it.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.site.sheet.is_none()));
}

#[gpui_kit::test]
fn nothing_goes_until_save_then_only_the_changes(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    open(&view, cx);
    view.update_in(cx, |v, window, cx| {
        v.site_choose_theme("custom", window, cx);
        v.site_edit(cx, |s| {
            s.form.font = Some("slab".into());
            s.form.hopper_feeds = Some(true);
            s.form.links_position = Some("bottom".into());
            s.form.extensions = Some(vec!["inspect".into()]);
        });
        let s = v.site.sheet.as_ref().unwrap();
        s.posts_path
            .update(cx, |st, cx| st.set_value("writing", window, cx));
        s.theme_name
            .update(cx, |st, cx| st.set_value("Pink Quill", window, cx));
        s.light[2].update(cx, |st, cx| st.set_value("#331122", window, cx));
    });
    settle(cx);
    // Not saved yet.
    assert_eq!(fake.site_config().unwrap().theme.as_deref(), Some("auto"));
    view.update_in(cx, |v, window, cx| v.save_site(window, cx));
    settle(cx);
    let c = fake.site_config().unwrap();
    assert_eq!(c.theme.as_deref(), Some("custom"));
    assert_eq!(c.custom_theme_name.as_deref(), Some("Pink Quill"));
    assert_eq!(c.custom_theme.clone().flatten().unwrap().ink, "#331122");
    assert_eq!(c.font.as_deref(), Some("slab"));
    assert_eq!(c.posts_path.as_deref(), Some("writing"));
    assert_eq!(c.hopper_feeds, Some(true));
    assert_eq!(c.links_position.as_deref(), Some("bottom"));
    assert!(
        c.server_extensions
            .iter()
            .any(|e| e.name == "inspect" && e.enabled)
    );
    view.read_with(cx, |v, _| {
        let s = v.site.sheet.as_ref().unwrap();
        assert!(s.saved && s.error.is_none(), "{:?}", s.error);
    });
}

#[gpui_kit::test]
fn a_bad_posts_path_is_caught_before_it_is_sent(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    open(&view, cx);
    view.update_in(cx, |v, window, cx| {
        let s = v.site.sheet.as_ref().unwrap();
        s.posts_path
            .update(cx, |st, cx| st.set_value("feed", window, cx));
        v.save_site(window, cx);
    });
    settle(cx);
    let err = view.read_with(cx, |v, _| v.site.sheet.as_ref().unwrap().error.clone());
    assert!(err.unwrap().contains("already uses"));
    assert_eq!(
        fake.site_config().unwrap().posts_path.as_deref(),
        Some("posts")
    );
}

#[gpui_kit::test]
fn a_refusal_shows_the_servers_words(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    open(&view, cx);
    // A front page that isn't a published thread: the "server" refuses.
    view.update_in(cx, |v, window, cx| {
        v.site_edit(cx, |s| {
            s.form.front_page = Some("01nosuchthread000000000000".into())
        });
        v.save_site(window, cx);
    });
    settle(cx);
    let err = view.read_with(cx, |v, _| v.site.sheet.as_ref().unwrap().error.clone());
    assert_eq!(
        err.as_deref(),
        Some("Your blyg refused it: frontPage must be a published thread")
    );
}

#[gpui_kit::test]
fn a_published_thread_can_be_the_front_page_and_in_the_menu(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    open(&view, cx);
    let threads = super::published_threads(&fake.items());
    let Some((id, _)) = threads.first().cloned() else {
        panic!("the sample blyg has a published thread");
    };
    view.update_in(cx, |v, window, cx| {
        v.site.sheet.as_mut().unwrap().picking = Some(super::Pick::FrontPage);
        v.site_pick_thread(id.clone(), cx);
        v.site.sheet.as_mut().unwrap().picking = Some(super::Pick::MenuThread);
        v.site_pick_thread(id.clone(), cx);
        v.save_site(window, cx);
    });
    settle(cx);
    let c = fake.site_config().unwrap();
    assert_eq!(c.front_page.as_deref(), Some(id.as_str()));
    assert_eq!(c.links_threads, Some(vec![id]));
}

#[gpui_kit::test]
fn turning_update_alerts_off_hides_the_notice(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    assert!(fake.studio_update().is_some());
    open(&view, cx);
    view.update_in(cx, |v, window, cx| {
        v.site_edit(cx, |s| s.form.update_check = Some(false));
        v.save_site(window, cx);
    });
    settle(cx);
    assert_eq!(fake.studio_update(), None);
}

/// ⌘⏎ (Ctrl+Enter on Windows) saves the sheet, from the sheet or from one
/// of its fields. The main window binds the same key to Publish, which
/// out-ranks a handler outside the keymap.
fn the_save_key_saves_with(p: Platform, cx: &mut TestAppContext) {
    let (view, fake, cx) = setup_keys(Some(p), cx);
    let save = match p {
        Platform::Mac => "cmd-enter",
        Platform::Windows => "ctrl-enter",
    };
    open(&view, cx);
    view.update(cx, |v, cx| {
        v.site_edit(cx, |s| s.form.font = Some("slab".into()))
    });
    settle(cx);
    cx.simulate_keystrokes(save);
    settle(cx);
    assert_eq!(
        fake.site_config().unwrap().font.as_deref(),
        Some("slab"),
        "{p:?}: {save} in the sheet saved it"
    );
    view.read_with(cx, |v, _| {
        let s = v.site.sheet.as_ref().expect("the sheet stays open");
        assert!(s.saved && s.error.is_none(), "{p:?}: {:?}", s.error);
        assert!(!v.sheet.is_open(), "{p:?}: no Publish sheet");
    });

    // Typing in one of its fields.
    view.update_in(cx, |v, window, cx| {
        let s = v.site.sheet.as_mut().unwrap();
        s.section = Section::HomePage;
        s.posts_path.update(cx, |st, cx| {
            st.set_value("writing", window, cx);
            st.focus(window, cx);
        });
        cx.notify();
    });
    settle(cx);
    cx.simulate_keystrokes(save);
    settle(cx);
    assert_eq!(
        fake.site_config().unwrap().posts_path.as_deref(),
        Some("writing"),
        "{p:?}: {save} in a field saved it"
    );
    assert!(
        view.read_with(cx, |v, _| !v.sheet.is_open()),
        "{p:?}: no Publish sheet"
    );
}

#[gpui_kit::test]
fn the_save_key_saves_on_the_mac_key_table(cx: &mut TestAppContext) {
    the_save_key_saves_with(Platform::Mac, cx);
}

#[gpui_kit::test]
fn the_save_key_saves_on_the_windows_key_table(cx: &mut TestAppContext) {
    the_save_key_saves_with(Platform::Windows, cx);
}

#[cfg(debug_assertions)]
use crate::a11y_support_tests::*;

/// The Site sheet is a dialog, its sections tabs (the open one selected),
/// its themes and typefaces radio buttons, one of each chosen.
#[cfg(debug_assertions)]
#[gpui_kit::test]
fn the_site_sheet_is_a_dialog_with_section_tabs(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    open(&view, cx);
    let t = ax_tree(cx);
    let d = ax(&t, "site.sheet");
    assert_eq!(d["role"], "Dialog");
    assert_eq!(d["label"], "Site");
    assert_eq!(ax(&t, "site.nav")["role"], "TabList");
    let (open_now, shown) = view.read_with(cx, |v, _| {
        let s = v.site.sheet.as_ref().unwrap();
        let shown: Vec<Section> = Section::ALL
            .into_iter()
            .filter(|x| x.shown(&s.form))
            .collect();
        (s.section, shown)
    });
    assert!(shown.len() > 1, "{shown:?}");
    for (i, s) in shown.into_iter().enumerate() {
        let tab = ax(
            &t,
            gpui_kit::SharedString::from(format!("site.nav-{}", s.label())),
        );
        assert_eq!(tab["role"], "Tab");
        assert_eq!(tab["label"], s.label());
        assert_eq!(tab["selected"], s == open_now, "{}", s.label());
        assert_eq!(tab["position_in_set"], i + 1);
        assert!(ax_pressable(tab), "{tab}");
    }
    // Appearance: one theme and one typeface chosen, each in its group.
    for group in ["site.themes", "site.fonts"] {
        assert_eq!(ax(&t, group)["role"], "RadioGroup", "{group}");
    }
    let radios = ax_with_role(&t, "RadioButton");
    let on = |prefix: &str| {
        radios
            .iter()
            .filter(|(k, a)| {
                a["toggled"] == "True"
                    && t["nodes"][*k]["element_id"]
                        .as_str()
                        .is_some_and(|e| e.contains(prefix))
            })
            .count()
    };
    assert_eq!(on("site.theme-"), 1, "{radios:?}");
    assert_eq!(on("site.font-"), 1, "{radios:?}");
}
