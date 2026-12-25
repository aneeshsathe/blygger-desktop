//! Burrow in a browser. The GPUI window can't run in a browser yet (see
//! `README.md`), so this crate compiles the parts of Burrow that aren't
//! pixels to WebAssembly and lets a small page draw them:
//!
//! - the model (`blyg_core::Item`, `Kind`, `Status`, `plain_title`, …);
//! - the view-model, `crates/blyg-app/src/vm.rs`, included as is: the NV
//!   list/omnibar state machine (`ListModel`), the counter, banner, pills,
//!   sync and version labels, highlight ranges, relative time, publish,
//!   delete and discard rules;
//! - the preview: `blyg_render::render_preview` with the app's own quote
//!   resolver and snapshot sanitiser (`crates/blyg-app/src/studio/`);
//! - the app's themes (`crates/blyg-core/themes/`).
//!
//! In the demo, the data is the native fake's invented sample posts, kept in
//! memory and persisted by the page to IndexedDB. Served from a blyg, it is
//! the owner's own posts (`live`): the page fetches the same-origin owner
//! API and this crate decides what to send and what the answers mean
//! (`api`). Nothing here opens a socket.

#![forbid(unsafe_code)]

use blyg_core::{FRAGMENT_LIMIT, Item, Kind, LocalId, Status, SyncStatus};
use chrono::{DateTime, Utc};
use serde::Serialize;
use wasm_bindgen::prelude::*;

pub mod api;
/// `vm.rs` calls `crate::keymap::{hint, hint_owned, keyless_on}`.
mod keymap;
pub mod live;
/// `vm.rs` and `reading/vm.rs` call `crate::platform_text`.
pub mod platform_text;
mod read_api;
pub mod seed;
pub mod shelf; // --- shelf sync --- (studio 0.61)
pub mod store;
pub mod theme;
// --- web-reading ---
pub mod web_feed;
pub mod web_reading; // --- reader order --- (studio 0.68: Feed, Raw, Agentic, Saved)
// --- end web-reading ---
// --- reader view / changelog --- the author's site, changelog display.
pub mod web_changelog;
// --- end reader view / changelog ---
pub mod web_background; // --- background --- (studio 0.61, contract 5.10.0)
// --- web-writing ---
pub mod composer;
pub mod writing;
// --- end web-writing ---
// --- web-parity --- studio parity: mark all read, filters, updates, tokens
pub mod parity;
pub mod syndication; // --- syndication --- copies elsewhere (decision #98)
pub mod web_agentic; // --- web-agentic --- who writes the Agentic feed (studio 0.75)
// --- web 0.78 --- studio 0.78 on the web: the unsubscribe trash, the Aa
// row, Discard in plain view, the TK position warning.
pub mod web_clips;
pub mod web_editor;
pub mod web_format;
pub mod web_judging; // --- background judging --- judging other blygs' changes (studio 0.83)
pub mod web_settings; // --- web settings --- the studio's Settings page (studio 0.83)
pub mod web_setup; // --- web setup --- the studio's setup and what's-new walk (studio 0.83)
pub mod web_theme; // --- custom theme --- the studio's custom-theme editor (studio 0.83)
pub mod web_trash; // --- video clips --- attach image or video (studio 0.81-0.83)

/// The native app's view-model, compiled unchanged.
#[path = "../../blyg-app/src/vm.rs"]
pub mod vm;

pub mod studio;

/// The native app's reading view-model, compiled unchanged.
pub mod reading;

/// `crate::app::notes::link`, which the reading view-model calls: the
/// native app's `notes` module also holds the notes drawer, which needs
/// GPUI, so this forwards to the one shared `vm::markdown_link`.
pub mod app {
    pub mod notes {
        pub fn link(title: &str, url: &str) -> String {
            crate::vm::markdown_link(title, url)
        }
    }
}

/// `crate::fake::reading_seed`, for the reading view-model's own tests.
#[cfg(test)]
pub mod fake {
    pub use crate::seed::reading_seed;
}

use store::WebStore;
use studio::resolver::{StoreResolver, render_kind};
use vm::{EnterAction, ListModel, PublishDecision, SyncDot};

