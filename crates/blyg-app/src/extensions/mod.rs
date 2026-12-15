//! --- extensions --- The main window's side of Burrow's extensions
//! (docs/SPEC.md § Extensions, docs/EXTENSIONS.md). The host itself is
//! `blyg_ext::Host`; this module runs it for the window:
//!
//! - this file: the window's extension state, starting the host after the
//!   first paint, its events (toasts naming the extension, status-bar
//!   notices, selecting an item), Reload Config, the publish hook, the
//!   config lines consent and Settings write, and putting text into the
//!   draft;
//! - `sheets`: the ⌃⌘P Extensions palette, the consent sheet and the
//!   Manage extensions sheet;
//! - `library`: a library (the bundled markdown-notes) in the notes drawer,
//!   and the quote picker's read-only Notes chip.
//!
//! The UI never waits on an extension: every call runs off the main thread
//! (the host's own timeouts bound it) and lands back here when it answers.
//! Nothing here needs a blyg: the host answers extensions from the window's
//! backend, whatever it holds (a blyg, the fake, or none).

pub(crate) mod auto_crosspost; // --- auto cross-post ---
mod declines;
mod library;
mod macros;
pub(crate) mod reading_slots; // --- reading slots ---
mod sheets;
mod tour; // --- onboarding --- the tour's sample extensions
mod words; // --- ux 0.30 --- capabilities and folders in words

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[cfg(test)]
#[path = "picker_tabs_tests.rs"]
mod picker_tabs_tests; // --- picker sources ---

#[cfg(test)]
pub(crate) mod children_tests;
#[cfg(test)]
mod test_hosts; // --- test children ---
#[cfg(test)]
mod words_tests; // --- ux 0.30 --- the manage sheet's wording, the tour's paths

use crate::a11y::GrowHit as _;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use blyg_core::ConfigStore;
use blyg_core::config::{Change, Config};
use blyg_core::{FRAGMENT_LIMIT, Kind, Status, published_len};
use blyg_ext::protocol::{CommandContext, ItemRef, ReadingRef, Screen};
use blyg_ext::{
    BackendApi, Capability, ConsentReply, ExtEvent, ExtState, Grants, Host, HostConfig, Timing,
};
use gpui_kit::*;

use crate::app::MainView;
use crate::scenes::Scene;

pub(crate) use library::Library;
pub(crate) use sheets::Overlay;
pub(crate) use sheets::RowAction; // --- palette ---

gpui_kit::actions!(
    blygger,
    [
        /// Post › Extensions…: the Extensions palette (its commands, its
        /// libraries, and "Manage extensions…"). ⌃⌘P's command palette
        /// lists the same rows as its Extensions group.
        ShowExtensions
    ]
);

/// The bundled notes extension's name.
pub use blyg_ext_notes::NAME as NOTES;

/// How long after the window opens the extensions start.
pub const START_DELAY: Duration = Duration::from_millis(1000);

/// How the app runs extensions: its own executable for the bundled one
/// (`blygger +ext markdown-notes`), and the data folder each extension's
/// storage lives under. A global, so tests can run the bundled extension
/// from the test binary over a temporary folder; the app derives it.
#[derive(Clone)]
pub struct Launch {
    pub program: PathBuf,
    /// markdown-notes: `program args…`.
    pub args: Vec<String>,
    /// cross-post: `program crosspost_args…`.
    pub crosspost_args: Vec<String>,
    /// --- reading slots --- reading-time and inspect: `program args…`.
    pub reading_time_args: Vec<String>,
    pub inspect_args: Vec<String>,
    pub data_dir: PathBuf,
    pub timing: Timing,
}

impl Global for Launch {}

impl Launch {
    /// The app's own: this executable, `+ext markdown-notes`. None in a
    /// test: there this executable is the test binary, which doesn't know
    /// `+ext` (it would start, run no test and exit, for every extension
    /// turned on, and again on each restart). Tests run extensions
    /// only when they say how (a `Launch` global, `test_launch`).
    fn app(data_dir: PathBuf) -> Option<Launch> {
        if cfg!(test) {
            return None;
        }
        Some(Launch {
            program: std::env::current_exe().ok()?,
            args: vec!["+ext".into(), NOTES.into()],
            crosspost_args: vec!["+ext".into(), blyg_ext_crosspost::NAME.into()],
            reading_time_args: vec!["+ext".into(), blyg_ext_reading_time::NAME.into()],
            inspect_args: vec!["+ext".into(), blyg_ext_inspect::NAME.into()],
            data_dir,
            timing: Timing::default(),
        })
    }
}

