//! Headless tests of the AI UI: real keystrokes through GPUI's dispatch,
//! a FakeBackend, and a scripted provider (never a real AI or CLI).

use std::sync::Arc;
use std::time::Duration;

use blyg_ai::cli::CliLocator;
use blyg_ai::{AiError, Endpoints, Provider};
use blyg_core::config::{MemoryTokenStore, TokenStore};
use blyg_core::{Backend, ConfigStore, LocalId};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::{MainView, Overlay};
use crate::ai::AiGlobal;
use crate::ai::tests_support::FakeProvider;
use crate::app::Mode;
use crate::fake::{FakeBackend, Timing};
use crate::prefs::Prefs;

const CONFIG: &str = "# test config\nblyg-url = https://blyg.example.com\n";
/// The seeded draft that opens first.
const DRAFT: &str = "01J9QK3";
const SECRET: &str = "sk-test-0000aaaa1111bbbb2222cccc3333dddd";

struct Env<'a> {
    view: Entity<MainView>,
    fake: Arc<FakeBackend>,
    tokens: Arc<MemoryTokenStore>,
    cx: &'a mut VisualTestContext,
}

fn setup(cx: &mut TestAppContext, provider: Option<FakeProvider>) -> Env<'_> {
    setup_with(cx, CONFIG, provider)
}

fn setup_with<'a>(
    cx: &'a mut TestAppContext,
    config: &str,
    provider: Option<FakeProvider>,
) -> Env<'a> {
    let config = config.to_string();
    let prefs = Prefs::from_config(ConfigStore::in_memory(&config).config());
    let tokens = Arc::new(MemoryTokenStore::default());
    let t2 = tokens.clone();
    let empty = std::env::temp_dir().join("blygger-ai-tests-no-cli");
    let _ = std::fs::create_dir_all(&empty);
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        crate::settings::init(ConfigStore::in_memory(&config), t2, None, cx);
        cx.set_global(AiGlobal {
            test_provider: provider.map(|p| Arc::new(p) as Arc<dyn Provider>),
            timeout: Some(Duration::from_secs(60)),
            endpoints: Some(Endpoints {
                cli: CliLocator::only(&empty),
                ..Endpoints::default()
            }),
        });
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
    Env {
        view,
        fake,
        tokens,
        cx,
    }
}

impl Env<'_> {
    fn text(&mut self) -> String {
        self.view
            .read_with(self.cx, |v, cx| v.editor.read(cx).value().to_string())
    }

    /// Open the first draft and put `text` in it, caret at the end.
    fn open_with(&mut self, text: &str) {
        self.cx.simulate_keystrokes("enter");
        self.cx.run_until_parked();
        assert_eq!(self.view.read_with(self.cx, |v, _| v.mode), Mode::Edit);
        self.view.update_in(self.cx, |v, window, cx| {
            let old = v.editor.read(cx).value().to_string();
            v.splice_editor(&old, text, Some(text.len()), window, cx);
        });
        self.cx.run_until_parked();
        assert_eq!(self.text(), text);
    }

    fn wait(&mut self, what: &str, f: impl Fn(&MainView) -> bool) {
        let view = self.view.clone();
        crate::test_wait::until(self.cx, what, |cx| {
            cx.executor().advance_clock(Duration::from_millis(30));
            cx.run_until_parked();
            view.read_with(cx, |v, _| f(v))
        });
    }

    fn wait_idle(&mut self) {
        self.wait("the AI job to finish", |v| v.ai.job.is_none());
    }

    fn toast(&mut self) -> String {
        self.view.read_with(self.cx, |v, _| {
            v.toast
                .as_ref()
                .map(|t| {
                    format!(
                        "{} | {}",
                        t.text,
                        t.sub.as_ref().map(|s| s.to_string()).unwrap_or_default()
                    )
                })
                .unwrap_or_default()
        })
    }

    fn tracked(&self) -> Option<(String, Vec<Option<blyg_core::ScopeProvenance>>)> {
        self.fake.tracked_tk_provenance(&LocalId(DRAFT.into()))
    }
}

#[gpui_kit::test]
fn cmd_g_fills_the_scope_and_records_provenance(cx: &mut TestAppContext) {
    let mut e = setup(
        cx,
        Some(FakeProvider::replying(&[
            "Because the sea keeps its own time.",
        ])),
    );
    e.open_with("Weather again. [TK]say why, briefly[/TK]");
    // Caret just inside the scope.
    e.view.update_in(e.cx, |v, _, cx| {
        v.editor
            .update(cx, |s, cx| s.set_selected_range(20..20, cx));
    });
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.wait_idle();
    // Written in the `impyrt` form, naming the model (studio 0.83): a blyg
    // that takes no provenance from a client discloses it by the text.
    assert_eq!(
        e.text(),
        "Weather again. [TK]impyrt fake-model-1[=]Because the sea keeps its own time.[/TK]"
    );
    let saves = e.fake.provenance_saves();
    assert_eq!(saves.last(), Some(&(LocalId(DRAFT.into()), 1)), "{saves:?}");
    let (keyed, scopes) = e.tracked().expect("tracked");
    assert_eq!(keyed, e.text());
    let p = scopes[0].as_ref().expect("generated scope has provenance");
    assert_eq!(p.model, "fake-model-1");
    assert!(p.at.is_some());
    assert!(e.toast().contains("fake-model-1"), "{}", e.toast());

    // Regenerate with ⌃⌘G again: two scopes now, the first keeps its record.
    e.view.update_in(e.cx, |v, window, cx| {
        let old = v.editor.read(cx).value().to_string();
        let new = format!("{old} [TK]and end it[/TK]");
        let end = new.len();
        v.splice_editor(&old, &new, Some(end), window, cx);
    });
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.wait_idle();
    assert_eq!(e.fake.provenance_saves().last().unwrap().1, 2);
    let (_, scopes) = e.tracked().unwrap();
    assert!(scopes.iter().all(Option::is_some), "{scopes:?}");

    // Rewriting a generated scope entirely by hand → null provenance.
    e.view.update_in(e.cx, |v, window, cx| {
        let old = v.editor.read(cx).value().to_string();
        let new = old.replacen(
            "Because the sea keeps its own time.",
            "Honestly nobody knows.",
            1,
        );
        v.splice_editor(&old, &new, None, window, cx);
    });
    let (_, scopes) = e.tracked().unwrap();
    assert!(scopes[0].is_none() && scopes[1].is_some(), "{scopes:?}");
}

#[gpui_kit::test]
fn esc_cancels_a_running_generation(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(FakeProvider::hanging()));
    e.open_with("[TK]write something[/TK]");
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.view.read_with(e.cx, |v, _| {
        let job = v.ai.job.as_ref().expect("running");
        assert_eq!(job.verb, "generating");
        assert_eq!(job.provider.config_name(), "codex");
        assert!(v.render_ai_status().is_some());
    });
    e.cx.simulate_keystrokes("escape");
    e.cx.run_until_parked();
    e.view.read_with(e.cx, |v, _| {
        assert!(v.ai.job.is_none());
        assert_eq!(
            v.mode,
            Mode::Edit,
            "esc cancelled instead of leaving the editor"
        );
    });
    assert!(e.toast().contains("cancelled"));
    // The cancelled job's thread would have answered by now.
    crate::test_wait::wall_clock(Duration::from_millis(30));
    e.cx.executor().advance_clock(Duration::from_millis(100));
    e.cx.run_until_parked();
    assert_eq!(e.text(), "[TK]write something[/TK]", "nothing written");
    assert!(e.fake.provenance_saves().is_empty());
}

#[gpui_kit::test]
fn a_hung_provider_times_out(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(FakeProvider::hanging()));
    e.open_with("[TK]write something[/TK]");
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.cx.executor().advance_clock(Duration::from_secs(61));
    e.cx.run_until_parked();
    assert!(e.view.read_with(e.cx, |v, _| v.ai.job.is_none()));
    assert!(e.toast().contains("took longer than 60 s"), "{}", e.toast());
}

