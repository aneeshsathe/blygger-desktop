//! --- 0.39 scenes --- The demo scenes for 0.39.0's screens that had none
//! (`scenes.rs`): each reaches its screen as a user would, and leaves what
//! a screenshot of it should show.
//!
//! - `site-studio-theme`: Blyg › Site… › Appearance, scrolled until every
//!   "Studio theme" swatch is inside the section.
//! - `blyg-setup-walk`: Blyg › Set Up Your Blyg… on a blyg never set up, at
//!   its first step; `blyg-whats-new-walk`: the same on a blyg whose studio
//!   has new settings, the what's-new walk.
//! - `clip-refused`: an HEVC `.mov` and an H.264 one over the blyg's limit
//!   handed to the editor: nothing goes, and "Can't attach that" stays.
//! - `error-log`: Help › Error Log… holding a sync error and that refusal.

use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size};

use crate::app::MainView;
use crate::app::edit::error_log::{ErrorLog, ErrorLogSheet, Source};
use crate::app::onboarding::blyg_setup::{BlygSetupSheet, Stage};
use crate::hig_visual_tests::hit_walk_tests::{CONNECTED, init, window};
use crate::scenes::Scene;
use crate::test_wait::settle_drawn;

/// Plays `name` a step at a time, drawing between the steps as the app's
/// frames do (a step may read where the last one put things).
fn play<'a>(
    name: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<MainView>, &'a mut VisualTestContext) {
    play_at(name, None, cx)
}

fn play_at<'a>(
    name: &str,
    at: Option<(f32, f32)>,
    cx: &'a mut TestAppContext,
) -> (Entity<MainView>, &'a mut VisualTestContext) {
    let scene = Scene::parse(name).unwrap_or_else(|e| panic!("{e}"));
    let (fake, prefs) = init(CONNECTED, cx);
    let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
    if let Some((w, h)) = at {
        cx.simulate_resize(size(px(w), px(h)));
        settle_drawn(cx);
    }
    for n in 0..3 {
        view.update_in(cx, |v, window, cx| v.demo_step(scene, n, window, cx));
        settle_drawn(cx);
    }
    (view, cx)
}

/// The toast's two lines, and whether it stays until it's dismissed.
fn toast(view: &Entity<MainView>, cx: &mut VisualTestContext) -> (String, String, bool) {
    view.read_with(cx, |v, _| {
        v.toast
            .as_ref()
            .map(|t| {
                (
                    t.text.to_string(),
                    t.sub.as_ref().map(|s| s.to_string()).unwrap_or_default(),
                    v.studio.guards.sticky_toast == Some(t.id),
                )
            })
            .unwrap_or_default()
    })
}

/// In the window a screenshot takes (1100×720, `BLYGGER_SNAPSHOT`'s), and
/// in a shorter one, every studio theme swatch is inside the section.
#[gpui_kit::test]
fn site_studio_theme_shows_every_studio_swatch(cx: &mut TestAppContext) {
    for at in [(1100., 720.), (1000., 620.)] {
        let (view, cx) = play_at("site-studio-theme", Some(at), cx);
        let names: Vec<String> = view.read_with(cx, |v, _| {
            let s = v.site.sheet.as_ref().expect("Site… is open");
            assert_eq!(s.section, crate::app::site::Section::Appearance);
            blyg_core::site::studio_theme_choices(&s.form)
                .into_iter()
                .map(|(id, _)| if id.is_empty() { "same".into() } else { id })
                .collect()
        });
        assert!(names.len() > 2, "the studio's choices: {names:?}");
        let section = cx.debug_bounds("site-section").expect("the section");
        for n in names {
            let sel: &'static str = format!("site-studio-theme-{n}").leak();
            let b = cx
                .debug_bounds(sel)
                .unwrap_or_else(|| panic!("{sel} isn't drawn"));
            assert!(
                b.top() >= section.top() && b.bottom() <= section.bottom(),
                "{at:?}: {sel} {b:?} is outside the section {section:?}"
            );
        }
    }
}

