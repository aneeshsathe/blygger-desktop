//! --- parity WP12 --- Help › Error Log…: the studio's device error log
//! (blygger-studio v0.83.0, other repo: blygger-studio:
//! `src/ui/settings.tsx:1215-1294`, `src/ui/error-log.ts`). A toast can go
//! before it's read, and "it said something about the sync" is not a bug
//! report; the log keeps what it said.
//!
//! - **What it keeps:** the errors Burrow already shows, and nothing new:
//!   the sync's (a core error, a sync that stops, a failing blyg, a refused
//!   sign-in; `note_sync_event`, called from `core_events.rs`) and every
//!   toast that says something failed (`note_toast`, called where every
//!   toast is shown: `show_toast_with` in `chrome.rs`). The config's problems are listed as they stand now, not kept.
//! - **Where:** in memory, and in `error-log.json` in the app's data
//!   folder, so a relaunch lists them again (`error_log_file.rs`; the
//!   studio keeps its own in the browser's storage). Nothing is sent anywhere: **Copy
//!   diagnostics** puts it on the clipboard for a bug report, and **Export
//!   Error Log…** saves the same text to a file through the save panel.
//! - **Keys:** the buttons are Tab stops (⏎ or space presses the one the
//!   keyboard has), so the sheet can be used without a pointer.
//! - **What it never keeps:** a message passes [`redact`] first, which
//!   hides credentials in every shape it knows (a header, a bearer token,
//!   JSON, `name=value`, `name: value`, a session cookie, a URL's userinfo)
//!   and the home folder in a path. The sync never puts a token in an
//!   error; this is the second lock. A file's name stays (it's what an
//!   attach refusal or "Couldn't read …" is about), its folder doesn't:
//!   those messages name the file alone, and a path that reaches the log
//!   loses its home folder.
//! - Each entry names the build that met it (the studio's `build`).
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

/// The build an entry was met by (the studio's `build`).
pub(crate) const BUILD: &str = env!("CARGO_PKG_VERSION");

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
    /// The Burrow version that met it ([`BUILD`]; empty when a file from
    /// before 0.39 didn't say).
    pub build: String,
}

/// The app's error log: one for every window, newest first.
#[derive(Default)]
pub(crate) struct ErrorLog {
    entries: Vec<Entry>,
}

impl Global for ErrorLog {}

impl ErrorLog {
    /// A log holding `entries` (newest first), as a relaunch reads them.
    pub(crate) fn from_entries(mut entries: Vec<Entry>) -> Self {
        entries.truncate(ERROR_LOG_MAX);
        ErrorLog { entries }
    }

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
                build: BUILD.to_string(),
            },
        );
        self.entries.truncate(ERROR_LOG_MAX);
    }

    /// A toast as it is shown (its text, and its second line after " · "):
    /// logged if it says something failed and the sync didn't just log the
    /// same words (a core error is shown as a toast).
    pub(crate) fn note_toast(&mut self, message: &str, now_ms: i64) {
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

/// `message` with nothing secret or personal in it: an `Authorization`
/// header's credentials, a bearer token (or one after "token", and any
/// quoted value there), a URL's userinfo (`https://owner:pw@host`), the
/// value of anything named as a secret (`token`, `…_token`, `password`,
/// `secret`, `…key`, `x-blyg-owner`, a session cookie) however it is
/// written (`name=v`, `name: v`, `name = v`, JSON's `"name":"v"`), and the
/// home folder of a path: this computer's own, wherever it is, and any
/// `/Users/<name>`, `/home/<name>` or `C:\Users\<name>` (spaces and all; on
/// another volume too).
pub(crate) fn redact(message: &str) -> String {
    let home = blyg_core::config::paths::home_var().map(|h| h.to_string_lossy().into_owned());
    let hidden = secret_values(&schemes(&authorization(&userinfo(message))));
    home_paths(&own_home(&hidden, home.as_deref()))
}

const HIDDEN: &str = "[hidden]";

fn token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-._~+/=".contains(c)
}