/// The preview's own stylesheet when no blyg's is at hand. Copied from
/// `crates/blyg-app/src/studio/style_cache.rs` (`BUILTIN_CSS`), which also
/// reads the filesystem and so isn't included here.
pub const BUILTIN_CSS: &str = r#"
:root { --paper: #fffff8; --ink: #111; --muted: #6b665d; --accent: #a4271b; --rule: #dcd6c9; --wash: rgba(17,17,17,0.04); color-scheme: light dark; }
@media (prefers-color-scheme: dark) {
  :root { --paper: #161513; --ink: #e4dfd3; --muted: #9a9489; --accent: #e0775a; --rule: #2f2d29; --wash: rgba(228,223,211,0.05); }
}
html { background: var(--paper); }
body { margin: 0; padding: 30px 38px 60px; background: var(--paper); color: var(--ink);
  font: 17px/1.7 Literata, "Iowan Old Style", Charter, Georgia, serif; -webkit-font-smoothing: antialiased; }
article { max-width: 36em; margin: 0 auto; }
a { color: var(--accent); text-decoration-thickness: 1px; text-underline-offset: 2px; }
h1, h2, h3, h4 { font-weight: 400; font-style: italic; line-height: 1.2; margin: 1.4em 0 0.5em; }
h1 { font-size: 1.8rem; } h2 { font-size: 1.5rem; } h3 { font-size: 1.25rem; }
p, ul, ol, pre, table, figure { margin: 0 0 0.9em; }
.item-content > :first-child { margin-top: 0; }
blockquote { margin: 1rem 0; padding: 0.6rem 0.9rem; border-left: 3px solid var(--rule); background: var(--wash); border-radius: 0 4px 4px 0; }
blockquote > :last-child { margin-bottom: 0; }
blockquote.blyg-transclusion { font-size: 0.94rem; }
.blyg-provenance, blockquote.blyg-transclusion > p:last-child small { color: var(--muted); font: 12px/1.4 Inter, -apple-system, system-ui, sans-serif; }
code, pre { font: 0.86em/1.5 "SF Mono", Menlo, monospace; }
pre { padding: 0.7em 0.9em; overflow-x: auto; background: var(--wash); border-radius: 4px; }
hr { border: 0; border-top: 1px solid var(--rule); margin: 1.6em 0; }
img { max-width: 100%; height: auto; }
table { border-collapse: collapse; } th, td { border-bottom: 1px solid var(--rule); padding: 0.2em 0.6em; text-align: left; }
figcaption { color: var(--muted); font: 12px/1.4 Inter, -apple-system, system-ui, sans-serif; margin-top: 4px; word-break: break-all; }
.stub-cite { color: var(--muted); font-size: 0.9rem; }
"#;

#[wasm_bindgen(start)]
pub fn start() {
    #[cfg(target_family = "wasm")]
    console_error_panic_hook::set_once();
}

fn at(ms: f64) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(ms as i64).unwrap_or_default()
}

fn rfc(ms: f64) -> String {
    at(ms).to_rfc3339()
}

fn json<T: Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "null".into())
}

/// The status bar's dot, as a class name for the page.
fn dot_class(d: vm::SyncDot) -> &'static str {
    match d {
        vm::SyncDot::Green => "green",
        vm::SyncDot::Amber => "amber",
        vm::SyncDot::Busy => "busy",
        vm::SyncDot::Grey => "grey",
        vm::SyncDot::Red => "red",
    }
}

fn level_class(l: vm::Level) -> &'static str {
    match l {
        vm::Level::Normal => "",
        vm::Level::Warn => "warn",
        vm::Level::Over => "over",
    }
}

/// `text` HTML-escaped, with every match of `query` in `<mark>`.
fn highlighted(text: &str, query: &str) -> String {
    let mut out = String::new();
    let mut last = 0;
    for r in vm::highlight_ranges(text, query) {
        out.push_str(&blyg_render::escape_html(&text[last..r.start]));
        out.push_str("<mark>");
        out.push_str(&blyg_render::escape_html(&text[r.clone()]));
        out.push_str("</mark>");
        last = r.end;
    }
    out.push_str(&blyg_render::escape_html(&text[last..]));
    out
}

#[derive(Serialize)]
struct Row {
    id: String,
    title_html: String,
    kind: &'static str,
    pill: String,
    pill_pub: bool,
    dot: bool,
    dot_tip: Option<String>,
    when: String,
    selected: bool,
    shelved: bool,
}

#[derive(Serialize)]
struct Current {
    id: Option<String>,
    content: String,
    kind: &'static str,
    kind_label: &'static str,
    counter: String,
    level: &'static str,
    banner: Option<&'static str>,
    version: String,
    permalink: Option<String>,
    status: &'static str,
    /// The new-post status line, while a ⌘N post is open.
    new_post: Option<String>,
    shelved: bool,
    /// What a reply stub answers (`host · title`), for the editor's header.
    stub_of: Option<String>,
    /// Live mode: the blyg changed this post under your edit.
    conflict: Option<live::ConflictView>,
    /// Live mode: an edit the blyg hasn't got yet.
    pending: bool,
    /// Published at least once (v1 or later): versions, withdraw.
    published: bool,
    /// Published, with edits since (Discard changes applies).
    has_edits: bool,
    /// --- web 0.78 --- Discard shows in plain view (studio's
    /// `discard-offer.ts`: `vm::discard_changes` would act, offline aside).
    discard_offer: bool,
    /// --- web 0.78 --- the TK position warning for the text now, if this
    /// edit moves a generated scope's AI label (`blyg_core::tk_order`).
    tk_warning: Option<String>,
    /// --- private items --- what Publish will do, from the blyg's
    /// `defaultVisibility`: Publish, Add version or Publish publicly.
    publish_button: &'static str,
}

#[derive(Serialize)]
struct View {
    title: String,
    query: String,
    hint: String,
    wants_create: bool,
    rows: Vec<Row>,
    current: Option<Current>,
    sync: String,
    sync_dot: &'static str,
    /// How many rows at the top are shelved (a hairline goes under them).
    shelf_len: usize,
    /// The shelf strip: every shelved post, in order, filtered or not.
    shelf: Vec<read_api::ShelfRow>,
    /// `live` (the blyg's own posts) or `demo` (the sample data).
    mode: &'static str,
    /// The line that says which, for the page's header.
    mode_label: String,
    /// Live, before your posts first arrived: no "No matches" yet.
    loading: bool,
}