#[gpui_kit::test]
fn shorten_proposes_then_accepts_or_rejects(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(FakeProvider::replying(&["Short and sweet."])));
    let long = "word ".repeat(260);
    e.open_with(long.trim_end());
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-shift-cmd-g"));
    e.wait("the proposal", |v| {
        matches!(v.ai.overlay, Some(Overlay::Shorten { .. }))
    });
    assert_eq!(e.text(), long.trim_end(), "nothing changes until accepted");
    // esc keeps the original.
    e.cx.simulate_keystrokes("escape");
    e.cx.run_until_parked();
    assert!(e.view.read_with(e.cx, |v, _| v.ai.overlay.is_none()));
    assert_eq!(e.text(), long.trim_end());

    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-shift-cmd-g"));
    e.wait("the proposal", |v| {
        matches!(v.ai.overlay, Some(Overlay::Shorten { .. }))
    });
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    let t = e.text();
    assert_eq!(t, "[TK]impyrt fake-model-1[=]Short and sweet.[/TK]");
    assert_eq!(e.fake.provenance_saves().last().unwrap().1, 1);
    let (_, scopes) = e.tracked().unwrap();
    assert!(scopes[0].is_some());
}

/// Shorten on a post already within a fragment's length asks no model: it
/// says so (user testing before 0.36: it was sent anyway and came back
/// rewritten, no shorter).
#[gpui_kit::test]
fn shorten_on_a_short_post_says_it_is_already_short(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(FakeProvider::replying(&["A rewrite."])));
    let short = "A harbour at dawn, the nets drying.";
    e.open_with(short);
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-shift-cmd-g"));
    e.cx.run_until_parked();
    assert!(
        e.toast().starts_with("Already within 1000 characters |"),
        "{}",
        e.toast()
    );
    assert!(e.view.read_with(e.cx, |v, _| v.ai.overlay.is_none()));
    assert_eq!(e.text(), short);
    // Exactly the limit is within it too.
    let full = "a".repeat(blyg_core::model::FRAGMENT_LIMIT);
    e.open_with(&full);
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-shift-cmd-g"));
    e.cx.run_until_parked();
    assert!(
        e.toast().starts_with("Already within 1000 characters |"),
        "{}",
        e.toast()
    );
    assert!(e.view.read_with(e.cx, |v, _| v.ai.overlay.is_none()));
}

/// Proofread is disclosed like every other AI helper (HIG plan 04:T7, the
/// Decisions: "Disclose proofread like every other AI helper"): each fix
/// it makes is generated text, written as an `impyrt` scope naming the
/// model, with its provenance.
#[gpui_kit::test]
fn proofread_fixes_are_disclosed(cx: &mut TestAppContext) {
    let reply = r#"[{"original":"Teh cat","replacement":"The cat","reason":"typo"},{"original":"teh mat","replacement":"the mat","reason":"typo"}]"#;
    let mut e = setup(cx, Some(FakeProvider::replying(&[reply])));
    e.open_with("Teh cat sat on teh mat.");
    // No TK under the caret: ⌃⌘G opens the helper palette.
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.cx.run_until_parked();
    assert!(e.view.read_with(e.cx, |v, _| matches!(
        v.ai.overlay,
        Some(Overlay::Palette { .. })
    )));
    e.cx.simulate_keystrokes("5"); // Proofread
    e.wait("suggestions", |v| {
        matches!(v.ai.overlay, Some(Overlay::Proofread { .. }))
    });
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    // The two fixes are a few words apart: one scope (user testing, 0.36).
    assert_eq!(
        e.text(),
        "[TK]impyrt fake-model-1[=]The cat sat on the mat[/TK]."
    );
    let saves = e.fake.provenance_saves();
    assert_eq!(saves.last(), Some(&(LocalId(DRAFT.into()), 1)), "{saves:?}");
    let (keyed, scopes) = e.tracked().expect("tracked");
    assert_eq!(keyed, e.text());
    assert!(
        scopes
            .iter()
            .all(|p| p.as_ref().is_some_and(|p| p.model == "fake-model-1")),
        "{scopes:?}"
    );
}

