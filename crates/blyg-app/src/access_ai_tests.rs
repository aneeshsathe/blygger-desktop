//! --- access-ai --- Client access, AI on the blyg and the publish sheet's
//! AI in a headless window: real keystrokes through GPUI's dispatch, against
//! a zero-latency FakeBackend (which signs in like a browser sign-in: client
//! access needs the studio password first).

use std::sync::Arc;

use blyg_core::access_ai::{AiFunction, ChangeCategory};
use blyg_core::config::MemoryTokenStore;
use blyg_core::{Backend, ConfigStore, LocalId, Status};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::access::{ShowClientAccess, Stage};
use super::note_ai::DraftChangeNote;
use super::server_ai::{AiLoad, ShowServerAi};
use crate::app::MainView;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;

const CONNECTED: &str = "# test config\nblyg-url = https://blyg.example.com\n";
const PUBLIC: &str = "01J9PX1"; // the second row: public v1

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

fn settle(cx: &mut VisualTestContext, done: impl Fn(&mut VisualTestContext) -> bool) {
    crate::test_wait::until(cx, "the access sheet's next state", done);
}

fn keys(cx: &mut VisualTestContext, k: &str) {
    cx.simulate_keystrokes(&crate::keymap::keys(k));
    cx.run_until_parked();
}

/// The client access sheet's stage, as a word, and its row count.
fn access(view: &Entity<MainView>, cx: &mut VisualTestContext) -> (&'static str, usize) {
    view.read_with(cx, |v, _| {
        match v.sheet.get::<crate::app::access::ClientAccessSheet>() {
            Some(s) => (
                match s.stage {
                    Stage::Password => "password",
                    Stage::Loading => "loading",
                    Stage::List => "list",
                    Stage::Confirm(_) => "confirm",
                    Stage::NewToken { .. } => "new",
                    Stage::Token { .. } => "token",
                },
                s.rows.len(),
            ),
            _ => ("closed", 0),
        }
    })
}

fn toast(view: &Entity<MainView>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, _| {
        v.toast
            .as_ref()
            .map(|t| format!("{} {}", t.text, t.sub.clone().unwrap_or_default()))
            .unwrap_or_default()
    })
}

#[gpui_kit::test]
fn client_access_asks_for_the_password_then_lists_makes_and_revokes(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    cx.dispatch_action(ShowClientAccess);
    cx.run_until_parked();
    assert_eq!(access(&view, cx).0, "password");
    // A refused password stays on the password, and says so.
    cx.simulate_input("wrong");
    keys(cx, "enter");
    settle(cx, |cx| {
        view.read_with(
            cx,
            |v, _| matches!(v.sheet.get::<crate::app::access::ClientAccessSheet>(), Some(s) if s.error.is_some()),
        )
    });
    assert_eq!(access(&view, cx).0, "password");
    cx.simulate_input("studio password");
    keys(cx, "enter");
    settle(cx, |cx| access(&view, cx).0 == "list");
    assert_eq!(access(&view, cx), ("list", 3));
    // Burrow's own grant is the first; revoking it warns.
    keys(cx, "backspace");
    assert_eq!(access(&view, cx).0, "confirm");
    view.read_with(cx, |v, _| {
        let Some(s) = v.sheet.get::<crate::app::access::ClientAccessSheet>() else {
            panic!()
        };
        let (_, warn) = super::access::confirm_text(&s.rows, Some(0), s.own.as_deref());
        assert!(warn.unwrap().contains("the Burrow you're using"));
    });
    keys(cx, "escape");
    assert_eq!(access(&view, cx), ("list", 3), "esc keeps it");
    // Revoke the second.
    keys(cx, "down");
    keys(cx, "backspace");
    keys(cx, "enter");
    settle(cx, |cx| access(&view, cx) == ("list", 2));
    assert_eq!(access(&view, cx), ("list", 2));
    assert!(toast(&view, cx).starts_with("Revoked “Notebook assistant”"));
    assert!(
        fake.authorizations()
            .unwrap()
            .iter()
            .all(|a| a.id != "gr-mcp")
    );

    // A new token: shown once, copyable, gone from the sheet afterwards.
    keys(cx, "n");
    assert_eq!(access(&view, cx).0, "new");
    cx.simulate_input("Deploy script");
    keys(cx, "enter");
    settle(cx, |cx| access(&view, cx).0 == "token");
    let token = view.read_with(cx, |v, _| {
        match v.sheet.get::<crate::app::access::ClientAccessSheet>() {
            Some(s) => match &s.stage {
                Stage::Token { name, token } => {
                    assert_eq!(name, "Deploy script");
                    token.clone()
                }
                _ => panic!(),
            },
            _ => panic!(),
        }
    });
    assert!(token.starts_with("fake-token-"));
    keys(cx, "c");
    assert_eq!(
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
        Some(token.as_str())
    );
    keys(cx, "enter");
    assert_eq!(access(&view, cx), ("list", 3));
    let made = fake.authorizations().unwrap().pop().unwrap();
    assert_eq!((made.name.as_str(), made.manual), ("Deploy script", true));
    assert_eq!(made.scope, ["owner:read"], "read-only by default");

    // Revoke all, then esc closes.
    keys(cx, "shift-backspace");
    assert_eq!(access(&view, cx).0, "confirm");
    keys(cx, "enter");
    settle(cx, |cx| access(&view, cx) == ("list", 0));
    assert!(fake.authorizations().unwrap().is_empty());
    assert!(toast(&view, cx).contains("signs in again"));
    keys(cx, "escape");
    assert_eq!(access(&view, cx).0, "closed");
    // The session stays for this run: no password the second time.
    cx.dispatch_action(ShowClientAccess);
    settle(cx, |cx| access(&view, cx).0 == "list");
    assert_eq!(access(&view, cx).0, "list");
}

