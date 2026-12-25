//! --- parity WP12 --- Help › Error Log…: the studio's device error log
//! (blygger-studio v0.83.0, other repo: blygger-studio:
//! `src/ui/settings.tsx:1215-1294`, `src/ui/error-log.ts`). A toast can go
//! before it's read, and "it said something about the sync" is not a bug
//! report; the log keeps what it said.
//!
//! - **What it keeps:** the errors Burrow already shows, and nothing new:
//!   the sync's (a core error, a sync that stops, a failing blyg, a refused
//!   sign-in; `note_sync_event`, called from `core_events.rs`) and every
//!   toast that says something failed (`note_toast`, as the window draws
//!   it). The config's problems are listed as they stand now, not kept.
//! - **Where:** in memory, for as long as Burrow runs (the studio keeps its
//!   own in the browser's storage). Nothing is sent anywhere: **Copy
//!   diagnostics** puts it on the clipboard for a bug report.
//! - **What it never keeps:** a message passes [`redact`] first, which
//!   hides a bearer token, a `token=`, `password=` or `…_key=` value, and
//!   the home folder in a path. The sync never puts a token in an error;
//!   this is the second lock.
//! - Like the studio's, the same failure again within a minute is one
//!   entry, counted, and only the latest [`ERROR_LOG_MAX`] are kept.

use super::*;
use crate::a11y::Scrolls as _;
use crate::type_scale::{TextSize, UiText as _};
use blyg_core::{CoreEvent, SyncStatus};

gpui_kit::actions!(
    blygger,
    [
        /// Help › Error Log…
        ShowErrorLog
    ]
);

/// How many entries the log keeps (the studio's `ERROR_LOG_MAX`).
pub(crate) const ERROR_LOG_MAX: usize = 100;

/// The same failure again this soon is one entry, counted.
const REPEAT_MS: i64 = 60_000;

/// Where Burrow met the error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    /// The sync: a core error, a sync that stopped, a refused sign-in.
    Sync,
    /// A toast that said something failed.
    Toast,
}

impl Source {
    fn label(self) -> &'static str {
        match self {
            Source::Sync => "from the sync",
            Source::Toast => "shown as a message",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub source: Source,
    pub message: String,
    /// How many times in a row.
    pub count: u32,
    /// The first time and the latest, in ms since the epoch.
    pub first_ms: i64,
    pub at_ms: i64,
}

/// The app's error log: one for every window, newest first.
#[derive(Default)]
pub(crate) struct ErrorLog {
    entries: Vec<Entry>,
    /// The toast last looked at (its window and number), so a toast drawn
    /// many times is noted once.
    last_toast: Option<(EntityId, usize)>,
}

impl Global for ErrorLog {}

impl ErrorLog {
    pub(crate) fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    /// Log `message` (made safe by [`redact`]) at `now_ms`.
    pub(crate) fn record(&mut self, source: Source, message: &str, now_ms: i64) {
        let message = redact(message.trim());
        if message.is_empty() {
            return;
        }
        if let Some(latest) = self.entries.first_mut()
            && latest.message == message
            && now_ms - latest.at_ms < REPEAT_MS
        {
            latest.count += 1;
            latest.at_ms = now_ms;
            return;
        }
        self.entries.insert(
            0,
            Entry {
                source,
                message,
                count: 1,
                first_ms: now_ms,
                at_ms: now_ms,
            },
        );
        self.entries.truncate(ERROR_LOG_MAX);
    }

    /// The toast in `window` numbered `id`: logged once, if it says
    /// something failed and the sync didn't just log the same words (a core
    /// error is shown as a toast).
    fn note_toast(&mut self, window: EntityId, id: usize, message: &str, now_ms: i64) {
        if self.last_toast == Some((window, id)) {
            return;
        }
        self.last_toast = Some((window, id));
        if !is_error_toast(message) {
            return;
        }
        let shown = redact(message.trim());
        if let Some(latest) = self.entries.first()
            && latest.source == Source::Sync
            && shown.starts_with(&latest.message)
            && now_ms - latest.at_ms < REPEAT_MS
        {
            return;
        }
        self.record(Source::Toast, message, now_ms);
    }
}

/// Whether a toast says something failed: Burrow's error toasts start
/// "Couldn't" (or "Can't"), or say it failed.
pub(crate) fn is_error_toast(text: &str) -> bool {
    let t = text.trim_start();
    ["Couldn't", "Couldn’t", "Can't", "Can’t", "Cannot"]
        .iter()
        .any(|w| t.starts_with(w))
        || t.contains(" failed")
}

/// `message` with nothing secret or personal in it: a bearer token, the
/// value of a `token=`, `password=`, `secret=` or `…_key=`, and the home
/// folder of a path (`/Users/<name>`, `/home/<name>`, `C:\Users\<name>`).
pub(crate) fn redact(message: &str) -> String {
    home_paths(&secret_values(&bearer(message)))
}

const HIDDEN: &str = "[hidden]";

fn token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-._~+/=".contains(c)
}