fn setup_walk(view: &Entity<MainView>, cx: &mut VisualTestContext) -> (usize, bool) {
    view.read_with(cx, |v, _| {
        let s = v
            .sheet
            .get::<BlygSetupSheet>()
            .expect("the setup walk is open");
        match s.stage {
            Stage::Walking { step } => (step, s.news.is_some()),
            _ => panic!("the walk isn't walking"),
        }
    })
}

#[gpui_kit::test]
fn blyg_setup_walk_opens_on_its_first_step(cx: &mut TestAppContext) {
    let (view, cx) = play("blyg-setup-walk", cx);
    assert_eq!(
        setup_walk(&view, cx),
        (0, false),
        "every step, from the first"
    );
}

#[gpui_kit::test]
fn blyg_whats_new_walk_shows_only_whats_new(cx: &mut TestAppContext) {
    let (view, cx) = play("blyg-whats-new-walk", cx);
    assert_eq!(setup_walk(&view, cx), (0, true), "the what's-new walk");
}

#[gpui_kit::test]
fn clip_refused_names_both_clips_in_a_notice_that_stays(cx: &mut TestAppContext) {
    let (view, cx) = play("clip-refused", cx);
    let (text, sub, sticky) = toast(&view, cx);
    assert_eq!(text, "Can't attach that");
    assert!(sub.contains(".mov is HEVC"), "{sub}");
    assert!(
        sub.contains("Largest clip"),
        "the one over the limit: {sub}"
    );
    assert!(sticky, "it stays until it's read");
}

#[gpui_kit::test]
fn error_log_holds_a_sync_error_and_a_refusal(cx: &mut TestAppContext) {
    let (view, cx) = play("error-log", cx);
    let open = view.read_with(cx, |v, _| v.sheet.is::<ErrorLogSheet>());
    assert!(open, "Help › Error Log… is open");
    let entries = cx.update(|_, cx| cx.global::<ErrorLog>().entries().to_vec());
    assert!(
        entries.iter().any(|e| e.source == Source::Sync),
        "a sync error: {entries:?}"
    );
    assert!(
        entries
            .iter()
            .any(|e| e.message.starts_with("Can't attach that") && e.message.contains(".mov")),
        "the refused clips: {entries:?}"
    );
}

/// The walk's settings Burrow draws a text field for.
const TEXT_FIELDS: &[&str] = &[
    "siteTitle",
    "authorName",
    "authorBio",
    "siteUrl",
    "timezone",
];

/// --- 0.39 scenes, on screen --- Every row of every step of both walks
/// has its setting's name over it (the Others step's checkboxes were a bare
/// "☑ on"), and every text field a step names is drawn, not hidden past
/// the end of a box that scrolls on its own ("Links about you" stood over
/// nothing in a 720 pt window: its field and the rest of the You step
/// were below a 380 pt box's fold).
#[gpui_kit::test]
fn every_row_of_the_walks_has_its_name_and_its_fields_show(cx: &mut TestAppContext) {
    for scene in ["blyg-setup-walk", "blyg-whats-new-walk"] {
        let (view, cx) = play_at(scene, Some((1100., 720.)), cx);
        let (steps, initial) = view.read_with(cx, |v, _| {
            let s = v.sheet.get::<BlygSetupSheet>().expect("the walk");
            (s.steps(), s.initial.clone().expect("read"))
        });
        let mut faults = Vec::new();
        for (i, step) in steps.iter().enumerate() {
            view.update(cx, |v, cx| v.blyg_setup_go(i, cx));
            settle_drawn(cx);
            let card = cx.debug_bounds("blyg-setup-fields").expect("the step");
            let shown: Vec<&str> = step
                .keys
                .iter()
                .copied()
                .filter(|k| blyg_core::setup_walk::settable(k, &initial))
                .chain(step.keys.contains(&"authorBio").then_some("authorLinks"))
                .collect();
            for key in shown {
                let at = |cx: &mut VisualTestContext, what: &str| {
                    cx.debug_bounds(format!("blyg-setup-{what}-{key}").leak())
                };
                if at(cx, "label").is_none() {
                    faults.push(format!("{scene} {}: {key} has no name", step.title));
                }
                if !TEXT_FIELDS.contains(&key) && key != "authorLinks" {
                    continue;
                }
                match at(cx, "field") {
                    Some(b) if b.size.height > gpui_kit::px(10.) => {
                        if b.top() < card.top() || b.bottom() > card.bottom() {
                            faults.push(format!(
                                "{scene} {}: {key}'s field {b:?} is outside its step {card:?}",
                                step.title
                            ));
                        }
                    }
                    b => faults.push(format!("{scene} {}: {key}'s field is {b:?}", step.title)),
                }
            }
        }
        assert!(faults.is_empty(), "{faults:#?}");
    }
}

