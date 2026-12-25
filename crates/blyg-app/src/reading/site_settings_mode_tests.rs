//! --- parity WP5 --- Site Settings sets the blyg's Mode (`defaultVisibility`)
//! and picker typing (`pickerTyping`) in the studio's words and options
//! (blygger-studio v0.83.0, other repo: blygger-studio:
//! `src/ui/settings.tsx:408-455`, `MODE_OPTIONS` at `:1385-1388`), with
//! "post" for the studio's "item" (SPEC "Naming").

use std::sync::Arc;

use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore, PickerTyping, Visibility};
use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext};

use super::site_settings::{MODE_QUESTION, MODES, PICKER_QUESTION, PICKER_TYPING};
use super::{Load, RSheet};
use crate::app::MainView;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;
use crate::test_wait::settle_drawn as settle;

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

fn open_sheet(view: &Entity<MainView>, cx: &mut VisualTestContext) {
    // Tall enough that the sheet's last rows are in view, not scrolled off.
    cx.simulate_resize(gpui_kit::size(gpui_kit::px(1400.), gpui_kit::px(1600.)));
    cx.dispatch_action(super::SiteSettings);
    settle(cx);
    assert!(view.read_with(cx, |v, _| matches!(
        v.reading.sheet,
        Some(RSheet::Site {
            load: Load::Ready(_),
            ..
        })
    )));
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let b = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is drawn"));
    cx.simulate_click(b.center(), Modifiers::none());
    settle(cx);
}

/// The studio's words, "item" read as "post".
#[test]
fn mode_and_picker_typing_use_the_studios_words() {
    let modes: Vec<(&str, &str)> = MODES.iter().map(|(v, l, _)| (v.as_str(), *l)).collect();
    assert_eq!(
        modes,
        [("public", "Publish mode"), ("private", "Notebook mode")]
    );
    assert_eq!(
        MODES[0].2,
        "public by default, a blog: publishing puts a post on your pages and feed"
    );
    assert_eq!(
        MODES[1].2,
        "private by default, a notebook: versions are yours until you choose to make one public"
    );
    assert_eq!(
        MODE_QUESTION,
        "When you add a version of a post that has never been public, it is"
    );
    let typing: Vec<(&str, &str)> = PICKER_TYPING
        .iter()
        .map(|(v, l, _)| (v.as_str(), *l))
        .collect();
    assert_eq!(
        typing,
        [
            ("auto", "Automatic"),
            ("editor", "The editor"),
            ("panel", "The picker")
        ]
    );
    assert_eq!(
        PICKER_TYPING[1].2,
        "keep typing after the brackets; arrow keys and Enter pick"
    );
    assert_eq!(
        PICKER_QUESTION,
        "When you type [[ or ![[, search by typing in"
    );
}

/// A click on Notebook mode, then Save: the blyg's `defaultVisibility` is
/// private, and what a publish naming none does follows it.
#[gpui_kit::test]
fn mode_is_chosen_in_site_settings_and_saved(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    fake.set_default_visibility(Visibility::Public);
    open_sheet(&view, cx);
    click(cx, "site-mode-private");
    click(cx, "site-save");
    assert_eq!(
        fake.saved_settings().default_visibility,
        Some(Visibility::Private)
    );
    assert_eq!(Backend::default_visibility(&*fake), Visibility::Private);

    // And back.
    open_sheet(&view, cx);
    click(cx, "site-mode-public");
    click(cx, "site-save");
    assert_eq!(
        fake.saved_settings().default_visibility,
        Some(Visibility::Public)
    );
}

/// Picker typing is a radio per studio option, saved the same way.
#[gpui_kit::test]
fn picker_typing_is_chosen_and_saved(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let s = fake.saved_settings();
    Backend::save_settings(
        &*fake,
        &blyg_core::Settings {
            picker_typing: Some(PickerTyping::Auto),
            ..s
        },
    )
    .unwrap();
    open_sheet(&view, cx);
    click(cx, "site-picker-panel");
    click(cx, "site-save");
    assert_eq!(
        fake.saved_settings().picker_typing,
        Some(PickerTyping::Panel)
    );
}

/// A blyg that serves no `defaultVisibility` (before studio 0.73) offers
/// no Mode: Burrow never writes a setting the blyg didn't report.
#[gpui_kit::test]
fn no_mode_row_without_the_setting(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    // (A write names what it sets; one that leaves a setting out is a blyg
    // that never had it.)
    fake.replace_settings(blyg_core::Settings {
        default_visibility: None,
        ..fake.saved_settings()
    });
    open_sheet(&view, cx);
    assert!(cx.debug_bounds("site-mode-public").is_none());
    assert!(cx.debug_bounds("site-mode-private").is_none());
}

/// B1 (user test 0.38.0): Save writes what was changed in the sheet, and
/// leaves the rest as the blyg has it now: a bio and a Mode changed
/// elsewhere while the sheet was open survive a new title. Red: Save wrote
/// back every setting as the sheet read them.
#[gpui_kit::test]
fn save_keeps_what_changed_elsewhere_meanwhile(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    fake.set_default_visibility(Visibility::Public);
    open_sheet(&view, cx);
    Backend::save_settings(
        &*fake,
        &blyg_core::Settings {
            author_bio: Some("Bio from the phone".into()),
            default_visibility: Some(Visibility::Private),
            ..blyg_core::Settings::default()
        },
    )
    .expect("a change elsewhere");
    view.update_in(cx, |v, window, cx| {
        let Some(RSheet::Site { title, .. }) = &v.reading.sheet else {
            panic!("the sheet");
        };
        title.update(cx, |st, cx| st.set_value("Harbour notebook", window, cx));
    });
    click(cx, "site-save");
    let s = fake.saved_settings();
    assert_eq!(s.site_title.as_deref(), Some("Harbour notebook"));
    assert_eq!(s.author_bio.as_deref(), Some("Bio from the phone"));
    assert_eq!(s.default_visibility, Some(Visibility::Private));
    assert!(
        view.read_with(cx, |v, _| v.reading.sheet.is_none()),
        "saved"
    );
}
