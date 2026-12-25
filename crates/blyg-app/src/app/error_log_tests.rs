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

// ---------------------------------------------------------------- 0.38 user test

/// I6: every shape a secret or a name takes in a message is hidden, and
/// the words around it stay. (message, what the log keeps.)
const REDACTED: &[(&str, &str)] = &[
    // JSON: a token, any `…_token`, `…key`, `secret` or `password`.
    (
        r#"401 {"token":"blyg_abc123secret","error":"bad"}"#,
        r#"401 {"token":"[hidden]","error":"bad"}"#,
    ),
    (
        r#"{"refresh_token": "r1x", "apikey":"k9", "client_secret":"s2", "password":"p3", "ok":"fine"}"#,
        r#"{"refresh_token": "[hidden]", "apikey":"[hidden]", "client_secret":"[hidden]", "password":"[hidden]", "ok":"fine"}"#,
    ),
    // An Authorization header, whatever its scheme.
    (
        "Authorization: Token abc123secret",
        "Authorization: Token [hidden]",
    ),
    (
        "authorization: Basic dXNlcjpwYXNz",
        "authorization: Basic [hidden]",
    ),
    // `key: value` and `key = value`, with spaces round the separator.
    ("refresh_token: abc123", "refresh_token: [hidden]"),
    ("api_key = abc", "api_key = [hidden]"),
    ("x-api-key: abc", "x-api-key: [hidden]"),
    ("client_secret=abc", "client_secret=[hidden]"),
    // Bearer, or Token, after any whitespace.
    ("Bearer\tabc", "Bearer\t[hidden]"),
    ("BEARER abc", "BEARER [hidden]"),
    ("bearer   abc.def", "bearer   [hidden]"),
    (
        "access token abc123secret rejected",
        "access token [hidden] rejected",
    ),
    // A token named in words, with no token after it, stays as written.
    (
        "Couldn't refresh the token because the blyg is offline",
        "Couldn't refresh the token because the blyg is offline",
    ),
    // A bare "key:" in a sentence isn't a secret's name.
    (
        "Couldn't save the key: HTTP 500",
        "Couldn't save the key: HTTP 500",
    ),
    // Session cookies.
    (
        "cookie blyg_session=abc123secret; Path=/",
        "cookie blyg_session=[hidden]; Path=/",
    ),
    (
        "Set-Cookie: sessionid=xyz",
        "Set-Cookie: sessionid=[hidden]",
    ),
    // URLs: a fragment's token, an OAuth code (the state isn't secret).
    (
        "https://blyg.example.com/x#access_token=abc123",
        "https://blyg.example.com/x#access_token=[hidden]",
    ),
    (
        "https://blyg.example.com/oauth/callback?code=abc&state=xyz",
        "https://blyg.example.com/oauth/callback?code=[hidden]&state=xyz",
    ),
    // A home folder ends at the next separator, spaces and all.
    (
        "can't open /Users/x Doe/Documents/x.png",
        "can't open ~/Documents/x.png",
    ),
    (
        "can't open /home/someone/y and /Users/x/z",
        "can't open ~/y and ~/z",
    ),
    (
        r"can't open C:\Users\someone Else\AppData\x",
        r"can't open ~\AppData\x",
    ),
    ("file:///Users/x/a.png", "file://~/a.png"),
];

#[test]
fn every_shape_of_a_secret_or_a_home_folder_is_hidden() {
    for (message, kept) in REDACTED {
        assert_eq!(redact(message), *kept, "{message:?}");
    }
}

/// 0.39 user test: one policy for file names. An attach refusal and a
/// file that couldn't be read both keep the file's name (it's what the
/// error is about), never its folder: a path that reaches the log loses
/// its home folder.
#[test]
fn an_attach_refusal_keeps_the_files_name_but_not_its_folder() {
    let why = [
        super::attach::refusal(std::path::Path::new("/tmp/Résumé of Lin.pdf")).unwrap(),
        super::attach::quicktime_refusal(std::path::Path::new("/tmp/beach walk.mov"), b"x")
            .unwrap(),
        super::attach::quicktime_refusal(std::path::Path::new("/tmp/Lin at the lake.mov"), &hevc())
            .unwrap(),
        "Couldn't read /Users/x Doe/Movies/IMG_0004.MOV: Permission denied".to_string(),
    ]
    .join(" ");
    let mut log = ErrorLog::default();
    log.note_toast(&format!("Can't attach that · {why}"), 0);
    let kept = &log.entries()[0].message;
    assert!(
        kept.starts_with("Can't attach that · Résumé of Lin.pdf can't be attached (.pdf)"),
        "{kept}"
    );
    assert!(
        kept.contains("beach walk.mov is a QuickTime file whose video"),
        "{kept}"
    );
    assert!(kept.contains("Lin at the lake.mov is HEVC"), "{kept}");
    assert!(
        kept.contains("Couldn't read ~/Movies/IMG_0004.MOV"),
        "{kept}"
    );
    assert!(!kept.contains("x Doe"), "{kept}");
}