/// --- 0.39 scenes, on screen --- A swatch's name is never cut: "Same as
/// public" read "Same as pu…". It goes onto a second line instead (at
/// larger text, where it can't fit on one).
#[gpui_kit::test]
fn a_studio_theme_swatchs_name_is_never_cut(cx: &mut TestAppContext) {
    let (view, cx) = play_at("site-studio-theme", Some((1100., 720.)), cx);
    let scale = crate::type_scale::UiScale::from_percent(150.);
    view.update_in(cx, |v, window, cx| v.set_ui_scale(scale, window, cx));
    settle_drawn(cx);
    let label = |cx: &mut VisualTestContext, id: &'static str| {
        cx.debug_bounds(id)
            .unwrap_or_else(|| panic!("{id} isn't drawn"))
    };
    let one = label(cx, "site.studio-theme-auto-label");
    let same = label(cx, "site.studio-theme-same-label");
    assert!(
        same.size.height > one.size.height * 1.5,
        "\"Same as public\" is on one line, cut: {same:?} (\"Auto\": {one:?})"
    );
}

/// --- 0.39 scenes, on screen --- Each setting's "current" (or "was …")
/// line sits under its own setting, above the next one's name. On screen the
/// You step drew "A line about you"'s line under the links field, so two
/// "current" lines stood under Links about you and none under the bio.
#[gpui_kit::test]
fn each_settings_current_line_is_under_its_own_setting(cx: &mut TestAppContext) {
    for scene in ["blyg-setup-walk", "blyg-whats-new-walk"] {
        let (view, cx) = play_at(scene, Some((1100., 720.)), cx);
        let (steps, initial) = view.read_with(cx, |v, _| {
            let s = v.sheet.get::<BlygSetupSheet>().expect("the walk");
            (s.steps(), s.initial.clone().expect("read"))
        });
        let mut faults = Vec::new();
        for (i, step) in steps.iter().enumerate() {
            view.update(cx, |v, cx| v.blyg_setup_go(i, cx));
            settle_drawn(cx);
            let mut shown: Vec<&str> = Vec::new();
            for &k in step.keys {
                if blyg_core::setup_walk::settable(k, &initial) {
                    shown.push(k);
                    if k == "authorBio" {
                        shown.push("authorLinks");
                    }
                }
            }
            let at = |cx: &mut VisualTestContext, what: &str, key: &str| {
                cx.debug_bounds(format!("blyg-setup-{what}-{key}").leak())
            };
            for (n, &key) in shown.iter().enumerate() {
                let Some(meta) = at(cx, "meta", key) else {
                    faults.push(format!("{scene} {}: {key} has no current line", step.title));
                    continue;
                };
                if let Some(label) = at(cx, "label", key)
                    && meta.top() < label.bottom()
                {
                    faults.push(format!(
                        "{scene} {}: {key}'s line is above its name",
                        step.title
                    ));
                }
                if let Some(&next) = shown.get(n + 1)
                    && let Some(next_label) = at(cx, "label", next)
                    && meta.top() > next_label.top()
                {
                    faults.push(format!(
                        "{scene} {}: {key}'s line is under {next}, not under {key}",
                        step.title
                    ));
                }
            }
        }
        assert!(faults.is_empty(), "{faults:#?}");
    }
}