#[gpui_kit::test]
fn server_ai_changes_a_model_and_a_switch_and_saves(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    cx.dispatch_action(ShowServerAi);
    settle(cx, |cx| {
        view.read_with(
            cx,
            |v, _| matches!(v.sheet.get::<crate::app::server_ai::ServerAiSheet>(), Some(s) if matches!(s.load, AiLoad::Ready)),
        )
    });
    // ↓ to `row` (rows the studio doesn't offer are passed over).
    let down_to = |cx: &mut VisualTestContext, row: super::server_ai::Row| {
        let at = super::server_ai::ROWS
            .iter()
            .position(|r| *r == row)
            .unwrap();
        for _ in 0..super::server_ai::ROWS.len() {
            let sel = view.read_with(cx, |v, _| {
                v.sheet
                    .get::<crate::app::server_ai::ServerAiSheet>()
                    .map(|s| s.sel)
            });
            if sel == Some(at) {
                return;
            }
            keys(cx, "down");
        }
        panic!("never reached {row:?}");
    };
    // TK: sonnet → the next text model (haiku).
    keys(cx, "right");
    // Change notes' automatic drafting: off → on.
    down_to(cx, super::server_ai::Row::AutoNotes);
    keys(cx, "space");
    // The classifier: clef-flash → none.
    down_to(cx, super::server_ai::Row::Model(AiFunction::Classify));
    keys(cx, "left");
    view.read_with(cx, |v, _| {
        let Some(s) = v.sheet.get::<crate::app::server_ai::ServerAiSheet>() else {
            panic!()
        };
        assert_eq!(s.settings.model(AiFunction::Classify), Some(""));
        assert_eq!(s.other_for, None);
    });
    keys(cx, "cmd-enter");
    settle(cx, |cx| view.read_with(cx, |v, _| !v.sheet.is_open()));
    let s = fake.server_ai_settings().unwrap();
    assert_eq!(s.model(AiFunction::Tk), Some("claude-haiku-4-5"));
    assert_eq!(s.auto_change_notes, Some(true));
    assert_eq!(s.model(AiFunction::Classify), Some(""));
    assert_eq!(
        s.style_prompt.as_deref(),
        Some("Plain words, short sentences, no exclamation marks."),
        "the house style is kept"
    );
    assert!(toast(&view, cx).starts_with("AI settings saved"));
}