/// 0.39 user test: the shapes the 0.38 list missed. (message, kept.)
const MORE_REDACTED: &[(&str, &str)] = &[
    // A URL's userinfo, a password or not.
    (
        "GET https://owner:pw@blyg.example.com/api/x failed",
        "GET https://[hidden]@blyg.example.com/api/x failed",
    ),
    (
        "fetch http://Zqowner@blyg.example.com/ failed",
        "fetch http://[hidden]@blyg.example.com/ failed",
    ),
    // A quoted value after "token", whatever it looks like.
    ("invalid token 'tk_live_ABC'", "invalid token '[hidden]'"),
    (
        r#"invalid token "tk_live_ABC""#,
        r#"invalid token "[hidden]""#,
    ),
    // The owner header the reference Worker reads.
    ("x-blyg-owner: 9f86d081884c7d65", "x-blyg-owner: [hidden]"),
    (
        r#"{"x-blyg-owner":"9f86d08"}"#,
        r#"{"x-blyg-owner":"[hidden]"}"#,
    ),
    // A home folder at the end of the message, spaces and all.
    ("can't open /Users/x Doe", "can't open ~"),
    // A home folder on another volume reads as one.
    (
        "can't open /Volumes/Backup Disk/Users/x/Movies/a.mov",
        "can't open ~/Movies/a.mov",
    ),
];

#[test]
fn the_shapes_the_last_list_missed_are_hidden() {
    for (message, kept) in MORE_REDACTED {
        assert_eq!(redact(message), *kept, "{message:?}");
    }
}

/// The real home folder is `~` wherever it is, however it's named.
#[test]
fn the_real_home_folder_is_hidden_outright() {
    let Some(home) = blyg_core::config::paths::home_var() else {
        return;
    };
    let home = home.to_string_lossy().into_owned();
    let kept = redact(&format!("can't open {home}/Movies/a.mov and {home}"));
    assert_eq!(kept, "can't open ~/Movies/a.mov and ~");
}

/// The real home folder is matched where it ends: another folder whose
/// name starts the same is left to the general rule.
#[test]
fn the_real_home_folder_is_matched_whole() {
    assert_eq!(
        super::error_log::own_home("a /srv/x/b, /srv/xavier/c and /srv/x", Some("/srv/x")),
        "a ~/b, /srv/xavier/c and ~"
    );
}

/// Each entry carries the build that met it (the studio's `build`,
/// `error-log.ts:38`), and the copy says it.
#[test]
fn each_entry_names_the_build_that_met_it() {
    let mut log = ErrorLog::default();
    log.record(Source::Toast, "Couldn't save: HTTP 500", 0);
    let build = env!("CARGO_PKG_VERSION");
    assert_eq!(log.entries()[0].build, build);
    let text = diagnostics(log.entries(), &[]);
    assert!(
        text.contains(&format!("shown as a message · Burrow {build}")),
        "{text}"
    );
}

/// An HEVC QuickTime file: its one video track's sample entry is `hvc1`.
fn hevc() -> Vec<u8> {
    let bx = |kind: &[u8; 4], body: &[u8]| {
        let mut b = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        b.extend_from_slice(kind);
        b.extend_from_slice(body);
        b
    };
    let mut hdlr = vec![0u8; 8];
    hdlr.extend_from_slice(b"vide");
    hdlr.extend_from_slice(&[0u8; 12]);
    let mut stsd = vec![0, 0, 0, 0, 0, 0, 0, 1];
    stsd.extend_from_slice(&bx(b"hvc1", &[0u8; 8]));
    let minf = bx(b"minf", &bx(b"stbl", &bx(b"stsd", &stsd)));
    let mdia = bx(b"mdia", &[bx(b"hdlr", &hdlr), minf].concat());
    [
        bx(b"ftyp", b"qt  \0\0\0\0qt  "),
        bx(b"moov", &bx(b"trak", &mdia)),
    ]
    .concat()
}