#[derive(Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Outcome {
    Open {
        id: String,
    },
    Create {
        id: String,
    },
    Nothing,
    Toast {
        message: String,
    },
    Shake {
        message: String,
    },
    Sheet {
        title: String,
        next_version: u32,
    },
    /// `ok` names the confirming button: the act, in the studio's words
    /// ("Discard draft", "Discard changes"), so two discards never share
    /// one "Discard".
    Confirm {
        title: String,
        body: String,
        ok: String,
    },
    Published {
        version: u32,
        permalink: String,
        note: Option<String>,
    },
    /// Live mode: the page publishes `id` on the blyg.
    RemotePublish {
        id: String,
        note: Option<String>,
    },
    /// Live mode: the page restores `id` to `version` on the blyg.
    RemoteRestore {
        id: String,
        version: u32,
    },
    // --- web-writing --- a published post: withdraw it (confirmed) instead.
    AskWithdraw,
    // --- end web-writing ---
}

fn status_name(s: Status) -> &'static str {
    match s {
        Status::Draft => "draft",
        Status::Public => "public",
        Status::Withdrawn => "withdrawn",
        Status::Scratch => "scratch",
        // --- private items --- the blyg's own word.
        Status::Private => blyg_core::api::wire::PRIVATE_STATUS,
    }
}

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Fragment => "fragment",
        Kind::Thread => "thread",
    }
}

/// The main window's state: the store, the NV list, and what's open.
#[wasm_bindgen]
pub struct Burrow {
    store: WebStore,
    list: ListModel,
    rd: seed::Reading,
    /// A ⌘N post: `Some(None)` before its first keystroke, then its id.
    new_post: Option<Option<LocalId>>,
    /// The row selected before ⌘N, where ↑/↓ go on from.
    before_new: Option<LocalId>,
    sync: SyncStatus,
    publishing: bool,
    offline: bool,
    /// Live: what the reading list was last read whole under, kept with
    /// its own snapshot (`reading_json`).
    reading_seen: store::Seen,
    /// The reading list changed since `reading_json` last wrote it.
    reading_dirty: bool,
    /// Live: the reading list was read (or held from a last visit), so an
    /// empty stream is empty, not still loading.
    reading_in: bool,
    /// Live: your posts were read (or held from a last visit).
    items_in: bool,
    /// --- new notice --- The reading rows this browser had when the news
    /// was last told, so a refresh can say how many came in since
    /// (`reading_news_seen`). `None` until it is armed: a browser holding
    /// nothing has no news, and a start's own fill isn't news.
    news: Option<std::collections::HashSet<String>>,
    /// Live: what the hoppers and the thumbs were last read whole under,
    /// when they're read on their own (`live::LISTS`). Not persisted: the
    /// first refresh after a load reads them once.
    side_seen: std::collections::BTreeMap<String, store::Seen>,
    /// Live: how often to check `GET /api/changes`, and the backoff.
    pace: live::Pace,
    /// Live: each list's safety net (`live::Net`). Not persisted.
    nets: std::collections::BTreeMap<String, live::Net>,
    /// Live: conditional reads (contract 6, no `GET /api/changes`): each
    /// path's last body and ETag, and whether the counters are gone.
    /// Not persisted: a load asks its first refresh unconditionally.
    cond: live::Conditional,
    /// Each reading row's stream excerpt, by key, with a fingerprint of
    /// the text it was made from (`read_api` `excerpt_of`): rendering
    /// thousands of posts' Markdown on every redraw was most of a phone's
    /// redraw.
    excerpts: std::cell::RefCell<std::collections::HashMap<String, (u64, String)>>,
    /// --- web 0.80 --- what each stub answers, by its key, worked out once
    /// per change of the rows (`read_api` `irt_of`): a target imported
    /// after its reply is labelled from the next change on.
    irts: std::cell::RefCell<std::collections::HashMap<String, Option<read_api::Irt>>>,
    /// The stream's order (`read_api` `placed`), as indices into the
    /// reading rows, worked out once per change of the rows instead of on
    /// every redraw (one every 30 s, over thousands of posts). Whatever
    /// changes a row calls `rows_changed`.
    placed: std::cell::RefCell<Option<(usize, Vec<usize>)>>,
    /// --- unread kept --- The unread-only view last drawn (its source,
    /// lens and query) and the posts read while it showed: they stay in it
    /// until you leave it, or reload the page (the web has no other
    /// refresh by hand), as the studio's unread view keeps them.
    unread_kept: std::cell::RefCell<(String, std::collections::HashSet<String>)>,
    // --- web-reading --- sources, subscriptions, mentions, peek.
    wr: web_reading::WebReading,
    // --- end web-reading ---
    // --- web-writing --- settings, contacts, uploads, versions read.
    writing: writing::Writing,
    // --- end web-writing ---
    /// --- web-parity --- the studio-parity screens' state.
    parity: parity::Parity,
    /// --- web-agentic --- the Agentic feed tab and its settings.
    ag: web_agentic::WebAgentic,
}

