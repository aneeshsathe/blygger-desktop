//! Reading & management screens, and the version UI.
//!
//! A child module of `app`, so it can extend `MainView` directly; `app.rs`
//! keeps only small, delimited hooks (the view switcher, the body swap, the
//! sheet overlay, and event forwarding). The screens:
//!
//! - **Reading** (⌘R): one row per post; edited posts on top with
//!   "edited · vN"; the author's notes since you read it, and a text diff only
//!   when the version you read was pinned. The version pill `‹ vN ▾ ›` shows
//!   only the current and pinned versions of someone else's post.
//! - **Mentions** (⌘⇧M): a list, never a count; a dot for new.
//! - **Subscriptions** (⌘⇧S): subscribe (preview first), unsubscribe,
//!   pause/resume, blogroll.
//! - **Versions** (⌘Y) of your own post: full private history, restore, pin
//!   (type-to-confirm).
//! - **Site settings** (Blyg › Site Settings…): the blyg's title, bio, links.
//! - **Quote picker** (⌘K, threads only): inserts `![[id]]` from held items.
//! - **Lineage** (⌃⌘J): a post's neighbours one step each way, walkable, with
//!   the reader's actions on a ring (`lineage.rs`, model in `lineage_vm.rs`).

#[cfg(test)]
mod a11y_body_tests;
#[cfg(test)]
mod a11y_press_tests;
#[cfg(test)]
mod a11y_reading_tests;
#[cfg(test)]
mod a11y_walk_tests;
#[cfg(test)]
pub(crate) mod ax_sent;
// --- agentic feed --- studio 0.69's edition in the Agentic feed tab.
pub(crate) mod agentic;
#[cfg(test)]
mod agentic_driver_tests; // --- agentic driver ---
#[cfg(test)]
mod agentic_tests;
#[cfg(test)]
mod agentic_thread_tests;
pub(crate) mod agentic_writer; // --- agentic writer --- Burrow's AI writes the edition
#[cfg(test)]
mod agentic_writer_tests;
pub(crate) mod background; // --- background --- placements and rules (studio 0.61)
#[cfg(test)]
mod background_tests;
mod change_lead;
pub(crate) mod in_response; // --- in response to --- (studio 0.79)
#[cfg(test)]
mod in_response_tests; // --- in response to --- (studio 0.79) // --- background ---
// --- reader view / changelog --- the author's own page in the reader's
// slot, and what an opened post shows of its changelog.
pub(crate) mod changelog_view;
#[cfg(test)]
mod site_settings_keys_tests;
#[cfg(test)]
mod site_settings_mode_tests;
pub(crate) mod site_view;
#[cfg(test)]
mod site_view_tests;
// --- reading compose --- the compose box along the reading screen's foot.
pub(crate) mod compose;
pub(crate) mod count_read; // --- studio 0.71 --- when an entry counts as read
// --- browse --- following links, quotes and stubs inside the reader.
pub(crate) mod browse;
// --- ux 0.29 --- which columns fit beside the open post.
#[cfg(test)]
mod browse_tests;
pub(crate) mod demo; // --- buttons --- (pub(crate): the toolbar demo snapshots too)
pub(crate) mod lineage; // --- lineage --- (the editor's line draws its glyph)
pub(crate) mod lineage_vm;
pub(crate) mod pane_fit;
// --- lineage --- the ⌃⌘J sheet zoomed out to two hops (`−`).
mod list;
pub(crate) mod marks;
pub(crate) mod maths_text; // --- ux 0.28 --- formulas in cards, as text // --- read/unread --- (and Mark All Read)
// --- catch up --- the conversation leading to a post, oldest first (⇧C).
pub(crate) mod catchup;
mod mentions;
pub(crate) mod mentions_feed; // --- contacts --- the Mentions smart feed
pub(crate) mod mentions_vm; // --- contacts --- why a post is in it (the web compiles it too)
// --- contacts --- the address book, the Mentions screen's Sent side, and
// the Subscriptions screen's poll status (a child here: it uses the
// screens' helpers).
#[path = "../contacts/mod.rs"]
pub(crate) mod contacts;
// --- end contacts ---
pub(crate) mod discover; // --- discover --- (studio 0.60, desktop only)
#[cfg(test)]
mod discover_tests; // --- discover --- who writes each blyg
// --- reader order --- studio 0.68's tabs: the Feed's order and controls, Raw.
pub(crate) mod feed;
#[cfg(test)]
mod feed_tests;
pub(crate) mod feed_vm;
pub(crate) mod neighbourhood;
#[cfg(test)]
mod neighbourhood_tests;
mod neighbourhood_view;
pub(crate) mod opml; // --- OPML import/export ---
pub(crate) mod retry_reads; // --- studio 0.71 --- Retry reads
// --- own posts --- your published posts as a reading source, and the
// reading actions on them from the Posts view.
pub(crate) mod hoppers; // --- hoppers ---
#[cfg(test)]
mod hoppers_tests;
#[cfg(test)]
mod mark_all_tests; // --- unread counts / mark all read ---
#[cfg(test)]
mod opml_tests;
pub(crate) mod own;
pub(crate) mod pick_vm; // --- read/unread ---
mod quote_picker;
#[cfg(test)]
mod retry_reads_tests; // --- studio 0.71 --- Retry reads
pub(crate) mod shelf_lens; // --- shelf sync --- the Shelf lens, + Add to shelf
pub(crate) mod site_settings; // --- parity WP11 --- its Mode and picker choices
// --- stream --- (issue #1: the default reading mode)
pub(crate) mod stream;
pub(crate) mod stream_vm;
// --- quote targets --- (issue #3)
pub(crate) mod original;
// --- responses --- (issue #7)
pub(crate) mod responses;
mod subscriptions;
mod trash; // --- trash --- the unsubscribe trash (studio 0.78)
#[cfg(test)]
mod trash_tests;
// --- stub quotes --- the stub editor's hint line and passage chooser.
pub(crate) mod stub_bar;
mod versions;
// --- private items --- Notebook mode: the `private` source and its cards.
pub(crate) mod private;
// --- reader folders --- the Reader's sources pane (smart feeds, folders).
pub(crate) mod sources;
pub(crate) mod sources_vm;
pub(crate) mod vm;

#[cfg(test)]
mod compose_tests; // --- reading compose ---
#[cfg(test)]
mod count_read_tests; // --- studio 0.71 --- when an entry counts as read
#[cfg(test)]
mod link_click_keys_tests;
#[cfg(test)]
mod own_tests; // --- own posts ---
#[cfg(test)]
mod perf_tests; // the reading screens at scale
#[cfg(test)]
mod pick_all_keys_tests;
#[cfg(test)]
mod private_tests;
mod read_mark; // opening a post marks its row, in place
#[cfg(test)]
mod read_mark_agreement_tests; // the in-place mark and a re-read agree
#[cfg(test)]
mod read_mark_tests;
#[cfg(test)]
mod sources_tests; // --- reader folders ---
#[cfg(test)]
mod stream_tests;
#[cfg(test)]
mod studio069_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod ux029_content_tests;
#[cfg(test)]
mod ux029_keys_tests;
#[cfg(test)]
mod ux029_layout_tests; // --- ux 0.29 --- layout
#[cfg(test)]
mod ux_reading_tests; // --- ux 0.28 --- // --- ux 0.29 ---

use std::collections::{HashMap, HashSet};

use blyg_core::{
    CoreError, LocalId, Mention, PinnedVersion, ReadingItem, RemoteVersion, Settings, SubId,
    SubscribePreview, Subscription, Version,
};
use gpui_kit::base::input::{InputState, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::MainView;
use crate::a11y::A11y as _;
use crate::a11y::Scrolls as _;
use crate::theme::Rule;
use crate::theme_ext::Round as _;
use crate::theme_ext::Selected;
use crate::type_scale::{TextSize, UiText as _, len};
use vm::Key; // --- themes --- dividers

gpui_kit::actions!(
    blygger,
    [
        ShowReading,
        ShowMentions,
        ShowSubscriptions,
        ShowVersions,
        ShowLineage,
        QuotePicker,
        SiteSettings,
        SubscribeTo,
    ]
);

/// Which screen the main window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Posts,
    Reading,
    Mentions,
    Subscriptions,
}

impl View {
    pub const ALL: [View; 4] = [
        View::Posts,
        View::Reading,
        View::Mentions,
        View::Subscriptions,
    ];

    pub fn label(self) -> &'static str {
        match self {
            View::Posts => "Posts",
            View::Reading => "Reading",
            View::Mentions => "Responses",
            View::Subscriptions => "Subscriptions",
        }
    }

    /// The keymap action that shows it.
    pub fn action(self) -> &'static str {
        match self {
            View::Posts => "FocusSearch",
            View::Reading => "ShowReading",
            View::Mentions => "ShowMentions",
            View::Subscriptions => "ShowSubscriptions",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            View::Posts => crate::keymap::hint("⌘L"),
            View::Reading => crate::keymap::hint("⌘R"),
            View::Mentions => crate::keymap::hint("⇧⌘M"),
            View::Subscriptions => crate::keymap::hint("⌃⇧⌘S"),
        }
    }
}

/// --- a11y --- (HIG 01:A3) [`crate::a11y::keyed`] for a post: its
/// subscription and remote id.
pub(crate) fn ax_post(name: &'static str, key: &Key) -> ElementId {
    crate::a11y::keyed(name, format_args!("{}-{}", key.0, key.1))
}