/// Fifteen slips, one a line (so each is its own scope), as `(text, the
/// provider's reply)`.
fn fifteen_slips() -> (String, String) {
    let letters: Vec<char> = ('A'..='O').collect();
    let text = letters
        .iter()
        .map(|c| format!("teh{c} sea"))
        .collect::<Vec<_>>()
        .join("\n");
    let reply = letters
        .iter()
        .map(|c| format!(r#"{{"original":"teh{c}","replacement":"the{c}","reason":"typo"}}"#))
        .collect::<Vec<_>>()
        .join(",");
    (text, format!("[{reply}]"))
}

fn proofread(e: &mut Env) {
    e.view.update_in(e.cx, |v, _, cx| {
        v.editor.update(cx, |s, cx| s.set_selected_range(0..0, cx));
    });
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.cx.run_until_parked();
    e.cx.simulate_keystrokes("5"); // Proofread
    e.wait("suggestions", |v| {
        matches!(v.ai.overlay, Some(Overlay::Proofread { .. }))
    });
}

/// Proofread shows every fix it would make (not the first twelve), each
/// kept to start with; ↑/↓ and space keep or skip one, and ⏎ applies the
/// kept ones and nothing else (user testing before 0.36: ⏎ applied fixes
/// the list never showed).
#[gpui_kit::test]
fn proofread_applies_only_the_fixes_shown_and_kept(cx: &mut TestAppContext) {
    let (text, reply) = fifteen_slips();
    let mut e = setup(cx, Some(FakeProvider::replying(&[reply.as_str()])));
    e.open_with(&text);
    proofread(&mut e);
    let state = |e: &mut Env| {
        e.view.read_with(e.cx, |v, _| match &v.ai.overlay {
            Some(Overlay::Proofread { chosen, cursor, .. }) => (chosen.clone(), *cursor),
            _ => panic!("the proofread list is up"),
        })
    };
    let (chosen, cursor) = state(&mut e);
    assert_eq!(chosen, vec![true; 15], "every fix listed, each kept");
    assert_eq!(cursor, 0);
    e.cx.simulate_keystrokes("down space");
    for _ in 0..20 {
        e.cx.simulate_keystrokes("down");
    }
    e.cx.simulate_keystrokes("space");
    e.cx.run_until_parked();
    let (chosen, cursor) = state(&mut e);
    assert_eq!(cursor, 14, "↓ stops at the last fix");
    assert!(!chosen[1] && !chosen[14], "space skipped two");
    assert_eq!(chosen.iter().filter(|c| **c).count(), 13);
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    let t = e.text();
    assert!(
        t.starts_with("[TK]impyrt fake-model-1[=]theA[/TK] sea\ntehB sea"),
        "{t}"
    );
    assert!(t.contains("[TK]impyrt fake-model-1[=]theN[/TK]"), "{t}");
    assert!(
        t.ends_with("\ntehO sea"),
        "the last, skipped, is untouched: {t}"
    );
    assert_eq!(t.matches("[TK]impyrt").count(), 13);
    assert!(e.toast().starts_with("13 fixes applied"), "{}", e.toast());
}

/// With every fix skipped, ⏎ changes nothing.
#[gpui_kit::test]
fn proofread_with_every_fix_skipped_changes_nothing(cx: &mut TestAppContext) {
    let reply = r#"[{"original":"Teh","replacement":"The","reason":"typo"}]"#;
    let mut e = setup(cx, Some(FakeProvider::replying(&[reply])));
    e.open_with("Teh harbour.");
    proofread(&mut e);
    e.cx.simulate_keystrokes("space enter");
    e.cx.run_until_parked();
    assert_eq!(e.text(), "Teh harbour.");
    assert!(e.toast().starts_with("No fixes applied"), "{}", e.toast());
}

/// The disclosure stays in the text, as the studio needs it, and the
/// editor draws its markers quietly: `[TK]impyrt …[=]` and `[/TK]` faded,
/// the generated words as the rest (user testing before 0.36).
#[gpui_kit::test]
fn the_editor_draws_the_impyrt_markers_quietly(cx: &mut TestAppContext) {
    let mut e = setup(cx, None);
    let text = "Morning at [TK]impyrt fake-model-1[=]the harbour[/TK]. [TK]say why[/TK]";
    e.open_with(text);
    let open = text.find("[TK]").unwrap();
    let words = text.find("the harbour").unwrap();
    let close = text.find("[/TK]").unwrap();
    let drawn = |e: &mut Env| {
        e.view.read_with(e.cx, |v, cx| {
            v.editor
                .read(cx)
                .decorations()
                .iter()
                .map(|d| (d.range.clone(), d.style.fade_out))
                .collect::<Vec<_>>()
        })
    };
    let faded = Some(crate::app::writing::IMPYRT_MARK.fade_out.expect("faded"));
    assert_eq!(
        drawn(&mut e),
        [(open..words, faded), (close..close + 5, faded)],
        "the markers, and not the words or a plain TK"
    );
    // An edit that takes the markers out takes their marks too.
    e.view.update_in(e.cx, |v, window, cx| {
        let old = v.editor.read(cx).value().to_string();
        v.splice_editor(&old, "Morning at the harbour.", None, window, cx);
    });
    e.cx.run_until_parked();
    assert!(drawn(&mut e).is_empty());
}

#[test]
fn impyrt_marks_are_the_generated_scopes_markers_only() {
    use crate::app::writing::impyrt_marks;
    assert!(impyrt_marks("plain words").is_empty());
    assert!(impyrt_marks("[TK]say why[/TK] and [TK]x[=]y[/TK]").is_empty());
    let md = "a [TK]impyrt m[=]b[/TK] c";
    assert_eq!(impyrt_marks(md), [2..17, 18..23]);
    assert_eq!(&md[2..17], "[TK]impyrt m[=]");
    assert_eq!(&md[18..23], "[/TK]");
    assert!(impyrt_marks("[TK]impyrt m[=]open").is_empty(), "unclosed");
}

/// A proofread fix inside a scope that's already generated text, or one
/// that only deletes, adds no scope: there is nothing new to disclose.
#[gpui_kit::test]
fn a_proofread_fix_inside_generated_text_adds_no_scope(cx: &mut TestAppContext) {
    let reply = r#"[{"original":"teh sea","replacement":"the sea","reason":"typo"},{"original":" very very","replacement":" very","reason":"repeated word"}]"#;
    let mut e = setup(cx, Some(FakeProvider::replying(&[reply])));
    e.open_with("It is very very calm. [TK]impyrt m[=]Look at teh sea.[/TK]");
    // The caret before the scope: ⌃⌘G opens the helpers.
    e.view.update_in(e.cx, |v, _, cx| {
        v.editor.update(cx, |s, cx| s.set_selected_range(0..0, cx));
    });
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.cx.run_until_parked();
    e.cx.simulate_keystrokes("5"); // Proofread
    e.wait("suggestions", |v| {
        matches!(v.ai.overlay, Some(Overlay::Proofread { .. }))
    });
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    assert_eq!(
        e.text(),
        "It is very calm. [TK]impyrt m[=]Look at the sea.[/TK]"
    );
}

#[gpui_kit::test]
fn palette_inserts_a_gap_and_continues(cx: &mut TestAppContext) {
    let mut e = setup(
        cx,
        Some(FakeProvider::replying(&["And then the fog lifted."])),
    );
    e.open_with("The harbour was quiet.");
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.cx.run_until_parked();
    e.cx.simulate_keystrokes("enter"); // first row: fill a gap here
    e.cx.run_until_parked();
    assert_eq!(e.text(), "The harbour was quiet.[TK][/TK]");
    // Undo that and continue the thought instead.
    e.view.update_in(e.cx, |v, window, cx| {
        let old = v.editor.read(cx).value().to_string();
        v.splice_editor(&old, "The harbour was quiet.", Some(22), window, cx);
    });
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.cx.run_until_parked();
    e.cx.simulate_keystrokes("3"); // continue this thought
    e.wait_idle();
    let t = e.text();
    assert!(
        t.starts_with("The harbour was quiet. [TK]impyrt fake-model-1[=]"),
        "{t}"
    );
    assert!(t.ends_with("[=]And then the fog lifted.[/TK]"), "{t}");
    assert_eq!(e.fake.provenance_saves().last().unwrap().1, 1);
}

/// On a blyg that takes no provenance from a client (contract 7), text
/// generated here naming only its model is disclosed by its `impyrt` form,
/// which every such blyg reads: nothing to warn of.
#[gpui_kit::test]
fn a_model_only_impyrt_scope_publishes_without_a_warning(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(FakeProvider::replying(&["Out."])));
    e.fake.set_provenance_available(false);
    e.open_with("Hi. [TK]go on[/TK]");
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.wait_idle();
    assert_eq!(e.text(), "Hi. [TK]impyrt fake-model-1[=]Out.[/TK]");
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-enter"));
    e.cx.run_until_parked();
    e.view.read_with(e.cx, |v, _| {
        assert!(v.ai.overlay.is_none());
        assert!(v.sheet.is::<crate::app::PublishSheet>());
    });
}

/// Text generated here naming a source, on a blyg that takes no
/// provenance from a client and hasn't shown it reads the names (before
/// studio 0.83 it reads the scope as an ordinary one): publishing it would
/// lose the disclosure, so Burrow warns first. Once the blyg has shown it
/// records names, it doesn't.
#[gpui_kit::test]
fn publishing_undisclosed_generated_text_warns_first(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(FakeProvider::replying(&["Out."])));
    e.fake.set_provenance_available(false);
    e.open_with(&format!("Hi. [TK]go on from ![[{RUE_TRUST}]][/TK]"));
    e.view.update_in(e.cx, |v, _, cx| {
        v.editor
            .update(cx, |s, cx| s.set_selected_range(10..10, cx));
    });
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.wait_idle();
    assert_eq!(
        e.text(),
        format!("Hi. [TK]impyrt fake-model-1 ![[{RUE_TRUST}]][=]Out.[/TK]")
    );

    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-enter"));
    e.cx.run_until_parked();
    e.view.read_with(e.cx, |v, _| {
        assert!(matches!(v.ai.overlay, Some(Overlay::PublishWarning { .. })));
        assert!(!v.sheet.is_open(), "no publish sheet behind the warning");
    });
    // ⏎ is Cancel (the default).
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    e.view.read_with(e.cx, |v, _| {
        assert!(v.ai.overlay.is_none() && !v.sheet.is_open());
    });
    assert_eq!(e.fake.item(&LocalId(DRAFT.into())).unwrap().version, 0);

    // P publishes anyway: on to the normal publish sheet.
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-enter"));
    e.cx.run_until_parked();
    e.cx.simulate_keystrokes("p");
    e.cx.run_until_parked();
    e.view.read_with(e.cx, |v, _| {
        assert!(v.ai.overlay.is_none());
        assert!(v.sheet.is::<crate::app::PublishSheet>());
    });

    // A blyg that records the names: no warning.
    e.view.update(e.cx, |v, cx| {
        v.sheet.close();
        cx.notify();
    });
    e.fake.set_names_impyrt_sources(true);
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-enter"));
    e.cx.run_until_parked();
    e.view.read_with(e.cx, |v, _| {
        assert!(v.ai.overlay.is_none(), "disclosed by the blyg");
    });
}

#[gpui_kit::test]
fn publishing_with_the_extension_does_not_warn(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(FakeProvider::replying(&["Out."])));
    e.open_with("Hi. [TK]go on[/TK]");
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.wait_idle();
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-enter"));
    e.cx.run_until_parked();
    e.view.read_with(e.cx, |v, _| {
        assert!(v.ai.overlay.is_none());
        assert!(v.sheet.is::<crate::app::PublishSheet>());
    });
}