/// The sheet sends only what was changed in it: a setting changed in
/// Studio after the sheet read them survives a save here.
#[gpui_kit::test]
fn server_ai_keeps_a_change_made_elsewhere_since_it_opened(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    cx.dispatch_action(ShowServerAi);
    settle(cx, |cx| {
        view.read_with(
            cx,
            |v, _| matches!(v.sheet.get::<crate::app::server_ai::ServerAiSheet>(), Some(s) if matches!(s.load, AiLoad::Ready)),
        )
    });
    // Studio, meanwhile: a new house style and change-notes model.
    let mut elsewhere = blyg_core::access_ai::ServerAiSettings {
        style_prompt: Some("Short. Warm.".into()),
        ..Default::default()
    };
    *elsewhere.model_mut(AiFunction::Changelog) = Some("claude-sonnet-5-5".into());
    fake.save_server_ai_settings(&elsewhere).unwrap();
    // Here: TK's model only.
    keys(cx, "right");
    keys(cx, "cmd-enter");
    settle(cx, |cx| view.read_with(cx, |v, _| !v.sheet.is_open()));
    let s = fake.server_ai_settings().unwrap();
    assert_eq!(s.model(AiFunction::Tk), Some("claude-haiku-4-5"));
    assert_eq!(
        s.style_prompt.as_deref(),
        Some("Short. Warm."),
        "Studio's style kept"
    );
    assert_eq!(
        s.model(AiFunction::Changelog),
        Some("claude-sonnet-5-5"),
        "Studio's model kept"
    );
}

/// Open the public post and type an edit, so it has a v2 to publish.
fn edit_public(cx: &mut VisualTestContext) {
    keys(cx, "down");
    keys(cx, "enter");
    cx.simulate_input(" Then the rain came.");
    cx.run_until_parked();
}

fn note_text(view: &Entity<MainView>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, cx| match v.sheet.get() {
        Some(crate::app::PublishSheet { note, .. }) => note.read(cx).value().to_string(),
        _ => String::new(),
    })
}

#[gpui_kit::test]
fn the_publish_sheet_classifies_and_drafts_and_says_so_when_published(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    edit_public(cx);
    keys(cx, "cmd-enter");
    // The classifier's label leads the (empty) note.
    settle(cx, |cx| note_text(&view, cx) == "minor");
    assert_eq!(note_text(&view, cx), "minor");
    // Draft a note: it fills the field, led by the label.
    if crate::keymap::keyless_here("DraftChangeNote") {
        cx.dispatch_action(DraftChangeNote);
    } else {
        keys(cx, "alt-cmd-n");
    }
    settle(cx, |cx| note_text(&view, cx).len() > 6);
    assert_eq!(
        note_text(&view, cx),
        "minor: Tightened the opening and added a closing example."
    );
    // Choosing another label swaps it in the note.
    view.update_in(cx, |v, window, cx| {
        v.note_ai_choose(ChangeCategory::Typo, window, cx)
    });
    assert_eq!(
        note_text(&view, cx),
        "typo: Tightened the opening and added a closing example."
    );
    keys(cx, "enter");
    let id = LocalId(PUBLIC.into());
    settle(cx, |_| fake.item(&id).unwrap().version == 2);
    let item = fake.item(&id).unwrap();
    assert_eq!((item.status, item.version), (Status::Public, 2));
    let x = fake.last_publish_extras().unwrap();
    assert_eq!(x.change_category, Some(Some(ChangeCategory::Typo)));
    assert!(!x.note_generated, "the label was changed by hand");
}