/// --- a11y --- (HIG 01:A3) What a screen reader's `action` on `d` does:
/// `f` on the view. (A control's own press and way into view are its
/// [`crate::a11y::Answers`]: a second handler would run as well.)
pub(crate) fn on_ax<E: StatefulInteractiveElement>(
    d: E,
    action: gpui_kit::accesskit::Action,
    cx: &Context<MainView>,
    f: impl Fn(&mut MainView, &mut Window, &mut Context<MainView>) + 'static,
) -> E {
    crate::a11y::on_action(d, action, on_view(cx, f))
}

/// `f` on the view, for [`crate::a11y::Answers`].
pub(crate) fn on_view(
    cx: &Context<MainView>,
    f: impl Fn(&mut MainView, &mut Window, &mut Context<MainView>) + 'static,
) -> impl Fn(&mut Window, &mut gpui_kit::App) + 'static {
    let view = cx.entity().downgrade();
    move |window, cx| {
        view.update(cx, |this, cx| f(this, window, cx)).ok();
    }
}

/// Something fetched from the server on demand.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Load<T> {
    #[default]
    Idle,
    Loading,
    Ready(T),
    /// The server lacks the read extensions (404).
    Unavailable,
    Failed(String),
}

impl<T> Load<T> {
    pub fn ready(&self) -> Option<&T> {
        match self {
            Load::Ready(t) => Some(t),
            _ => None,
        }
    }

    fn from_result(r: blyg_core::Result<T>) -> Self {
        match r {
            Ok(t) => Load::Ready(t),
            Err(CoreError::NotFound) => Load::Unavailable,
            Err(e) => Load::Failed(e.to_string()),
        }
    }
}

/// The key context of the reading body (user keybinding configs may name it).
pub const CONTEXT: &str = "Reading";

/// The header hints' one line (`MainView::header_hints`).
const HINT_LINE_H: f32 = 18.;
/// Between two of them.
const HINT_GAP: f32 = 5.;

pub const NOT_AVAILABLE: &str = "Not available on this server";
pub const NOT_AVAILABLE_SUB: &str = "This blyg doesn't have the owner-API read extensions \
     (GET /api/reading/imported, /api/mentions, /api/settings). See docs/SERVER.md.";

/// A reading item open in the detail pane.
pub struct Opened {
    pub key: Key,
    /// As it was when opened: `read_version` is the version read *before*
    /// this visit, so "edited since you read it" survives marking it read.
    pub item: ReadingItem,
    pub changelog: Load<Vec<RemoteVersion>>,
    /// Current + pinned only, oldest first.
    pub shown: Load<Vec<RemoteVersion>>,
    /// The pinned version you last read, when it was pinned: diff base.
    pub diff_base: Option<PinnedVersion>,
    /// Index into `shown` of the version on screen.
    pub ix: Option<usize>,
    pub dropdown: bool,
    pub pins: HashMap<u32, Load<PinnedVersion>>,
    pub diff_vs_now: bool,
    // --- responses --- posts here that quote, stub or fork this one.
    pub responses: Vec<blyg_core::Response>,
}

impl Opened {
    /// The version on screen when it's a pin (not the current one).
    pub fn pinned_on_screen(&self) -> Option<&RemoteVersion> {
        let shown = self.shown.ready()?;
        let v = shown.get(self.ix?)?;
        (!v.current).then_some(v)
    }

    /// The current version is pinned too (one entry in the pill, marked
    /// current): Fork forks it without stepping anywhere.
    pub fn current_is_pinned(&self) -> bool {
        self.shown
            .ready()
            .is_some_and(|s| s.iter().any(|v| v.current && v.pinned))
    }
}

/// Your own post's history (⌘Y).
pub struct OwnVersions {
    pub id: LocalId,
    pub list: Load<Vec<Version>>,
    pub sel: Option<u32>,
    /// The post as last read off the UI thread: the pane draws every frame
    /// and must not read the store (`refresh_own_post`).
    pub item: blyg_core::Item,
    /// Responses to it in your network: (origin, server id, the list).
    pub network: Option<(String, String, Vec<blyg_core::Response>)>,
}

#[expect(clippy::large_enum_variant, reason = "one sheet at a time")]
pub enum RSheet {
    /// Type-to-confirm pin of your own version.
    Pin {
        id: LocalId,
        version: u32,
        input: Entity<InputState>,
        error: Option<String>,
        busy: bool,
    },
    Restore {
        id: LocalId,
        version: u32,
        next: u32,
        dirty: bool,
        focus: FocusHandle,
    },
    Subscribe {
        input: Entity<InputState>,
        /// The URL the preview was made for.
        previewed: Option<(String, SubscribePreview)>,
        error: Option<String>,
        busy: bool,
    },
    Site {
        title: Entity<InputState>,
        name: Entity<InputState>,
        bio: Entity<InputState>,
        links: Entity<TextareaState>,
        /// IANA zone; shown only when the server has the setting (studio 0.8).
        timezone: Entity<InputState>,
        load: Load<Settings>,
        error: Option<String>,
        busy: bool,
        focus: FocusHandle,
        /// The radios, checkboxes and Save, as ⇥ stops (user test 0.38.0).
        stops: crate::app::sheet::stops::Stops,
        /// The settings as read: Save writes what differs from them.
        read: Option<Settings>,
    },
    // --- reader folders --- New Folder… / Rename…
    Folder {
        input: Entity<InputState>,
        /// Renaming this folder (else a new one).
        rename: Option<String>,
        /// File this subscription in the new folder once it's made
        /// ("Move to folder › New Folder…").
        then_file: Option<SubId>,
        error: Option<String>,
        /// The name the error is about.
        tried: String,
    },
    /// --- subscription names --- Rename… a subscription.
    SubName {
        input: Entity<InputState>,
        sub: SubId,
        error: Option<String>,
        busy: bool,
    },
    /// Lineage (⌃⌘J).
    Lineage(Box<lineage::Sheet>),
    /// --- catch up --- the conversation leading to a post (⇧C).
    CatchUp(Box<catchup::Sheet>),
    /// --- hoppers --- Hopper › on a post: each hopper with a check.
    HopperPick {
        /// The open post, or the posts picked in the list.
        keys: Vec<Key>,
        /// The post (or "3 posts"), as the sheet names it.
        title: String,
        /// The highlighted row (the hoppers, then "New Hopper…").
        sel: usize,
        focus: FocusHandle,
    },
    /// --- hoppers --- New Hopper…, Rename…, Description….
    HopperName {
        input: Entity<InputState>,
        what: hoppers::NameFor,
        error: Option<String>,
        /// The text the error is about (⏎ also reports a change).
        tried: String,
        busy: bool,
    },
    /// --- hoppers --- Make Public… or Delete…, asked first.
    HopperConfirm {
        id: String,
        what: hoppers::Confirm,
        error: Option<String>,
        busy: bool,
        focus: FocusHandle,
    },
    /// --- private items --- "Make public": asked first, naming the public
    /// collections the raise would show it on.
    RaisePublic {
        id: LocalId,
        /// The post, as the question names it.
        title: String,
        /// Its public collections (`Backend::item_hoppers`, filtered), read
        /// when the question is asked.
        hoppers: Load<Vec<blyg_core::api::wire::ItemHopper>>,
        focus: FocusHandle,
    },
    /// --- OPML --- Import Subscriptions from OPML… (preview, run, summary).
    Opml(Box<opml::Sheet>),
    /// --- discover --- Discover Blygs… (blygger.com's directory).
    Discover(Box<discover::Sheet>),
    /// The `[[` / `![[` picker with its own search box (⌘K, or typing the
    /// brackets with `picker_typing = panel`).
    Quote {
        target: LocalId,
        input: Entity<InputState>,
        sel: usize,
        /// Opened by typing `![[` / `[[`: where that text was taken from,
        /// and the text itself, so esc can put it back.
        typed: Option<(usize, String)>,
        /// Link (`[[id]]`) or quote (`![[id]]`).
        kind: crate::composer::picker::PickKind,
        /// What the search found for the box and the filters.
        rows: Vec<blyg_core::Pickable>,
        /// --- picker sources --- the extension tabs, and a count that
        /// drops a stale answer.
        ext_tabs: crate::composer::picker::TabState,
        tab_gen: usize,
    },
}

/// The space over an open post's header.
pub(crate) const ABOVE_POST: f32 = 14.;

