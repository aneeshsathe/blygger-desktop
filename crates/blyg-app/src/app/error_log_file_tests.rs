//! --- error log file --- Help › Error Log… keeps its entries across a
//! relaunch, as the studio's device log does in the browser's storage
//! (blygger-studio v0.83.0, other repo: blygger-studio:
//! `src/ui/error-log.ts`): the newest [`ERROR_LOG_MAX`] in a small JSON
//! file in the app's data folder, written a moment after a change (as
//! `state.json`'s window frame is) and when the app quits. What is written
//! is what the log holds, which [`redact`](super::error_log::redact) has
//! already made safe; Clear empties the file too, and a file that can't be
//! read is set aside as an empty log.

use std::path::Path;

use gpui_kit::{Modifiers, TestAppContext, VisualTestContext};

use super::error_log::{ERROR_LOG_MAX, ErrorLog, ShowErrorLog, Source};
use super::error_log_file::{self as file, ERROR_LOG_FILE, SAVE_AFTER};
use crate::app::trails_tests::setup;
use crate::test_wait::settle_drawn as settle;

/// The entries the file in `dir` holds, as a relaunch reads them.
fn on_disk(dir: &Path) -> Vec<(Source, String)> {
    file::load(dir)
        .entries()
        .iter()
        .map(|e| (e.source, e.message.clone()))
        .collect()
}

fn in_memory(cx: &mut VisualTestContext) -> Vec<(Source, String)> {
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

fn wait_out_the_pause(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(SAVE_AFTER);
    cx.run_until_parked();
}

/// A failed toast is in the file a moment later, not at once, and a
/// relaunch (the log read from the same folder) lists it again.
#[gpui_kit::test]
fn the_log_comes_back_after_a_relaunch(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = setup(cx);
    cx.update(|_, cx| file::keep(dir.path().to_path_buf(), cx));
    view.update(cx, |v, cx| {
        v.show_toast("Couldn't save: HTTP 500", Some("Try again".into()), cx);
        v.show_toast("Couldn't move it", None, cx);
    });
    cx.run_until_parked();
    assert!(
        !dir.path().join(ERROR_LOG_FILE).exists(),
        "written once the changes pause, not on each one"
    );
    wait_out_the_pause(cx);
    let want = vec![
        (Source::Toast, "Couldn't move it".to_string()),
        (
            Source::Toast,
            "Couldn't save: HTTP 500 · Try again".to_string(),
        ),
    ];
    assert_eq!(on_disk(dir.path()), want);
    assert_eq!(cx.update(|_, cx| file::writes(cx)), 1, "one write for both");
    // A relaunch: an empty log, then the folder's read.
    cx.update(|_, cx| {
        cx.set_global(ErrorLog::default());
        file::keep(dir.path().to_path_buf(), cx);
    });
    assert_eq!(in_memory(cx), want);
}

/// Only the newest hundred are written.
#[gpui_kit::test]
fn the_file_keeps_the_newest_hundred(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = setup(cx);
    cx.update(|_, cx| file::keep(dir.path().to_path_buf(), cx));
    view.update(cx, |v, cx| {
        for i in 0..(ERROR_LOG_MAX + 20) {
            v.show_toast(format!("Couldn't save draft {i}"), None, cx);
        }
    });
    wait_out_the_pause(cx);
    let kept = on_disk(dir.path());
    assert_eq!(kept.len(), ERROR_LOG_MAX);
    assert_eq!(
        kept[0].1,
        format!("Couldn't save draft {}", ERROR_LOG_MAX + 19),
        "newest first"
    );
}

/// Clear error log empties the file as well as the list.
#[gpui_kit::test]
fn clear_empties_the_file(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = setup(cx);
    cx.update(|_, cx| file::keep(dir.path().to_path_buf(), cx));
    view.update(cx, |v, cx| {
        v.show_toast("Couldn't save: HTTP 500", None, cx)
    });
    wait_out_the_pause(cx);
    assert_eq!(on_disk(dir.path()).len(), 1);
    cx.dispatch_action(ShowErrorLog);
    settle(cx);
    let b = cx.debug_bounds("error-log-clear").expect("Clear error log");
    cx.simulate_click(b.center(), Modifiers::none());
    settle(cx);
    wait_out_the_pause(cx);
    assert!(on_disk(dir.path()).is_empty(), "the file is emptied too");
    cx.update(|_, cx| {
        cx.set_global(ErrorLog::default());
        file::keep(dir.path().to_path_buf(), cx);
    });
    assert!(in_memory(cx).is_empty(), "a relaunch lists nothing");
}

/// A file that can't be read (damaged, or from a future Burrow) is an
/// empty log, and the next error writes a good one over it.
#[gpui_kit::test]
fn an_unreadable_file_is_ignored(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(ERROR_LOG_FILE), b"{ not json \xff").unwrap();
    let (view, _, cx) = setup(cx);
    cx.update(|_, cx| file::keep(dir.path().to_path_buf(), cx));
    assert!(in_memory(cx).is_empty());
    view.update(cx, |v, cx| v.show_toast("Couldn't move it", None, cx));
    wait_out_the_pause(cx);
    assert_eq!(
        on_disk(dir.path()),
        [(Source::Toast, "Couldn't move it".to_string())]
    );
}

