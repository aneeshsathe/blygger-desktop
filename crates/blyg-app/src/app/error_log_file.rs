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
//! - An entry that can't be read is skipped, and the rest are kept. A
//!   file that can't be read at all (damaged, or written by a Burrow that
//!   keeps a different shape) is set aside as `error-log.json.bad`, whole,
//!   and the log starts empty.
//! - The file is the owner's alone (0600 on unix), and a run on the sample
//!   data keeps none in the real data folder ([`kept_in`]).
//!
//! Nothing here is sent anywhere.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{App, Global, Subscription, Task};
use serde::{Deserialize, Serialize};

use super::error_log::{ERROR_LOG_MAX, Entry, ErrorLog, Source, redact};
use crate::dev_flags::DevFlags;

/// The file's name in the data folder.
pub(crate) const ERROR_LOG_FILE: &str = "error-log.json";

/// How long the log stays unchanged before it is written.
pub(crate) const SAVE_AFTER: Duration = Duration::from_millis(500);

/// The file in `data_dir`.
pub(crate) fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(ERROR_LOG_FILE)
}

/// The file's shape: the entries, newest first.
#[derive(Serialize)]
struct OnDisk {
    entries: Vec<Saved>,
}

/// The file as read: each entry on its own, so one that can't be read
/// costs only itself.
#[derive(Deserialize)]
struct Read {
    entries: Vec<serde_json::Value>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    source: SavedSource,
    message: String,
    count: u32,
    first_ms: i64,
    at_ms: i64,
    /// The Burrow version that met it (absent before 0.39).
    #[serde(default)]
    build: String,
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

/// Where a run keeps its log: the data folder, but for a run on the
/// sample data (`BLYGGER_FAKE`), which keeps none unless `BLYGGER_DATA_DIR`
/// says where (so trying the sample data never writes the real log).
pub(crate) fn kept_in(flags: &DevFlags, data_dir: &Path) -> Option<PathBuf> {
    (!flags.fake.on || flags.data_dir_override).then(|| data_dir.to_path_buf())
}

/// What the file in a folder holds.
enum OnFile {
    /// No file.
    Missing,
    /// A file that isn't a log at all.
    Unreadable,
    /// The entries that could be read.
    Entries(Vec<Entry>),
}

fn read_file(data_dir: &Path) -> OnFile {
    let Ok(bytes) = std::fs::read(path(data_dir)) else {
        return OnFile::Missing;
    };
    let Ok(file) = serde_json::from_slice::<Read>(&bytes) else {
        return OnFile::Unreadable;
    };
    OnFile::Entries(
        file.entries
            .into_iter()
            .filter_map(|v| serde_json::from_value::<Saved>(v).ok())
            .map(|s| Entry {
                source: s.source.into(),
                message: redact(&s.message),
                count: s.count.max(1),
                first_ms: s.first_ms,
                at_ms: s.at_ms,
                build: s.build,
            })
            .filter(|e| !e.message.is_empty())
            .take(ERROR_LOG_MAX)
            .collect(),
    )
}

/// The log the file in `data_dir` holds: empty when there's none or it
/// can't be read, without the entries that can't. Each message is
/// redacted again as it's read. (The app reads it in [`keep`].)
#[cfg(test)]
pub(crate) fn load(data_dir: &Path) -> ErrorLog {
    match read_file(data_dir) {
        OnFile::Entries(entries) => ErrorLog::from_entries(entries),
        OnFile::Missing | OnFile::Unreadable => ErrorLog::default(),
    }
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
                build: e.build.clone(),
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
    let mut log = match read_file(&data_dir) {
        OnFile::Entries(entries) => ErrorLog::from_entries(entries),
        OnFile::Missing => ErrorLog::default(),
        OnFile::Unreadable => {
            // Set aside whole, never written over.
            let aside = data_dir.join(format!("{ERROR_LOG_FILE}.bad"));
            if let Err(e) = std::fs::rename(path(&data_dir), aside) {
                eprintln!("blygger: couldn't set the unreadable error log aside: {e}");
            }
            ErrorLog::default()
        }
    };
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
        cx.update(write);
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
    match write_file(&dir, &body) {
        Ok(()) => kept.writes += 1,
        Err(e) => eprintln!("blygger: couldn't keep the error log: {e}"),
    }
}

/// `body` into the file in `dir`, through a file beside it, so a crash
/// mid-write leaves the old file whole.
fn write_file(dir: &Path, body: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{ERROR_LOG_FILE}.tmp"));
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    std::io::Write::write_all(&mut open.open(&tmp)?, body.as_bytes())?;
    // `mode` sets a new file's; one left by an older build is narrowed too.
    #[cfg(unix)]
    std::fs::set_permissions(&tmp, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    std::fs::rename(&tmp, path(dir))
}

/// How many times the file was written (tests).
#[cfg(test)]
pub(crate) fn writes(cx: &App) -> usize {
    cx.try_global::<Kept>().map_or(0, |k| k.writes)
}