#[gpui_kit::test]
fn no_provider_says_how_to_set_one_up(cx: &mut TestAppContext) {
    let mut e = setup(cx, None);
    e.open_with("[TK]x[/TK]");
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.cx.run_until_parked();
    let t = e.toast();
    assert!(
        t.contains("AI isn't ready") && t.contains("Settings › AI"),
        "{t}"
    );
}

#[gpui_kit::test]
fn an_enabled_cli_that_isnt_installed_says_so(cx: &mut TestAppContext) {
    let mut e = setup_with(cx, &format!("{CONFIG}ai-enable = codex\n"), None);
    e.open_with("[TK]x[/TK]");
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.cx.run_until_parked();
    let t = e.toast();
    assert!(t.contains("isn't installed") && t.contains("codex"), "{t}");
}

#[gpui_kit::test]
fn a_failing_cli_says_what_to_do(cx: &mut TestAppContext) {
    let p = FakeProvider::failing(AiError::CliFailed {
        name: "codex".into(),
        code: Some(1),
        message: "not logged in".into(),
    });
    let mut e = setup(cx, Some(p));
    e.open_with("[TK]x[/TK]");
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.wait_idle();
    let t = e.toast();
    assert!(t.contains("exit code 1") && t.contains("signed in"), "{t}");
    assert_eq!(e.text(), "[TK]x[/TK]");
}

#[gpui_kit::test]
fn api_keys_go_to_the_keychain_and_are_never_echoed(cx: &mut TestAppContext) {
    let mut e = setup(cx, None);
    e.view
        .update_in(e.cx, |v, window, cx| v.ai_open_settings(window, cx));
    e.cx.run_until_parked();
    let input = e.view.read_with(e.cx, |v, _| match &v.ai.overlay {
        Some(Overlay::Settings(s)) => s.anthropic_key.clone(),
        _ => panic!("settings open"),
    });
    e.view.update_in(e.cx, |_, window, cx| {
        input.update(cx, |s, cx| s.focus(window, cx));
    });
    e.cx.simulate_input(SECRET);
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();

    assert_eq!(
        e.tokens
            .get(blyg_ai::accounts::ANTHROPIC_KEY_ACCOUNT)
            .unwrap()
            .as_deref(),
        Some(SECRET)
    );
    let (field, message, row) = e.view.read_with(e.cx, |v, cx| match &v.ai.overlay {
        Some(Overlay::Settings(s)) => (
            s.anthropic_key.read(cx).value().to_string(),
            s.message.clone(),
            s.rows
                .iter()
                .find(|r| r.kind == blyg_ai::ProviderKind::AnthropicApi)
                .cloned()
                .unwrap(),
        ),
        _ => panic!("settings open"),
    });
    assert_eq!(field, "", "the field is cleared at once");
    let (msg, is_err) = message.unwrap();
    assert!(!is_err && msg.contains("saved"), "{msg}");
    assert!(!msg.contains(SECRET) && !msg.contains("sk-test"));
    assert!(!e.toast().contains("sk-test"));
    assert!(row.enabled);
    assert_eq!(crate::ai::settings::status_label(&row).0, "signed in");
    let config = e.cx.update(|_, cx| {
        crate::settings::get(cx)
            .store
            .text()
            .unwrap_or_default()
            .to_string()
    });
    assert!(config.contains("ai-enable = anthropic"), "{config}");
    assert!(!config.contains("sk-test"), "never in the config file");

    // A bad paste is refused without repeating it.
    e.view.update_in(e.cx, |_, window, cx| {
        input.update(cx, |s, cx| {
            s.set_value("sk-test with spaces", window, cx);
            s.focus(window, cx);
        });
    });
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    let msg = e.view.read_with(e.cx, |v, _| match &v.ai.overlay {
        Some(Overlay::Settings(s)) => s.message.clone().unwrap().0,
        _ => panic!(),
    });
    assert!(!msg.contains("sk-test"), "{msg}");

    // Remove forgets it and switches the provider off.
    e.view.update_in(e.cx, |v, _, cx| {
        v.ai_remove(blyg_ai::ProviderKind::AnthropicApi, cx)
    });
    assert_eq!(
        e.tokens
            .get(blyg_ai::accounts::ANTHROPIC_KEY_ACCOUNT)
            .unwrap(),
        None
    );
}

#[gpui_kit::test]
fn settings_switch_a_cli_on_and_pick_it(cx: &mut TestAppContext) {
    let e = setup(cx, None);
    e.view
        .update_in(e.cx, |v, window, cx| v.ai_open_settings(window, cx));
    e.view.update_in(e.cx, |v, window, cx| {
        v.ai_toggle(blyg_ai::ProviderKind::LocalCodex, true, cx);
        v.ai_use(blyg_ai::ProviderKind::LocalCodex, window, cx);
    });
    let config = e.cx.update(|_, cx| {
        crate::settings::get(cx)
            .store
            .text()
            .unwrap_or_default()
            .to_string()
    });
    assert!(config.contains("ai-enable = codex"), "{config}");
    assert!(config.contains("ai-provider = codex"), "{config}");
    // The CLI isn't installed here, so the row says so.
    let word = e.view.read_with(e.cx, |v, _| match &v.ai.overlay {
        Some(Overlay::Settings(s)) => {
            crate::ai::settings::status_label(
                s.rows
                    .iter()
                    .find(|r| r.kind == blyg_ai::ProviderKind::LocalCodex)
                    .unwrap(),
            )
            .0
        }
        _ => panic!(),
    });
    assert_eq!(word, "not installed");
}

// --- follow-ups --- AI reply to a reading item.

const RUE_TRUST: &str = crate::fake::reading_seed::RUE_TRUST;

impl Env<'_> {
    /// ⌘R, then open a reading row (its current version).
    fn open_reading(&mut self, remote_id: &str) {
        self.cx.simulate_keystrokes(&crate::keymap::keys("cmd-r"));
        self.cx.run_until_parked();
        let key = self.view.read_with(self.cx, |v, _| {
            v.reading_rows()
                .iter()
                .find(|r| r.remote_id == remote_id)
                .map(crate::app::reading::vm::key)
                .expect("row shown")
        });
        self.view
            .update_in(self.cx, |v, window, cx| v.open_reading(key, window, cx));
        self.settle();
    }

    fn settle(&mut self) {
        crate::test_wait::settle(self.cx);
    }

    fn stubs(&self) -> Vec<blyg_core::Item> {
        self.fake
            .items()
            .into_iter()
            .filter(|i| i.stub_of.is_some())
            .collect()
    }
}

#[gpui_kit::test]
fn ai_reply_drafts_a_stub_with_a_disclosed_scope(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(FakeProvider::replying(&["Trust compounds, too."])));
    e.open_reading(RUE_TRUST);
    let current = e
        .fake
        .reading()
        .into_iter()
        .find(|r| r.remote_id == RUE_TRUST)
        .unwrap();
    assert!(e.view.read_with(e.cx, |v, _| {
        v.pill_model().unwrap().actions.contains(&"AI reply")
    }));
    e.view.update_in(e.cx, |v, window, cx| {
        v.reading_action_for_test("AI reply", window, cx)
    });
    e.wait_idle();

    let stubs = e.stubs();
    assert_eq!(stubs.len(), 1);
    let stub = &stubs[0];
    assert_eq!(stub.stub_of.as_ref().unwrap().id, RUE_TRUST);
    assert_eq!(stub.stub_of.as_ref().unwrap().version, current.version);
    assert_eq!(
        stub.status,
        blyg_core::Status::Draft,
        "reviewed, not published"
    );
    assert_eq!(stub.version, 0);
    let text = e.text();
    assert!(text.starts_with(&format!("![[{RUE_TRUST}]]\n\n")), "{text}");
    assert!(text.contains("[=]Trust compounds, too.[/TK]"), "{text}");
    // The post it answers is the source it names.
    assert!(
        text.contains(&format!("[TK]impyrt fake-model-1 ![[{RUE_TRUST}]][=]")),
        "{text}"
    );
    assert_eq!(stub.content_md, text);
    assert_eq!(
        e.view
            .read_with(e.cx, |v, _| v.current.as_ref().map(|c| c.local_id.clone())),
        Some(stub.local_id.clone()),
        "the stub is open for review"
    );
    // Provenance for the generated scope.
    let (_, scopes) = e.fake.tracked_tk_provenance(&stub.local_id).unwrap();
    assert_eq!(scopes.len(), 1);
    assert_eq!(scopes[0].as_ref().unwrap().model, "fake-model-1");
    assert!(e.toast().starts_with("Reply drafted"), "{}", e.toast());
}

