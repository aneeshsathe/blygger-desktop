//! --- parity WP12 --- Help › Error Log…: Burrow's recent errors, kept on
//! this computer only, with a button that copies them for a bug report, as
//! the studio's device error log does (blygger-studio v0.83.0, other repo:
//! blygger-studio: `src/ui/settings.tsx:1215-1294`, `src/ui/error-log.ts`).
//! The errors are the ones Burrow already shows: the sync's (core errors,
//! a refused sign-in, a failing blyg) and the toasts that say something
//! failed. Config problems are listed as they stand now.

use blyg_core::{CoreEvent, SyncStatus};
use gpui_kit::{Entity, Modifiers, TestAppContext, VisualTestContext};

use super::error_log::{
    ERROR_LOG_MAX, ErrorLog, ErrorLogSheet, ShowErrorLog, Source, diagnostics, is_error_toast,
    redact,
};
use crate::app::MainView;
use crate::app::trails_tests::setup;
use crate::hig_menu_structure_tests::{actions, tree};
use crate::menu_bar::{self, MenuState};
use crate::platform_text::Platform;
use crate::test_wait::settle_drawn as settle;

const MIN: i64 = 60_000;

#[test]
fn repeats_are_counted_and_the_newest_hundred_kept() {
    let mut log = ErrorLog::default();
    log.record(Source::Sync, "Couldn't reach the blyg", 0);
    log.record(Source::Sync, "Couldn't reach the blyg", 10_000);
    assert_eq!(
        log.entries().len(),
        1,
        "the same failure again soon is one entry"
    );
    assert_eq!(log.entries()[0].count, 2);
    assert_eq!(log.entries()[0].first_ms, 0);
    assert_eq!(log.entries()[0].at_ms, 10_000);
    log.record(Source::Sync, "Couldn't reach the blyg", 10_000 + 2 * MIN);
    assert_eq!(log.entries().len(), 2, "much later, a new entry");
    for i in 0..(ERROR_LOG_MAX as i64 + 5) {
        log.record(Source::Toast, &format!("Couldn't save: {i}"), 5 * MIN + i);
    }
    assert_eq!(log.entries().len(), ERROR_LOG_MAX);
    assert_eq!(
        log.entries()[0].message,
        format!("Couldn't save: {}", ERROR_LOG_MAX + 4),
        "newest first"
    );
    log.clear();
    assert!(log.entries().is_empty());
}

/// Nothing secret or personal is kept: a token, a password or a key in a
/// message, and the home folder in a path.
#[test]
fn tokens_and_home_paths_are_never_kept() {
    assert_eq!(
        redact("401 for Authorization: Bearer abc.DEF-123_x"),
        "401 for Authorization: Bearer [hidden]"
    );
    assert_eq!(
        redact("GET https://blyg.example.com/api/x?token=s3cret&page=2 failed"),
        "GET https://blyg.example.com/api/x?token=[hidden]&page=2 failed"
    );
    assert_eq!(
        redact("bad password=hunter2 and api_key=k1"),
        "bad password=[hidden] and api_key=[hidden]"
    );
    assert_eq!(
        redact("can't read /Users/x/.config/blygger/config"),
        "can't read ~/.config/blygger/config"
    );
    assert_eq!(
        redact(r"can't read C:\Users\someone\AppData\x"),
        r"can't read ~\AppData\x"
    );
    let mut log = ErrorLog::default();
    log.record(Source::Sync, "Bearer abcdef", 0);
    assert_eq!(log.entries()[0].message, "Bearer [hidden]");
}

#[test]
fn only_toasts_that_say_something_failed_are_errors() {
    assert!(is_error_toast("Couldn't save: HTTP 500"));
    assert!(is_error_toast("Couldn’t move it"));
    assert!(is_error_toast("Can't reach your blyg"));
    assert!(is_error_toast("The upload failed"));
    assert!(!is_error_toast("Copied [[id]]"));
    assert!(!is_error_toast("Site settings saved"));
}

/// The copy: Burrow's version and system, then each error, newest first,
/// then the config's problems; or "no logged errors".
#[test]
fn the_copy_names_the_build_and_each_error() {
    let mut log = ErrorLog::default();
    log.record(Source::Toast, "Couldn't save: HTTP 500", 0);
    log.record(Source::Sync, "Couldn't save: HTTP 500", 0);
    log.record(Source::Sync, "Your blyg signed Burrow out", MIN * 5);
    let text = diagnostics(
        log.entries(),
        &["config:12: unknown font `Comic`".to_string()],
    );
    assert!(text.starts_with("Burrow "), "{text}");
    assert!(text.contains(std::env::consts::OS), "{text}");
    assert!(text.contains("2 logged errors, newest first"), "{text}");
    let signed = text.find("Your blyg signed Burrow out").unwrap();
    let save = text.find("Couldn't save: HTTP 500").unwrap();
    assert!(signed < save, "newest first: {text}");
    assert!(text.contains("(×2, first "), "{text}");
    assert!(text.contains("Config problems"), "{text}");
    assert!(text.contains("config:12: unknown font"), "{text}");
    assert!(diagnostics(&[], &[]).contains("no logged errors"));
}