pub struct State {
    pub view: View,
    pub focus: FocusHandle,
    /// Reading rows in display order (stable while the screen is open).
    pub rows: Vec<ReadingItem>,
    pub sel: Option<Key>,
    pub opened: Option<Opened>,
    pub list_scroll: UniformListScrollHandle,
    pub subs: Vec<Subscription>,
    pub sub_sel: usize,
    /// A subscription whose "Unsubscribe" was clicked once (click again).
    pub unsub_confirm: Option<SubId>,
    /// --- trash --- The blyg's unsubscribe trash (`None`: it keeps none),
    /// and the entry whose "Delete now" was clicked once (click again).
    pub trash: Option<blyg_core::trash::Trash>,
    pub purge_confirm: Option<SubId>,
    pub mentions: Load<Vec<Mention>>,
    pub mentions_seen: HashSet<String>,
    pub show_hidden: bool,
    /// Responses' row cursor: the selected mention's id (j/k).
    pub mention_sel: Option<String>,
    pub own: Option<OwnVersions>,
    pub sheet: Option<RSheet>,
    pub sheet_gen: usize,
    pub available: bool,
    /// The reading search field (made on first show; it needs a window).
    pub search: Option<Entity<InputState>>,
    /// The reading search, as typed. Filters `rows` into `shown`.
    pub query: String,
    /// Indices into `rows` that match `query`, in display order: what the
    /// list shows and ↑/↓ move through.
    pub shown: Vec<usize>,
    /// The last search's matches (indices into `rows`) and its normalized
    /// query: a query typed further only searches those again.
    searched: (String, Vec<usize>),
    /// The next `refilter` follows typing only (the rows are as they were).
    narrow: bool,
    // --- stream ---
    /// Stream (the default) or Reader (list + post), remembered in state.json.
    pub mode: stream_vm::ReadMode,
    pub stream: stream::Stream,
    // --- quote targets ---
    /// The version to show once the post being opened has its versions
    /// (a quote's version), when it's current or pinned.
    pub want_version: Option<u32>,
    // --- responses --- (and lineage)
    /// Every post's lineage edges over what this Mac holds (the rows,
    /// `own_posts` and the mentions): the glyph's two sides, and its counts
    /// when the node doesn't serve them (`blyg_core::lineage::Local`).
    pub lineage: blyg_core::lineage::Local,
    /// The glyph counts the node serves (`lineage-glyph`), by reading entry
    /// key (`blyg_core::lineage::imported_key`). Empty when it doesn't.
    pub served: HashMap<String, blyg_core::lineage::LineageSummary>,
    /// Your own published posts, and your blyg's origin
    /// (`MainView::own_lineage`).
    pub own_posts: Vec<blyg_core::Item>,
    pub own_origin: Option<String>,
    // --- reader folders --- the Reader's three panes.
    /// Local folders, in order, and subscription id → folder id.
    pub folders: Vec<blyg_core::Folder>,
    pub filed: HashMap<SubId, String>,
    /// --- hoppers --- the blyg's hoppers, in its order.
    pub hoppers: Vec<blyg_core::Hopper>,
    /// --- private items --- the keys of the rows the blyg calls private
    /// (`private::keys`): the one place the screen asks whether a row in
    /// hand is a notebook row. Rebuilt wherever `rows` is.
    pub private_keys: HashSet<Key>,
    /// --- hoppers --- rows held only because a hopper read returned them
    /// (posts this Mac doesn't hold): listed under their hopper, nowhere else.
    pub hopper_only: HashSet<Key>,
    /// --- hoppers --- hopper id → its posts in its own order (newest added
    /// first): how a hopper's list is ordered.
    pub hopper_order: HashMap<String, Vec<Key>>,
    /// What the list shows (Reader mode; the stream shows everything).
    pub source: sources_vm::Source,
    /// Which pane has the keyboard.
    pub pane: sources_vm::Pane,
    /// The sources pane is shown (⌥⌘S), and its width (drag its edge).
    pub sources_open: bool,
    pub sources_w: f32,
    /// The sources pane's scroll (its ornament asks where the rows end).
    pub sources_scroll: ScrollHandle,
    /// Folders whose subscriptions are hidden.
    pub collapsed: HashSet<String>,
    /// Posts opened since the source was picked: they stay listed even when
    /// they no longer match (read in "All unread", no longer More like this in "More like this").
    pub sticky: HashSet<Key>,
    /// How many times `reading_changed` ran (a sync burst should be one).
    pub refreshes: u64,
    /// --- studio 0.71 --- Retry reads is running (`retry_reads.rs`).
    pub retrying: bool,
    /// The sources pane's (or a subscription's) context menu.
    pub src_menu: Option<sources::SourceMenu>,
    /// (origin, avatar URL) of every cached profile, for the source rows.
    pub avatars: Vec<(String, String)>,
    /// --- stub quotes --- a passage selected in the editor preview's quote.
    pub stub: Option<stub_bar::Pick>,
    /// --- read/unread --- posts picked in the list (⌘-click, ⇧-click, ⌘A).
    pub picked: pick_vm::Picked,
    /// --- undo --- What the last undo or redo restored, marked for a
    /// moment (`app/undo.rs`), and which marking that is.
    pub undo_marked: Option<crate::app::undo::Marked>,
    pub undo_marked_gen: u64,
    // --- background ---
    /// The stream cards' "V3: …" leads, asked once a session.
    pub leads: change_lead::Leads,
    /// --- browse --- the walk, the link answers, the history pane.
    pub browse: browse::Browse,
    /// --- reading compose --- the compose box.
    pub compose: compose::Compose,
    /// --- trails --- your trails, the current one, the bar's field.
    pub trails: crate::app::trails::Trails,
    /// --- shelf sync --- the shelf's posts, in its order (the Shelf lens).
    pub shelved: Vec<Key>,
    /// --- agentic feed --- the edition and the tab's name (studio 0.69).
    pub agentic: agentic::Agentic,
    /// --- agentic writer --- Burrow's own AI writing the edition.
    pub agentic_writer: agentic_writer::Writer,
    /// --- contacts --- the Mentions smart feed's posts.
    pub mentioned: mentions_feed::Feed,
    // --- reader view / changelog ---
    /// The author's-site view (`open-posts-on-site`).
    pub site: site_view::SiteView,
    /// The blyg's changelog settings and the summaries asked this session.
    pub changelogs: changelog_view::Changelogs,
    // --- end reader view / changelog ---
    /// --- background --- whether the blyg has Background (studio 0.61), and
    /// its rules for Settings.
    pub background: background::Background,
    /// --- reader order --- the Feed's order and each row's place in it.
    pub feed: feed::Feed,
    /// --- studio 0.71 --- when an entry counts as read (`readerMarkRead`).
    pub count_read: count_read::CountRead,
}

impl State {
    /// The text changed size: the lists that keep their rows' heights
    /// measure them again, and stay where they were read to.
    pub(crate) fn remeasure(&self) {
        self.stream.list.remeasure();
        if let Some(RSheet::CatchUp(s)) = &self.sheet {
            s.list.remeasure();
        }
    }

    pub fn new(backend: &dyn blyg_core::Backend, cx: &mut App) -> Self {
        let data_dir = cx
            .try_global::<crate::connection::Connection>()
            .map(|c| c.data_dir.clone());
        // --- reader order --- the Feed's order; its places are worked
        // out off the UI thread when Reading opens (`feed_rebuild`).
        let rows = vm::order(backend.reading());
        let feed = feed::Feed::new(backend.reader_order());
        Self {
            view: View::Posts,
            focus: cx.focus_handle(),
            rows,
            sel: None,
            opened: None,
            list_scroll: UniformListScrollHandle::new(),
            subs: backend.subscriptions(),
            sub_sel: 0,
            unsub_confirm: None,
            trash: None,         // --- trash ---
            purge_confirm: None, // --- trash ---
            mentions: Load::Idle,
            mentions_seen: HashSet::new(),
            show_hidden: false,
            mention_sel: None,
            own: None,
            sheet: None,
            sheet_gen: 0,
            available: backend.read_extensions_available(),
            search: None,
            query: String::new(),
            shown: Vec::new(),
            searched: Default::default(),
            narrow: false,
            mode: stream_vm::load_mode(
                cx.try_global::<crate::connection::Connection>()
                    .map(|c| c.data_dir.as_path()),
            ),
            stream: stream::Stream::new(),
            want_version: None,
            lineage: Default::default(),
            served: HashMap::new(),
            own_posts: Vec::new(),
            own_origin: None,
            folders: backend.folders(),
            filed: backend.subscription_folders(),
            hoppers: backend.hoppers(),
            hopper_only: hoppers::unheld_keys(backend),
            // --- private items --- `rows` here is the backend's reading
            // list, which holds none of yours; `reading_with_own` fills both.
            private_keys: HashSet::new(),
            hopper_order: backend.hopper_order(),
            source: sources_vm::Source::default(),
            pane: sources_vm::Pane::default(),
            sources_open: sources::load_open(data_dir.as_deref()),
            sources_scroll: ScrollHandle::new(),
            sources_w: sources::load_width(data_dir.as_deref()),
            collapsed: HashSet::new(),
            sticky: HashSet::new(),
            refreshes: 0,
            retrying: false,
            src_menu: None,
            avatars: sources::avatars(backend),
            stub: None,
            picked: Default::default(),
            undo_marked: None,
            undo_marked_gen: 0,
            leads: Default::default(), // --- background ---
            browse: Default::default(),
            // --- reading compose --- kept in state.json, except on the sample
            // data (BLYGGER_FAKE shares the real data dir; its text mustn't
            // turn up in the real box).
            compose: compose::Compose::new(
                data_dir
                    .clone()
                    .filter(|_| crate::connection::mode(cx) != Some(crate::connection::Mode::Fake)),
            ),
            trails: crate::app::trails::Trails::load(backend), // --- trails ---
            shelved: shelf_lens::keys(backend),                // --- shelf sync ---
            agentic: Default::default(),                       // --- agentic feed ---
            agentic_writer: Default::default(),                // --- agentic writer ---
            mentioned: Default::default(),                     // --- contacts ---
            // --- reader view / changelog ---
            site: site_view::SiteView::new(data_dir.clone()),
            changelogs: Default::default(),
            background: Default::default(),
            feed,
            count_read: count_read::CountRead::new(backend.reader_mark_read()), // --- studio 0.71 ---
        }
        .refiltered()
    }

    fn refiltered(mut self) -> Self {
        self.refilter();
        self
    }