#[wasm_bindgen]
impl Burrow {
    /// Open the store: `saved` is a previous `to_json()`, else the sample data.
    #[wasm_bindgen(constructor)]
    pub fn new(now_ms: f64, saved: Option<String>) -> Burrow {
        let now = at(now_ms);
        let store = saved
            .as_deref()
            .and_then(WebStore::from_json)
            .unwrap_or_else(|| WebStore::seeded(now));
        let mut b = Burrow::from_parts(store, seed::reading(now));
        // --- private items --- the demo's private posts, in Reading.
        b.place_private_rows();
        b
    }

    /// Back to the sample data.
    pub fn reset(&mut self, now_ms: f64) {
        *self = Burrow::new(now_ms, None);
    }

    pub fn to_json(&self) -> String {
        self.store.to_json()
    }

    /// A Burrow over `store` and the reading list `rd`, with the marks the
    /// store holds put over the rows. Live mode starts here too, without
    /// building the demo's sample data first (a cold start's cost).
    pub(crate) fn from_parts(store: WebStore, mut rd: seed::Reading) -> Burrow {
        let mut list = ListModel::default();
        list.set_query("", store.arrange(store.items()).0);
        for r in &mut rd.rows {
            let key = read_api::key_of(r);
            if let Some(v) = store.read.get(&key) {
                r.read_version = *v;
            }
            if let Some(h) = store.hopped.get(&key) {
                r.hoppers = h.clone();
            }
        }
        Burrow {
            store,
            list,
            rd,
            new_post: None,
            before_new: None,
            sync: SyncStatus::Synced,
            publishing: false,
            offline: false,
            reading_seen: store::Seen::default(),
            reading_dirty: false,
            reading_in: true,
            items_in: true,
            news: None, // --- new notice --- armed when a refresh settles
            side_seen: Default::default(),
            pace: Default::default(),
            nets: Default::default(),
            cond: Default::default(),
            excerpts: Default::default(),
            irts: Default::default(),
            placed: Default::default(),
            unread_kept: Default::default(),
            // --- web-reading ---
            wr: Default::default(),
            // --- end web-reading ---
            writing: Default::default(), // --- web-writing ---
            parity: Default::default(),  // --- web-parity ---
            ag: Default::default(),      // --- web-agentic ---
        }
    }

    fn current_id(&self) -> Option<LocalId> {
        match &self.new_post {
            Some(id) => id.clone(),
            None => self.list.selected().cloned(),
        }
    }

    fn current_item(&self) -> Option<Item> {
        self.current_id().and_then(|id| self.store.item(&id))
    }

    /// Leaving a ⌘N post while it's empty deletes it (no blank items).
    fn leave_new_post(&mut self) {
        if let Some(Some(id)) = self.new_post.take()
            && self
                .store
                .item(&id)
                .is_some_and(|i| i.content_md.trim().is_empty())
        {
            self.store.delete(&id);
            self.list.remove(&id);
        }
        self.before_new = None;
    }

    fn refresh(&mut self) {
        let q = self.list.query().to_string();
        self.list.refresh(self.results(&q));
    }

    /// The store's matches for `q`, shelved posts first (with an empty
    /// `q`, those the Posts filter keeps; `parity/filters.rs`).
    fn results(&self, q: &str) -> Vec<Item> {
        self.store.arrange(self.filtered(q, self.store.search(q))).0
    }

    /// After a change to the open post: fresh results, and the post stays
    /// open. Selected if the filter lists it; otherwise it stays open
    /// unlisted, as a ⌘N post does, rather than the editor jumping to
    /// whatever row is first.
    fn keep_open(&mut self, id: &LocalId) {
        self.refresh();
        if self.list.results().iter().any(|i| &i.local_id == id) {
            self.list.select(id);
            self.new_post = None;
            self.before_new = None;
        } else {
            self.new_post = Some(Some(id.clone()));
        }
    }