/// Where the run of spaces and tabs at `at` ends.
fn skip_blank(s: &str, at: usize) -> usize {
    at + s[at..]
        .find(|c: char| c != ' ' && c != '\t')
        .unwrap_or(s.len() - at)
}

/// Where the run of token characters at `at` ends.
fn token_end(s: &str, at: usize) -> usize {
    at + s[at..]
        .find(|c: char| !token_char(c))
        .unwrap_or(s.len() - at)
}

/// `Authorization: <scheme> <credentials>` (or `=`, quoted or not): the
/// scheme stays, the credentials go.
fn authorization(s: &str) -> String {
    const NAME: &str = "authorization";
    let lower = s.to_ascii_lowercase();
    let b = s.as_bytes();
    let (mut out, mut from, mut search) = (String::with_capacity(s.len()), 0, 0);
    while let Some(i) = lower[search..].find(NAME).map(|i| i + search) {
        search = i + NAME.len();
        let mut j = search;
        if j < b.len() && (b[j] == b'"' || b[j] == b'\'') {
            j += 1;
        }
        j = skip_blank(s, j);
        if j >= b.len() || (b[j] != b':' && b[j] != b'=') {
            continue;
        }
        j = skip_blank(s, j + 1);
        if j < b.len() && (b[j] == b'"' || b[j] == b'\'') {
            j += 1;
        }
        let word_end = j + s[j..]
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(s.len() - j);
        if ["bearer", "token", "basic", "digest"].contains(&&lower[j..word_end])
            && s[word_end..].starts_with([' ', '\t'])
        {
            j = skip_blank(s, word_end);
        }
        let end = token_end(s, j);
        if end > j {
            out.push_str(&s[from..j]);
            out.push_str(HIDDEN);
            from = end;
            search = end;
        }
    }
    out.push_str(&s[from..]);
    out
}

/// A value that looks like a credential rather than a word: it has a
/// digit, or is long.
fn looks_secret(v: &str) -> bool {
    v.chars().any(|c| c.is_ascii_digit()) || v.len() >= 16
}