#[gpui_kit::test]
fn ai_reply_is_never_offered_on_a_pinned_version(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(FakeProvider::replying(&["x"])));
    e.open_reading(RUE_TRUST);
    // Step back to the pinned v3.
    e.cx.simulate_keystrokes("left");
    e.settle();
    let actions = e
        .view
        .read_with(e.cx, |v, _| v.pill_model().unwrap().actions);
    assert!(actions.contains(&"Fork this pin"), "{actions:?}");
    assert!(!actions.contains(&"AI reply"), "{actions:?}");
    // Even if asked directly, nothing happens on a pinned view.
    e.view.update_in(e.cx, |v, window, cx| {
        v.reading_action_for_test("AI reply", window, cx)
    });
    e.cx.run_until_parked();
    assert!(e.stubs().is_empty());
    assert!(e.view.read_with(e.cx, |v, _| v.ai.job.is_none()));
}

#[gpui_kit::test]
fn the_palette_reply_row_follows_the_open_reading_item(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(FakeProvider::replying(&["Agreed, mostly."])));
    e.open_with("Notes on trust.");
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.cx.run_until_parked();
    let reply_enabled = |e: &mut Env| {
        e.view.read_with(e.cx, |v, _| match &v.ai.overlay {
            Some(Overlay::Palette { entries, .. }) => entries
                .iter()
                .find(|x| x.action == crate::ai::palette::Action::Reply)
                .unwrap()
                .enabled(),
            _ => panic!("no palette"),
        })
    };
    assert!(!reply_enabled(&mut e), "nothing open in Reading yet");
    e.cx.simulate_keystrokes("escape");
    e.cx.run_until_parked();

    e.open_reading(RUE_TRUST);
    // Back to the draft, ⌃⌘G: the row is on now.
    e.view.update_in(e.cx, |v, window, cx| {
        v.show_view(crate::app::reading::View::Posts, window, cx);
        v.open(&LocalId(DRAFT.into()), window, cx);
    });
    e.cx.run_until_parked();
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.cx.run_until_parked();
    assert!(reply_enabled(&mut e));
    e.cx.simulate_keystrokes("6"); // Reply to a reading item
    e.wait_idle();
    let stubs = e.stubs();
    assert_eq!(stubs.len(), 1);
    assert!(
        stubs[0].content_md.contains("[=]Agreed, mostly.[/TK]"),
        "{}",
        stubs[0].content_md
    );
}

// --- studio 0.71 --- ⌃⌘G on the blyg: a link it can't read stops it at a
// checkpoint (the fake blyg can't read a `.invalid` host), and what it read
// is listed.

/// The blyg's own generation, as ⌃⌘G picks it.
fn on_blyg() -> FakeProvider {
    FakeProvider {
        kind: blyg_ai::ProviderKind::BlygServer,
        ..FakeProvider::replying(&["never asked"])
    }
}

const UNREAD: &str = "Fog. [TK]sum up https://gone.invalid/a and https://news.example.com/b[/TK]";

impl Env<'_> {
    /// The draft holds `text` on the blyg too, the caret inside its gap.
    fn on_the_blyg(&mut self, text: &str) {
        self.open_with(text);
        self.view.update_in(self.cx, |v, _, cx| {
            v.editor
                .update(cx, |s, cx| s.set_selected_range(10..10, cx));
        });
        let fake = self.fake.clone();
        let want = text.to_string();
        crate::test_wait::until(self.cx, "the draft to reach the blyg", move |cx| {
            cx.executor().advance_clock(Duration::from_secs(2));
            cx.run_until_parked();
            fake.item(&LocalId(DRAFT.into()))
                .is_some_and(|i| !i.pending_sync && i.content_md == want)
        });
    }

    fn checkpoint(&mut self) -> Option<(String, bool, Vec<String>)> {
        self.view.read_with(self.cx, |v, _| {
            v.sheet
                .get::<super::checkpoint::TkCheckpointSheet>()
                .map(|s| {
                    (
                        super::checkpoint::heading(&s.checkpoint),
                        s.details,
                        s.checkpoint.failed.iter().map(|f| f.link.clone()).collect(),
                    )
                })
        })
    }

    fn click(&mut self, selector: &'static str) {
        let at = crate::test_wait::still(self.cx, selector);
        self.cx
            .simulate_click(at.center(), gpui_kit::Modifiers::none());
        self.cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn a_link_the_blyg_cant_read_stops_at_the_checkpoint_and_esc_keeps_the_draft(
    cx: &mut TestAppContext,
) {
    let mut e = setup(cx, Some(on_blyg()));
    e.on_the_blyg(UNREAD);
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.wait("the checkpoint", |v| {
        v.sheet.is::<super::checkpoint::TkCheckpointSheet>()
    });
    let (heading, details, failed) = e.checkpoint().unwrap();
    assert_eq!(
        heading,
        "1 of 2 links in this TK could not be read. Generate anyway?"
    );
    assert_eq!(failed, vec!["https://gone.invalid/a".to_string()]);
    // The keys are shown, and with one failure Details is open already.
    assert!(e.cx.debug_bounds("tk-checkpoint-generate").is_some());
    assert!(e.cx.debug_bounds("tk-checkpoint-cancel").is_some());
    assert!(e.cx.debug_bounds("tk-checkpoint-details-key").is_some());
    assert!(details, "Details opens by itself for a few failures");
    assert!(e.cx.debug_bounds("tk-checkpoint-failed-0").is_some());
    // d hides it and shows it again; so does a click.
    e.cx.simulate_keystrokes("d");
    e.cx.run_until_parked();
    assert!(!e.checkpoint().unwrap().1, "d closed Details");
    assert!(e.cx.debug_bounds("tk-checkpoint-failed-0").is_none());
    e.click("tk-checkpoint-details");
    assert!(e.checkpoint().unwrap().1, "Details opened");
    assert!(e.cx.debug_bounds("tk-checkpoint-failed-0").is_some());
    // esc: nothing generated, nothing changed, and it says what to do.
    e.cx.simulate_keystrokes("escape");
    e.cx.run_until_parked();
    assert!(e.checkpoint().is_none(), "the sheet closed");
    let toast = e.toast();
    assert!(
        toast.starts_with("Nothing was generated | Remove or replace the link"),
        "{toast}"
    );
    assert_eq!(e.text(), UNREAD);
    assert_eq!(
        e.fake.item(&LocalId(DRAFT.into())).unwrap().content_md,
        UNREAD,
        "the blyg saved nothing"
    );
    assert!(e.tracked().is_none(), "no provenance");
}

#[gpui_kit::test]
fn enter_generates_anyway_and_lists_what_it_read(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(on_blyg()));
    e.on_the_blyg(UNREAD);
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.wait("the checkpoint", |v| {
        v.sheet.is::<super::checkpoint::TkCheckpointSheet>()
    });
    e.cx.simulate_keystrokes("enter");
    e.wait("the text the blyg generated", |v| {
        v.ai.job.is_none() && !v.sheet.is_open()
    });
    assert_eq!(
        e.toast(),
        "Generated on your blyg | Your blyg noted what it read"
    );
    let view = e.view.clone();
    crate::test_wait::until(e.cx, "the spliced text in the editor", move |cx| {
        cx.run_until_parked();
        view.read_with(cx, |v, cx| {
            v.editor
                .read(cx)
                .value()
                .contains("[=]A line the fake blyg wrote.[/TK]")
        })
    });
    // The page it read is recorded with the scope, and listed.
    let (_, scopes) = e.tracked().expect("the blyg's provenance");
    let p = scopes[0].as_ref().expect("the scope's");
    assert_eq!(p.pages.len(), 1);
    assert_eq!(p.pages[0].url, "https://news.example.com/b");
    let read = e.view.read_with(e.cx, |v, cx| v.tk_read(cx));
    assert_eq!(read.len(), 1, "{read:?}");
    let (scope, entries) = &read[0];
    assert_eq!(*scope, 0);
    // The page's site is its host: said once, as its address.
    assert_eq!(entries[0].what, "read");
    assert_eq!(
        entries[0].url.as_deref(),
        Some("https://news.example.com/b")
    );
    assert!(!entries[0].tells, "a web page tells no one");
    // The publish sheet shows it before anything is sent.
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-enter"));
    e.cx.run_until_parked();
    assert!(
        e.cx.debug_bounds("tk-read").is_some(),
        "listed in the sheet"
    );
    assert!(e.cx.debug_bounds("tk-read-0-0").is_some());
}