/// Tests elsewhere (the tour's): every bundled extension, run as this test
/// binary's child tests (`tests.rs`, `reading_slots_tests.rs`).
#[cfg(test)]
pub(crate) fn test_launch(data_dir: PathBuf) -> Launch {
    let m = module_path!();
    let m = m.split_once("::").map(|(_, rest)| rest).unwrap_or(m);
    let args = |t: &str| -> Vec<String> {
        vec![
            "--exact".into(),
            format!("{m}::{t}"),
            "--ignored".into(),
            "--quiet".into(),
            "--test-threads=1".into(),
        ]
    };
    Launch {
        program: std::env::current_exe().expect("the test binary"),
        args: args("tests::markdown_notes_child"),
        crosspost_args: args("tests::cross_post_child"),
        reading_time_args: args("reading_slots::tests::reading_time_child"),
        inspect_args: args("reading_slots::tests::inspect_child"),
        data_dir,
        timing: Timing::default(),
    }
}

/// A window's extension host (the user's, or the tour's sample one). In a
/// test it is stopped when the test ends (`test_hosts`): GPUI's test
/// contexts never drop the window, so its own drop never comes.
fn new_host(
    hc: HostConfig,
    api: Arc<dyn blyg_ext::HostApi>,
    sink: impl Fn(ExtEvent) + Send + Sync + 'static,
) -> Host {
    let host = Host::new(hc, api, sink);
    #[cfg(test)]
    test_hosts::stop_at_test_end(&host);
    host
}

/// The host's configuration from the config file: what's enabled, what's
/// granted, each extension's settings, and the bundled markdown-notes
/// (whose manifest names the configured vault).
/// `cli::host_config` (the same view `+list-extensions` has), run from
/// `launch`'s program, data folder and timing.
pub fn host_config(store: &ConfigStore, launch: &Launch) -> HostConfig {
    let mut hc = crate::cli::host_config(store);
    hc.data_dir = launch.data_dir.clone();
    let notes = hc.settings.get(NOTES).cloned().unwrap_or_default();
    // Both are off until the config names them (`extension = …`).
    hc.bundled = vec![
        blyg_ext_notes::bundled(launch.program.clone(), launch.args.clone(), &notes),
        blyg_ext_crosspost::bundled(launch.program.clone(), launch.crosspost_args.clone()),
    ];
    hc.bundled.extend(reading_slots::bundled(launch)); // --- reading slots ---
    hc.timing = launch.timing.clone();
    hc
}

// ------------------------------------------------------------ config lines

/// `key`'s values with `add` appended (those not already there).
fn with_values(cfg: &Config, key: &'static str, add: &[String]) -> Option<(&'static str, Change)> {
    let mut v = cfg.list(key);
    let before = v.len();
    for a in add {
        if !v.iter().any(|x| x.trim() == a.trim()) {
            v.push(a.clone());
        }
    }
    (v.len() != before).then_some((key, Change::List(v)))
}

/// The config changes that grant `caps` to `name` (and enable it).
pub fn allow_changes(cfg: &Config, name: &str, caps: &[Capability]) -> Vec<(&'static str, Change)> {
    let mut out = vec![];
    out.extend(with_values(cfg, "extension", &[name.to_string()]));
    out.extend(with_values(
        cfg,
        "extension-allow",
        &Grants::allow_lines(name, caps),
    ));
    out
}

/// `key`'s values without the ones `drop` picks; `Remove` (no `key =`
/// line left behind) when none stay.
fn without_values(
    cfg: &Config,
    key: &'static str,
    drop: impl Fn(&str) -> bool,
) -> Option<(&'static str, Change)> {
    let v = cfg.list(key);
    let kept: Vec<String> = v.iter().filter(|x| !drop(x)).cloned().collect();
    if kept.len() == v.len() {
        return None;
    }
    Some((
        key,
        if kept.is_empty() {
            Change::Remove
        } else {
            Change::List(kept)
        },
    ))
}

/// The config changes that turn `name` off: its `extension` lines go.
/// Its `extension-allow` and `extension-setting` lines stay, so Turn on
/// brings it back as it was, unless `forget_grants`, which drops its
/// `extension-allow` lines too (the next Turn on asks again).
pub fn disable_changes(
    cfg: &Config,
    name: &str,
    forget_grants: bool,
) -> Vec<(&'static str, Change)> {
    let mut out = vec![];
    out.extend(without_values(cfg, "extension", |v| v.trim() == name));
    if forget_grants {
        out.extend(without_values(cfg, "extension-allow", |v| {
            v.split_whitespace().next() == Some(name)
        }));
    }
    out
}

/// markdown-notes' settings as the config has them now.
fn notes_settings(cfg: &Config) -> BTreeMap<String, String> {
    blyg_ext::settings_from_lines(&cfg.list("extension-setting"))
        .0
        .remove(NOTES)
        .unwrap_or_default()
}

/// The vaults the config names for markdown-notes (enabled or not).
pub fn configured_vaults(cfg: &Config) -> Vec<blyg_ext_notes::VaultSpec> {
    blyg_ext_notes::vaults(&notes_settings(cfg))
}