/// What reaches the file is redacted: a token in a message never does. A
/// hand-edited file with one in it is redacted as it's read.
#[gpui_kit::test]
fn nothing_secret_reaches_the_file(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = setup(cx);
    cx.update(|_, cx| file::keep(dir.path().to_path_buf(), cx));
    view.update(cx, |v, cx| {
        v.show_toast(
            "Couldn't sync: 401 for Authorization: Bearer Zq9secretTOKEN123",
            Some("open /Users/x/Documents/notes.md".into()),
            cx,
        )
    });
    wait_out_the_pause(cx);
    let raw = std::fs::read_to_string(dir.path().join(ERROR_LOG_FILE)).unwrap();
    assert!(!raw.contains("Zq9secretTOKEN123"), "{raw}");
    assert!(raw.contains("open ~/Documents/notes.md"), "{raw}");
    assert!(raw.contains("Bearer [hidden]"), "{raw}");

    let edited = raw.replace("[hidden]", "Zq9secretTOKEN123");
    std::fs::write(dir.path().join(ERROR_LOG_FILE), edited).unwrap();
    let back = on_disk(dir.path());
    assert!(!back[0].1.contains("Zq9secretTOKEN123"), "{back:?}");
}

/// The log as the app opens it: `main` keeps it in the data folder, and
/// a run on the sample data keeps it too (`BLYGGER_DATA_DIR` sets where).
#[test]
fn the_file_is_in_the_data_folder() {
    assert_eq!(ERROR_LOG_FILE, "error-log.json");
    assert_eq!(
        file::path(Path::new("/tmp/burrow-data")),
        Path::new("/tmp/burrow-data").join("error-log.json")
    );
}

// ---------------------------------------------------------------- 0.39 user test