/// Burrow's own provider reads a gap's links too (`hydrate_tests.rs`);
/// a gap with none goes straight to the model, as it always did.
#[gpui_kit::test]
fn a_local_provider_with_no_links_reads_nothing(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(FakeProvider::replying(&["Grey all day."])));
    e.on_the_blyg("Fog. [TK]sum up the weather[/TK]");
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.wait_idle();
    assert!(e.checkpoint().is_none());
    assert!(e.text().contains("[=]Grey all day.[/TK]"), "{}", e.text());
    let (_, scopes) = e.tracked().expect("tracked");
    let p = scopes[0].as_ref().unwrap();
    assert_eq!(p.model, "fake-model-1");
    assert!(p.pages.is_empty(), "no links, no pages");
}

/// What generation read is listed up to 50 entries, then how many more:
/// the blyg's own generate decides how many pages a scope read.
#[gpui_kit::test]
fn a_long_list_of_what_generation_read_shows_the_first_fifty(cx: &mut TestAppContext) {
    let mut e = setup(cx, None);
    let text = "[TK]sum up the news[=]A summary.[/TK]";
    e.open_with(text);
    let pages: Vec<serde_json::Value> = (0..60)
        .map(|i| {
            let url = format!("https://news.example.com/{i}");
            serde_json::json!({ "url": url, "cited": { "source": "News", "url": url, "retrieved": "2030-01-01" } })
        })
        .collect();
    let scope: blyg_core::ScopeProvenance =
        serde_json::from_value(serde_json::json!({ "model": "m", "sources": pages })).unwrap();
    e.fake
        .save_with_provenance(&LocalId(DRAFT.into()), text, &[Some(scope)])
        .unwrap();
    e.cx.run_until_parked();
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-enter"));
    e.cx.run_until_parked();
    assert!(e.cx.debug_bounds("tk-read-0-49").is_some(), "the 50th");
    assert!(e.cx.debug_bounds("tk-read-0-50").is_none(), "no 51st");
    assert!(e.cx.debug_bounds("tk-read-more").is_some(), "+10 more");
}

// --- studio 0.71 --- typing while the blyg generates: the editor stays
// live for the seconds a model takes.

const ASKED: &str = "Fog. [TK]write one line[/TK]\n\nThe end.";
const ANSWERED: &str = "Fog. [TK]write one line[=]A line.[/TK]\n\nThe end.";

/// What the editor takes after a generate on the blyg: the blyg's text when
/// nothing was typed, the two merged when a keystroke landed elsewhere in
/// the post, and nothing (a conflict, for the writer) when it landed in the
/// generated scope.
#[test]
fn server_fill_merges_a_keystroke_outside_the_scope() {
    use crate::ai::generate::server_fill;
    let theirs = || Some(ANSWERED.to_string());
    assert_eq!(
        server_fill(ASKED, ASKED, theirs()).as_deref(),
        Some(ANSWERED)
    );
    assert_eq!(server_fill(ASKED, ASKED, None), None, "pulled instead");
    assert_eq!(
        server_fill(ASKED, &format!("Grey. {ASKED}"), theirs()),
        Some(format!("Grey. {ANSWERED}")),
        "typed before the scope"
    );
    assert_eq!(
        server_fill(
            ASKED,
            &ASKED.replace("The end.", "The end, at last."),
            theirs()
        ),
        Some(ANSWERED.replace("The end.", "The end, at last.")),
        "typed after it"
    );
    assert_eq!(
        server_fill(ASKED, &ASKED.replace("one line", "two lines"), theirs()),
        None,
        "typed in the scope the blyg filled"
    );
}

impl Env<'_> {
    /// The blyg generates the draft's scope (its answer not back in the
    /// window yet) while `typed` replaces the editor's text.
    fn generate_while_typing(&mut self, typed: &str) -> blyg_core::generate::Generated {
        use blyg_core::generate::GenerateOutcome;
        self.on_the_blyg(ASKED);
        let id = LocalId(DRAFT.into());
        let Ok(GenerateOutcome::Generated(g)) = self.fake.generate_on_blyg(&id, 0, true) else {
            panic!("the fake blyg generates");
        };
        assert!(g.content_md.as_deref().is_some_and(|c| c.contains("[=]")));
        let typed = typed.to_string();
        self.view.update_in(self.cx, |v, window, cx| {
            v.splice_editor(ASKED, &typed, Some(5), window, cx)
        });
        self.cx.run_until_parked();
        g
    }

    /// The answer reaches the window (`Done::Server`, as the AI job ends).
    fn answer(&mut self, g: &blyg_core::generate::Generated) {
        let done = super::Done::Server {
            item: LocalId(DRAFT.into()),
            sent: ASKED.into(),
            content_md: g.content_md.clone(),
            revision: g.revision,
        };
        self.view.update_in(self.cx, |v, window, cx| {
            v.ai_done(done, blyg_ai::ProviderKind::BlygServer, window, cx)
        });
        self.cx.run_until_parked();
    }

    /// The draft as pushed: `want`, with nothing waiting and no conflict.
    fn pushed(&mut self, want: &str) {
        let fake = self.fake.clone();
        let w = want.to_string();
        crate::test_wait::until(self.cx, "the text pushed", move |cx| {
            cx.executor().advance_clock(Duration::from_secs(2));
            cx.run_until_parked();
            fake.item(&LocalId(DRAFT.into()))
                .is_some_and(|i| !i.pending_sync && i.content_md == w)
        });
        assert!(!self.fake.item(&LocalId(DRAFT.into())).unwrap().conflict);
    }
}

/// A word typed at the top of the post while the blyg generates ends as the
/// generated text with the word, in the editor and in the copy that is
/// pushed, with no conflict. Before 0.28.0's fix the editor was reloaded
/// with the typed text alone, and its push (at the revision before the
/// generate) came back as a conflict sheet.
#[gpui_kit::test]
fn a_word_typed_while_the_blyg_generates_is_kept_with_its_text(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(on_blyg()));
    let g = e.generate_while_typing(&format!("Grey. {ASKED}"));
    e.answer(&g);
    let want = format!("Grey. {}", g.content_md.clone().unwrap());
    assert_eq!(e.text(), want, "the editor holds both");
    assert!(
        e.view.read_with(e.cx, |v, _| !v.sheet.is_open()),
        "no conflict sheet"
    );
    let toast = e.toast();
    assert!(toast.starts_with("Generated on your blyg |"), "{toast}");
    e.pushed(&want);
}