/// `Bearer <token>` after any spaces or tabs, in any case; and `token
/// <value>` when the value looks like a credential (so "the token
/// expired" stays as it is).
fn schemes(s: &str) -> String {
    let lower = s.to_ascii_lowercase();
    let (mut out, mut from, mut search) = (String::with_capacity(s.len()), 0, 0);
    loop {
        let next = ["bearer", "token"]
            .iter()
            .filter_map(|w| lower[search..].find(w).map(|i| (i + search, *w)))
            .min();
        let Some((i, word)) = next else { break };
        search = i + word.len();
        let at_word = !s[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_');
        if !at_word || !s[search..].starts_with([' ', '\t']) {
            continue;
        }
        let j = skip_blank(s, search);
        // A quoted value is a value, whatever it looks like.
        if let Some(q) = s[j..].chars().next().filter(|c| "'\"‘“".contains(*c)) {
            let start = j + q.len_utf8();
            let close = match q {
                '‘' => '’',
                '“' => '”',
                q => q,
            };
            if let Some(len) = s[start..].find(close).filter(|n| *n > 0) {
                out.push_str(&s[from..start]);
                out.push_str(HIDDEN);
                from = start + len;
                search = from;
            }
            continue;
        }
        let end = token_end(s, j);
        if end > j && (word == "bearer" || looks_secret(&s[j..end])) {
            out.push_str(&s[from..j]);
            out.push_str(HIDDEN);
            from = end;
            search = end;
        }
    }
    out.push_str(&s[from..]);
    out
}

/// Whether a value named `name` is a secret. `loose` (in a URL's
/// `name=value` or a quoted JSON name) also takes a bare `key` or `code`
/// and anything ending in "key"; `eq` (a `name=value`, as a cookie is
/// written) takes any name with "session" in it.
fn secret_name(name: &str, loose: bool, eq: bool) -> bool {
    let n = name.to_ascii_lowercase();
    [
        "token",
        "password",
        "passwd",
        "secret",
        "apikey",
        "x-blyg-owner",
    ]
    .contains(&n.as_str())
        || ["token", "_key", "-key", "secret", "password", "passwd"]
            .iter()
            .any(|e| n.ends_with(e))
        || (eq && n.contains("session"))
        || (loose && (n == "code" || n.ends_with("key")))
}

/// The value of anything named as a secret, written `name=value`,
/// `name: value`, `name = value` or `"name": "value"`.
fn secret_values(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut from, mut i) = (String::with_capacity(s.len()), 0, 0);
    while i < b.len() {
        let sep = b[i];
        if sep != b':' && sep != b'=' {
            i += 1;
            continue;
        }
        // The name before: past any blanks, inside any quotes.
        let mut k = i;
        while k > 0 && (b[k - 1] == b' ' || b[k - 1] == b'\t') {
            k -= 1;
        }
        let blank_before = k < i;
        let quoted = k > 0 && (b[k - 1] == b'"' || b[k - 1] == b'\'');
        if quoted {
            k -= 1;
        }
        let mut n = k;
        while n > 0 && (b[n - 1].is_ascii_alphanumeric() || b[n - 1] == b'_' || b[n - 1] == b'-') {
            n -= 1;
        }
        // The value after: past any blanks, inside any quotes.
        let mut j = i + 1;
        while j < b.len() && (b[j] == b' ' || b[j] == b'\t') {
            j += 1;
        }
        let blank_after = j > i + 1;
        let quote = (j < b.len() && (b[j] == b'"' || b[j] == b'\'')).then(|| b[j] as char);
        let start = j + usize::from(quote.is_some());
        let end = match quote {
            Some(q) => s[start..].find(q).map_or(s.len(), |e| start + e),
            None => {
                start
                    + s[start..]
                        .find(|c: char| c.is_whitespace() || "&\"',;)".contains(c))
                        .unwrap_or(s.len() - start)
            }
        };
        let eq = sep == b'=';
        let loose = quoted || (eq && !blank_before && !blank_after);
        if n < k && end > start && &s[start..end] != HIDDEN && secret_name(&s[n..k], loose, eq) {
            out.push_str(&s[from..start]);
            out.push_str(HIDDEN);
            from = end;
            i = end;
            continue;
        }
        i += 1;
    }
    out.push_str(&s[from..]);
    out
}

/// A URL's userinfo (`scheme://user:password@host`): everything between
/// `://` and the host's `@` is hidden.
fn userinfo(s: &str) -> String {
    let (mut out, mut from, mut search) = (String::with_capacity(s.len()), 0, 0);
    while let Some(i) = s[search..].find("://").map(|i| i + search) {
        let start = i + 3;
        let authority = s[start..]
            .find(|c: char| c.is_whitespace() || "/?#\"'<>".contains(c))
            .map_or(s.len(), |e| start + e);
        search = authority.max(start);
        if let Some(at) = s[start..authority].rfind('@').map(|a| start + a)
            && at > start
        {
            out.push_str(&s[from..start]);
            out.push_str(HIDDEN);
            from = at;
        }
    }
    out.push_str(&s[from..]);
    out
}