#[gpui_kit::test]
fn an_unedited_draft_publishes_as_generated_and_no_ai_means_a_plain_publish(
    cx: &mut TestAppContext,
) {
    let (view, fake, cx) = setup(cx);
    // Classifier off, automatic notes on: the sheet drafts as it opens.
    fake.set_server_ai(|s| {
        s.model_classify = Some(String::new());
        s.auto_change_notes = Some(true);
    });
    edit_public(cx);
    keys(cx, "cmd-enter");
    settle(cx, |cx| !note_text(&view, cx).is_empty());
    assert_eq!(
        note_text(&view, cx),
        "Tightened the opening and added a closing example."
    );
    keys(cx, "enter");
    let id = LocalId(PUBLIC.into());
    settle(cx, |_| fake.item(&id).unwrap().version == 2);
    let x = fake.last_publish_extras().unwrap();
    assert!(x.note_generated);
    assert_eq!(x.change_category, None, "no classifier, no category");

    // A blyg with no change-notes model and no classifier: nothing shows,
    // and ⌥⌘N says where to set one up.
    fake.set_server_ai(|s| {
        s.model_changelog = Some(String::new());
        s.auto_change_notes = Some(false);
    });
    cx.simulate_input(" Later still.");
    cx.run_until_parked();
    keys(cx, "cmd-enter");
    cx.run_until_parked();
    view.read_with(cx, |v, _| match v.sheet.get() {
        Some(crate::app::PublishSheet { ai, .. }) => assert_eq!(ai.helpers, None),
        _ => panic!("no publish sheet"),
    });
    cx.dispatch_action(DraftChangeNote);
    cx.run_until_parked();
    assert!(toast(&view, cx).contains("change-notes model"));
}

/// User testing, 0.28: studio 0.69's rows (the text helpers' model, the
/// Agentic feed's tab name) were below the fold, and the header spoke of
/// models.json and wrangler. They come first now, under a header in plain
/// words.
#[gpui_kit::test]
fn server_ai_shows_the_new_rows_first_in_plain_words(cx: &mut TestAppContext) {
    use super::server_ai::{MODELS_FROM, MODELS_FROM_LOCAL, ROWS, Row};
    let at = |r: Row| ROWS.iter().position(|x| *x == r).unwrap();
    assert!(at(Row::Model(AiFunction::Helpers)) < at(Row::Model(AiFunction::Changelog)));
    assert!(at(Row::Model(AiFunction::Feed)) < at(Row::Model(AiFunction::Changelog)));
    for t in [MODELS_FROM, MODELS_FROM_LOCAL] {
        for jargon in ["models.json", "wrangler", "Worker"] {
            assert!(!t.contains(jargon), "{t}");
        }
    }
    let (view, fake, cx) = setup(cx);
    fake.set_server_ai(|s| {
        s.model_helpers = Some("claude-haiku-4-5".into());
        s.agentic_title = Some("Agentic".into());
    });
    cx.dispatch_action(ShowServerAi);
    settle(cx, |cx| {
        view.read_with(
            cx,
            |v, _| matches!(v.sheet.get::<crate::app::server_ai::ServerAiSheet>(), Some(s) if matches!(s.load, AiLoad::Ready)),
        )
    });
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let notes = Box::leak(
        format!("server-ai-row-{}", at(Row::Model(AiFunction::Changelog))).into_boxed_str(),
    );
    let notes = cx.debug_bounds(notes).expect("the change notes' row");
    let tab = cx
        .debug_bounds("server-ai-agentic-title")
        .expect("the tab name");
    assert!(tab.top() < notes.top(), "{tab:?} above {notes:?}");
}

// --- agentic driver --- studio 0.75's Agentic feed settings, as Studio's
// Settings › AI › agentic feed has them (blygger-studio v0.75.0, other repo:
// blygger-studio, `src/ui/settings.tsx:949-978`): who writes it, how often
// (only for the built-in digest), and hiding the tab (only while off).

fn open_server_ai(view: &Entity<MainView>, cx: &mut VisualTestContext) {
    cx.dispatch_action(ShowServerAi);
    settle(cx, |cx| {
        view.read_with(
            cx,
            |v, _| matches!(v.sheet.get::<crate::app::server_ai::ServerAiSheet>(), Some(s) if matches!(s.load, AiLoad::Ready)),
        )
    });
}

/// ↓ to `row`, passing over the rows not shown.
fn server_ai_down_to(
    view: &Entity<MainView>,
    cx: &mut VisualTestContext,
    row: super::server_ai::Row,
) {
    let at = super::server_ai::ROWS
        .iter()
        .position(|r| *r == row)
        .unwrap();
    for _ in 0..super::server_ai::ROWS.len() {
        let sel = view.read_with(cx, |v, _| {
            v.sheet
                .get::<crate::app::server_ai::ServerAiSheet>()
                .map(|s| s.sel)
        });
        if sel == Some(at) {
            return;
        }
        keys(cx, "down");
    }
    panic!("never reached {row:?}");
}