proptest::proptest! {
    /// I6: a secret in any of the shapes is never kept, whatever it is.
    #[test]
    fn no_secret_survives_in_any_shape(secret in "Zq9[A-Za-z0-9]{3,20}") {
        let shapes = [
            format!(r#"{{"token":"{secret}"}}"#),
            format!(r#"{{"session_token" : "{secret}"}}"#),
            format!(r#"{{"privatekey":"{secret}"}}"#),
            format!("Authorization: Token {secret}"),
            format!("Authorization: {secret}"),
            format!("refresh_token: {secret}"),
            format!("api_key = {secret}"),
            format!("x-api-key: {secret}"),
            format!("password={secret}&x=1"),
            format!("Bearer\t{secret}"),
            format!("bearer  {secret}"),
            format!("the token {secret} expired"),
            format!("blyg_session={secret}; Path=/"),
            format!("a_session_id={secret}"),
            format!("#access_token={secret}"),
        ];
        for s in shapes {
            let kept = redact(&s);
            proptest::prop_assert!(!kept.contains(&secret), "{s:?} kept as {kept:?}");
        }
    }

    /// I6: a home folder's name, spaces and all, never reaches the log.
    #[test]
    fn no_home_folders_name_survives(name in "Zq[A-Za-z]{1,6}( [A-Za-z]{1,6})?") {
        for s in [
            format!("/Users/{name}/Documents/x.png"),
            format!("/home/{name}/y"),
            format!(r"C:\Users\{name}\AppData\x"),
        ] {
            let kept = redact(&s);
            proptest::prop_assert!(!kept.contains(&name), "{s:?} kept as {kept:?}");
            proptest::prop_assert!(kept.starts_with('~'), "{kept:?}");
        }
    }
}

/// B3: Tab and Shift-Tab reach Copy diagnostics, Export Error Log… and
/// Clear error log, stay in the sheet, and ⏎ presses the one reached.
#[cfg(debug_assertions)]
#[gpui_kit::test]
fn tab_reaches_the_logs_buttons_and_enter_presses_them(cx: &mut TestAppContext) {
    use crate::a11y_support_tests::{ax_descendants, ax_key, ax_main_window, ax_tree};
    let (view, cx) = ax_main_window(cx);
    view.update(cx, |v, cx| {
        v.show_toast("Couldn't save: HTTP 500", None, cx)
    });
    settle(cx);
    open_log(&view, cx);
    let buttons = ["error-log.copy", "error-log.export", "error-log.clear"];
    let at = |cx: &mut VisualTestContext| {
        let t = ax_tree(cx);
        let focus = t["gpui_focus"].as_str().unwrap_or_default().to_string();
        let dialog = ax_key(&t, "sheet.dialog").expect("the sheet is a dialog");
        assert!(
            focus == dialog || ax_descendants(&t, &dialog).contains(&focus),
            "the focus left the sheet"
        );
        buttons
            .iter()
            .find(|b| ax_key(&t, **b).as_deref() == Some(focus.as_str()))
            .copied()
    };
    for key in ["tab", "shift-tab"] {
        let mut seen = Vec::new();
        for _ in 0..8 {
            cx.simulate_keystrokes(key);
            settle(cx);
            seen.extend(at(cx));
        }
        for b in buttons {
            assert!(seen.contains(&b), "{key} never reached {b}: {seen:?}");
        }
    }
    // ⏎ on Copy diagnostics copies.
    for _ in 0..8 {
        if at(cx) == Some("error-log.copy") {
            break;
        }
        cx.simulate_keystrokes("tab");
        settle(cx);
    }
    assert_eq!(at(cx), Some("error-log.copy"));
    cx.simulate_keystrokes("enter");
    settle(cx);
    let copied = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default();
    assert!(copied.contains("Couldn't save: HTTP 500"), "{copied}");
}

/// W7: Export Error Log… saves the log through the save panel, as the
/// studio's "export error log" does.
#[gpui_kit::test]
fn export_saves_the_log_to_a_file(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    view.update(cx, |v, cx| {
        v.show_toast("Couldn't save: HTTP 500", None, cx)
    });
    settle(cx);
    open_log(&view, cx);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("burrow-error-log.txt");
    let b = cx
        .debug_bounds("error-log-export")
        .expect("Export Error Log…");
    cx.simulate_click(b.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(cx.did_prompt_for_new_path(), "the save panel");
    let to = path.clone();
    cx.simulate_new_path_selection(move |_| Some(to));
    settle(cx);
    let saved = std::fs::read_to_string(&path).expect("the file");
    assert!(saved.starts_with("Burrow "), "{saved}");
    assert!(saved.contains("Couldn't save: HTTP 500"), "{saved}");
    let toast = view.read_with(cx, |v, _| v.toast.as_ref().map(|t| t.text.to_string()));
    assert_eq!(toast.as_deref(), Some("Exported the error log"));
}