/// An `extension-setting` value that sets markdown-notes' `key`.
fn is_notes_setting(line: &str, key: &str) -> bool {
    line.trim()
        .split_once(char::is_whitespace)
        .is_some_and(|(name, kv)| {
            name == NOTES && kv.split_once('=').is_some_and(|(k, _)| k.trim() == key)
        })
}

/// The config changes that add `folders` to markdown-notes (and enable
/// it): a `vault=` line for the first vault, `vault-<label>=` for each one
/// after (label from the folder's name). Folders already there are skipped;
/// other lines are kept as they are. The new keys come back too.
pub fn vault_add_changes(
    cfg: &Config,
    folders: &[String],
) -> (Vec<(&'static str, Change)>, Vec<String>) {
    let mut out = vec![];
    out.extend(with_values(cfg, "extension", &[NOTES.to_string()]));
    let mut settings = notes_settings(cfg);
    let mut lines = cfg.list("extension-setting");
    let mut keys = vec![];
    for f in folders {
        let Some(key) = blyg_ext_notes::new_vault_key(&settings, f) else {
            continue;
        };
        // An empty `vault=` (or a bad one) is replaced, not shadowed.
        lines.retain(|l| !is_notes_setting(l, &key));
        lines.push(format!("{NOTES} {key}={f}"));
        settings.insert(key.clone(), f.clone());
        keys.push(key);
    }
    if !keys.is_empty() {
        out.push(("extension-setting", Change::List(lines)));
    }
    (out, keys)
}

/// The config changes that drop markdown-notes' vault `key`: its setting
/// lines, and the `fs:` grant for its folder when no other vault uses it.
/// The folder and its notes are never touched.
pub fn vault_remove_changes(cfg: &Config, key: &str) -> Vec<(&'static str, Change)> {
    let vaults = configured_vaults(cfg);
    let Some(gone) = vaults.iter().find(|v| v.key == key) else {
        return vec![];
    };
    let mut out = vec![];
    let lines: Vec<String> = cfg
        .list("extension-setting")
        .into_iter()
        .filter(|l| !is_notes_setting(l, key))
        .collect();
    out.push(("extension-setting", Change::List(lines)));
    let shared = vaults
        .iter()
        .any(|v| v.key != key && blyg_ext_notes::same_folder(&v.path, &gone.path));
    if !shared {
        let grant = Capability::Fs(gone.path.clone());
        let allow = cfg.list("extension-allow");
        let kept: Vec<String> = allow
            .iter()
            .filter(|l| {
                let mut w = l.split_whitespace();
                !(w.next() == Some(NOTES)
                    && w.next().and_then(Capability::parse).as_ref() == Some(&grant)
                    && w.next().is_none())
            })
            .cloned()
            .collect();
        if kept.len() != allow.len() {
            out.push(("extension-allow", Change::List(kept)));
        }
    }
    out
}

/// A folder as the config writes it: `~/…` under the home folder.
pub fn vault_text(path: &std::path::Path) -> String {
    let home = blyg_ext::capability::home_dir();
    if let Some(h) = home
        && let Ok(rest) = path.strip_prefix(&h)
    {
        let rest = rest.to_string_lossy().replace('\\', "/");
        return if rest.is_empty() {
            "~".into()
        } else {
            format!("~/{rest}")
        };
    }
    path.to_string_lossy().into_owned()
}

// ------------------------------------------------------------ state

/// A status-bar notice for one extension.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Notice {
    /// Enabled but not allowed (yet): a click opens the consent sheet.
    NeedsPermission,
    /// Failed or stopped: a click opens Manage extensions.
    Problem(String),
}

/// A consent request waiting for the user.
pub(crate) struct Ask {
    pub name: String,
    pub caps: Vec<Capability>,
    /// `burrow/requestCapability`: answer it.
    pub reply: Option<ConsentReply>,
}

/// The window's extension state (a field of `MainView`).
#[derive(Default)]
pub(crate) struct Extensions {
    pub host: Option<Host>,
    pub launch: Option<Launch>,
    /// `Host::start` has run (after the first paint).
    pub started: bool,
    pub notices: BTreeMap<String, Notice>,
    /// Consent requests not shown yet (a sheet was up).
    pub asks: std::collections::VecDeque<Ask>,
    /// `(name, missing)` already asked about this session. What the
    /// owner declined is kept across launches ([`declines`]).
    pub asked: Vec<(String, Vec<Capability>)>,
    pub overlay: Option<Overlay>,
    pub overlay_gen: usize,
    /// Events from the host's threads, for the UI to handle.
    pub inbox: Arc<std::sync::Mutex<std::collections::VecDeque<ExtEvent>>>,
    // --- library ---
    pub lib: Library,
    /// --- reading slots --- byline markers and the ⋯ sheet.
    pub slots: reading_slots::Slots,
    /// --- onboarding --- the tour's sample extensions, while it runs.
    pub tour: Option<tour::Tour>,
    /// --- auto cross-post --- per post, the sites to start on publish.
    pub auto: auto_crosspost::Auto,
}