/// The rows show as Studio's do: frequency only for the built-in digest,
/// the hide switch only while off, none on a studio without the keys.
#[test]
fn server_ai_driver_rows_show_as_studio_shows_them() {
    use super::server_ai::{Row, row_shown};
    use blyg_core::access_ai::ServerAiSettings;
    use blyg_core::agentic::{Driver, Frequency};
    let with = |d: Option<Driver>| ServerAiSettings {
        agentic_driver: d,
        agentic_frequency: Some(Frequency::Daily),
        agentic_hidden: Some(false),
        ..Default::default()
    };
    let shown = |s: &ServerAiSettings| {
        [
            Row::AgenticDriver,
            Row::AgenticFrequency,
            Row::AgenticHidden,
        ]
        .map(|r| row_shown(r, s))
    };
    assert_eq!(shown(&with(None)), [false, false, false], "an older studio");
    assert_eq!(shown(&with(Some(Driver::Resident))), [true, true, false]);
    assert_eq!(shown(&with(Some(Driver::External))), [true, false, false]);
    assert_eq!(shown(&with(Some(Driver::Off))), [true, false, true]);
}

/// Choose the built-in digest and its frequency; a save sends those.
#[gpui_kit::test]
fn server_ai_chooses_the_digest_and_how_often(cx: &mut TestAppContext) {
    use super::server_ai::Row;
    use blyg_core::agentic::{Driver, Frequency};
    let (view, fake, cx) = setup(cx);
    open_server_ai(&view, cx);
    server_ai_down_to(&view, cx, Row::AgenticDriver);
    // External (the studio's default) ← The built-in digest.
    keys(cx, "left");
    server_ai_down_to(&view, cx, Row::AgenticFrequency);
    // Every day → every Monday.
    keys(cx, "right");
    keys(cx, "cmd-enter");
    settle(cx, |cx| view.read_with(cx, |v, _| !v.sheet.is_open()));
    let s = fake.server_ai_settings().unwrap();
    assert_eq!(s.agentic_driver, Some(Driver::Resident));
    assert_eq!(s.agentic_frequency, Some(Frequency::Weekly));
    assert_eq!(s.agentic_hidden, Some(false), "not sent, not moved");
}

/// Off, and the tab hidden; a save sends those.
#[gpui_kit::test]
fn server_ai_turns_the_feed_off_and_hides_the_tab(cx: &mut TestAppContext) {
    use super::server_ai::Row;
    use blyg_core::agentic::{Driver, Frequency};
    let (view, fake, cx) = setup(cx);
    open_server_ai(&view, cx);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("server-ai-agentic-external-hint").is_some(),
        "an external agent: how to give it a token"
    );
    server_ai_down_to(&view, cx, Row::AgenticDriver);
    // External → Off.
    keys(cx, "right");
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("server-ai-agentic-external-hint").is_none(),
        "the token hint is for an external agent"
    );
    server_ai_down_to(&view, cx, Row::AgenticHidden);
    keys(cx, "space");
    keys(cx, "cmd-enter");
    settle(cx, |cx| view.read_with(cx, |v, _| !v.sheet.is_open()));
    let s = fake.server_ai_settings().unwrap();
    assert_eq!(s.agentic_driver, Some(Driver::Off));
    assert_eq!(s.agentic_hidden, Some(true));
    assert_eq!(s.agentic_frequency, Some(Frequency::Daily), "not moved");
}