fn bearer(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.to_ascii_lowercase().find("bearer ") {
        let after = i + "bearer ".len();
        out.push_str(&rest[..after]);
        let tail = &rest[after..];
        let end = tail.find(|c: char| !token_char(c)).unwrap_or(tail.len());
        if end > 0 {
            out.push_str(HIDDEN);
        }
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

fn secret_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["token", "password", "passwd", "secret", "key", "code"].contains(&n.as_str())
        || ["token", "_key", "-key", "secret", "password"]
            .iter()
            .any(|e| n.ends_with(e))
}

fn secret_values(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(eq) = rest.find('=') {
        let (head, tail) = rest.split_at(eq);
        let name_at = head
            .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
            .map_or(0, |i| i + 1);
        out.push_str(head);
        out.push('=');
        let tail = &tail[1..];
        let end = tail
            .find(|c: char| c.is_whitespace() || "&\"',;)".contains(c))
            .unwrap_or(tail.len());
        if secret_name(&head[name_at..]) && end > 0 {
            out.push_str(HIDDEN);
            rest = &tail[end..];
        } else {
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

fn home_paths(s: &str) -> String {
    let mut out = s.to_string();
    for (root, sep) in [("/Users/", '/'), ("/home/", '/'), ("\\Users\\", '\\')] {
        while let Some(i) = out.find(root) {
            let name_at = i + root.len();
            let end = out[name_at..]
                .find(|c: char| c == sep || c.is_whitespace())
                .map_or(out.len(), |e| name_at + e);
            // A Windows path's drive goes with it: `C:\Users\x` is `~`.
            let start = if sep == '\\' && i >= 2 && out.as_bytes()[i - 1] == b':' {
                i - 2
            } else {
                i
            };
            out.replace_range(start..end, "~");
        }
    }
    out
}

/// One entry as text, for an issue.
fn describe(e: &Entry) -> String {
    let when = iso(e.at_ms);
    let first = if e.count > 1 {
        format!(" (×{}, first {})", e.count, iso(e.first_ms))
    } else {
        String::new()
    };
    format!("{when}{first}\n{}\n{}", e.message, e.source.label())
}

/// The whole log as text, for pasting into a bug report: Burrow's version
/// and system, the errors newest first, then the config's problems now.
pub(crate) fn diagnostics(entries: &[Entry], config: &[String]) -> String {
    let mut parts = vec![format!(
        "Burrow {} ({} {})",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    )];
    parts.push(match entries.len() {
        0 => "no logged errors".to_string(),
        1 => "1 logged error".to_string(),
        n => format!("{n} logged errors, newest first"),
    });
    parts.extend(entries.iter().map(describe));
    if !config.is_empty() {
        parts.push(format!("Config problems\n{}", config.join("\n")));
    }
    parts.join("\n\n")
}

/// The config's problems now, one line each, a file by its name only.
fn config_lines(cx: &App) -> Vec<String> {
    crate::settings::current_diagnostics(cx)
        .iter()
        .map(|d| {
            let file = d
                .file
                .file_name()
                .map_or_else(String::new, |f| f.to_string_lossy().into_owned());
            redact(&format!("{file}:{}: {}", d.line, d.message))
        })
        .collect()
}

/// The sheet.
pub(crate) struct ErrorLogSheet {
    focus: FocusHandle,
    /// "Copied", until the log changes or the sheet closes.
    copied: bool,
}

impl crate::app::sheet::SheetView for ErrorLogSheet {
    fn render(
        &self,
        v: &MainView,
        kit: &crate::app::sheet::Kit,
        cx: &mut Context<MainView>,
    ) -> crate::app::sheet::Shown {
        v.render_error_log(self, kit, cx).into()
    }
}

impl MainView {
    /// Hook (`menu_actions`): this file's action, and the toast in view.
    pub(super) fn error_log_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if let Some(t) = &self.toast {
            let shown = match &t.sub {
                Some(sub) => format!("{} · {sub}", t.text),
                None => t.text.to_string(),
            };
            let window = cx.entity_id();
            cx.default_global::<ErrorLog>()
                .note_toast(window, t.id, &shown, now_ms());
        }
        d.on_action(
            cx.listener(|this, _: &ShowErrorLog, window, cx| this.toggle_error_log(window, cx)),
        )
    }

    /// The sync's errors (`core_events.rs`, before the event is handled):
    /// a core error, a refused sign-in, and a sync that stops or meets a
    /// failing blyg, once as it starts.
    pub(crate) fn note_sync_event(&self, ev: &CoreEvent, cx: &mut App) {
        let message = match ev {
            CoreEvent::Error(m) => Some(m.clone()),
            CoreEvent::SignedOut => Some("Your blyg signed Burrow out (it refused the saved sign-in)".into()),
            CoreEvent::SyncStatus(s) if !same_kind(*s, self.sync) => match s {
                SyncStatus::Error => {
                    Some("Sync stopped: the last try failed for a reason other than the network".into())
                }
                SyncStatus::Unavailable { quota: true, .. } => Some(
                    "Your blyg answered with a server error: its database's daily limit is spent; Burrow waits and tries again".into(),
                ),
                SyncStatus::Unavailable { .. } => Some(
                    "Your blyg answered with a server error; Burrow waits longer each time and tries again".into(),
                ),
                _ => None,
            },
            _ => None,
        };
        if let Some(m) = message {
            cx.default_global::<ErrorLog>()
                .record(Source::Sync, &m, now_ms());
        }
    }

    /// Help › Error Log…: open the sheet, or close it.
    pub(crate) fn toggle_error_log(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sheet.is::<ErrorLogSheet>() {
            return self.close_sheet(window, cx);
        }
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.sheet.open(ErrorLogSheet {
            focus,
            copied: false,
        });
        cx.notify();
    }

    fn copy_error_log(&mut self, cx: &mut Context<Self>) {
        let entries = cx
            .try_global::<ErrorLog>()
            .map(|l| l.entries().to_vec())
            .unwrap_or_default();
        let text = diagnostics(&entries, &config_lines(cx));
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        if let Some(s) = self.sheet.get_mut::<ErrorLogSheet>() {
            s.copied = true;
        }
        cx.notify();
    }

    fn clear_error_log(&mut self, cx: &mut Context<Self>) {
        cx.default_global::<ErrorLog>().clear();
        if let Some(s) = self.sheet.get_mut::<ErrorLogSheet>() {
            s.copied = false;
        }
        cx.notify();
    }

    fn render_error_log(
        &self,
        s: &ErrorLogSheet,
        kit: &crate::app::sheet::Kit,
        cx: &mut Context<Self>,
    ) -> (f32, AnyElement) {
        let p = kit.p;
        let entries: Vec<Entry> = cx
            .try_global::<ErrorLog>()
            .map(|l| l.entries().to_vec())
            .unwrap_or_default();
        let config = config_lines(cx);
        let note = |t: String| {
            div()
                .ui_text(TextSize::Callout)
                .line_height(relative(1.45))
                .text_color(p.muted)
                .child(t)
        };
        let list: AnyElement = if entries.is_empty() {
            note("No errors logged since Burrow started.".into())
                .debug_selector(|| "error-log-empty".into())
                .into_any_element()
        } else {
            let mut list = crate::a11y::list("error-log.list", "Errors, newest first")
                .max_h(px(360.))
                .scrolls_y()
                .flex()
                .flex_col()
                .gap(px(6.));
            for (i, e) in entries.iter().enumerate() {
                let when = crate::vm::relative_time(&iso(e.at_ms), self.now);
                let times = if e.count > 1 {
                    format!(" · ×{}", e.count)
                } else {
                    String::new()
                };
                list = list.child(
                    div()
                        .debug_selector(move || format!("error-log-row-{i}"))
                        .flex()
                        .flex_col()
                        .child(div().text_color(p.ink).child(e.message.clone()))
                        .child(
                            div()
                                .ui_text(TextSize::Label)
                                .text_color(p.muted)
                                .child(format!("{when}{times} · {}", e.source.label())),
                        ),
                );
            }
            list.into_any_element()
        };
        let button = |d: Stateful<Div>, name: &'static str, selector: &'static str| {
            d.map(|d| crate::theme_ext::chip(d, kit.theme, false))
                .debug_selector(move || selector.into())
                .px(px(10.))
                .py(px(3.))
                .ui_text(TextSize::Callout)
                .cursor_pointer()
                .child(name)
        };
        let copy_label = if s.copied {
            "Copied"
        } else {
            "Copy diagnostics"
        };
        let body = crate::a11y::sheet_body("error-log.sheet")
            .track_focus(&s.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" {
                    cx.stop_propagation();
                    this.close_sheet(window, cx);
                }
            }))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(kit.heading("Error log".into()))
            .child(note(format!(
                "The last errors Burrow showed since it started, kept on this computer \
                 only: nothing here is sent anywhere unless you copy it. It keeps the \
                 latest {ERROR_LOG_MAX}. A copy carries the errors with Burrow's version \
                 and your system, and none of your text."
            )))
            .child(list)
            .when(!config.is_empty(), |d| {
                d.child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Config problems"),
                )
                .children(config.iter().map(|c| note(c.clone())))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        button(
                            crate::a11y::button("error-log.copy", copy_label),
                            copy_label,
                            "error-log-copy",
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.copy_error_log(cx))),
                    )
                    .when(!entries.is_empty(), |d| {
                        d.child(
                            button(
                                crate::a11y::button("error-log.clear", "Clear error log"),
                                "Clear error log",
                                "error-log-clear",
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.clear_error_log(cx))),
                        )
                    }),
            )
            .child(kit.keys_row(vec![kit.key_hint("esc", "close")]));
        (480., body.into_any_element())
    }
}

/// Two statuses of the same kind (a counter moving inside one isn't a new
/// error).
fn same_kind(a: SyncStatus, b: SyncStatus) -> bool {
    std::mem::discriminant(&a) == std::mem::discriminant(&b)
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// `ms` since the epoch as RFC 3339 in UTC, to the second.
fn iso(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
        .unwrap_or_default()
}