impl Extensions {
    /// A palette, consent or manage sheet (or a reading entry's ⋯ sheet)
    /// is up (web views hide).
    pub fn has_overlay(&self) -> bool {
        self.overlay.is_some() || self.slots.sheet.is_some()
    }
}

impl MainView {
    // ------------------------------------------------------------ host

    /// Hook (`MainView::new`): make the host and start it about a second
    /// after the window's first frame. No data folder (a test without
    /// one), no host.
    pub(crate) fn ext_init(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let launch = cx.try_global::<Launch>().cloned().or_else(|| {
            cx.try_global::<crate::connection::Connection>()
                .and_then(|c| Launch::app(c.data_dir.clone()))
        });
        let Some(launch) = launch else {
            return;
        };
        let Some(conf) = cx.try_global::<crate::settings::AppConfig>() else {
            return;
        };
        let hc = host_config(&conf.store, &launch);
        // Host threads put events in the inbox; the UI drains it. In the
        // app a wake-up channel says when (tests drain it themselves with
        // `ext_pump`: GPUI's test scheduler refuses wake-ups from other
        // threads).
        let inbox = self.ext.inbox.clone();
        let (wake, woken) = async_channel::bounded::<()>(1);
        let live = !cfg!(test);
        // The window's backend is a switch: connecting or disconnecting a
        // blyg swaps what's inside it, so the host follows without rewiring.
        let host = new_host(
            hc,
            Arc::new(BackendApi::new(self.backend.clone())),
            move |ev| {
                inbox
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .push_back(ev);
                if live {
                    let _ = wake.try_send(());
                }
            },
        );
        self.ext.host = Some(host.clone());
        // --- picker sources --- the editor's picker asks it for tabs.
        let picker_host = host.clone();
        self.assist
            .update(cx, |a, _| a.set_ext_host(Some(picker_host)));
        self.ext.launch = Some(launch);
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            while woken.recv().await.is_ok() {
                if this
                    .update_in(cx, |v, window, cx| v.ext_pump(window, cx))
                    .is_err()
                {
                    break;
                }
            }
        }));
        // Stop them when the app quits (the host's drop does it too).
        self._subs.push(cx.on_app_quit(move |_, cx| {
            let host = host.clone();
            cx.background_spawn(async move { host.shutdown() })
        }));
        if cfg!(test) {
            return; // tests start it themselves (`ext_start`)
        }
        // The first frame is long painted by then.
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(START_DELAY).await;
            let _ = this.update_in(cx, |v, window, cx| v.ext_start(window, cx));
        }));
    }

    /// Start the enabled extensions (once).
    pub(crate) fn ext_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(host) = self.ext.host.clone() else {
            return;
        };
        if self.ext.started {
            return; // later changes go through `ext_reload`
        }
        self.ext.started = true;
        host.start();
        self.ext_check_missing(window, cx);
    }

    /// Hook (Reload Config, and after consent or Settings wrote the
    /// config): hand the host the config as it is now. Off the main
    /// thread: stopping an extension waits for it.
    pub(crate) fn ext_reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(host), Some(launch)) = (self.ext.host.clone(), self.ext.launch.clone()) else {
            return;
        };
        if self.ext_tour_defer_reload() {
            return; // --- onboarding --- the tour's host isn't the config's
        }
        if !self.ext.started {
            return; // the first start reads the config itself
        }
        let conf = crate::settings::get(cx);
        let hc = host_config(&conf.store, &launch);
        // Problems from a run that's being retried are stale now.
        self.ext
            .notices
            .retain(|_, n| matches!(n, Notice::NeedsPermission));
        let task = cx.background_spawn(async move { host.reload(hc) });
        cx.spawn_in(window, async move |this, cx| {
            task.await;
            let _ = this.update_in(cx, |v, window, cx| {
                v.ext_check_missing(window, cx);
                v.ext_lib_refresh(window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Enabled extensions that were allowed something but now ask for more
    /// (a new vault folder, a manifest that grew): ask once per session,
    /// else leave a notice.
    fn ext_check_missing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(host) = self.ext.host.clone() else {
            return;
        };
        for s in host.status() {
            if !s.enabled || s.missing.is_empty() || s.granted.is_empty() {
                continue;
            }
            if matches!(s.state, ExtState::Missing) {
                continue;
            }
            // Declined before (on any launch): not a problem to nag about.
            let caps = self.ext_to_ask(&s.name, &s.requested, &s.missing);
            if caps.is_empty() {
                continue;
            }
            let key = (s.name.clone(), caps.clone());
            if self.ext.asked.contains(&key) {
                self.ext
                    .notices
                    .insert(s.name.clone(), Notice::NeedsPermission);
                continue;
            }
            self.ext.asked.push(key);
            self.ext_ask(
                Ask {
                    name: s.name,
                    caps,
                    reply: None,
                },
                window,
                cx,
            );
        }
        cx.notify();
    }

    /// Handle every event the host has sent since last time.
    pub(crate) fn ext_pump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        loop {
            let ev = self
                .ext
                .inbox
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .pop_front();
            match ev {
                Some(ev) => self.ext_event(ev, window, cx),
                None => break,
            }
        }
        self.ext_tour_pump(window, cx); // --- onboarding ---
    }

    /// What the host says, on the UI thread.
    pub(crate) fn ext_event(&mut self, ev: ExtEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            ExtEvent::Started { name, .. } => {
                self.ext.slots.forget(&name); // --- reading slots ---
                if self.ext.notices.get(&name) != Some(&Notice::NeedsPermission) {
                    self.ext.notices.remove(&name);
                }
                self.ext_lib_refresh(window, cx);
            }
            ExtEvent::Failed { name, message, .. } => {
                self.ext.notices.insert(name, Notice::Problem(message));
            }
            ExtEvent::Stopped { name, message } => match message {
                Some(m) => {
                    self.ext.notices.insert(name, Notice::Problem(m));
                }
                None => {
                    if matches!(self.ext.notices.get(&name), Some(Notice::Problem(_))) {
                        self.ext.notices.remove(&name);
                    }
                }
            },
            ExtEvent::NeedsConsent { name, requested } => {
                self.ext.asked.push((name.clone(), requested.clone()));
                // All of it declined before: a notice, not the sheet again.
                let caps = self.ext_to_ask(&name, &requested, &requested);
                if caps.is_empty() {
                    self.ext.notices.insert(name, Notice::NeedsPermission);
                    cx.notify();
                    return;
                }
                self.ext_ask(
                    Ask {
                        name,
                        caps,
                        reply: None,
                    },
                    window,
                    cx,
                );
            }
            ExtEvent::Toast { name, text, detail } => {
                let sub = match detail {
                    Some(d) => format!("{d} · {name}"),
                    None => name,
                };
                self.show_toast(text, Some(sub.into()), cx);
            }
            ExtEvent::OpenItem { id, .. } => self.ext_open_item(&id, window, cx),
            ExtEvent::CapabilityRequested {
                name,
                capability,
                reply,
            } => self.ext_ask(
                Ask {
                    name,
                    caps: vec![capability],
                    reply: Some(reply),
                },
                window,
                cx,
            ),
            ExtEvent::BrowserPage { reply, .. } => self.ext_browser_page(reply, window, cx),
            ExtEvent::BrowserOpen { url, reply, .. } => {
                self.ext_browser_open(url, reply, window, cx)
            }
        }
        cx.notify();
    }

    /// `burrow/openItem`, a command's `open`: select the item.
    fn ext_open_item(
        &mut self,
        id: &blyg_core::LocalId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.backend.item(id).is_none() {
            return;
        }
        self.leave_reading();
        self.open_new_draft(id, window, cx);
    }

    /// Hook (publish completion): tell extensions holding
    /// `hooks:itemPublished`. Never blocks.
    pub(crate) fn ext_item_published(
        &self,
        id: &blyg_core::LocalId,
        outcome: &blyg_core::PublishOutcome,
        note: Option<&str>,
    ) {
        if let (Some(host), Some(item)) = (&self.ext.host, self.backend.item(id)) {
            host.item_published(&item, outcome, note);
        }
    }

    /// Write `changes` to the config file (comments kept), then reload the
    /// host. `false` (after a toast) when the file couldn't be written.
    pub(crate) fn ext_write_config(
        &mut self,
        changes: &[(&'static str, Change)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // --- onboarding --- the tour writes nothing.
        if self.ext_tour_refuses("Not during the tour".into(), cx) {
            return false;
        }
        if let Err(e) = crate::settings::write(changes, cx) {
            self.show_toast(e, None, cx);
            return false;
        }
        self.config.restamp(cx);
        self.refresh_problems(cx);
        if self.ext.started {
            self.ext_reload(window, cx);
        } else {
            self.ext_start(window, cx);
        }
        true
    }

    /// Settings › Notes folders and the drawer's "Add folder…": add
    /// `folders` to markdown-notes (enabling it); the consent sheet follows
    /// for the new folders. The drawer then shows the first one added.
    pub(crate) fn ext_add_vaults(
        &mut self,
        folders: &[std::path::PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let texts: Vec<String> = folders.iter().map(|f| vault_text(f)).collect();
        let cfg = crate::settings::get(cx).store.config().clone();
        let (changes, keys) = vault_add_changes(&cfg, &texts);
        // From Settings: out of the way, so the consent sheet can follow.
        if self.sheet.is_open() {
            self.close_sheet(window, cx);
        }
        if keys.is_empty() {
            if changes.is_empty() {
                return self.show_toast("Already a notes folder", None, cx);
            }
            // Only turning it on (the folders were configured already).
            self.ext_write_config(&changes, window, cx);
            return;
        }
        // A new folder is a new question.
        self.ext.asked.retain(|(n, _)| n != NOTES);
        if !self.ext_write_config(&changes, window, cx) {
            return;
        }
        let now = configured_vaults(crate::settings::get(cx).store.config());
        if let Some(v) = now.iter().find(|v| v.key == keys[0]) {
            self.ext_lib_choose(Some(v.library.clone()), window, cx);
        }
        let (what, it) = if keys.len() == 1 {
            let added = now.iter().find(|v| v.key == keys[0]);
            let path = added.map(|v| v.path.clone()).unwrap_or_default();
            (format!("Notes folder: {path}"), "it")
        } else {
            (format!("{} notes folders added", keys.len()), "them")
        };
        self.show_toast(
            what,
            Some(format!("{NOTES} reads and writes {it}, once you allow it").into()),
            cx,
        );
    }

    /// "Remove from Burrow": drop vault `key` from the config (its setting
    /// and folder grant). The folder and its notes stay as they are.
    pub(crate) fn ext_remove_vault(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cfg = crate::settings::get(cx).store.config().clone();
        // --- onboarding --- a sample folder stays where it is.
        if let Some(t) = self.ext.tour.as_ref() {
            let title = t
                .vaults
                .iter()
                .find(|v| v.key == key)
                .map_or_else(String::new, |v| v.title.clone());
            self.ext_tour_refuses(format!("“{title}” would be removed from Burrow"), cx);
            return;
        }
        let Some(gone) = configured_vaults(&cfg).into_iter().find(|v| v.key == key) else {
            return;
        };
        let changes = vault_remove_changes(&cfg, key);
        if self.ext.lib.vault.as_deref() == Some(gone.library.as_str()) {
            self.ext_lib_choose(None, window, cx);
        }
        if self.ext_write_config(&changes, window, cx) {
            self.show_toast(
                format!("Removed “{}” from Burrow", gone.title),
                Some(format!("{} and its notes stay as they are", gone.path).into()),
                cx,
            );
        }
    }

    /// The vaults the config names for markdown-notes, and whether it's on.
    pub(crate) fn ext_vaults(&self, cx: &App) -> (bool, Vec<blyg_ext_notes::VaultSpec>) {
        // --- onboarding --- the tour's sample folders.
        if let Some(t) = self.ext.tour.as_ref() {
            return (true, t.vaults.clone());
        }
        let Some(conf) = cx.try_global::<crate::settings::AppConfig>() else {
            return (false, vec![]);
        };
        let cfg = conf.store.config();
        let on = cfg.extensions_enabled().iter().any(|n| n == NOTES);
        (on, configured_vaults(cfg))
    }

    /// The folder picker for notes folders (several at once); what's
    /// picked is added.
    pub(crate) fn ext_pick_vaults(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // --- onboarding --- no folder picker in the tour.
        if self.ext_tour_refuses("Add folder… asks for a folder of notes".into(), cx) {
            return;
        }
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: true,
            prompt: Some("Add as notes folder".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            if paths.is_empty() {
                return;
            }
            let _ = this.update_in(cx, |v, window, cx| v.ext_add_vaults(&paths, window, cx));
        })
        .detach();
    }

    // ------------------------------------------------------------ context

    /// The screen a command runs from.
    pub(crate) fn ext_screen(&self, window: &Window, cx: &App) -> Screen {
        if self.notes.open && self.notes.has_keyboard(window, cx) {
            Screen::Notes
        } else if self.reading.view != crate::app::reading::View::Posts {
            Screen::Reading
        } else {
            Screen::Posts
        }
    }

    /// What a command runs on (the selection is filled in separately).
    fn ext_context(&self, screen: Screen) -> CommandContext {
        CommandContext {
            item: self
                .current
                .as_ref()
                .filter(|_| screen == Screen::Posts)
                .map(ItemRef::of),
            selection: None,
            reading: self.reading.opened.as_ref().map(|o| ReadingRef {
                subscription_id: o.item.subscription_id.to_string(),
                remote_id: o.item.remote_id.to_string(),
            }),
            screen,
        }
    }

    /// The text selected wherever the user is: the notes drawer (or its
    /// open note), the browser pane's page, the reading pane's post, else
    /// the editor. Web views answer asynchronously; `then` gets the text
    /// ("" when nothing is selected).
    pub(crate) fn ext_selection(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut MainView, String, &mut Window, &mut Context<MainView>) + 'static,
    ) {
        if let Some(text) = self.ext_lib_selection(cx) {
            return then(self, text, window, cx);
        }
        if self.notes.open
            && let Some((sel, _)) = self.notes_selected_passage(cx)
        {
            return then(self, sel, window, cx);
        }
        let (tx, rx) = async_channel::bounded::<String>(1);
        let asked = if self.browser.open {
            self.browser.selection(tx.clone())
        } else if self.studio.reader.active() && self.reading.opened.is_some() {
            self.studio.reader.selection(tx.clone())
        } else {
            false
        };
        if !asked {
            let text = {
                let s = self.editor.read(cx);
                let r = s.selected_range();
                s.value().get(r).unwrap_or_default().to_string()
            };
            let text = if self.current.is_some() {
                text
            } else {
                String::new()
            };
            return then(self, text, window, cx);
        }
        // A page that never answers mustn't make the command look dead.
        cx.spawn(async move |_, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            let _ = tx.try_send(String::new());
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| {
            let text = rx.recv().await.unwrap_or_default();
            let _ = this.update_in(cx, |v, window, cx| then(v, text, window, cx));
        })
        .detach();
    }

    // ------------------------------------------------------------ into the draft

    /// "Copy into post": `block` into the draft (or scratch note) open in
    /// the editor, at its caret, or a new draft when none is open.
    pub(crate) fn ext_insert_into_draft(
        &mut self,
        block: String,
        from: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let block = block.trim_end().to_string();
        if block.trim().is_empty() {
            return self.show_toast("Nothing to copy", None, cx);
        }
        let target = self.current.clone().filter(|c| {
            matches!(c.status, Status::Draft | Status::Scratch)
                && self.notes.id.as_ref() != Some(&c.local_id)
        });
        match target {
            Some(item) => {
                // The caret before anything moves it (opening puts it at the end).
                let (text, cursor) = {
                    let s = self.editor.read(cx);
                    (s.value().to_string(), s.cursor())
                };
                self.leave_reading();
                self.back_to_search(window, cx);
                self.open(&item.local_id, window, cx);
                let now = self.editor.read(cx).value().to_string();
                let cursor = if now == text { cursor } else { now.len() };
                let (new_text, caret) = crate::app::reading::insert_block(&now, cursor, &block);
                self.splice_editor(&now, &new_text, Some(caret), window, cx);
                self.show_toast(
                    format!("Copied into “{}”", crate::vm::item_title(&item)),
                    Some(from.to_string().into()),
                    cx,
                );
            }
            None => {
                let kind = if published_len(&block) > FRAGMENT_LIMIT {
                    Kind::Thread
                } else {
                    Kind::Fragment
                };
                match self.backend.create_draft(kind, &format!("{block}\n\n")) {
                    Ok(id) => {
                        self.open_new_draft(&id, window, cx);
                        self.show_toast("New draft with it", Some(from.to_string().into()), cx);
                    }
                    Err(e) => self.show_toast(format!("Couldn't start a draft: {e}"), None, cx),
                }
            }
        }
    }

    // ------------------------------------------------------------ notices

    /// The status bar's extension notices: "markdown-notes needs
    /// permission" (a click asks), or why one stopped (a click manages).
    pub(crate) fn render_ext_notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (name, notice) = self.ext.notices.iter().next()?;
        let more = self.ext.notices.len() - 1;
        let warn = self.palette.on_status_text(self.palette.warn);
        let link = self.palette.on_status_text(self.palette.accent);
        let (text, action) = match notice {
            Notice::NeedsPermission => (format!("{name} needs permission"), "Allow…"),
            Notice::Problem(m) => (m.clone(), "Extensions…"),
        };
        let text = if more > 0 {
            format!("{text} (+{more})")
        } else {
            text
        };
        let n = name.clone();
        let asks = matches!(notice, Notice::NeedsPermission);
        Some(
            crate::a11y::button("ext.notice", format!("{text}: {action}"))
                .debug_selector(|| "ext-notice".into())
                .flex()
                .items_center()
                .gap(px(6.))
                .min_w_0()
                .max_w(crate::type_scale::len(360.))
                .overflow_hidden()
                .cursor_pointer()
                .hit_tall(18.5)
                .on_click(cx.listener(move |this, _, window, cx| {
                    if asks {
                        this.ext_ask_again(&n, window, cx);
                    } else {
                        this.ext_open_manage(window, cx);
                    }
                }))
                .child(div().truncate().text_color(warn).child(text))
                .child("·")
                .child(
                    div()
                        .flex_none()
                        .text_color(link)
                        .hover(|s| s.underline())
                        .child(action),
                )
                .into_any_element(),
        )
    }

    /// The data folder for consent answers kept across launches (none in
    /// the tour, whose answers are never kept).
    fn ext_declines_dir(&self) -> Option<std::path::PathBuf> {
        if self.ext_tour_on() {
            return None;
        }
        self.ext.launch.as_ref().map(|l| l.data_dir.clone())
    }

    /// Of `missing`, what to ask `name` about: not what the owner declined
    /// against this same capability list.
    fn ext_to_ask(
        &self,
        name: &str,
        requested: &[Capability],
        missing: &[Capability],
    ) -> Vec<Capability> {
        match self.ext_declines_dir() {
            Some(d) => declines::Declines::load(&d).to_ask(name, requested, missing),
            None => missing.to_vec(),
        }
    }

    /// Remember, across launches, that the owner declined `caps` for `name`.
    pub(crate) fn ext_record_declines(&self, name: &str, caps: &[Capability]) {
        let (Some(d), Some(host)) = (self.ext_declines_dir(), self.ext.host.as_ref()) else {
            return;
        };
        let Some(s) = host.status().into_iter().find(|s| s.name == name) else {
            return;
        };
        let _ = declines::Declines::update(&d, |x| x.record(name, &s.requested, caps));
    }

    /// Forget what `name` was refused (turned off, or permissions forgotten).
    pub(crate) fn ext_forget_declines(&self, name: &str) {
        if let Some(d) = self.ext_declines_dir() {
            let _ = declines::Declines::update(&d, |x| x.forget(name));
        }
    }

    /// Reopen the consent sheet for what `name` still lacks.
    pub(crate) fn ext_ask_again(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(host) = self.ext.host.clone() else {
            return;
        };
        let Some(s) = host.status().into_iter().find(|s| s.name == name) else {
            return;
        };
        let caps = if s.missing.is_empty() {
            s.requested
        } else {
            s.missing
        };
        self.ext_show_consent(
            Ask {
                name: name.to_string(),
                caps,
                reply: None,
            },
            window,
            cx,
        );
    }

    /// Something else is on screen that a sheet mustn't cover.
    fn ext_blocked(&self) -> bool {
        self.sheet.is_open()
            || self.reading.sheet.is_some()
            || self.ai.has_overlay()
            || self.ext.has_overlay()
            || self.onboarding.flow.is_some()
            || self.onboarding.tutorial.is_some()
    }

    /// Ask now, or queue it with a notice when a sheet is up.
    fn ext_ask(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        // The same question already on screen or waiting: once is enough.
        if ask.reply.is_none() {
            let showing = matches!(
                &self.ext.overlay,
                Some(Overlay::Consent { name, reply: None, .. }) if *name == ask.name
            );
            let queued = self
                .ext
                .asks
                .iter()
                .any(|a| a.name == ask.name && a.reply.is_none());
            if showing || queued {
                return;
            }
        }
        if self.ext_blocked() {
            if ask.reply.is_none() {
                self.ext
                    .notices
                    .insert(ask.name.clone(), Notice::NeedsPermission);
            }
            self.ext.asks.push_back(ask);
            cx.notify();
            return;
        }
        self.ext_show_consent(ask, window, cx);
    }

    /// After an extension sheet closes: the next queued ask, if any.
    fn ext_next_ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ext_blocked() {
            return;
        }
        if let Some(ask) = self.ext.asks.pop_front() {
            self.ext_show_consent(ask, window, cx);
        }
    }

    // ------------------------------------------------------------ demos

    /// `BLYGGER_DEMO=ext-…` (snapshots; the config decides what runs):
    /// `ext-consent` (an enabled extension's first start), `ext-palette`
    /// (⌃⌘P), `ext-manage`, `ext-notes` (the library in the drawer with a
    /// note open: `BLYGGER_DEMO_NOTE`, default the first in the folder).
    pub(crate) fn ext_demo(
        &mut self,
        scenario: Scene,
        n: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (scenario, n) {
            (_, 0) => self.ext_start(window, cx),
            (s @ (Scene::ExtSlots | Scene::ExtSlotsInspect), n) => {
                self.slots_demo(s, n, window, cx)
            } // --- reading slots ---
            // --- ux 0.28 --- Allow on cross-post's first-start question
            // (config `extension = cross-post`), then a published post
            // edited and ⌘⏎: the Publish sheet with "Then cross-post to".
            (Scene::ExtAutoCrosspost | Scene::ExtAutoCrosspostPalette, 1) => {
                self.ext_allow(window, cx)
            }
            (Scene::ExtAutoCrosspostPalette, 2) => {
                self.open(&blyg_core::LocalId("01J9PX1".into()), window, cx);
                self.ext_toggle_palette(window, cx);
            }
            (Scene::ExtAutoCrosspost, 2) => {
                self.open(&blyg_core::LocalId("01J9PX1".into()), window, cx);
                self.demo_type(" Then the rain came.", window, cx);
                self.publish(window, cx);
            }
            (Scene::ExtPalette, 1) => self.ext_toggle_palette(window, cx),
            (Scene::ExtManage, 1) => self.ext_open_manage(window, cx),
            (Scene::ExtNotes, 1) => self.ext_lib_show(window, cx),
            (Scene::ExtNotes, 2) => {
                let id = crate::dev_flags::get().demo.note.clone().or_else(|| {
                    self.ext
                        .lib
                        .entries
                        .iter()
                        .find(|e| !e.is_dir)
                        .map(|e| e.id.clone())
                });
                if let Some(id) = id.filter(|i| i != "-") {
                    self.ext_lib_open(id, window, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }
}