    /// Everything the page draws, as JSON.
    pub fn view(&self, now_ms: f64) -> String {
        let now = at(now_ms);
        let q = self.list.trimmed_query().to_string();
        let sel = self.current_id();
        let rows = self
            .list
            .results()
            .iter()
            .map(|it| Row {
                id: it.local_id.0.clone(),
                title_html: highlighted(&vm::truncate_chars(&vm::item_title(it), 140), &q),
                kind: vm::kind_label(it.kind),
                pill: vm::pill(it).0,
                pill_pub: vm::pill(it).1,
                dot: vm::has_unpublished_edits(it),
                dot_tip: vm::edits_tip(it),
                when: vm::relative_time(&it.updated, now),
                selected: sel.as_ref() == Some(&it.local_id),
                shelved: self.store.is_shelved(&it.local_id),
            })
            .collect();
        let shelf_len = self
            .list
            .results()
            .iter()
            .take_while(|i| self.store.is_shelved(&i.local_id))
            .count();
        let default = self.default_visibility(); // --- private items ---
        let current = match (&self.new_post, self.current_item()) {
            (Some(None), _) => Some(Current {
                id: None,
                content: String::new(),
                kind: "fragment",
                kind_label: vm::kind_label(Kind::Fragment),
                counter: vm::counter(Kind::Fragment, 0).0,
                level: "",
                banner: None,
                version: String::new(),
                permalink: None,
                status: "new",
                new_post: Some(keymap::hint(NEW_NOTE).into()),
                shelved: false,
                stub_of: None,
                conflict: None,
                pending: false,
                published: false,
                has_edits: false,
                discard_offer: false,
                tk_warning: None,
                publish_button: parity::notebook::publish_button(default, Status::Scratch, 0),
            }),
            (_, Some(it)) => {
                let chars = it.char_count();
                let (counter, level) = vm::counter(it.kind, chars);
                Some(Current {
                    id: Some(it.local_id.0.clone()),
                    kind: kind_name(it.kind),
                    kind_label: vm::kind_label(it.kind),
                    counter,
                    level: level_class(level),
                    banner: vm::banner(it.kind, chars),
                    version: vm::version_label(&it),
                    permalink: it.permalink.clone(),
                    status: status_name(it.status),
                    new_post: (self.new_post.is_some() && it.status == Status::Scratch)
                        .then(|| keymap::hint(NEW_NOTE).into()),
                    shelved: self.store.is_shelved(&it.local_id),
                    stub_of: self.stub_label(&it),
                    conflict: self.conflict_view(&it.local_id),
                    pending: it.pending_sync,
                    published: it.version > 0,
                    has_edits: vm::has_unpublished_edits(&it),
                    discard_offer: web_editor::discard_offer(&it),
                    tk_warning: self.tk_warning(&it),
                    publish_button: parity::notebook::publish_button(
                        default, it.status, it.version,
                    ),
                    content: it.content_md,
                })
            }
            _ => None,
        };
        let sync = if self.offline {
            SyncStatus::Offline {
                pending: self.store.pending(),
            }
        } else {
            self.sync
        };
        let (label, dot) = self.status_of_open(sync);
        let origin = self.origin_str();
        json(&View {
            title: vm::window_title(Some(&origin)),
            mode: if self.is_live() { "live" } else { "demo" },
            mode_label: if self.is_live() {
                format!(
                    "Live · your posts on {}",
                    origin
                        .trim_start_matches("https://")
                        .trim_start_matches("http://")
                )
            } else {
                "Demo · invented sample posts, kept in this browser. Nothing is sent anywhere."
                    .into()
            },
            query: self.list.query().to_string(),
            hint: self.list.hint(),
            wants_create: self.list.wants_create(),
            rows,
            current,
            sync: label,
            sync_dot: dot_class(dot),
            shelf_len,
            shelf: self.shelf_rows(now),
            loading: self.is_live() && !self.items_in,
        })
    }

    /// The status bar's sync label and dot, for the open post: a scratch
    /// note is never sent, so it's never "synced"; a conflict is a choice
    /// to make, not a failure. Otherwise `vm::sync_label`.
    fn status_of_open(&self, sync: SyncStatus) -> (String, SyncDot) {
        let open = self.current_item();
        if !self.publishing {
            if open.as_ref().is_some_and(|i| i.conflict)
                || (sync == SyncStatus::Error && !self.store.live.conflicts.is_empty())
            {
                return (CONFLICT_LABEL.into(), SyncDot::Amber);
            }
            if open.as_ref().is_some_and(|i| i.status == Status::Scratch)
                && !matches!(sync, SyncStatus::Offline { .. })
            {
                return (SCRATCH_LABEL.into(), SyncDot::Grey);
            }
        }
        vm::sync_label(sync, self.publishing)
    }

    /// The omnibar changed: filter live, the selection jumps to the first
    /// match and the editor shows it (NV).
    pub fn set_query(&mut self, query: &str) {
        self.leave_new_post();
        let results = self.results(query);
        self.list.set_query(query, results);
    }

    /// ↑/↓ in the omnibar. Returns the newly selected id, if it changed.
    pub fn move_selection(&mut self, delta: i32) -> Option<String> {
        if self.new_post.is_some() {
            let back = self.before_new.clone();
            self.leave_new_post();
            if let Some(id) = back {
                self.list.select(&id);
            }
        }
        self.list.move_selection(delta as isize).map(|id| id.0)
    }

    /// ⏎ in the omnibar: open the selection, or create a draft from the
    /// query when nothing matches.
    pub fn enter(&mut self, now_ms: f64) -> String {
        match self.list.enter() {
            EnterAction::Open(id) => json(&Outcome::Open { id: id.0 }),
            EnterAction::Create(text) => {
                let id = self.create_draft(&text, now_ms);
                json(&Outcome::Create { id })
            }
            // --- capture --- no page fetch here: the address is its own text.
            EnterAction::LinkFragment(url) => {
                let id = self.create_draft(&crate::vm::markdown_link("", &url), now_ms);
                json(&Outcome::Create { id })
            }
            EnterAction::Nothing => json(&Outcome::Nothing),
        }
    }

    /// A row clicked.
    pub fn open(&mut self, id: &str) {
        self.leave_new_post();
        self.list.select(&LocalId(id.into()));
    }

    /// A draft seeded with `text`; the omnibar clears and it's selected.
    pub fn create_draft(&mut self, text: &str, now_ms: f64) -> String {
        self.leave_new_post();
        let id = self.store.insert(
            Kind::Fragment,
            text,
            Status::Draft,
            &rfc(now_ms),
            now_ms as i64,
        );
        self.list.set_query("", self.results(""));
        self.list.select(&id);
        self.touched();
        id.0
    }

