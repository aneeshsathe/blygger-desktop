//! --- error log file --- Help › Error Log… across relaunches: the log's
//! entries (the newest [`ERROR_LOG_MAX`]) in `error-log.json` in the app's
//! data folder, as the studio keeps its device log in the browser's
//! storage (blygger-studio v0.83.0, other repo: blygger-studio:
//! `src/ui/error-log.ts`).
//!
//! - **When:** [`SAVE_AFTER`] after the log last changed (a burst of
//!   failures is one write, as `state.json`'s window frame is), and when
//!   the app quits.
//! - **What:** the entries as the log holds them. Each was made safe by
//!   [`redact`] as it was recorded, and is again as the file is read, so a
//!   hand-edited file can't bring a secret into a copy.
//! - **Clear** empties the file as well as the list.
//! - A file that can't be read (damaged, or written by a Burrow that keeps
//!   a different shape) is an empty log; the next write replaces it.
//!
//! Nothing here is sent anywhere.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{App, Global, Subscription, Task};
use serde::{Deserialize, Serialize};

use super::error_log::{ERROR_LOG_MAX, Entry, ErrorLog, Source, redact};

/// The file's name in the data folder.
pub(crate) const ERROR_LOG_FILE: &str = "error-log.json";

/// How long the log stays unchanged before it is written.
pub(crate) const SAVE_AFTER: Duration = Duration::from_millis(500);

/// The file in `data_dir`.
pub(crate) fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(ERROR_LOG_FILE)
}

/// The file's shape: the entries, newest first.
#[derive(Serialize, Deserialize)]
struct OnDisk {
    entries: Vec<Saved>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    source: SavedSource,
    message: String,
    count: u32,
    first_ms: i64,
    at_ms: i64,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum SavedSource {
    Sync,
    Toast,
}

impl From<Source> for SavedSource {
    fn from(s: Source) -> Self {
        match s {
            Source::Sync => SavedSource::Sync,
            Source::Toast => SavedSource::Toast,
        }
    }
}

impl From<SavedSource> for Source {
    fn from(s: SavedSource) -> Self {
        match s {
            SavedSource::Sync => Source::Sync,
            SavedSource::Toast => Source::Toast,
        }
    }
}

/// The log the file in `data_dir` holds: empty when there's none or it
/// can't be read. Each message is redacted again as it's read.
pub(crate) fn load(data_dir: &Path) -> ErrorLog {
    let entries = std::fs::read(path(data_dir))
        .ok()
        .and_then(|b| serde_json::from_slice::<OnDisk>(&b).ok())
        .map(|d| d.entries)
        .unwrap_or_default()
        .into_iter()
        .map(|s| Entry {
            source: s.source.into(),
            message: redact(&s.message),
            count: s.count.max(1),
            first_ms: s.first_ms,
            at_ms: s.at_ms,
        })
        .filter(|e| !e.message.is_empty())
        .take(ERROR_LOG_MAX)
        .collect();
    ErrorLog::from_entries(entries)
}

/// The text of the file for `log`.
fn text(log: &ErrorLog) -> String {
    let d = OnDisk {
        entries: log
            .entries()
            .iter()
            .take(ERROR_LOG_MAX)
            .map(|e| Saved {
                source: e.source.into(),
                message: e.message.clone(),
                count: e.count,
                first_ms: e.first_ms,
                at_ms: e.at_ms,
            })
            .collect(),
    };
    serde_json::to_string_pretty(&d).unwrap_or_default()
}

/// Where the log is kept, and the write waiting for it to settle.
struct Kept {
    data_dir: PathBuf,
    pending: Option<Task<()>>,
    writes: usize,
    _quit: Subscription,
}

impl Global for Kept {}

/// Keep the app's error log in `data_dir`: read what the last run left,
/// then write it there after each change settles, and when the app quits.
pub(crate) fn keep(data_dir: PathBuf, cx: &mut App) {
    let mut log = load(&data_dir);
    // Anything logged before now (this run's earliest errors) stays, newest
    // first, ahead of the last run's.
    if let Some(now) = cx.try_global::<ErrorLog>() {
        log = ErrorLog::from_entries(
            now.entries()
                .iter()
                .chain(log.entries())
                .take(ERROR_LOG_MAX)
                .cloned()
                .collect(),
        );
    }
    cx.set_global(log);
    let quit = cx.on_app_quit(|cx| {
        write(cx);
        async {}
    });
    cx.set_global(Kept {
        data_dir,
        pending: None,
        writes: 0,
        _quit: quit,
    });
}

/// Hook (every change to the log: `error_log.rs`'s `log_toast`,
/// `note_sync_event`, Clear): write the file once changes pause.
pub(crate) fn changed(cx: &mut App) {
    if !cx.has_global::<Kept>() {
        return;
    }
    let task = cx.spawn(async move |cx| {
        cx.background_executor().timer(SAVE_AFTER).await;
        let _ = cx.update(write);
    });
    // The write it replaces is dropped, so a burst is one write.
    cx.global_mut::<Kept>().pending = Some(task);
}

/// Write the file now, if there is one to keep.
fn write(cx: &mut App) {
    let Some(dir) = cx.try_global::<Kept>().map(|k| k.data_dir.clone()) else {
        return;
    };
    let body = cx.try_global::<ErrorLog>().map(text).unwrap_or_default();
    let kept = cx.global_mut::<Kept>();
    kept.pending = None;
    kept.writes += 1;
    if let Err(e) = write_file(&dir, &body) {
        eprintln!("blygger: couldn't keep the error log: {e}");
    }
}

/// `body` into the file in `dir`, through a file beside it, so a crash
/// mid-write leaves the old file whole.
fn write_file(dir: &Path, body: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{ERROR_LOG_FILE}.tmp"));
    std::fs::write(&tmp, body)?;
    std::fs::rename(&tmp, path(dir))
}

/// How many times the file was written (tests).
#[cfg(test)]
pub(crate) fn writes(cx: &App) -> usize {
    cx.try_global::<Kept>().map_or(0, |k| k.writes)
}