    /// Recompute `shown` after `rows` or `query` changed.
    pub fn refilter(&mut self) {
        let searched = self.search();
        // --- reader folders --- Reader lists the selected source only.
        self.shown = if self.mode == stream_vm::ReadMode::Reader {
            sources_vm::filter_source(
                &self.rows,
                &searched,
                &self.source,
                &self.filed,
                &self.sticky,
                chrono::Utc::now(),
            )
        } else {
            sources_vm::stream_rows(&self.rows, &searched) // --- background ---
        };
        // --- contacts --- the Mentions feed lists what it holds.
        if self.mode == stream_vm::ReadMode::Reader && self.source == sources_vm::Source::Mentions {
            self.shown = self.mentions_shown(&searched);
        }
        // --- private items --- the notebook lists the private rows, in the
        // one list order the rest follow.
        if self.mode == stream_vm::ReadMode::Reader && self.source == sources_vm::Source::Private {
            self.shown = self.private_shown(&searched);
        }
        // --- hoppers --- a post only a hopper holds shows under it alone.
        let in_hopper = match (&self.mode, &self.source) {
            (stream_vm::ReadMode::Reader, sources_vm::Source::Hopper(h)) => Some(h),
            _ => None,
        };
        if !self.hopper_only.is_empty() && in_hopper.is_none() {
            let only = &self.hopper_only;
            let rows = &self.rows;
            self.shown
                .retain(|&i| rows.get(i).is_none_or(|r| !only.contains(&vm::key(r))));
        }
        // --- hoppers --- a hopper lists its posts in its own order.
        if let Some(order) = in_hopper.and_then(|h| self.hopper_order.get(h)) {
            hoppers::in_hopper_order(&self.rows, &mut self.shown, order);
        }
        // --- reader order --- the Feed's order (pace-layered or not), or Raw's;
        // held (nothing listed) until its first places arrive.
        feed::arrange(
            &self.rows,
            &mut self.shown,
            self.mode,
            &self.source,
            &self.feed,
        );
        if self.feed_waiting() {
            self.shown.clear();
        }
        // --- trails --- a trail lists its held stops, in its order.
        if let (stream_vm::ReadMode::Reader, sources_vm::Source::Trail(t)) =
            (&self.mode, &self.source)
        {
            let keys = self.trails.keys(t);
            self.shown = crate::app::trails::in_trail_order(&self.rows, &searched, &keys);
        }
        // --- shelf sync --- the Shelf lens lists its held posts, in its order.
        if self.mode == stream_vm::ReadMode::Reader
            && self.source == sources_vm::Source::Smart(sources_vm::Smart::Shelf)
        {
            self.shown = crate::app::trails::in_trail_order(&self.rows, &searched, &self.shelved);
        }
        // --- agentic feed --- the edition's held posts, in its order.
        if self.mode == stream_vm::ReadMode::Reader
            && self.source == sources_vm::Source::Smart(sources_vm::Smart::Agentic)
        {
            let keys = self.agentic.keys().to_vec();
            self.shown = crate::app::trails::in_trail_order(&self.rows, &searched, &keys);
        }
        self.stream.sync(&self.rows, &self.shown);
        // --- read/unread --- picks the list no longer shows let go.
        if !self.picked.is_empty() {
            let keys: Vec<vm::Key> = self.shown_rows().map(vm::key).collect();
            self.picked.retain_shown(&keys);
        }
        // --- own posts --- your rows are counted from the posts themselves.
        self.lineage = blyg_core::lineage::Local::build_borrowed(
            &own::theirs(&self.rows),
            &self.own_posts,
            self.own_origin.as_deref(),
            self.mentions.ready().map(Vec::as_slice).unwrap_or(&[]),
        );
    }

    /// `vm::filter(&self.rows, &self.query)`. While the query is only typed
    /// further (`narrow`), a row that didn't match before can't match now,
    /// so only the last matches are searched again: each keystroke scans
    /// fewer posts instead of every post's text.
    fn search(&mut self) -> Vec<usize> {
        let q = vm::normalize_query(&self.query);
        let (prev, hits) = &self.searched;
        let narrowing = std::mem::take(&mut self.narrow)
            && q.contains(prev.as_str())
            && hits.iter().all(|&i| i < self.rows.len());
        let out = if narrowing {
            hits.iter()
                .copied()
                .filter(|&i| vm::matches_query(&self.rows[i], &self.query))
                .collect()
        } else {
            vm::filter(&self.rows, &self.query)
        };
        self.searched = (q, out.clone());
        out
    }

    /// The next `refilter` only follows a change of `query` (the rows
    /// haven't changed since the last one).
    pub fn narrow_next(&mut self) {
        self.narrow = true;
    }

    /// --- reader order --- What's on screen follows the Feed, which waits
    /// for its first places: the list is held, with no "nothing here" note.
    pub fn feed_waiting(&self) -> bool {
        self.feed.held() && feed::follows_feed(self.mode, &self.source)
    }

    /// The rows the list shows (all of them without a search).
    pub fn shown_rows(&self) -> impl Iterator<Item = &ReadingItem> {
        self.shown.iter().filter_map(|&i| self.rows.get(i))
    }

    /// Position of `key` in the shown rows.
    pub fn shown_pos(&self, key: &Key) -> Option<usize> {
        self.shown_rows().position(|r| &vm::key(r) == key)
    }

    pub fn has_new_mentions(&self, now: chrono::DateTime<chrono::Utc>) -> bool {
        self.mentions.ready().is_some_and(|ms| {
            ms.iter()
                .any(|m| vm::is_new_mention(m, &self.mentions_seen, now))
        })
    }
}

/// The fresh rows in the order on screen: posts not held before on top
/// (in `fresh`'s order), then the held ones where they were, with their
/// fresh data; the ones gone are dropped. Rows are moved, not copied
/// (a key twice over takes copies).
pub(crate) fn keep_order(held: &[ReadingItem], fresh: Vec<ReadingItem>) -> Vec<ReadingItem> {
    let fresh_keys: Vec<(&str, &str)> = fresh
        .iter()
        .map(|n| (n.subscription_id.as_str(), n.remote_id.as_str()))
        .collect();
    let held_keys: HashSet<(&str, &str)> = held
        .iter()
        .map(|o| (o.subscription_id.as_str(), o.remote_id.as_str()))
        .collect();
    // The first of a key wins, as a search from the top would.
    let mut first: HashMap<(&str, &str), usize> = HashMap::new();
    for (i, k) in fresh_keys.iter().enumerate() {
        first.entry(*k).or_insert(i);
    }
    let mut picks: Vec<usize> = (0..fresh.len())
        .filter(|&i| !held_keys.contains(&fresh_keys[i]))
        .collect();
    picks.extend(held.iter().filter_map(|o| {
        first
            .get(&(o.subscription_id.as_str(), o.remote_id.as_str()))
            .copied()
    }));
    let mut uses = vec![0usize; fresh.len()];
    for &i in &picks {
        uses[i] += 1;
    }
    drop((fresh_keys, held_keys, first));
    let mut slots: Vec<Option<ReadingItem>> = fresh.into_iter().map(Some).collect();
    picks
        .into_iter()
        .filter_map(|i| {
            uses[i] -= 1;
            if uses[i] == 0 {
                slots[i].take()
            } else {
                slots[i].clone()
            }
        })
        .collect()
}

// ================================================================ hooks

impl MainView {
    /// Hook: this module's actions on the root element.
    pub(super) fn reading_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        d.on_action(cx.listener(|this, _: &ShowReading, window, cx| {
            this.show_view(View::Reading, window, cx)
        }))
        .on_action(cx.listener(|this, _: &ShowMentions, window, cx| {
            this.show_view(View::Mentions, window, cx)
        }))
        .on_action(cx.listener(|this, _: &ShowSubscriptions, window, cx| {
            this.show_view(View::Subscriptions, window, cx)
        }))
        .on_action(
            cx.listener(|this, _: &ShowVersions, window, cx| this.toggle_versions(window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &QuotePicker, window, cx| this.open_quote_picker(window, cx)),
        )
        .on_action(cx.listener(|this, _: &ShowLineage, window, cx| this.toggle_lineage(window, cx)))
        .on_action(
            cx.listener(|this, _: &SiteSettings, window, cx| this.open_site_settings(window, cx)),
        )
        .on_action(cx.listener(|this, _: &SubscribeTo, window, cx| this.open_subscribe(window, cx)))
        .map(|d| self.stream_actions(d, cx))
        .map(|d| self.sources_actions(d, cx)) // --- reader folders ---
        .map(|d| self.opml_actions(d, cx)) // --- OPML ---
        .map(|d| self.retry_reads_actions(d, cx)) // --- studio 0.71 ---
        .map(|d| self.discover_actions(d, cx)) // --- discover ---
        .map(|d| self.own_post_actions(d, cx)) // --- own posts ---
        .map(|d| self.browse_actions(d, cx)) // --- browse ---
        .map(|d| self.compose_actions(d, cx)) // --- reading compose ---
        .map(|d| self.hopper_actions(d, cx)) // --- hoppers ---
        .map(|d| self.catch_up_actions(d, cx)) // --- catch up ---
        .map(|d| self.agentic_writer_actions(d, cx)) // --- agentic writer ---
        .map(|d| self.agentic_driver_actions(d, cx)) // --- agentic driver ---
    }