/// W1: the list has the studio's visible "Authorizations" heading and a
/// visible "Revoke All Client Access…" button (`authorizations.tsx:28,
/// 33`), which asks first, as ⇧⌫ does.
#[gpui_kit::test]
fn client_access_shows_authorizations_and_revoke_all(cx: &mut TestAppContext) {
    let (view, _fake, cx) = setup(cx);
    cx.dispatch_action(ShowClientAccess);
    cx.run_until_parked();
    cx.simulate_input("studio password");
    keys(cx, "enter");
    settle(cx, |cx| access(&view, cx).0 == "list");
    assert!(
        cx.debug_bounds("access-authorizations").is_some(),
        "the Authorizations heading"
    );
    let b = cx
        .debug_bounds("access-revoke-all")
        .expect("Revoke All Client Access…");
    cx.simulate_click(b.center(), gpui_kit::Modifiers::none());
    cx.run_until_parked();
    let all = view.read_with(cx, |v, _| {
        matches!(
            v.sheet
                .get::<crate::app::access::ClientAccessSheet>()
                .map(|s| &s.stage),
            Some(Stage::Confirm(None))
        )
    });
    assert!(all, "it asks about all of them");
}

/// Each grant's line says when it ends in the studio's words (studio 0.84,
/// `grant-times.ts`): a manual token expires; an OAuth grant with offline
/// access was last renewed at its listed end less 90 days, and ends if
/// unused; one without ends with its hour.
#[test]
fn a_grants_line_says_when_it_ends_as_the_studio_does() {
    use super::access::when_line;
    use blyg_core::access_ai::Authorization;
    const DAY: i64 = 86_400;
    let now = 100 * DAY;
    let row = |manual: bool, created_at: i64, expires_at: Option<i64>| Authorization {
        id: "g1".into(),
        client_id: "client-g1".into(),
        name: "Sample tool".into(),
        manual,
        resource: "https://blyg.example.com/api".into(),
        scope: vec!["owner:read".into()],
        created_at,
        expires_at,
    };
    assert_eq!(
        when_line(&row(true, now - 2 * DAY, Some(now + 28 * DAY)), now),
        "made 2 days ago · expires in 28 days"
    );
    assert_eq!(
        when_line(&row(false, now - 20 * DAY, Some(now + 87 * DAY)), now),
        "made 20 days ago · last renewed 3 days ago · ends if unused in 87 days"
    );
    assert_eq!(
        when_line(&row(false, now, Some(now + 90 * DAY)), now),
        "made today · ends if unused in 90 days"
    );
    assert_eq!(
        when_line(&row(false, now, Some(now + 3600)), now),
        "made today · ends today"
    );
    assert_eq!(when_line(&row(false, now, None), now), "made today");
}

/// The fake blyg's sample grants read as studio 0.84 lists them: the
/// browser sign-ins (Burrow's own among them) have been renewed since they
/// were made, so they say "last renewed" and end about 90 days out, and the
/// manual token keeps its fixed 30-day "expires". The old samples followed
/// the 30-day rule: Burrow's said "ends if unused in 17 days".
#[test]
fn the_sample_grants_follow_studio_0_84() {
    use super::access::when_line;
    use blyg_core::access_ai::GrantTimeLabel::{EndsIfUnused, Expires, LastRenewed};
    const DAY: i64 = 86_400;
    let seed = crate::fake::access_ai_seed::Seed::default();
    let now = chrono::Utc::now().timestamp();
    let signins: Vec<_> = seed.authorizations.iter().filter(|a| !a.manual).collect();
    assert!(
        signins
            .iter()
            .any(|a| a.client_id == crate::fake::access_ai_seed::OWN_CLIENT),
        "Burrow's own sign-in is a sample"
    );
    for a in &signins {
        let times = a.times();
        let labels: Vec<_> = times.iter().map(|t| t.label).collect();
        assert_eq!(labels, [LastRenewed, EndsIfUnused], "{}", a.name);
        let left = times[1].at - now;
        assert!(
            (80 * DAY..=90 * DAY).contains(&left),
            "{} ends in {} days, not about 90: {}",
            a.name,
            left / DAY,
            when_line(a, now)
        );
        assert!(
            when_line(a, now).contains(" · last renewed "),
            "{}",
            when_line(a, now)
        );
    }
    let manual: Vec<_> = seed.authorizations.iter().filter(|a| a.manual).collect();
    assert!(!manual.is_empty(), "a manual token is a sample");
    for a in manual {
        let times = a.times();
        assert_eq!(times.len(), 1, "{}", a.name);
        assert_eq!(times[0].label, Expires, "{}", a.name);
        assert_eq!(times[0].at - a.created_at, 30 * DAY, "{}", a.name);
    }
}