/// A post left while the blyg generated gets the merge too: the generated
/// text with the word typed before leaving, kept and pushed. Before the fix
/// only an open post was merged, and a left one ended in a conflict.
#[gpui_kit::test]
fn a_post_left_while_the_blyg_generates_is_merged_too(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(on_blyg()));
    let g = e.generate_while_typing(&format!("Grey. {ASKED}"));
    // Leave it for the next post in the list.
    e.cx.simulate_keystrokes("escape");
    e.cx.run_until_parked();
    e.cx.simulate_keystrokes("down");
    e.cx.run_until_parked();
    let open = e.view.read_with(e.cx, |v, _| {
        v.current.as_ref().map(|c| c.local_id.0.clone())
    });
    assert_ne!(open.as_deref(), Some(DRAFT), "the draft was left");
    let elsewhere = e.text();
    e.answer(&g);
    assert_eq!(e.text(), elsewhere, "the open post is untouched");
    e.pushed(&format!("Grey. {}", g.content_md.clone().unwrap()));
}

/// A keystroke in the scope the blyg filled can't be merged: the toast says
/// so in plain words, the typed text stays, and the conflict comes (both
/// texts kept).
#[gpui_kit::test]
fn an_edit_in_the_filled_scope_says_it_overlaps(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(on_blyg()));
    let typed = ASKED.replace("one line", "two lines");
    let g = e.generate_while_typing(&typed);
    e.answer(&g);
    let toast = e.toast();
    assert!(
        toast.contains("Generated on your blyg") && toast.contains("your edit overlaps it"),
        "{toast}"
    );
    assert_eq!(e.text(), typed, "the typed text stays in the editor");
}

/// A post left during the generate with nothing typed: the store already
/// holds the blyg's text, which isn't an edit. The plain toast shows, with
/// no sync started and nothing waiting. Before the fix that text read as an
/// edit over the generated one, and the toast said it overlapped.
#[gpui_kit::test]
fn a_post_left_untouched_while_the_blyg_generates_says_nothing_overlaps(cx: &mut TestAppContext) {
    use blyg_core::generate::GenerateOutcome;
    let mut e = setup(cx, Some(on_blyg()));
    e.on_the_blyg(ASKED);
    let Ok(GenerateOutcome::Generated(g)) =
        e.fake.generate_on_blyg(&LocalId(DRAFT.into()), 0, true)
    else {
        panic!("the fake blyg generates");
    };
    e.cx.simulate_keystrokes("escape");
    e.cx.run_until_parked();
    e.cx.simulate_keystrokes("down");
    e.cx.run_until_parked();
    let answer = g.content_md.clone().unwrap();
    assert_eq!(
        e.fake.item(&LocalId(DRAFT.into())).unwrap().content_md,
        answer,
        "the store holds the blyg's text"
    );
    e.answer(&g);
    assert_eq!(
        e.toast(),
        "Generated on your blyg | Your blyg noted what it read"
    );
    let it = e.fake.item(&LocalId(DRAFT.into())).unwrap();
    assert!(!it.pending_sync && !it.conflict, "nothing to push: {it:?}");
}

/// The merge reads a text that already is the blyg's answer as no edit.
#[test]
fn server_fill_takes_the_answer_already_held() {
    use crate::ai::generate::server_fill;
    assert_eq!(
        server_fill(ASKED, ANSWERED, Some(ANSWERED.into())).as_deref(),
        Some(ANSWERED)
    );
}

// --- studio 0.71 user testing ---

/// Finding 3: ⏎ while another AI job runs did nothing. The sheet stays,
/// and a toast says why.
#[gpui_kit::test]
fn enter_while_another_ai_job_runs_keeps_the_checkpoint_and_says_why(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(on_blyg()));
    e.on_the_blyg(UNREAD);
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.wait("the checkpoint", |v| {
        v.sheet.is::<super::checkpoint::TkCheckpointSheet>()
    });
    e.view.update(e.cx, |v, _| {
        v.ai.job = Some(super::Job {
            id: 999,
            provider: blyg_ai::ProviderKind::BlygServer,
            cancel: Default::default(),
            verb: "generating",
        })
    });
    e.cx.simulate_keystrokes("enter");
    e.cx.run_until_parked();
    assert!(e.checkpoint().is_some(), "the sheet stays");
    assert_eq!(
        e.toast(),
        crate::keymap::hint("Another AI job is still running | When it's done, press ⏎ again")
    );
    e.view.update(e.cx, |v, _| v.ai.job = None);
}

/// Sixty pages read, in a 720 px window.
fn a_long_list(cx: &mut TestAppContext) -> Env<'_> {
    let mut e = setup(cx, None);
    e.cx.simulate_resize(gpui_kit::size(gpui_kit::px(1100.), gpui_kit::px(720.)));
    let text = "[TK]sum up the news[=]A summary.[/TK]";
    e.open_with(text);
    let pages: Vec<serde_json::Value> = (0..60)
        .map(|i| {
            let url = format!("https://site{i}.example.org/harbour/tides/{i}");
            serde_json::json!({ "url": url, "cited": { "url": url, "retrieved": "2030-01-01" } })
        })
        .collect();
    let scope: blyg_core::ScopeProvenance =
        serde_json::from_value(serde_json::json!({ "model": "m", "sources": pages })).unwrap();
    e.fake
        .save_with_provenance(&LocalId(DRAFT.into()), text, &[Some(scope)])
        .unwrap();
    e.cx.run_until_parked();
    e
}

fn window_h(e: &mut Env) -> f32 {
    e.cx.update(|window, _| f32::from(window.viewport_size().height))
}

/// The BLOCKER: fourteen or more entries pushed the note field and the
/// keys off the window. The list scrolls inside a fixed height now.
#[gpui_kit::test]
fn a_long_list_scrolls_and_the_publish_keys_stay_on_screen(cx: &mut TestAppContext) {
    let mut e = a_long_list(cx);
    e.cx.simulate_keystrokes(&crate::keymap::keys("cmd-enter"));
    e.cx.run_until_parked();
    let list = e.cx.debug_bounds("tk-read-list").expect("the list");
    assert!(
        f32::from(list.size.height) <= super::checkpoint::READ_LIST_MAX_H + 0.5,
        "{list:?}"
    );
    let keys = e.cx.debug_bounds("publish-keys").expect("the keys");
    let h = window_h(&mut e);
    assert!(f32::from(keys.bottom()) <= h, "{keys:?} in {h}");
    assert!(e.cx.debug_bounds("tk-read-tells-no-one").is_some());
}

/// Any tall sheet stops short of the window's bottom and scrolls.
#[gpui_kit::test]
fn a_tall_sheet_stops_short_of_the_window_bottom(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(on_blyg()));
    e.cx.simulate_resize(gpui_kit::size(gpui_kit::px(1100.), gpui_kit::px(600.)));
    e.open_with(UNREAD);
    let failed = (0..40)
        .map(|i| blyg_core::generate::UnreadLink {
            link: format!("https://gone{i}.invalid/a"),
            reason: "HTTP 404".into(),
        })
        .collect();
    let checkpoint = blyg_core::generate::Checkpoint {
        read: 0,
        total: 40,
        failed,
    };
    e.view.update_in(e.cx, |v, window, cx| {
        v.tk_checkpoint_open(
            LocalId(DRAFT.into()),
            0,
            blyg_ai::ProviderKind::BlygServer,
            checkpoint,
            window,
            cx,
        )
    });
    e.cx.run_until_parked();
    assert!(
        !e.checkpoint().unwrap().1,
        "Details waits for a click with this many"
    );
    e.cx.simulate_keystrokes("d");
    e.cx.run_until_parked();
    assert!(e.cx.debug_bounds("tk-checkpoint-failed-39").is_some());
    let sheet = e.cx.debug_bounds("sheet").expect("the sheet");
    let h = window_h(&mut e);
    assert!(f32::from(sheet.bottom()) <= h, "{sheet:?} in {h}");
}