    /// Hook: the reading/backend event (`CoreEvent::ReadingChanged`).
    pub(super) fn reading_changed(&mut self, cx: &mut Context<Self>) {
        self.reading.refreshes += 1;
        // --- own posts --- your published posts among the rows.
        // --- background --- and the withdrawn posts, at the end.
        let fresh = self.reading_with_own();
        let r = &mut self.reading;
        r.background.served = self.backend.background_served(); // --- background ---
        r.background.placing = self.backend.background_placing();
        r.available = self.backend.read_extensions_available();
        r.subs = self.backend.subscriptions();
        r.trash = self.backend.subscription_trash(); // --- trash ---
        // --- reader folders ---
        r.folders = self.backend.folders();
        r.filed = self.backend.subscription_folders();
        // --- hoppers ---
        r.hoppers = self.backend.hoppers();
        r.hopper_only = hoppers::unheld_keys(self.backend.as_ref());
        r.hopper_order = self.backend.hopper_order();
        // --- private items --- a source that stops being listed (the last
        // private post raised to public) keeps its empty state rather than
        // jumping the selection, as an emptied folder does.
        r.private_keys = private::keys(&self.backend.private_items());
        if let sources_vm::Source::Hopper(id) = &r.source
            && !r.hoppers.iter().any(|h| &h.id == id)
        {
            r.source = sources_vm::Source::default();
        }
        r.avatars = sources::avatars(self.backend.as_ref());
        r.trails.reload(self.backend.as_ref()); // --- trails ---
        r.shelved = shelf_lens::keys(self.backend.as_ref()); // --- shelf sync ---
        if r.view == View::Reading {
            // Keep the order stable under the cursor: update rows in place,
            // put new posts on top, drop what went away.
            // (Keyed lookups and moves: with thousands of rows, a pairwise
            // scan and a copy of every post took seconds.)
            let next = keep_order(&r.rows, fresh);
            // --- background --- the withdrawn posts stay last, newest first.
            r.rows = own::with_background(next, vec![]);
        } else {
            r.rows = fresh;
        }
        let (own_posts, own_origin) = self.own_lineage();
        let r = &mut self.reading;
        r.own_posts = own_posts;
        r.own_origin = own_origin;
        r.background.set_rows(&r.rows); // --- background --- "+N parts"
        r.agentic.refresh_cards(&r.rows); // --- agentic feed --- built once per change
        self.feed_rebuild(cx); // --- reader order ---
        let r = &mut self.reading;
        r.refilter();
        self.refresh_lineage_counts(cx); // --- lineage counts ---
        let r = &mut self.reading;
        if let Some(o) = &mut r.opened {
            // Fresh metadata (thumb, state), but keep the read version seen
            // at open time.
            if let Some(n) = r.rows.iter().find(|n| vm::key(n) == o.key) {
                let read = o.item.read_version;
                o.item = n.clone();
                o.item.read_version = read;
            }
            o.responses = self.backend.responses(&o.item.origin, &o.item.remote_id);
        }
        self.agentic_writer_after_reading_changed(cx); // --- agentic writer ---
        cx.notify();
    }

    /// Switch screens. Pressing a screen's key again returns to Posts.
    pub(super) fn show_view(&mut self, v: View, window: &mut Window, cx: &mut Context<Self>) {
        let v = if v == self.reading.view && v != View::Posts {
            View::Posts
        } else {
            v
        };
        let was = self.reading.view;
        if was == View::Mentions && v != View::Mentions {
            // Leaving Mentions: what was on screen is no longer new.
            if let Some(ms) = self.reading.mentions.ready() {
                let ids: Vec<String> = ms.iter().map(|m| m.id.clone()).collect();
                self.reading.mentions_seen.extend(ids);
            }
        }
        if v == View::Mentions {
            crate::notify_sink::read_all(cx); // --- notifications --- read now
        }
        self.reading.view = v;
        self.reading.own = None;
        match v {
            View::Posts => {
                self.back_to_search(window, cx);
                return;
            }
            View::Reading => {
                self.reading.available = self.backend.read_extensions_available();
                self.reading.rows = self.reading_with_own(); // --- own posts ---
                let r = &mut self.reading;
                r.agentic.refresh_cards(&r.rows); // --- agentic feed ---
                self.reading.background.served = self.backend.background_served(); // --- background ---
                self.reading.background.placing = self.backend.background_placing();
                // --- reader folders ---
                self.reading.subs = self.backend.subscriptions();
                self.reading.folders = self.backend.folders();
                self.reading.filed = self.backend.subscription_folders();
                self.reading.hoppers = self.backend.hoppers(); // --- hoppers ---
                self.reading.hopper_only = hoppers::unheld_keys(self.backend.as_ref());
                self.reading.hopper_order = self.backend.hopper_order();
                // --- private items ---
                self.reading.private_keys = private::keys(&self.backend.private_items());
                self.reload_reading_shelf(); // --- shelf sync ---
                self.agentic_refresh(false, cx); // --- agentic feed ---
                self.dictionary_refresh(false, cx); // --- dictionary ---
                self.load_kept_reading_mentions(); // --- contacts ---
                (self.reading.own_posts, self.reading.own_origin) = self.own_lineage();
                let r = &mut self.reading;
                r.background.set_rows(&r.rows); // --- background --- "+N parts"
                self.feed_rebuild(cx); // --- reader order ---
                self.reader_order_refresh(false, cx);
                self.count_read_refresh(false, cx); // --- studio 0.71 ---
                self.reading.refilter();
                self.refresh_lineage_counts(cx); // --- lineage counts ---
                self.ensure_reading_search(window, cx);
                if self.reading.mode == stream_vm::ReadMode::Stream {
                    self.ensure_stream_timer(window, cx);
                }
                if self
                    .reading
                    .sel
                    .as_ref()
                    .is_none_or(|k| self.reading.shown_pos(k).is_none())
                {
                    self.reading.sel = None;
                    self.reading.opened = None;
                }
            }
            View::Mentions => self.load_mentions(cx),
            View::Subscriptions => {
                self.reading.subs = self.backend.subscriptions();
                // --- reader folders --- the folder chooser on each row.
                self.reading.folders = self.backend.folders();
                self.reading.filed = self.backend.subscription_folders();
                self.reading.unsub_confirm = None;
                // --- trash --- the trash at the end of the list.
                self.reading.trash = self.backend.subscription_trash();
                self.reading.purge_confirm = None;
                self.refresh_poll_status(cx); // --- contacts --- poll status
            }
        }
        window.focus(&self.reading.focus, cx);
        cx.notify();
    }

    /// --- reading compose --- Hook (the app's launch, `main.rs`): open on
    /// the reading screen. Not while onboarding or the tour runs (the tour
    /// starts from Posts and walks there itself), not over a sheet (the
    /// Connect sheet when no blyg is connected, which belongs with Posts),
    /// and not when there's no blyg to read from (disconnected, or a blyg
    /// without the owner read API): those stay on Posts as before.
    /// `State::new` keeps Posts, so a view built without launching (the
    /// headless tests, a demo) starts where it always did.
    pub(crate) fn launch_into_reading(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.onboarding.flow.is_some() || self.onboarding.tutorial.is_some() {
            return;
        }
        if self.sheet.is_open() || self.reading.sheet.is_some() {
            return;
        }
        if !self.can_read_at_launch(cx) {
            return;
        }
        if self.reading.view == View::Posts {
            self.show_view(View::Reading, window, cx);
        }
    }

    /// There's a blyg to read from (connected, with the owner read API):
    /// a launch may open on a reading screen (`launch_into_reading`, and
    /// `restore.rs` reopening one).
    pub(crate) fn can_read_at_launch(&self, cx: &App) -> bool {
        let connected = match crate::connection::mode(cx) {
            Some(crate::connection::Mode::Fake) => true,
            Some(crate::connection::Mode::Disconnected) => false,
            _ => crate::settings::blyg_url(cx).is_some(),
        };
        connected && self.backend.read_extensions_available()
    }

    /// Hook: ⌘L goes back to the posts list.
    pub(super) fn leave_reading(&mut self) {
        self.reading.view = View::Posts;
        self.reading.own = None;
    }

    /// Something unread or new is in `v`, which its tab marks with a dot.
    pub(super) fn view_has_new(&self, v: View) -> bool {
        match v {
            View::Reading => self.reading.rows.iter().any(|r| r.is_unread()),
            View::Mentions => self.reading.has_new_mentions(self.now),
            _ => false,
        }
    }