/// Help › Error Log…, after Report an Issue…, on both platforms.
#[test]
fn help_has_error_log_after_report_an_issue() {
    for p in [Platform::Mac, Platform::Windows] {
        let bar = actions(&tree(menu_bar::bar(p, &MenuState::default())));
        let at = |action: &str| bar.iter().position(|(_, a)| a == action);
        let log = at("ShowErrorLog").unwrap_or_else(|| panic!("{p:?}: no Error Log…"));
        assert_eq!(bar[log].0, "Help › Error Log…");
        assert_eq!(at("ReportIssue").map(|i| i + 1), Some(log), "{p:?}");
    }
}

fn open_log(view: &Entity<MainView>, cx: &mut VisualTestContext) {
    cx.dispatch_action(ShowErrorLog);
    settle(cx);
    assert!(view.read_with(cx, |v, _| v.sheet.is::<ErrorLogSheet>()));
}

fn messages(cx: &mut VisualTestContext) -> Vec<(Source, String)> {
    cx.update(|_, cx| {
        cx.try_global::<ErrorLog>()
            .map(|l| {
                l.entries()
                    .iter()
                    .map(|e| (e.source, e.message.clone()))
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// A toast that says something failed is logged; others aren't. The log
/// lists it, Copy diagnostics puts it on the clipboard, and Clear empties it.
#[gpui_kit::test]
fn failed_toasts_are_logged_and_copied(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    view.update(cx, |v, cx| v.show_toast("Copied [[id]]", None, cx));
    settle(cx);
    view.update(cx, |v, cx| {
        v.show_toast("Couldn't save: HTTP 500", Some("Try again".into()), cx)
    });
    settle(cx);
    settle(cx); // drawn again: still one entry
    assert_eq!(
        messages(cx),
        [(
            Source::Toast,
            "Couldn't save: HTTP 500 · Try again".to_string()
        )]
    );
    open_log(&view, cx);
    assert!(cx.debug_bounds("error-log-row-0").is_some());
    let b = cx.debug_bounds("error-log-copy").expect("Copy diagnostics");
    cx.simulate_click(b.center(), Modifiers::none());
    settle(cx);
    let copied = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default();
    assert!(copied.starts_with("Burrow "), "{copied}");
    assert!(copied.contains("Couldn't save: HTTP 500"), "{copied}");
    let b = cx.debug_bounds("error-log-clear").expect("Clear error log");
    cx.simulate_click(b.center(), Modifiers::none());
    settle(cx);
    assert!(messages(cx).is_empty());
    assert!(cx.debug_bounds("error-log-empty").is_some());
}

/// A failed toast is logged where it is shown (`show_toast_with`), not
/// when the window draws it: one replaced by the next before a frame is
/// drawn is still logged, and the next as well, each once.
#[gpui_kit::test]
fn a_toast_is_logged_when_shown_not_when_drawn(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    settle(cx);
    view.update(cx, |v, cx| {
        v.show_toast("Couldn't move it", None, cx);
        v.show_toast("Couldn't save: HTTP 500", None, cx);
        v.show_toast("Copied [[id]]", None, cx);
    });
    // Before any frame: both failures are already in the log.
    assert_eq!(
        messages(cx),
        [
            (Source::Toast, "Couldn't save: HTTP 500".to_string()),
            (Source::Toast, "Couldn't move it".to_string()),
        ]
    );
    settle(cx);
    settle(cx); // drawn, and drawn again: nothing more
    assert_eq!(messages(cx).len(), 2, "{:?}", messages(cx));
}

/// The sync's errors are logged once each: a core error (not again as the
/// toast that shows it), a sync that stops, a refused sign-in.
#[gpui_kit::test]
fn the_syncs_errors_are_logged(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    view.update_in(cx, |v, window, cx| {
        v.on_core_event(
            CoreEvent::Error("Couldn't push: HTTP 503".into()),
            window,
            cx,
        )
    });
    settle(cx);
    assert_eq!(
        messages(cx),
        [(Source::Sync, "Couldn't push: HTTP 503".to_string())]
    );
    for _ in 0..2 {
        view.update_in(cx, |v, window, cx| {
            v.on_core_event(CoreEvent::SyncStatus(SyncStatus::Error), window, cx)
        });
        settle(cx);
    }
    let m = messages(cx);
    assert_eq!(m.len(), 2, "a status repeated is one entry: {m:?}");
    assert_eq!(m[0].0, Source::Sync);
    assert!(m[0].1.starts_with("Sync stopped"), "{m:?}");
    view.update_in(cx, |v, window, cx| {
        v.on_core_event(
            CoreEvent::SyncStatus(SyncStatus::Unavailable {
                pending: 1,
                quota: false,
            }),
            window,
            cx,
        )
    });
    settle(cx);
    assert!(
        messages(cx)[0].1.contains("server error"),
        "{:?}",
        messages(cx)
    );
}