/// Finding 2: a post of yours that generation drew on is named by its
/// title and opens here, never by its id; one not held, by its blyg.
#[gpui_kit::test]
fn a_post_held_here_is_listed_by_its_title(cx: &mut TestAppContext) {
    let e = setup(cx, None);
    let own = e
        .fake
        .items()
        .into_iter()
        .find(|i| i.server_id.is_some() && i.local_id.0 != DRAFT)
        .expect("a published post");
    let source = |id: &str, origin: Option<&str>| blyg_core::ProvenanceSource {
        id: id.into(),
        origin: origin.map(str::to_string),
        ..Default::default()
    };
    let names = crate::ai::read::Names::new(&*e.fake, None);
    let mine = source(&own.server_id.as_ref().unwrap().0, None);
    let entry = crate::ai::read::post(&mine, names.get(&mine), true);
    let title = crate::vm::item_title(&own);
    assert_eq!(entry.what, format!("drew on your post “{title}”"));
    assert_eq!(
        entry.link.as_ref().map(|(_, o)| o.clone()),
        Some(crate::ai::read::Open::Own(own.local_id.clone()))
    );
    let far = source("01kunheld", Some("https://kit.blyg.example.com"));
    assert_eq!(names.get(&far), None);
    let entry = crate::ai::read::post(&far, None, true);
    assert_eq!(entry.what, "drew on a post on kit.blyg.example.com");
}

/// HIG 01 O3: with Reduce Motion on, a running job's dot holds still
/// instead of breathing (`app/reduce_motion_sites_tests.rs`).
#[gpui_kit::test]
fn a_running_jobs_dot_holds_still_under_reduce_motion(cx: &mut TestAppContext) {
    let e = setup(cx, None);
    crate::app::chrome::reduce_motion_sites_tests::cuts("ai-pulse", &e.view, e.cx, |view, cx| {
        view.update(cx, |v, cx| {
            v.ai.job = Some(super::Job {
                id: 999,
                provider: blyg_ai::ProviderKind::BlygServer,
                cancel: Default::default(),
                verb: "generating",
            });
            cx.notify();
        })
    });
    e.view.update(e.cx, |v, _| v.ai.job = None);
}

#[cfg(debug_assertions)]
use crate::a11y_support_tests::*;

/// ⌃⌘G's palette is a modal dialog; its helpers a list whose first row is
/// the cursor, each said with its place in the list.
#[cfg(debug_assertions)]
#[gpui_kit::test]
fn the_ai_palette_is_a_dialog_with_a_cursor_row(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(FakeProvider::replying(&["Fog."])));
    e.open_with("The harbour was quiet.");
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.cx.run_until_parked();
    let t = ax_tree(e.cx);
    let d = ax(&t, "ai.sheet");
    assert_eq!(d["role"], "Dialog");
    assert_eq!(d["label"], "AI helpers");
    assert_eq!(ax(&t, "ai.palette-list")["role"], "ListBox");
    let first = ax(&t, ("ai.palette-row", 0usize));
    assert_eq!(first["role"], "ListBoxOption");
    assert_eq!(first["selected"], true);
    assert_eq!(first["position_in_set"], 1);
    let n = first["size_of_set"].as_u64().expect("a set size");
    assert!(n >= 3, "{first}");
    let second = ax(&t, ("ai.palette-row", 1usize));
    assert_ne!(second["selected"], true);
    assert!(
        second["label"].as_str().is_some_and(|l| !l.is_empty()),
        "{second}"
    );
    assert_eq!(
        t["active_descendant_focus"].as_str(),
        ax_key(&t, ("ai.palette-row", 0usize)).as_deref(),
        "the cursor row"
    );
}

/// Settings › AI holds the keyboard on a named group inside its dialog (so
/// the accessibility focus stays in it); the key fields are named and a
/// key typed in one is never read out.
#[cfg(debug_assertions)]
#[gpui_kit::test]
fn ai_settings_hold_focus_in_a_named_group(cx: &mut TestAppContext) {
    let e = setup(cx, None);
    e.view
        .update_in(e.cx, |v, window, cx| v.ai_open_settings(window, cx));
    e.cx.run_until_parked();
    let key = e.view.read_with(e.cx, |v, _| match &v.ai.overlay {
        Some(Overlay::Settings(s)) => s.anthropic_key.clone(),
        _ => panic!("no settings"),
    });
    e.view.update_in(e.cx, |_, window, cx| {
        key.update(cx, |s, cx| s.set_value(SECRET, window, cx))
    });
    let t = ax_tree(e.cx);
    assert_eq!(ax(&t, "ai.sheet")["label"], "Settings, AI");
    let g = ax(&t, "ai.settings");
    assert_eq!(g["role"], "Group");
    assert_ne!(g["label"], "Settings, AI", "not the dialog's name again");
    let fields = ax_with_role(&t, "TextInput");
    assert!(
        fields
            .iter()
            .any(|(_, a)| a["label"] == "Anthropic API key"),
        "{fields:?}"
    );
    assert!(!t.to_string().contains(SECRET), "the key leaked");
}

/// The checkpoint's question is the dialog's title, said once (HIG 01:A4).
#[cfg(debug_assertions)]
#[gpui_kit::test]
fn the_checkpoint_says_its_question_once(cx: &mut TestAppContext) {
    let mut e = setup(cx, Some(on_blyg()));
    e.on_the_blyg(UNREAD);
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.wait("the checkpoint", |v| {
        v.sheet.is::<super::checkpoint::TkCheckpointSheet>()
    });
    let (heading, _, _) = e.checkpoint().unwrap();
    ax_sheet_titled_once(&ax_tree(e.cx), &heading);
}

/// HIG 01:A7: an AI helper that writes at the caret without a toast says
/// it's done, once and politely; one with a toast is said by the toast.
#[gpui_kit::test]
fn a_helper_done_is_said_once(cx: &mut TestAppContext) {
    use crate::a11y::announce_tests::{Recorder, polite};
    let mut e = setup(
        cx,
        Some(FakeProvider::replying(&["And then the fog lifted."])),
    );
    e.open_with("The harbour was quiet.");
    let r = e.cx.update(|_, cx| Recorder::install(cx));
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.cx.run_until_parked();
    e.cx.simulate_keystrokes("3"); // continue this thought
    e.wait_idle();
    crate::test_wait::settle(e.cx);
    assert_eq!(r.said(), [polite("Continued with fake-model-1")]);
    // A gap filled: its toast is what's said.
    r.clear();
    e.view.update_in(e.cx, |v, window, cx| {
        let old = v.editor.read(cx).value().to_string();
        let tk = "[TK]write something[/TK]";
        v.splice_editor(&old, tk, Some(6), window, cx); // inside the scope
    });
    e.cx.simulate_keystrokes(&crate::keymap::keys("ctrl-cmd-g"));
    e.wait_idle();
    crate::test_wait::settle(e.cx);
    let said = r.said();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].text.starts_with("Generated with fake-model-1"),
        "{said:?}"
    );
}

/// A name in generated text the blyg couldn't resolve is a quiet note in
/// the status bar, never a refusal: the text is saved as written.
#[gpui_kit::test]
fn an_unresolved_source_is_a_quiet_note(cx: &mut TestAppContext) {
    let mut e = setup(cx, None);
    let text = "Fog. [TK]impyrt m ![[0000000000000000000000zzzz]][=]Grey.[/TK]";
    e.open_with(text);
    assert!(
        e.view
            .read_with(e.cx, |v, _| v.render_ai_unresolved().is_none())
    );
    e.fake
        .set_unresolved_sources(&LocalId(DRAFT.into()), &["0000000000000000000000zzzz"]);
    assert!(
        e.view
            .read_with(e.cx, |v, _| v.render_ai_unresolved().is_some())
    );
    assert_eq!(e.text(), text, "nothing was changed or refused");
}