    /// ⌘N: an empty editor; nothing exists until the first keystroke.
    pub fn new_post(&mut self) {
        self.leave_new_post();
        self.before_new = self.list.selected().cloned();
        self.list.clear_selection();
        self.new_post = Some(None);
    }

    /// Every keystroke in the editor. Returns true if the store changed.
    pub fn edit(&mut self, text: &str, now_ms: f64) -> bool {
        if let Some(None) = self.new_post {
            if text.is_empty() {
                return false;
            }
            let id = self.store.insert(
                Kind::Fragment,
                text,
                Status::Scratch,
                &rfc(now_ms),
                now_ms as i64,
            );
            self.new_post = Some(Some(id.clone()));
            self.refresh();
            self.list.select(&id);
            return true;
        }
        let Some(id) = self.current_id() else {
            return false;
        };
        if !self.store.save(&id, text, &rfc(now_ms)) {
            return false;
        }
        if let Some(it) = self.store.item(&id) {
            if it.status != Status::Scratch {
                self.touched();
            }
            self.list.update_item(it);
        }
        true
    }

    fn touched(&mut self) {
        if !self.offline {
            self.sync = SyncStatus::Saving;
        }
    }

    /// The debounce ran out and the page wrote the store to IndexedDB: the
    /// demo's push. `phase` is `"syncing"` then `"synced"`.
    pub fn sync_phase(&mut self, phase: &str) {
        if self.offline {
            return;
        }
        self.sync = match phase {
            "syncing" => SyncStatus::Syncing,
            "saving" => SyncStatus::Saving,
            "error" => SyncStatus::Error,
            _ => {
                // Live, "synced" is the outbox's to say (`pending_sync`).
                if !self.is_live() {
                    self.store.mark_synced();
                }
                SyncStatus::Synced
            }
        };
    }

    /// The demo's network switch: offline keeps changes waiting.
    pub fn set_offline(&mut self, offline: bool) -> usize {
        let pending = self.store.pending();
        self.offline = offline;
        if !offline {
            self.sync = if pending > 0 {
                SyncStatus::Syncing
            } else {
                SyncStatus::Synced
            };
        }
        pending
    }

    pub fn is_offline(&self) -> bool {
        self.offline
    }

    /// ⌘T: fragment ⇄ thread.
    pub fn toggle_kind(&mut self, now_ms: f64) -> String {
        let Some(it) = self.current_item() else {
            return json(&Outcome::Nothing);
        };
        if self.is_live() && it.version > 0 {
            return json(&Outcome::Toast {
                message: "A published post keeps its kind".into(),
            });
        }
        let kind = match it.kind {
            Kind::Fragment => Kind::Thread,
            Kind::Thread => Kind::Fragment,
        };
        self.store.set_kind(&it.local_id, kind, &rfc(now_ms));
        if let Some(it) = self.store.item(&it.local_id) {
            if it.status != Status::Scratch {
                self.touched();
            }
            self.list.update_item(it);
        }
        json(&Outcome::Toast {
            message: match kind {
                Kind::Thread => {
                    "Now a thread: no length limit, and it can quote other blygs".into()
                }
                Kind::Fragment => "Now a fragment: 1000 characters max".into(),
            },
        })
    }

    /// ⌘⏎: what publishing the open post would do (`vm::publish_decision`).
    pub fn publish_check(&self) -> String {
        let Some(it) = self.current_item() else {
            return json(&Outcome::Toast {
                message: "Nothing to publish yet".into(),
            });
        };
        if self.offline {
            return json(&Outcome::Toast {
                message: "Publishing needs the blyg. Your edits are kept until you're back online."
                    .into(),
            });
        }
        // A fragment over the limit shakes, scratch or not: publishing it
        // would quietly make it a thread (the README's rule; ⌘T says so).
        let decision = if it.over_limit() {
            PublishDecision::Shake
        } else {
            vm::publish_decision(&it)
        };
        json(&match decision {
            PublishDecision::Shake => Outcome::Shake {
                message: keymap::hint(
                    "Too long to publish as a fragment. Press ⌘T to make it a thread.",
                )
                .into(),
            },
            PublishDecision::AlreadyPublished(v) => Outcome::Toast {
                message: format!("Already published as v{v}"),
            },
            PublishDecision::Empty => Outcome::Toast {
                message: "Nothing to publish yet".into(),
            },
            PublishDecision::Sheet {
                title,
                next_version,
            } => Outcome::Sheet {
                title,
                next_version,
            },
        })
    }

    /// The publish sheet's ⏎. Live, `remote_publish` for the page to send;
    /// the sample blyg publishes at once (nothing leaves the page). ---
    /// private items --- with the visibility the sheet chose, if any, and
    /// refused when the blyg would refuse it (`parity::notebook`).
    pub fn publish(&mut self, note: &str, now_ms: f64) -> String {
        self.publish_as(note, now_ms)
    }

