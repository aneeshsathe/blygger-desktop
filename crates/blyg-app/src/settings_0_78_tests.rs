//! --- settings 0.78 --- Studio 0.78's new settings on the desktop:
//! `socialAvatar` (Blyg › Site… › Profile, after the avatar) and
//! `linksBlogroll` (› Links, after the OPML file), with studio's wording;
//! and "Start the change note with the label", which no longer waits for a
//! classifier model (studio 0.78, ROADMAP row 87).

use blyg_core::access_ai::ServerAiSettings;
use blyg_core::site::SiteConfig;

use crate::app::server_ai::{CATEGORY_HINT, CATEGORY_HINT_NO_MODEL, CATEGORY_LABEL, category_row};
use crate::app::site::{LINKS_BLOGROLL_LABEL, SOCIAL_AVATAR_HINT, SOCIAL_AVATAR_LABEL, Section};

/// `socialAvatar` and `linksBlogroll` are read from the blyg, and a change
/// to one sends that key alone: the keys Burrow doesn't know stay as the
/// blyg has them.
#[test]
fn social_avatar_and_links_blogroll_are_read_and_sent_alone() {
    let served = serde_json::json!({
        "socialAvatar": true,
        "linksBlogroll": false,
        "linksOpml": true,
        "someNewerSetting": "kept",
    });
    let base: SiteConfig = serde_json::from_value(served).unwrap();
    assert_eq!(base.social_avatar, Some(true));
    assert_eq!(base.links_blogroll, Some(false));
    let mut next = base.clone();
    next.social_avatar = Some(false);
    let patch = next.patch(&base);
    assert_eq!(
        serde_json::Value::Object(patch),
        serde_json::json!({ "socialAvatar": false })
    );
    let mut next = base.clone();
    next.links_blogroll = Some(true);
    assert_eq!(
        serde_json::Value::Object(next.patch(&base)),
        serde_json::json!({ "linksBlogroll": true })
    );
    // An older studio reports neither, and neither is ever sent.
    let old: SiteConfig = serde_json::from_value(serde_json::json!({"linksOpml": true})).unwrap();
    assert_eq!((old.social_avatar, old.links_blogroll), (None, None));
    assert!(old.patch(&old).is_empty());
}

/// Studio's own words, where studio puts them.
#[test]
fn social_avatar_and_links_blogroll_say_what_studio_says() {
    assert_eq!(
        SOCIAL_AVATAR_LABEL,
        "Use the avatar in link previews of posts with no image"
    );
    assert_eq!(
        SOCIAL_AVATAR_HINT,
        "Off, a post with no image of its own shares as a text card. Either way the avatar shows as a small thumbnail, never the large banner."
    );
    assert_eq!(LINKS_BLOGROLL_LABEL, "Each blog in your blogroll as its own link");
    // Profile shows for a blyg that reports only `socialAvatar`.
    let only = SiteConfig {
        social_avatar: Some(true),
        ..SiteConfig::default()
    };
    assert!(Section::Profile.shown(&only));
}

/// "Start the change note with the label" shows, and can be switched,
/// with no classifier model; its note says what it does then.
#[test]
fn change_category_in_note_shows_without_a_classifier() {
    assert_eq!(CATEGORY_LABEL, "Start the change note with the label");
    let mut s = ServerAiSettings {
        change_category_in_note: Some(true),
        ..ServerAiSettings::default()
    };
    assert_eq!(category_row(&s), (true, CATEGORY_HINT_NO_MODEL));
    s.model_classify = Some("some-model".into());
    assert_eq!(category_row(&s), (true, CATEGORY_HINT));
    assert!(CATEGORY_HINT_NO_MODEL.contains("minor: what changed"));
    assert!(CATEGORY_HINT.contains("minor: your note"));
    // A blyg that doesn't report the key: shown greyed, as before.
    s.change_category_in_note = None;
    assert!(!category_row(&s).0);
}

mod ui {
    use std::sync::Arc;

    use blyg_core::config::MemoryTokenStore;
    use blyg_core::{Backend, ConfigStore};
    use gpui_kit::{Entity, TestAppContext, VisualTestContext};

    use crate::app::MainView;
    use crate::app::site::ShowSite;
    use crate::fake::{FakeBackend, Timing};
    use crate::prefs::Prefs;
    use crate::test_wait::settle;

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
            MainView::new(backend, Some(f2), prefs, std::time::Instant::now(), window, cx)
        });
        cx.run_until_parked();
        (view, fake, cx)
    }

    /// The sample studio has studio 0.78's defaults; switching both and
    /// saving stores both, and nothing else changes.
    #[gpui_kit::test]
    fn social_avatar_and_links_blogroll_save_from_site_settings(cx: &mut TestAppContext) {
        let (view, fake, cx) = setup(cx);
        let before = fake.site_config().unwrap();
        assert_eq!(before.social_avatar, Some(true), "socialAvatar is on by default");
        assert_eq!(before.links_blogroll, Some(false), "linksBlogroll is off by default");
        cx.dispatch_action(ShowSite);
        settle(cx);
        for section in [crate::app::site::Section::Profile, crate::app::site::Section::Links] {
            view.update(cx, |v, cx| {
                v.site.sheet.as_mut().unwrap().section = section;
                cx.notify();
            });
            cx.run_until_parked();
        }
        view.update_in(cx, |v, window, cx| {
            v.site_edit(cx, |s| {
                s.form.social_avatar = s.form.social_avatar.map(|b| !b);
                s.form.links_blogroll = s.form.links_blogroll.map(|b| !b);
            });
            v.save_site(window, cx);
        });
        settle(cx);
        let after = fake.site_config().unwrap();
        assert_eq!(after.social_avatar, Some(false));
        assert_eq!(after.links_blogroll, Some(true));
        assert_eq!(
            SiteConfigWithout(after),
            SiteConfigWithout(before),
            "nothing else changed"
        );
    }

    /// The config minus the two keys, for "nothing else changed".
    #[derive(Debug)]
    struct SiteConfigWithout(blyg_core::site::SiteConfig);

    impl PartialEq for SiteConfigWithout {
        fn eq(&self, other: &Self) -> bool {
            let strip = |c: &blyg_core::site::SiteConfig| {
                let mut c = c.clone();
                c.social_avatar = None;
                c.links_blogroll = None;
                c.update = None;
                c
            };
            strip(&self.0) == strip(&other.0)
        }
    }
}