/// This computer's home folder (`home`), wherever it is in `s`, is `~`:
/// its name can be anything, so it's matched whole rather than guessed,
/// and only where it ends (a home `x` isn't the start of a folder `xavier` beside it).
pub(crate) fn own_home(s: &str, home: Option<&str>) -> String {
    let Some(h) = home
        .map(|h| h.trim_end_matches(['/', '\\']))
        .filter(|h| h.len() > 1)
    else {
        return s.to_string();
    };
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find(h) {
        let after = &rest[i + h.len()..];
        let ends = after
            .chars()
            .next()
            .is_none_or(|c| !(c.is_alphanumeric() || "_-.".contains(c)));
        out.push_str(&rest[..i]);
        out.push_str(if ends { "~" } else { h });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The home folder of a path is `~`: its name ends at the next separator
/// on the line (a name can have spaces), else at the line's end, so no
/// part of a name with a space in it is left. A home on another volume
/// (`/Volumes/<disk>/Users/<name>`) is `~` too, disk and all.
fn home_paths(s: &str) -> String {
    let mut out = s.to_string();
    for (root, sep) in [("/Users/", '/'), ("/home/", '/'), ("\\Users\\", '\\')] {
        while let Some(i) = out.find(root) {
            let name_at = i + root.len();
            let rest = &out[name_at..];
            let line = rest.find('\n').unwrap_or(rest.len());
            let end = name_at + rest[..line].find(sep).unwrap_or(line);
            // A Windows path's drive goes with it: `C:\Users\someone` is `~`.
            let start = if sep == '\\' && i >= 2 && out.as_bytes()[i - 1] == b':' {
                i - 2
            } else {
                volume_start(&out[..i]).unwrap_or(i)
            };
            out.replace_range(start..end, "~");
        }
    }
    out
}

/// Where `/Volumes/<disk>` starts when `before` ends with one.
fn volume_start(before: &str) -> Option<usize> {
    const VOLUMES: &str = "/Volumes/";
    let v = before.rfind(VOLUMES)?;
    let disk = &before[v + VOLUMES.len()..];
    (!disk.is_empty() && !disk.contains(['/', '\n'])).then_some(v)
}

/// One entry as text, for an issue.
fn describe(e: &Entry) -> String {
    let when = iso(e.at_ms);
    let first = if e.count > 1 {
        format!(" (×{}, first {})", e.count, iso(e.first_ms))
    } else {
        String::new()
    };
    let build = if e.build.is_empty() {
        String::new()
    } else {
        format!(" · Burrow {}", e.build)
    };
    format!("{when}{first}\n{}\n{}{build}", e.message, e.source.label())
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
    /// The buttons' own Tab stops: Copy diagnostics, Export Error Log…,
    /// Clear error log.
    stops: [FocusHandle; 3],
    /// "Copied", until the log changes or the sheet closes.
    copied: bool,
}

/// The sheet's buttons, in their order.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Press {
    Copy,
    Export,
    Clear,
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
    /// Hook (`chrome.rs`'s `show_toast_with`, where every toast is shown):
    /// the toast in the log, once, if it says something failed.
    pub(crate) fn log_toast(text: &str, sub: Option<&str>, cx: &mut App) {
        let shown = match sub {
            Some(sub) => format!("{text} · {sub}"),
            None => text.to_string(),
        };
        cx.default_global::<ErrorLog>().note_toast(&shown, now_ms());
        super::error_log_file::changed(cx);
    }

    /// Hook (`menu_actions`): this file's action.
    pub(super) fn error_log_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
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
            super::error_log_file::changed(cx);
        }
    }

    /// Help › Error Log…: open the sheet, or close it.
    pub(crate) fn toggle_error_log(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sheet.is::<ErrorLogSheet>() {
            return self.close_sheet(window, cx);
        }
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let stops = std::array::from_fn(|_| cx.focus_handle().tab_stop(true));
        self.sheet.open(ErrorLogSheet {
            focus,
            stops,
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

    /// Export Error Log…: the copy's text, saved where the save panel
    /// says (the studio's "export error log", `settings.tsx:1290`).
    fn export_error_log(&mut self, cx: &mut Context<Self>) {
        let entries = cx
            .try_global::<ErrorLog>()
            .map(|l| l.entries().to_vec())
            .unwrap_or_default();
        let text = diagnostics(&entries, &config_lines(cx));
        let dir = blyg_core::config::paths::home_var()
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let name = format!(
            "burrow-error-log-{}.txt",
            chrono::Utc::now().format("%Y-%m-%d")
        );
        let rx = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = rx.await else {
                return;
            };
            let r = std::fs::write(&path, text);
            let _ = this.update(cx, |v, cx| match r {
                Ok(()) => v.show_toast(
                    "Exported the error log",
                    Some(blyg_core::config::paths::tilde(&path).into()),
                    cx,
                ),
                Err(e) => v.show_toast(format!("Couldn't save the file: {e}"), None, cx),
            });
        })
        .detach();
    }

    /// `BLYGGER_DEMO=error-log` (fake mode): the log holding what a user
    /// meets: the sync failing on an upload (an invented path), and the
    /// clips `clip-refused` hands the editor, refused; then Help › Error
    /// Log…. Each goes in as the app logs it (the sync's event, the toast).
    pub(crate) fn error_log_demo(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.fake.is_none() {
            return;
        }
        match n {
            0 => self.clip_refused_demo(0, window, cx),
            1 => {
                self.note_sync_event(
                    &CoreEvent::Error(
                        "Couldn't upload media/2026/12/harbour-walk.jpg: HTTP 503 from blyg.example.com"
                            .into(),
                    ),
                    cx,
                );
                self.clip_refused_demo(1, window, cx);
            }
            2 => self.toggle_error_log(window, cx),
            _ => {}
        }
    }

    fn press_error_log(&mut self, press: Press, window: &mut Window, cx: &mut Context<Self>) {
        match press {
            Press::Copy => self.copy_error_log(cx),
            Press::Export => self.export_error_log(cx),
            Press::Clear => self.clear_error_log(window, cx),
        }
    }

    /// Clear error log. The button goes with the entries, so the keys go
    /// back to the sheet (else they'd be on a button no longer drawn).
    fn clear_error_log(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.default_global::<ErrorLog>().clear();
        super::error_log_file::changed(cx);
        if let Some(s) = self.sheet.get_mut::<ErrorLogSheet>() {
            s.copied = false;
            if s.stops[Press::Clear as usize].is_focused(window) {
                window.focus(&s.focus, cx);
            }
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
            note("No errors logged.".into())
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
        // Each button is a Tab stop (⏎ or space presses it), its ring the
        // border while the keyboard has it (`sheet::stops`, as the setup
        // walk's and Site Settings' are).
        let ring = crate::a11y::ring_colour(&p);
        let button =
            |d: Stateful<Div>, name: &'static str, selector: &'static str, press: Press| {
                let stop = &s.stops[press as usize];
                d.map(|d| crate::theme_ext::chip(d, kit.theme, false))
                    .debug_selector(move || selector.into())
                    .px(px(10.))
                    .py(px(3.))
                    .ui_text(TextSize::Callout)
                    .cursor_pointer()
                    .map(|d| {
                        crate::app::sheet::stops::stop(
                            d,
                            stop,
                            ring,
                            crate::app::sheet::stops::Keys::SpaceAndEnter,
                            cx,
                            move |this, window, cx| this.press_error_log(press, window, cx),
                        )
                    })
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
                "The last errors Burrow showed, kept on this computer only (across \
                 relaunches, in its data folder): nothing here is sent anywhere unless you copy or \
                 export it. It keeps the latest {ERROR_LOG_MAX}. A copy carries the errors with Burrow's version \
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
                        crate::a11y::button("error-log.copy", copy_label)
                            .map(|d| button(d, copy_label, "error-log-copy", Press::Copy))
                            .on_click(cx.listener(|this, _, _, cx| this.copy_error_log(cx))),
                    )
                    .child(
                        crate::a11y::button("error-log.export", "Export Error Log…")
                            .map(|d| {
                                button(d, "Export Error Log…", "error-log-export", Press::Export)
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.export_error_log(cx))),
                    )
                    .when(!entries.is_empty(), |d| {
                        d.child(
                            crate::a11y::button("error-log.clear", "Clear error log")
                                .map(|d| {
                                    button(d, "Clear error log", "error-log-clear", Press::Clear)
                                })
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.clear_error_log(window, cx)
                                })),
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