    /// ⌘D: the open scratch note becomes a draft.
    pub fn make_draft(&mut self, now_ms: f64) -> String {
        let Some(it) = self.current_item() else {
            return json(&Outcome::Toast {
                message: "Nothing to save as a draft yet".into(),
            });
        };
        if let Some(why) = vm::make_draft_blocked(&it) {
            return json(&Outcome::Toast {
                message: why.into(),
            });
        }
        let kind = self.store.promote(&it.local_id, &rfc(now_ms));
        self.touched();
        self.keep_open(&it.local_id);
        json(&Outcome::Toast {
            message: if kind == Some(Kind::Thread) && it.kind == Kind::Fragment {
                format!("Saved as a draft · now a thread: over {FRAGMENT_LIMIT} characters")
            } else {
                "Saved as a draft".into()
            },
        })
    }

    /// ⇧⌘⌫: what deleting the open post means (`vm::discard`).
    pub fn delete_check(&self) -> String {
        let Some(it) = self.current_item() else {
            return json(&Outcome::Nothing);
        };
        json(&match vm::discard(&it) {
            // The studio's words for a draft (`authoring.tsx:2395`); it has
            // no scratch notes, which are still deleted.
            vm::Discard::Delete => {
                let noun = vm::discard_noun(&it);
                let draft = noun == "draft";
                Outcome::Confirm {
                    title: if draft {
                        "Discard this draft? It was never published.".into()
                    } else {
                        format!("Delete this {noun}?")
                    },
                    body: format!(
                        "“{}” will be gone. This can't be undone.",
                        vm::truncate_chars(&vm::item_title(&it), 48)
                    ),
                    ok: if draft { "Discard draft" } else { "Delete" }.into(),
                }
            }
            // --- web-writing --- published posts are withdrawn, not deleted.
            vm::Discard::Withdraw => Outcome::AskWithdraw,
            vm::Discard::AlreadyWithdrawn => Outcome::Toast {
                message: "Already withdrawn".into(),
            },
        })
    }

    pub fn delete(&mut self) -> String {
        let Some(it) = self.current_item() else {
            return json(&Outcome::Nothing);
        };
        let noun = vm::discard_noun(&it);
        self.new_post = None;
        self.before_new = None;
        self.queue_delete(&it);
        self.store.delete(&it.local_id);
        self.list.remove(&it.local_id);
        json(&Outcome::Toast {
            message: format!("{} deleted", capitalise(noun)),
        })
    }

    /// ⌥⌘Z: whether the open post's unpublished changes can be discarded.
    pub fn discard_check(&self) -> String {
        let Some(it) = self.current_item() else {
            return json(&Outcome::Nothing);
        };
        json(&match vm::discard_changes(&it, self.offline) {
            Ok(v) => Outcome::Confirm {
                title: "Discard unpublished changes?".into(),
                body: format!(
                    "“{}”: the editor goes back to v{v} as published. You can't undo this.",
                    vm::truncate_chars(&vm::item_title(&it), 48)
                ),
                ok: "Discard changes".into(),
            },
            Err(why) => Outcome::Toast {
                message: why.into(),
            },
        })
    }

    pub fn discard(&mut self, now_ms: f64) -> String {
        let Some(it) = self.current_item() else {
            return json(&Outcome::Nothing);
        };
        let Ok(v) = vm::discard_changes(&it, self.offline) else {
            return json(&Outcome::Nothing);
        };
        if self.is_live() {
            return json(&Outcome::RemoteRestore {
                id: it.local_id.0,
                version: v,
            });
        }
        match self.store.restore(&it.local_id, v, &rfc(now_ms)) {
            Some(it) => {
                self.list.update_item(it);
                json(&Outcome::Toast {
                    message: format!("Back to v{v} as published"),
                })
            }
            None => json(&Outcome::Nothing),
        }
    }

    /// The open post's preview: a complete, sandboxable document, rendered
    /// as the native studio preview renders it. `nonce` comes from the
    /// page's `crypto.getRandomValues` (std has no clock or RNG here).
    pub fn preview_page(&self, nonce: &str, dark: bool) -> String {
        let (md, kind, item) = match self.current_item() {
            Some(it) => (it.content_md.clone(), it.kind, Some(it)),
            None => (String::new(), Kind::Fragment, None),
        };
        let out = self.render(&md, kind, item.as_ref());
        let body = blyg_render::article_html(render_kind(kind), &out.html, None, None);
        let scheme = if dark {
            ":root { --paper: #161513; --ink: #e4dfd3; --muted: #9a9489; --accent: #e0775a; --rule: #2f2d29; --wash: rgba(228,223,211,0.05); color-scheme: dark; }"
        } else {
            ":root { --paper: #fffff8; --ink: #111; --muted: #6b665d; --accent: #a4271b; --rule: #dcd6c9; --wash: rgba(17,17,17,0.04); color-scheme: light; }"
        };
        page_shell(&format!("{BUILTIN_CSS}\n{scheme}\n"), &body, nonce)
    }

    /// The preview's counts, for the status bar (quotes, links, AI spans,
    /// what would stop publish).
    pub fn preview_stats(&self) -> String {
        let Some(it) = self.current_item() else {
            return String::new();
        };
        let s = self.render(&it.content_md, it.kind, Some(&it)).stats;
        let mut parts = Vec::new();
        let n =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        if s.quotes > 0 {
            parts.push(n(s.quotes, "quote", "quotes"));
        }
        if s.links > 0 {
            parts.push(n(s.links, "link", "links"));
        }
        if s.ai_spans > 0 {
            parts.push(n(s.ai_spans, "AI span", "AI spans"));
        }
        if s.videos > 0 {
            parts.push(n(s.videos, "video", "videos"));
        }
        if s.images > 0 {
            parts.push(n(s.images, "image", "images"));
        }
        let blocking = s.unresolved.len() + s.ungenerated + s.tk_errors.len();
        if blocking > 0 {
            parts.push(n(
                blocking,
                "issue would stop publish",
                "issues would stop publish",
            ));
        }
        parts.join(" · ")
    }