/// One entry the file can't read costs that entry, not the whole log.
#[test]
fn one_bad_entry_costs_only_itself() {
    let dir = tempfile::tempdir().unwrap();
    let entry = |message: &str| {
        format!(r#"{{"source":"toast","message":"{message}","count":1,"firstMs":5,"atMs":5}}"#)
    };
    let bad = r#"{"source":"toast","message":"Couldn't B","count":"many","firstMs":5,"atMs":5}"#;
    std::fs::write(
        dir.path().join(ERROR_LOG_FILE),
        format!(
            r#"{{"entries":[{},{bad},{}]}}"#,
            entry("Couldn't A"),
            entry("Couldn't C")
        ),
    )
    .unwrap();
    let kept: Vec<String> = on_disk(dir.path()).into_iter().map(|e| e.1).collect();
    assert_eq!(kept, ["Couldn't A", "Couldn't C"]);
}

/// A file that can't be read at all is set aside as `error-log.json.bad`,
/// not written over, so nothing in it is lost.
#[gpui_kit::test]
fn an_unreadable_file_is_set_aside_not_overwritten(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let garbage = b"{ not json \xff".to_vec();
    std::fs::write(dir.path().join(ERROR_LOG_FILE), &garbage).unwrap();
    let (view, _, cx) = setup(cx);
    cx.update(|_, cx| file::keep(dir.path().to_path_buf(), cx));
    view.update(cx, |v, cx| v.show_toast("Couldn't move it", None, cx));
    wait_out_the_pause(cx);
    let aside = dir.path().join(format!("{ERROR_LOG_FILE}.bad"));
    assert_eq!(std::fs::read(&aside).ok(), Some(garbage), "set aside whole");
    assert_eq!(
        on_disk(dir.path()),
        [(Source::Toast, "Couldn't move it".to_string())]
    );
}

/// The file is the owner's alone (0600 on unix; Windows has no such mode
/// and keeps the data folder's own access).
#[gpui_kit::test]
fn the_file_is_the_owners_alone(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = setup(cx);
    cx.update(|_, cx| file::keep(dir.path().to_path_buf(), cx));
    view.update(cx, |v, cx| v.show_toast("Couldn't move it", None, cx));
    wait_out_the_pause(cx);
    let meta = std::fs::metadata(dir.path().join(ERROR_LOG_FILE)).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = meta.permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{mode:o}");
    }
    assert!(meta.is_file());
}

/// A write that fails isn't counted as one.
#[gpui_kit::test]
fn a_failed_write_is_not_counted(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    // A file where the folder should be: every write fails.
    let not_a_folder = dir.path().join("data");
    std::fs::write(&not_a_folder, b"x").unwrap();
    let (view, _, cx) = setup(cx);
    cx.update(|_, cx| file::keep(not_a_folder.clone(), cx));
    view.update(cx, |v, cx| v.show_toast("Couldn't move it", None, cx));
    wait_out_the_pause(cx);
    assert_eq!(cx.update(|_, cx| file::writes(cx)), 0);
}

/// Each saved entry names the build that met it, and a relaunch keeps it.
#[gpui_kit::test]
fn the_file_keeps_each_entrys_build(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, _, cx) = setup(cx);
    cx.update(|_, cx| file::keep(dir.path().to_path_buf(), cx));
    view.update(cx, |v, cx| v.show_toast("Couldn't move it", None, cx));
    wait_out_the_pause(cx);
    let raw = std::fs::read_to_string(dir.path().join(ERROR_LOG_FILE)).unwrap();
    let build = env!("CARGO_PKG_VERSION");
    assert!(raw.contains(&format!(r#""build": "{build}""#)), "{raw}");
    assert_eq!(file::load(dir.path()).entries()[0].build, build);
}

/// A run on the sample data (`BLYGGER_FAKE`) keeps no log in the real data
/// folder: only where `BLYGGER_DATA_DIR` sends it.
#[test]
fn the_sample_data_keeps_no_log_in_the_real_data_folder() {
    use crate::dev_flags::{DevFlags, Fake};
    let dir = Path::new("/tmp/burrow-data");
    let live = DevFlags::default();
    assert_eq!(file::kept_in(&live, dir), Some(dir.to_path_buf()));
    let fake = DevFlags {
        fake: Fake {
            on: true,
            ..Fake::default()
        },
        ..DevFlags::default()
    };
    assert_eq!(file::kept_in(&fake, dir), None);
    let fake_elsewhere = DevFlags {
        data_dir_override: true,
        ..fake
    };
    assert_eq!(file::kept_in(&fake_elsewhere, dir), Some(dir.to_path_buf()));
}