    /// Hook: the segmented view switcher, on the right of the title bar.
    pub(super) fn render_view_switcher(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // --- themes --- on the window's ground: the title row has none of
        // its own (HIG 03:L-B), so the page's palette.
        let p = self.palette.on_page();
        let tabs = View::ALL.iter().enumerate().map(|(i, &v)| {
            let on = self.reading.view == v;
            let dot = self.view_has_new(v);
            // --- a11y --- a tab of the views, saying its key (HIG 01:A2).
            crate::a11y::tab(
                SharedString::from(format!("view.{}", v.label().to_lowercase())),
                v.label(),
                on,
            )
            .in_set(i, View::ALL.len())
            .shortcut_of(v.action())
            .when(dot, |d| d.aria_description("new"))
            .debug_selector(move || format!("view-tab-{}", v.label()))
            .px(px(9.))
            .py(px(2.))
            .corner(self.theme.radii().bar_item)
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(4.))
            .when(on, |d| d.selected_on(&p, p.sel).text_color(p.ink))
            .when(!on, |d| d.hover(|s| s.text_color(p.ink)))
            .child(v.label())
            .when(dot, |d| d.child(div().size(px(5.)).capsule().bg(p.accent)))
            .tooltip(move |_, cx| {
                cx.new(|_| Tip(format!("{} · {}", v.label(), v.key())))
                    .into()
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.reading.view == v {
                    return;
                }
                this.show_view(v, window, cx)
            }))
        });
        let row = if self.views_fold(window) {
            let button = self.render_views_button(window, cx);
            crate::a11y::group("view.switcher", "Views").child(button)
        } else {
            crate::a11y::tab_list("view.switcher", "Views").children(tabs)
        };
        row.absolute()
            .top_0()
            .right(px(12.))
            .debug_selector(|| "view-switcher".into())
            .h(px(self.titlebar_h()))
            .flex()
            .items_center()
            .gap(px(2.))
            .font_family("Inter")
            .ui_text(TextSize::Label)
            .text_color(p.muted)
            .into_any_element()
    }

    /// Hook: the body for every screen but Posts (omnibar + list + editor);
    /// `None` = draw the Posts screen as usual.
    pub(super) fn render_reading_body(
        &self,
        body_font: &SharedString,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let inner = match self.reading.view {
            View::Posts => return None,
            View::Reading => self.render_reading_screen(body_font, cx),
            View::Mentions => self.render_mentions_screen(cx),
            View::Subscriptions => self.render_subscriptions_screen(cx),
        };
        Some(
            // --- a11y --- in the tree, so the list holding the keys can
            // say its cursor row (`A11y::keyboard_cursor`).
            crate::a11y::group("reading.body", self.reading.view.label())
                .key_context(CONTEXT)
                // --- tab order --- a stop itself where it has no panes
                // (Mentions, Subscriptions, the stream).
                .track_focus(
                    &self
                        .reading
                        .focus
                        .clone()
                        .tab_stop(!self.reader_has_panes()),
                )
                .on_action(cx.listener(Self::on_pick_all)) // --- read/unread ---
                .on_key_down(cx.listener(Self::reading_key_down))
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(inner)
                .children(self.render_trails_bar(cx)) // --- trails ---
                .map(|d| {
                    let shown = self.ring_shown(&self.reading.focus);
                    let ring = crate::a11y::ring_colour(&self.palette.on_page());
                    crate::a11y::focus_ring(d, shown, "focus-ring reading.body", ring)
                }),
        )
    }

    /// A field of the reading screen has the keys, so the screen's own
    /// keys ([`Self::reading_key_down`]) aren't read: the search field (its
    /// esc, ↑/↓ and ⏎ are handled in `render_reading_search`), the compose
    /// box (its esc and ⌘⏎ are its own, `compose.rs`), or the trail bar's
    /// field and publish sheet.
    pub(crate) fn reading_field_focused(&self, window: &Window, cx: &App) -> bool {
        self.reading_search_focused(window, cx)
            || self.reading.compose.has_keyboard(window, cx)
            || self.trail_field_focused(window, cx)
    }

    fn reading_key_down(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.reading.sheet.is_some() {
            return;
        }
        if self.reading_field_focused(window, cx) {
            return;
        }
        let k = &ev.keystroke;
        // ⌘F searches the reading list. Handled here, not in the keymap
        // table: gpui-base's inputs bind ⌘F themselves, and this is the
        // reading list's own key like `/`, ↑/↓ and ←/→.
        // `secondary` is ⌘ on macOS and Ctrl elsewhere, and nothing else
        // held: of Ctrl and the platform key, only the one `secondary`
        // reads (exactly one of the two is down).
        let m = &k.modifiers;
        let secondary_alone = m.secondary(cx) && m.control != m.platform && !(m.alt || m.shift);
        if self.reading.view == View::Reading && secondary_alone && k.key == "f" {
            self.focus_reading_search(window, cx);
            cx.stop_propagation();
            return;
        }
        // --- browse --- ⌘[ goes back along the walk (the reading screen's
        // own key, as ⌘F: gpui-base's inputs bind ⌘[ too).
        if self.reading.view == View::Reading && secondary_alone && k.key == "[" {
            self.reader_back(window, cx);
            cx.stop_propagation();
            return;
        }
        if k.modifiers.platform || k.modifiers.control || k.modifiers.alt {
            return;
        }
        let stream = self.reading.mode == stream_vm::ReadMode::Stream;
        let handled = match (self.reading.view, k.key.as_str()) {
            (View::Reading, "escape")
                if self.reading.opened.as_ref().is_some_and(|o| o.dropdown) =>
            {
                if let Some(o) = &mut self.reading.opened {
                    o.dropdown = false;
                }
                cx.notify();
                true
            }
            // --- browse --- the history pane closes before anything else.
            (View::Reading, "escape") if self.reading.browse.history_open => {
                self.toggle_browse_history(cx);
                true
            }
            // --- reader folders --- a context menu takes esc first.
            (View::Reading | View::Subscriptions, "escape") if self.reading.src_menu.is_some() => {
                self.reading.src_menu = None;
                cx.notify();
                true
            }
            // --- read/unread --- esc lets go of the picks first; r / u
            // mark the picks (else the open post) read / unread.
            (View::Reading, "escape") if !self.reading.picked.is_empty() => {
                self.reading.picked.clear();
                cx.notify();
                true
            }
            // --- mark all read --- ⇧R: everything the list or stream holds
            // for the current source, at once (Edit › Undo takes it back).
            (View::Reading, "r") if k.modifiers.shift => {
                self.mark_all_read(None, window, cx);
                true
            }
            (View::Reading, "r") => {
                self.mark_picked(true, cx);
                true
            }
            (View::Reading, "u") => {
                self.mark_picked(false, cx);
                true
            }
            // [ / ] step through the versions (←/→ in the stream).
            (View::Reading, "[") => {
                self.step_version(-1, cx);
                true
            }
            (View::Reading, "]") => {
                self.step_version(1, cx);
                true
            }
            // --- background --- `p` folds a thread's parts, 1–9 open one.
            (View::Reading, key) if self.burst_parts_key(key, window, cx) => true,
            // --- responses --- the row cursor and its keys.
            (View::Mentions, key) if self.mentions_key(key, window, cx) => true,
            // --- stream --- j/k select, ⏎/Space read more, esc closes the pane.
            (View::Reading, key) if stream && self.stream_key(key, window, cx) => true,
            // --- reader folders --- ←/→ between the panes, ↑/↓ within one,
            // j/k posts from anywhere, Space pages then next unread.
            (View::Reading, key) if !stream && self.reader_key(key, window, cx) => true,
            // esc clears a search before it leaves the screen.
            (View::Reading, "escape") if !self.reading.query.is_empty() => {
                self.set_reading_query("", window, cx);
                true
            }
            // --- ux 0.28 --- esc on the Agentic feed closes the post: the
            // edition takes the reading pane again.
            (View::Reading, "escape")
                if !stream
                    && self.reading.opened.is_some()
                    && self.reading.source
                        == sources_vm::Source::Smart(sources_vm::Smart::Agentic) =>
            {
                self.reading.opened = None;
                self.set_pane(sources_vm::Pane::List, cx);
                cx.notify();
                true
            }
            (View::Reading, "/") => {
                self.focus_reading_search(window, cx);
                true
            }
            // --- hoppers --- `h`: Hopper › on the post in front of you.
            (View::Reading, "h") => {
                self.open_hopper_picker(window, cx);
                true
            }
            // --- background --- `b`: the post in front of you to Background,
            // or back to Foreground (studio 0.61).
            (View::Reading, "b") => {
                self.background_key(cx);
                true
            }
            // --- tray --- `q` puts the post in front of you on the quote tray.
            (View::Reading, "q") => {
                self.add_to_tray(window, cx);
                true
            }
            // --- trails --- `t` adds the post in front of you, ⇧T a new trail.
            (View::Reading, "t") => self.trail_key(k.modifiers.shift, window, cx),
            // --- catch up --- ⇧C: the conversation leading to the post.
            (View::Reading, "c") if k.modifiers.shift => {
                self.catch_up_key(window, cx);
                true
            }
            // --- reading compose --- `c` writes a post, as in social apps.
            (View::Reading, "c") => {
                self.focus_compose(window, cx);
                true
            }
            (_, "escape") => {
                self.show_view(View::Posts, window, cx);
                true
            }
            (View::Reading, "down" | "j") => {
                self.move_reading(1, window, cx);
                true
            }
            (View::Reading, "up" | "k") => {
                self.move_reading(-1, window, cx);
                true
            }
            (View::Reading, "left") => {
                self.step_version(-1, cx);
                true
            }
            (View::Reading, "right") => {
                self.step_version(1, cx);
                true
            }
            (View::Subscriptions, "down" | "j") => {
                let n = self.reading.subs.len();
                if n > 0 {
                    self.reading.sub_sel = (self.reading.sub_sel + 1).min(n - 1);
                }
                cx.notify();
                true
            }
            (View::Subscriptions, "up" | "k") => {
                self.reading.sub_sel = self.reading.sub_sel.saturating_sub(1);
                cx.notify();
                true
            }
            _ => false,
        };
        if handled {
            cx.stop_propagation();
        }
    }

    /// Hook: this module's sheets (drawn over everything).
    pub(super) fn render_reading_sheet(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let sheet = self.reading.sheet.as_ref()?;
        let (title, about) = self.reading_sheet_name(sheet);
        let (width, content) = match sheet {
            RSheet::Pin { .. } | RSheet::Restore { .. } => {
                (460., self.render_version_sheet(sheet, cx))
            }
            RSheet::Subscribe { .. } => (500., self.render_subscribe_sheet(sheet, cx)),
            RSheet::Site { .. } => (540., self.render_site_sheet(sheet, cx)),
            RSheet::Quote { .. } => (520., self.render_quote_sheet(sheet, cx)),
            RSheet::Lineage(s) => (880., self.render_lineage_sheet(s, cx)),
            RSheet::CatchUp(s) => (760., self.render_catch_up_sheet(s, cx)), // --- catch up ---
            RSheet::Folder { .. } => (420., self.render_folder_sheet(sheet, cx)), // --- reader folders ---
            RSheet::SubName { .. } => (440., self.render_sub_name_sheet(sheet, cx)),
            RSheet::Opml(s) => (560., self.render_opml_sheet(s, cx)), // --- OPML ---
            RSheet::Discover(s) => (600., self.render_discover_sheet(s, cx)), // --- discover ---
            // --- hoppers ---
            RSheet::HopperPick { .. } => (420., self.render_hopper_pick(sheet, cx)),
            RSheet::HopperName { .. } => (440., self.render_hopper_name_sheet(sheet, cx)),
            // The confirm sheets: their words as their dialog says them,
            // worded once.
            RSheet::HopperConfirm { .. } => {
                let words = (
                    title.to_string(),
                    about.clone().unwrap_or_default().to_string(),
                );
                (460., self.render_hopper_confirm(sheet, words, cx))
            }
            // --- private items ---
            RSheet::RaisePublic { .. } => {
                let question = about.clone().unwrap_or_default().to_string();
                (480., self.render_raise_private(sheet, question, cx))
            }
        };
        Some(self.sheet_frame(width, title, about, content, cx))
    }

    /// --- a11y --- (HIG 01:A4) What a sheet's dialog is called: its
    /// heading, or what it is for where the heading is a long question.
    /// A confirm sheet's question goes in its description.
    fn reading_sheet_name(&self, sheet: &RSheet) -> (SharedString, Option<SharedString>) {
        let ask = |(q, about): (String, String)| (q.into(), Some(about.into()));
        let title: SharedString = match sheet {
            RSheet::Pin { version, .. } => {
                return (
                    format!("Pin v{version} forever?").into(),
                    Some(format!("{} {}", versions::PIN_NOTE, versions::PIN_FINAL).into()),
                );
            }
            RSheet::Restore { version, next, .. } => {
                return (
                    format!("Restore v{version}?").into(),
                    Some(versions::restore_note(*next).into()),
                );
            }
            RSheet::HopperConfirm { id, what, .. } => {
                return ask(self.hopper_confirm_words(id, *what));
            }
            RSheet::RaisePublic { title, hoppers, .. } => {
                // Until the collections are known, the question asks
                // without naming any: one spelling of it, and "no public
                // hopper" would be a claim the read hasn't come back with
                // yet.
                let known = hoppers.ready().map(Vec::as_slice).unwrap_or(&[]);
                return ask((private::RAISE.into(), private::raise_question(title, known)));
            }
            RSheet::Subscribe { .. } => "Subscribe".into(),
            RSheet::Site { .. } => "Site settings".into(),
            RSheet::Quote { kind, .. } => kind.heading().into(),
            RSheet::Lineage(_) => "Lineage".into(),
            RSheet::CatchUp(_) => "Catch up".into(),
            RSheet::Folder { rename, .. } => if rename.is_some() {
                "Rename Folder"
            } else {
                "New Folder"
            }
            .into(),
            RSheet::SubName { .. } => "Rename Subscription".into(),
            RSheet::Opml(s) => match s.phase {
                opml::Phase::Done(_) => "Import finished".into(),
                _ => format!("Import subscriptions from {}", s.file).into(),
            },
            RSheet::Discover(_) => "Discover blygs".into(),
            RSheet::HopperPick { .. } => "Hopper".into(),
            RSheet::HopperName { what, .. } => match what {
                hoppers::NameFor::New { .. } => "New Hopper".into(),
                hoppers::NameFor::Rename(_) => "Rename Hopper".into(),
                hoppers::NameFor::Describe(id) => {
                    format!("Describe “{}”", self.hopper_name(id)).into()
                }
            },
        };
        (title, None)
    }

    pub(super) fn close_reading_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel_catch_up_summary(); // --- catch up ---
        self.reading.sheet = None;
        if self.reading.view == View::Posts {
            self.focus_after_sheet(window, cx);
        } else {
            window.focus(&self.reading.focus, cx);
        }
        cx.notify();
    }

    fn open_reading_sheet(&mut self, sheet: RSheet, cx: &mut Context<Self>) {
        self.reading.sheet_gen += 1;
        self.reading.sheet = Some(sheet);
        cx.notify();
    }

    // ------------------------------------------------------------ shared UI

    /// The same drop-from-the-title-bar frame the main sheets use.
    fn sheet_frame(
        &self,
        width: f32,
        title: SharedString,
        about: Option<SharedString>,
        content: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette.on_page();
        let gen_ = self.reading.sheet_gen;
        div()
            .absolute()
            .top(px(self.titlebar_h()))
            .left_0()
            .right_0()
            // --- ux 0.29 --- a tall sheet stops above the status bar and
            // scrolls (as the main sheets do), so its keys stay in view.
            .bottom(px(self.sheet_bottom_gap()))
            .flex()
            .justify_center()
            .items_start()
            // During the tour, the sheet centres in the room right of the
            // tour card, so the card never covers it.
            .when_some(self.tutorial_card_inset(), |d, inset| {
                d.pl(px(inset)).pr(px(14.))
            })
            .child(crate::app::delight::sheet_in(
                // --- a11y --- a modal dialog named by its title (HIG 01:A4).
                crate::a11y::dialog("reading.sheet", title)
                    .map(|d| crate::a11y::keeps_tab(d, &self.tab.reading_sheet)) // --- tab order ---
                    .when_some(about, |d, about| d.aria_description(about))
                    .debug_selector(|| "reading-sheet".into())
                    .occlude()
                    // The lineage sheet's drawing keeps its size, so it does.
                    .map(|d| match self.reading.sheet {
                        Some(RSheet::Lineage(_)) => d.w(px(width)),
                        _ => d.w(len(width)),
                    })
                    .max_w(relative(0.92))
                    .max_h_full()
                    .scrolls_y()
                    .flex()
                    .flex_col()
                    .map(|d| self.sheet_style(d))
                    .text_color(p.ink)
                    // Windows: Esc closes the sheet from anywhere inside it,
                    // not only from its text field (which loses focus after
                    // a click or an error).
                    .when(cfg!(target_os = "windows"), |d| {
                        d.on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                            if ev.keystroke.key == "escape" {
                                cx.stop_propagation();
                                this.close_reading_sheet(window, cx);
                            }
                        }))
                    })
                    .child(content),
                ("reading-sheet-in", gen_),
                "reading-sheet",
            ))
            .into_any_element()
    }

    /// A sheet's ground, edge, corners and shadow, as the theme draws the
    /// main sheets (`sheet.radius`, `sheet.border`), in the interface font.
    pub(crate) fn sheet_style<E: Styled>(&self, d: E) -> E {
        let p = self.palette;
        let drop = BoxShadow {
            color: p.shadow,
            offset: point(px(0.), px(18.)),
            blur_radius: px(40.),
            spread_radius: px(-12.),
            inset: false,
        };
        crate::ornament::border_with_shadow(
            d.bg(p.bg),
            self.theme.sheet_border,
            p.line,
            p.bg,
            Some(drop),
        )
        .border_t_0()
        .corner_b(self.theme.radii().sheet)
        .px(px(18.))
        .py(px(16.))
        .font_family(self.prefs.ui().family)
        .ui_text(TextSize::Body)
    }

    /// The small-label font: the theme's chrome font (Inter unless the
    /// theme or the interface font says otherwise), as the posts list's
    /// metadata uses.
    pub(crate) fn chrome(&self) -> &'static str {
        self.theme.chrome_font(&self.prefs)
    }

    /// The mark on something new (an unread post, a new mention): the
    /// theme's `marker.new` (Fortress's `*`), else a small dot in the
    /// accent of `p`, the palette of what it's drawn on.
    pub(crate) fn unread_marker(&self, p: &crate::theme::Palette) -> AnyElement {
        self.read_marker(p, false)
    }

    /// An unread row's mark, or (`edited`) one edited since you read it:
    /// under Differentiate Without Colour, or an accent like the edited
    /// colour, each its own shape (`ax_marks::unread_shape`), or the two
    /// marks of a theme that has both; else the theme's marker or a dot.
    pub(crate) fn read_marker(&self, p: &crate::theme::Palette, edited: bool) -> AnyElement {
        use blyg_core::config::theme::Slot;
        let color = p.accent;
        if let Some(shape) = crate::ax_marks::unread_shape(edited, &self.theme, p) {
            return crate::app::focus::dot_shape(shape, color).into_any_element();
        }
        // Here the accent is like the edited colour only where the theme has
        // a mark for each.
        let slot = if edited && p.marks_alike() {
            Slot::MarkerEdited
        } else {
            Slot::MarkerNew
        };
        crate::ornament::marker(&self.theme, slot, color, self.chrome())
            .unwrap_or_else(|| div().size(len(6.)).capsule().bg(color).into_any_element())
    }

    fn kbd(&self, k: &'static str) -> Div {
        let p = self.palette.on_page();
        div()
            .px(px(6.))
            .py(px(1.))
            .min_w(px(20.))
            .flex()
            .justify_center()
            .corner(self.theme.radii().button)
            .border_1()
            .border_b_2()
            .border_color(p.line)
            .text_color(p.ink)
            .font_weight(FontWeight::MEDIUM)
            .ui_text(TextSize::Label)
            .child(k)
    }

    fn key_hint(&self, k: &'static str, label: &'static str) -> Div {
        self.key_hint_on(div(), k, label)
    }

    /// [`Self::key_hint`]'s look on an element the caller started, so a
    /// key hint that acts can be an `a11y::` control.
    fn key_hint_on<E: Styled + ParentElement + gpui_kit::prelude::FluentBuilder>(
        &self,
        d: E,
        k: &'static str,
        label: &'static str,
    ) -> E {
        d.flex()
            .items_center()
            .gap(px(5.))
            .child(self.kbd(k))
            .map(|d| match self.prefs.ui_scale.is_large() {
                true => d.max_w_full().child(div().min_w_0().child(label)),
                false => d.child(label),
            })
    }

    fn keys_row(&self, items: Vec<Div>) -> Div {
        div()
            .mt(px(12.))
            .flex()
            .flex_wrap()
            .gap(px(14.))
            .text_color(self.palette.muted)
            .children(items)
    }

    fn sheet_heading(&self, s: impl Into<SharedString>) -> Div {
        div()
            .mb(px(8.))
            .font_weight(FontWeight::SEMIBOLD)
            .ui_text(TextSize::Body)
            .child(s.into())
    }

    fn input_box(&self, el: AnyElement, error: bool) -> Div {
        let p = self.palette.on_page();
        div()
            .px(px(10.))
            .py(px(7.))
            .corner(self.theme.radii().control)
            .border_1()
            .border_color(if error { p.over } else { p.line })
            .ui_text(TextSize::BodyLarge)
            .child(el)
    }

    /// A small bordered action chip (`Quote`, `Reply`, …).
    fn chip(&self, id: impl Into<SharedString>, label: impl Into<SharedString>) -> Stateful<Div> {
        self.chip_on(div().id(ElementId::Name(id.into())), label)
    }

    /// [`Self::chip`]'s look on an element the caller started, so a chip
    /// can be an `a11y::` control: `a11y::button(..).map(|d| self.chip_on(d, ..))`.
    fn chip_on(&self, d: Stateful<Div>, label: impl Into<SharedString>) -> Stateful<Div> {
        let p = self.palette.on_page();
        d.px(px(8.))
            .py(px(3.))
            .when(self.prefs.ui_scale.is_large(), |d| d.max_w_full())
            // --- themes --- `chip.radius` and `chip.border`.
            .corner(self.theme.radii().chip)
            .map(|d| crate::ornament::border(d, self.theme.chip_border, p.line))
            .cursor_pointer()
            .font_family(self.chrome())
            .ui_text(TextSize::Label)
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.ink)
            .hover(|s| s.border_color(p.accent))
            .child(label.into())
    }

    /// A chip that can't be clicked now, on an element the caller started
    /// (an `a11y::` control marked disabled): greyed, dashed, its tooltip
    /// says why.
    fn chip_disabled_on(&self, d: Stateful<Div>, label: impl Into<SharedString>) -> Stateful<Div> {
        let p = self.palette.on_page();
        d.px(px(8.))
            .py(px(3.))
            .when(self.prefs.ui_scale.is_large(), |d| d.max_w_full())
            .corner(self.theme.radii().chip)
            .border_1()
            .border_dashed()
            .border_color(p.line)
            .font_family(self.chrome())
            .ui_text(TextSize::Label)
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.muted)
            .child(label.into())
    }

    /// The screen header: a title, a hint, and actions on the right.
    fn screen_header(&self, title: &'static str, hint: String, actions: Vec<AnyElement>) -> Div {
        let p = self.palette.on_page();
        div()
            .debug_selector(|| "screen-header".into())
            // Larger text: what the width has no room for goes on a next line.
            .map(|d| match self.prefs.ui_scale.is_large() {
                true => d.min_h(px(self.omni_h())).py(px(6.)).flex_wrap(),
                false => d.h(px(self.omni_h())),
            })
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(14.))
            .rule_b(&p)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .ui_text(TextSize::Emphasis)
                    .child(title),
            )
            .child(self.header_hints(&hint))
            .children(actions)
    }

    /// --- ux 0.29 --- The header's keys ("j/k move · ⏎ read more · …"),
    /// each hint whole or not at all: one line, and the hints that don't
    /// fit on it (the last, least-used ones) wrap out of sight rather than
    /// being cut mid-hint with "…".
    fn header_hints(&self, hint: &str) -> Div {
        let large = self.prefs.ui_scale.is_large();
        let p = self.palette.on_page();
        div()
            .debug_selector(|| "screen-hint".into())
            .flex_1()
            .min_w_0()
            .h(len(HINT_LINE_H))
            .overflow_hidden()
            .flex()
            .flex_wrap()
            .gap_x(px(HINT_GAP))
            .font_family(self.chrome())
            .ui_text(TextSize::Callout)
            .line_height(len(HINT_LINE_H))
            .text_color(p.muted)
            // Of no width, and first: in larger text a first hint that
            // doesn't fit wraps out of sight like any other (there was a
            // "." left of one).
            .when(large, |d| {
                d.child(div().mr(px(-HINT_GAP)).h(len(HINT_LINE_H)))
            })
            .children(
                hint.split(" · ")
                    .filter(|h| !h.is_empty())
                    .enumerate()
                    .map(|(i, h)| {
                        div()
                            .debug_selector(move || format!("screen-hint-{i}"))
                            .whitespace_nowrap()
                            // At 100% it stays, cut.
                            .map(|d| match i == 0 && !large {
                                true => d.min_w_0().truncate(),
                                false => d.flex_none(),
                            })
                            .child(if i == 0 {
                                h.to_string()
                            } else {
                                format!("· {h}")
                            })
                    }),
            )
    }

    /// "Not available on this server", centred.
    fn unavailable(&self) -> AnyElement {
        let p = self.palette.on_page();
        div()
            .id("not-available")
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .p(px(24.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .ui_text(TextSize::Emphasis)
                    .child(NOT_AVAILABLE),
            )
            .child(
                div()
                    .max_w(px(420.))
                    .text_center()
                    .ui_text(TextSize::Callout)
                    .text_color(p.muted)
                    .child(NOT_AVAILABLE_SUB),
            )
            .into_any_element()
    }

    /// A muted message that wraps within whatever holds it. In a flex row
    /// (the reading pane) a text box is as wide as its one-line text unless
    /// it may shrink: the Agentic feed's no-edition note ran off the pane.
    fn muted_note(&self, s: impl Into<SharedString>) -> AnyElement {
        div()
            .debug_selector(|| "reading-note".into())
            .w_full()
            .min_w_0()
            .p(px(16.))
            .italic()
            .ui_text(TextSize::CalloutLarge)
            .text_color(self.palette.muted)
            .child(s.into())
            .into_any_element()
    }

    /// An empty list's message, under the theme's `empty.art` (a lit burrow
    /// room, a compass rose…) as the empty posts list shows it.
    fn empty_note(&self, s: impl Into<SharedString>) -> AnyElement {
        let Some(art) = crate::ornament::empty_art_on(&self.theme, self.palette.bg) else {
            return self.muted_note(s);
        };
        div()
            .id("reading-empty")
            .w_full()
            .min_w_0()
            .pt(px(16.))
            .px(px(16.))
            .flex()
            .flex_col()
            .child(art)
            .child(div().mx(px(-16.)).child(self.muted_note(s)))
            .into_any_element()
    }

    /// Send a quote (`![[id]]` or a quoted pin) to a thread: the thread
    /// being written if there is one, else a new thread draft. Then edit it.
    fn quote_into_thread(&mut self, snippet: String, window: &mut Window, cx: &mut Context<Self>) {
        let target = self
            .current
            .clone()
            .filter(|c| vm::can_quote_into(Some(c)) && c.status == blyg_core::Status::Draft);
        self.leave_reading();
        match target {
            Some(item) => {
                self.back_to_search(window, cx);
                self.open(&item.local_id, window, cx);
                let (text, cursor) = {
                    let s = self.editor.read(cx);
                    (s.value().to_string(), s.cursor())
                };
                let (new_text, caret) = insert_block(&text, cursor, &snippet);
                self.splice_editor(&text, &new_text, Some(caret), window, cx);
                self.show_toast(format!("Quoted in “{}”", item.title()), None, cx);
            }
            None => match self
                .backend
                .create_draft(blyg_core::Kind::Thread, &format!("{snippet}\n\n"))
            {
                Ok(id) => {
                    self.open_new_draft(&id, window, cx);
                    self.show_toast(
                        "New thread with the quote",
                        Some("Quotes go in threads".into()),
                        cx,
                    );
                }
                Err(e) => self.show_toast(format!("Couldn't start a thread: {e}"), None, cx),
            },
        }
    }

    /// Show a draft just made elsewhere (reply, fork, quote) in the editor.
    pub(super) fn open_new_draft(
        &mut self,
        id: &LocalId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.leave_reading();
        self.set_query_text("", window, cx);
        let results = self.backend.search("");
        self.list.set_query("", results);
        self.list.select(id);
        self.current = None;
        self.open(id, window, cx);
        self.list_scroll.scroll_to_item(0, ScrollStrategy::Top);
    }
}

/// Insert a block of markdown on its own paragraph at `cursor`; returns the
/// text and the caret after the block.
pub(crate) fn insert_block(text: &str, cursor: usize, block: &str) -> (String, usize) {
    if block.starts_with("![[") && !block.contains('\n') {
        // `![[id]]` or `![[id | label]]`, on its own line.
        return vm::insert_directive(text, cursor, block);
    }
    let mut c = cursor.min(text.len());
    while c > 0 && !text.is_char_boundary(c) {
        c -= 1;
    }
    let (before, after) = text.split_at(c);
    let mut out = before.to_string();
    if !before.is_empty() {
        while !out.ends_with("\n\n") {
            out.push('\n');
        }
    }
    out.push_str(block);
    let caret = out.len();
    out.push_str("\n\n");
    out.push_str(after.trim_start_matches('\n'));
    (out, caret)
}

/// Tooltip text.
pub struct Tip(pub String);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // --- themes --- the theme's toast colours and chrome font.
        let s = crate::theme::tip_style();
        div()
            .px(px(7.))
            .py(px(3.))
            .corner(s.radius)
            .bg(s.bg)
            .text_color(s.ink)
            .font_family(s.font)
            .ui_text(TextSize::Small)
            .child(self.0.clone())
    }
}