    /// Burrow's themes (`crates/blyg-core/themes/`), as JSON.
    pub fn themes() -> String {
        json(&theme::all())
    }
}

impl Burrow {
    fn render(&self, md: &str, kind: Kind, item: Option<&Item>) -> blyg_render::Rendered {
        let opts = blyg_render::RenderOpts {
            mount: self.origin_str(),
            self_id: item.and_then(|i| i.server_id.as_ref()).map(|s| s.0.clone()),
            ..blyg_render::RenderOpts::default()
        };
        let resolver = if md.contains("[[") {
            let theirs = self
                .rd
                .rows
                .iter()
                .filter(|r| !blyg_core::own::is_own_row(r))
                .cloned()
                .collect();
            StoreResolver::new(self.store.items(), theirs, &[], &opts.mount)
        } else {
            StoreResolver::empty(&opts.mount)
        };
        // --- web-writing --- `@handle` → its contact's link, then its
        // h-card; this page's uploads from their thumbnails.
        let handles = self.w_before_render(md);
        let src = handles.as_ref().map_or(md, |(t, _)| t.as_str());
        let mut out = blyg_render::render_preview(src, render_kind(kind), &resolver, &opts);
        self.w_after_render(
            &mut out.html,
            handles.as_ref().map_or(&[], |(_, u)| u.as_slice()),
        );
        out
        // --- end web-writing ---
    }

    /// For tests: the open post's id.
    pub fn current(&self) -> Option<String> {
        self.current_id().map(|id| id.0)
    }
}

const NEW_NOTE: &str = "New note · saved in this browser · ⌘D draft · ⌘⏎ publish";
/// The status bar on a scratch note: kept here, never sent.
const SCRATCH_LABEL: &str = "on this device only";
/// The status bar while the blyg holds a newer copy of a post you edited.
const CONFLICT_LABEL: &str = "edited elsewhere · choose a copy";

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

// --- lang ---
static PAGE_LANG: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());

/// The `lang` of the preview pages (`en` until set): the desktop's `lang`
/// setting, for the web app. Nothing calls it from the page yet.
#[wasm_bindgen]
pub fn set_page_lang(lang: &str) {
    if let Ok(mut l) = PAGE_LANG.write() {
        *l = lang.trim().to_string();
    }
}
// --- end lang ---

/// `blyg_render::page_shell_with`, with the nonce passed in: the original
/// seeds its nonce from `SystemTime::now()`, which panics in
/// `wasm32-unknown-unknown`. Same document otherwise.
pub fn page_shell(theme_css: &str, body: &str, nonce: &str) -> String {
    let style_safe = |css: &str| css.replace("</", "<\\/");
    let lang = PAGE_LANG.read().map(|l| l.clone()).unwrap_or_default();
    format!(
        "<!doctype html>\n<html lang=\"{lang}\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{csp}\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>Preview</title>\n<style>{theme}</style>\n<style>{studio}</style>\n</head>\n<body>\n{body}\n\
         <script nonce=\"{nonce}\">{script}</script>\n</body>\n</html>\n",
        csp = blyg_render::escape_html(&blyg_render::csp(nonce)),
        lang = blyg_render::shell_lang(Some(&lang)),
        theme = style_safe(theme_css),
        studio = style_safe(&blyg_render::studio_css()),
        script = blyg_render::preview_script(),
    )
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod live_tests;

#[cfg(test)]
mod order_tests; // the one list order, and your posts in Reading

#[cfg(test)]
mod studio69_tests;

#[cfg(test)]
mod hardening_tests; // the mount, API paths, CSP and escaping

#[cfg(test)]
mod ux_tests;

#[cfg(test)]
mod flow_tests; // the 0.29 flow pass: what felt lost, jumpy or chatty

#[cfg(test)]
mod web_polish_tests;

#[cfg(test)]
mod web_agentic_tests;

#[cfg(test)]
mod web_lists_tests;

// --- web 0.78 --- studio 0.78 on the web.
#[cfg(test)]
mod web078_tests;

#[cfg(test)]
mod web080_tests;

#[cfg(test)]
mod web_fixes_080_tests;

#[cfg(test)]
mod web_labels_tests;

#[cfg(test)]
mod web_clips_tests;

#[cfg(test)]
mod web_backup_tests;

#[cfg(test)]
mod web_settings_tests;

#[cfg(test)]
mod ut038_tests;

// --- web setup --- the studio's setup and what's-new walk (studio 0.83).
#[cfg(test)]
mod web_setup_tests;

// --- custom theme --- the studio's custom-theme editor (studio 0.83).
#[cfg(test)]
mod web_theme_tests;

// --- background judging --- judging other blygs' changes (studio 0.83).
#[cfg(test)]
mod web_judging_tests;

#[cfg(test)]
mod ut039_tests;
