//! Domain types shared by the store, the API client and the UI.
//!
//! Wire types mirror the blyg Worker's owner API (see docs/SPEC.md §API). Local
//! types (`Item`, `SyncStatus`, …) are what the UI sees: every item has a
//! `LocalId` from the moment it's created, even offline, and gains a server id
//! once the outbox has pushed its `POST /api/items`.

use serde::{Deserialize, Serialize};

pub use crate::ids::{RemoteId, SubId};

/// Client-generated id, stable for the life of the item on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LocalId(pub String);

/// Server id: 26-char base32 assigned by the Worker.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ServerId(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Fragment,
    Thread,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Draft,
    Public,
    Withdrawn,
    // --- scratch notes ---
    /// A local-only scratch note (docs/SPEC.md § Scratch notes): kept in the
    /// local store, searchable and editable, but never enqueued, pushed or
    /// pulled. `Backend::promote` turns it into a `Draft` (same `LocalId`);
    /// nothing turns an item back into scratch.
    Scratch,
    // --- private items ---
    /// Published, but to the notebook only (contract 7.0.0, `status:
    /// "private"`): no public route serves it, so it has no public version
    /// number and no permalink. Its history counts p1, p2, …
    /// ([`PrivateVersion`]), and the blyg refuses to make a published item
    /// private ([`crate::CoreError::CannotMakePrivate`]).
    ///
    /// The fifth status is the blyg's own word, read where a served item
    /// enters ([`crate::api::wire::parse_status`]) and written back as
    /// [`crate::api::wire::PRIVATE_STATUS`]. [`PrivateState`] stays the
    /// answer for what a *status* cannot carry: how far the private history
    /// has got, and whether the working copy drew on a private item.
    Private,
}

/// Upstream caps fragments at 1000 chars (counted after TK stripping; we count
/// `chars()` of the working copy, which is what the user sees).
pub const FRAGMENT_LIMIT: usize = 1000;

/// Strip every TK scope to its output (an ungenerated scope contributes
/// nothing): the studio's `stripToOutput` over `parseScopes`
/// ([`blyg_render::parse_scopes`], its port), so pasted generated text
/// (`[TK]impyrt=…[/TK]`, `[TK]impyrt <model>=…[/TK]`) reduces to its words
/// as a model's output does, and a `[TK]` written in code stays text.
pub fn strip_tk(md: &str) -> String {
    if !md.contains("[TK]") {
        return md.to_string();
    }
    let (scopes, _) = blyg_render::parse_scopes(md);
    let mut out = String::with_capacity(md.len());
    let mut last = 0;
    for s in &scopes {
        out.push_str(&md[last..s.start]);
        if let Some(o) = &s.output {
            out.push_str(o);
        }
        last = s.end;
    }
    out.push_str(&md[last..]);
    out
}

/// Published length in UTF-16 code units, the unit the Worker's 1000 cap uses.
///
/// Deliberately not code points: the protocol's caps count code points
/// (§5.3, decision #103), but this 1000 is the studio's own, stricter cap,
/// checked by the studio in UTF-16 units at publish. Counting the same way
/// keeps Burrow from offering a publish the studio refuses, and a text
/// within 1000 UTF-16 units is always within the protocol's 2,000 code
/// points.
pub fn published_len(md: &str) -> usize {
    strip_tk(md).encode_utf16().count()
}

/// `{origin, id, version}` reference to an item on some blyg (stub_of, forked_from).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteRef {
    pub origin: String,
    pub id: String,
    pub version: u32,
    /// The citation frozen with the reference (protocol 0.3 §16.1; remote
    /// references only, studio 0.41+). Remote data: shown as plain text.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub cited: Option<Cited>,
}

/// What the UI renders. Content is the local working copy.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub local_id: LocalId,
    pub server_id: Option<ServerId>,
    /// Authored kind (a thread stays a thread even if withdrawn).
    pub kind: Kind,
    pub status: Status,
    /// Last published version; 0 = never published.
    pub version: u32,
    /// Working copy differs from the last published version.
    pub dirty: bool,
    pub content_md: String,
    pub created: String,
    /// When it last changed here or on the blyg, whichever is later: the
    /// Posts list's order (a local edit moves a post up).
    pub updated: String,
    /// The blyg's own `updated` as last read (`None`: never read, a post
    /// made here and not yet sent). For a published or private post it is
    /// when it was last published: saving a working copy doesn't move it
    /// (blygger-studio `model.ts`). Your post's place in Reading
    /// ([`crate::own::published_at`]).
    pub server_updated: Option<String>,
    pub permalink: Option<String>,
    pub stub_of: Option<RemoteRef>,
    pub forked_from: Option<RemoteRef>,
    /// Whether the item's page shows its verified responses right now (the
    /// effective state, after any global default).
    pub show_responses: bool,
    /// The item's own choice about responses (studio 0.8). `None` when the
    /// server doesn't report one (pre-0.8), which offers only show and hide.
    pub responses_mode: Option<ResponsesMode>,
    /// Local edits not yet acknowledged by the server.
    pub pending_sync: bool,
    /// Server changed this item underneath a local edit; see `Backend::resolve_conflict`.
    pub conflict: bool,
    /// Whether the item's public page highlights its generated (`[TK]`)
    /// text right now: the effective state, after the blyg's
    /// `highlight_generated_default` (studio 0.27).
    pub highlight: bool,
    /// The item's own highlight choice (studio 0.27, `PATCH {highlight}`).
    /// `None` when the server doesn't report one (before 0.27).
    pub highlight_mode: Option<HighlightMode>,
}

impl Item {
    /// The first line with readable text, as plain text (see [`plain_title`]).
    pub fn title(&self) -> String {
        plain_title(&self.content_md).unwrap_or_else(|| "Untitled".into())
    }

    /// Length exactly as the Worker measures it at publish: TK markup stripped
    /// to its output, then JavaScript `.length` (UTF-16 code units, so an emoji
    /// counts as 2). See apps/blyg/src/model.rs `FragmentTooLongError`.
    pub fn char_count(&self) -> usize {
        published_len(&self.content_md)
    }

    pub fn over_limit(&self) -> bool {
        self.kind == Kind::Fragment && self.char_count() > FRAGMENT_LIMIT
    }
}

/// What one item does about showing its verified responses
/// (`PUT /api/items/:id/responses {mode}`). The same three-way choice is the
/// item's generated-text highlight ([`HighlightMode`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResponsesMode {
    /// No choice of its own: follows the blyg's `show_responses_default`.
    Default,
    Show,
    Hide,
}

impl ResponsesMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ResponsesMode::Default => "default",
            ResponsesMode::Show => "show",
            ResponsesMode::Hide => "hide",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "default" => Some(ResponsesMode::Default),
            "show" => Some(ResponsesMode::Show),
            "hide" => Some(ResponsesMode::Hide),
            _ => None,
        }
    }

    /// The server's `responses_override` (`1`, `0`, or `null` for none).
    pub fn from_override(o: Option<i64>) -> Self {
        match o {
            None => ResponsesMode::Default,
            Some(0) => ResponsesMode::Hide,
            Some(_) => ResponsesMode::Show,
        }
    }
}

/// What one item does about highlighting its generated text on the public
/// page (studio 0.27, `PATCH /api/items/:id {highlight}`): `default`
/// follows the blyg's `highlight_generated_default`, `show`/`hide` are the
/// post's own choice (a `gen-on`/`gen-off` class on its `<article>`).
pub type HighlightMode = ResponsesMode;

/// Where the `[[` / `![[` picker takes its query (studio 0.29's
/// `picker_typing`): typed in the editor after the brackets, or in the
/// picker's own box. `Auto` is the editor on a Mac (upstream gives the
/// picker its own box only on a touch screen).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PickerTyping {
    Editor,
    Panel,
    /// Also what an unknown value reads as.
    #[default]
    #[serde(other)]
    Auto,
}

impl PickerTyping {
    pub fn as_str(self) -> &'static str {
        match self {
            PickerTyping::Auto => "auto",
            PickerTyping::Editor => "editor",
            PickerTyping::Panel => "panel",
        }
    }

    /// Whether the query is typed in the editor (desktop: `auto` is).
    pub fn in_editor(self) -> bool {
        self != PickerTyping::Panel
    }
}

/// --- parity WP11 --- Where the blyg's setup walk-through stands
/// (`Settings.setup`): `pending` on a fresh install, `notice` on a blyg that
/// published before the walk existed, `done` once finished or dismissed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SetupState {
    Pending,
    Notice,
    Done,
}

impl SetupState {
    pub fn as_str(self) -> &'static str {
        match self {
            SetupState::Pending => "pending",
            SetupState::Notice => "notice",
            SetupState::Done => "done",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Version {
    pub version: u32,
    pub published_at: String,
    pub note: Option<String>,
    pub pinned: bool,
    /// The withdraw marker version (no content).
    pub endcap: bool,
}

/// --- private items --- What a publish does with the words (contract 7.0.0,
/// `POST /items/{id}/publish {visibility}`): `public` is an ordinary publish,
/// and raises a private item to public as v1; `private` keeps a private
/// version no public route serves and makes the item's status `private`. Only
/// an item that has never gone public can go private.
///
/// Burrow sends the key **only** when the author chose in that action
/// ([`crate::access_ai::PublishExtras::visibility`]). Omitted, the blyg's
/// [`Settings::default_visibility`] decides, which is the one setting a
/// notebook's owner set to protect themselves: a client that always sent
/// `public` would silently override it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    #[default]
    Public,
    Private,
}

impl Visibility {
    pub fn as_str(self) -> &'static str {
        match self {
            Visibility::Public => "public",
            Visibility::Private => "private",
        }
    }

    /// The contract's two values; anything else is no visibility Burrow knows.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "public" => Some(Visibility::Public),
            "private" => Some(Visibility::Private),
            _ => None,
        }
    }

    pub fn is_private(self) -> bool {
        self == Visibility::Private
    }
}

/// --- private items --- One private version of one of your items
/// (`GET /items/{id}/private-versions`, contract 7.0.0): the owner's notebook
/// history. Its counter is its own — p1, p2, … — and never a public version
/// number, so a label saying "v2" would name a version nobody can read
/// ([`PrivateVersion::label`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivateVersion {
    /// The item's server id.
    pub item_id: String,
    pub version: u32,
    pub note: Option<String>,
    pub published_at: String,
    pub content_md: String,
    /// Rendered for the owner's reader: a `[[id]]` that resolves is an
    /// anchor, anything else stays as typed. Remote data as far as display
    /// goes: sanitized before it is drawn, like every served HTML.
    pub content_html: String,
}

impl PrivateVersion {
    /// How a private version is named: `p2`, never `v2`.
    pub fn label(&self) -> String {
        format!("p{}", self.version)
    }
}

/// --- private items --- What one of your items is to the private surface:
/// whether the blyg calls it private, how far its private history has got,
/// and whether its working copy drew on a private item.
///
/// One structure rather than booleans in three places. Whether the blyg
/// calls the item private is also [`Status::Private`], which the Notebook
/// wave added; this carries what a status cannot — the p-counter and the
/// taint — and stays the one answer for both
/// ([`crate::Backend::private_state`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PrivateState {
    /// The blyg's own word (`status: "private"`): published privately, and
    /// served by no public route.
    pub private: bool,
    /// The newest private version known here (p1, p2, …), whether or not
    /// the item is still private: a fact about its history, so an item
    /// raised to public still names the p-numbers it had.
    pub version: Option<u32>,
    /// `GenerationProvenance.private`: a generated scope drew on a private
    /// item, so these words may publish only privately. The studio keeps the
    /// mark in a column of its own and refuses a public publish on it; this
    /// is what a client can see of it.
    pub tainted: bool,
}

impl PrivateState {
    pub fn is_private(&self) -> bool {
        self.private
    }

    /// The newest private version's label (`p2`), when one is known.
    pub fn latest_label(&self) -> Option<String> {
        self.version.map(|v| format!("p{v}"))
    }

    /// Whether these words may go public at all. A private *item* may: being
    /// raised to public is the point of a notebook that shares deliberately.
    /// Tainted words may not, whatever became of the source they drew on.
    pub fn publishes_publicly(&self) -> bool {
        !self.tainted
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubscriptionKind {
    Blyg,
    Rss,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Subscription {
    pub id: SubId,
    pub kind: SubscriptionKind,
    pub origin: String,
    pub feed_url: String,
    pub title: String,
    /// "active" | "paused" | "degraded"
    pub status: String,
    pub in_blogroll: bool,
    /// The name is the source's own, refreshed while polling (studio 0.30).
    /// False once the owner renamed it (`PATCH {title}`); `PATCH {title:
    /// null}` hands it back. Absent from servers before 0.30 (false).
    #[serde(default)]
    pub title_follows_source: bool,
    /// --- contacts --- The blyg's last poll of it: when, how many in a row
    /// failed, and its flags (Studio's subscription Inspector).
    #[serde(default)]
    pub poll: SubscriptionPoll,
}

/// --- contacts --- A subscription's poll status, as the studio keeps it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SubscriptionPoll {
    /// `lastPollAt` (RFC 3339); `None`: never polled.
    #[serde(default)]
    pub last_poll_at: Option<String>,
    /// Polls failed in a row (`failCount`).
    #[serde(default)]
    pub fail_count: u32,
    /// `flags`: `{type, at, detail}`, e.g. a site mismatch.
    #[serde(default)]
    pub flags: Vec<SubscriptionFlag>,
}

/// --- contacts --- One of a subscription's flags.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SubscriptionFlag {
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub detail: Option<String>,
}

/// Result of `POST /api/subscriptions` without `confirm` — what the URL resolved to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubscribePreview {
    pub kind: SubscriptionKind,
    pub title: String,
    pub origin: Option<String>,
    pub feed_url: Option<String>,
    pub site_mismatch: Option<bool>,
}

/// A post's `author` object (protocol §5.5). `name` and `url` are what the
/// app reads; every other member (`avatar`, `bio`, `links`, …) is kept as
/// served in `extra`, so nothing the origin said is lost on the way through.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Author {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// One item from a subscription (imported_items), for the reading view.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadingItem {
    pub subscription_id: SubId,
    pub remote_id: RemoteId,
    pub subscription_title: String,
    pub origin: String,
    pub kind: Kind,
    /// "current" | "tombstone"
    pub state: String,
    pub version: u32,
    pub created: Option<String>,
    pub updated: Option<String>,
    pub observed_at: String,
    pub content_md: String,
    pub content_html: String,
    pub author: Option<Author>,
    /// Canonical page URL, if the source declared one.
    pub page: Option<String>,
    /// 1 = thumbs up, -1 = thumbs down.
    pub thumb: Option<i8>,
    pub hoppers: Vec<String>,
    /// On a tombstone: the pinned version whose content is retained (from the
    /// server's `pinned_version_retained`, or a pin this client cached). The
    /// content fields then hold that pinned version, and the UI attributes it
    /// with a link to the pin (`pin_url`). `None` on a tombstone = no content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned_version_retained: Option<u32>,
    /// Read state: the highest version the user has seen, set by
    /// `Backend::mark_read`. `None` = unread. Only the number is kept, never
    /// the text of that version (spec §8.4: unpinned history of other people's
    /// posts is not retained). See `Backend::pinned_diff_base`. On a pulled
    /// reading page it's the server's copy (owner-API extension 5), which the
    /// store merges as `max(local, server)`. Lenient: junk reads as `None`.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub read_version: Option<u32>,
    // --- profiles ---
    /// `stub_of` from the item document (v0.3, threads only): the post this
    /// one replies to. Tolerant: a shape we don't understand reads as `None`.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub stub_of: Option<StubOf>,
    /// `forked_from` (v0.3): the pinned version this post descends from.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub forked_from: Option<RemoteRef>,
    /// `transclusions[]`: the posts this thread quotes (`origin` only for
    /// remote ones). Entries we can't read are skipped.
    #[serde(
        default,
        deserialize_with = "lenient_vec",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub transclusions: Vec<TransclusionRef>,
    /// The server sent `stub_of` and `forked_from` with the row (studio
    /// 0.18+), so empty ones mean none and the public document isn't fetched
    /// for them (`Engine::fill_lineage`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lineage_known: bool,
    /// The page the post came from, as the server resolved it (`sourceUrl`,
    /// studio 0.40+): the canonical page, else the item's own URL.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub source_url: Option<String>,
    /// The origin's generation provenance (`generated`, studio 0.40+): one
    /// `{sources, model, at}` per generated scope. Remote data, kept as served.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub generated: Option<Vec<serde_json::Value>>,
    /// --- background --- Where the row stands in the reader, as the
    /// studio's Background lens says (`crate::background`). `None` until
    /// it's known (an older studio, or not read yet): then a withdrawn post
    /// is background and nothing else is. Never stored with the row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<crate::background::EntryBackground>,
}

// --- profiles ---

/// `stub_of`: `{origin, id, version}` for a blyg target, or `{url}` for any
/// web page (digest §2.3). Every field is optional so an odd shape still
/// reads.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StubOf {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The citation frozen with the reply (protocol 0.3 §16.1).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub cited: Option<Cited>,
}

impl StubOf {
    /// Where to go for "↳ stub of …": the blyg origin, else the page URL.
    pub fn target(&self) -> Option<&str> {
        self.origin
            .as_deref()
            .or(self.url.as_deref())
            .filter(|s| !s.trim().is_empty())
    }
}

/// One `transclusions[]` entry: `{id, version, origin?, cited?, selector?}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransclusionRef {
    pub id: String,
    #[serde(default)]
    pub version: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    /// §16.4's text-quote `selector`: present when the quote is a passage,
    /// not the whole post. Kept as served; only its presence is read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selector: Option<serde_json::Value>,
    /// The citation frozen when the quote was made (protocol 0.3 §16.1;
    /// remote entries only). Remote data: shown as plain text, never markup.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub cited: Option<Cited>,
}

/// A reference's human half (`cited`): who and what was quoted, as the
/// quoting blyg saw it. Every field is optional; one we can't read is absent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cited {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub source: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub author: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub excerpt: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub url: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub retrieved: Option<String>,
}

impl Cited {
    /// Who to name: the author, else the source blyg, trimmed and non-empty.
    pub fn name(&self) -> Option<&str> {
        [&self.author, &self.source]
            .into_iter()
            .flatten()
            .map(|s| s.trim())
            .find(|s| !s.is_empty())
    }

    /// Has what upstream's strict `Citation` requires: source, url, retrieved.
    pub fn complete(&self) -> bool {
        self.source.is_some() && self.url.is_some() && self.retrieved.is_some()
    }
}

/// A post's lineage: what it stubs, forks and quotes. On a reading item the
/// owner API may leave these out, so the item document's copy (carried on the
/// current changelog row, see [`RemoteVersion::lineage`]) fills the gaps.
/// Every field is lenient: a shape we don't understand reads as absent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lineage {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub stub_of: Option<StubOf>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub forked_from: Option<RemoteRef>,
    #[serde(
        default,
        deserialize_with = "lenient_vec",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub transclusions: Vec<TransclusionRef>,
}

impl Lineage {
    pub fn is_empty(&self) -> bool {
        self.stub_of.is_none() && self.forked_from.is_none() && self.transclusions.is_empty()
    }

    /// Each field from `self` when present, else from `fallback`.
    pub fn or(mut self, fallback: &Lineage) -> Lineage {
        if self.stub_of.is_none() {
            self.stub_of = fallback.stub_of.clone();
        }
        if self.forked_from.is_none() {
            self.forked_from = fallback.forked_from.clone();
        }
        if self.transclusions.is_empty() {
            self.transclusions = fallback.transclusions.clone();
        }
        self
    }

    /// The item document's lineage, from a cached or fetched changelog: the
    /// current row's copy.
    pub fn of_changelog(changelog: &[RemoteVersion]) -> Option<&Lineage> {
        changelog
            .iter()
            .find(|v| v.current)
            .map(|v| &v.lineage)
            .filter(|l| !l.is_empty())
    }
}

/// Deserialize `T`, or `None` when the value is null or doesn't fit
/// (tolerance rule: never reject a whole item over one odd field).
pub(crate) fn lenient<'de, D, T>(d: D) -> std::result::Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(v).ok())
}

/// A list where entries that don't fit are dropped (and a non-list is empty).
pub(crate) fn lenient_vec<'de, D, T>(d: D) -> std::result::Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::Array(a) => a
            .into_iter()
            .filter_map(|x| serde_json::from_value(x).ok())
            .collect(),
        _ => vec![],
    })
}

impl ReadingItem {
    /// --- background --- In the Background lens, and out of every other:
    /// as the studio says once known (`background`), else withdrawn.
    pub fn is_background(&self) -> bool {
        self.background
            .as_ref()
            .map_or(self.state == "tombstone", |b| b.on)
    }

    /// `stub_of`, `forked_from` and `transclusions` as this row holds them.
    pub fn lineage(&self) -> Lineage {
        Lineage {
            stub_of: self.stub_of.clone(),
            forked_from: self.forked_from.clone(),
            transclusions: self.transclusions.clone(),
        }
    }

    /// Fill the lineage fields this row lacks from `doc` (the item
    /// document's copy). Fields the row already has win.
    pub fn fill_lineage(&mut self, doc: &Lineage) {
        let l = self.lineage().or(doc);
        self.stub_of = l.stub_of;
        self.forked_from = l.forked_from;
        self.transclusions = l.transclusions;
    }

    pub fn is_unread(&self) -> bool {
        self.read_version.is_none()
    }

    /// What "unread" means everywhere a count or a dot says it (the
    /// reading header, the status bar, All unread, the folder counts, the
    /// stream's dot): never read, or edited since you read it (SPEC: "All
    /// unread: never read or edited since you read it"). Background posts
    /// are left out by the callers, which know the studio's Background.
    pub fn to_read(&self) -> bool {
        self.is_unread() || self.edited_since_read()
    }

    /// The post's own date for the reading list (issue #6): when the author
    /// last wrote it (`updated`, else `created`), falling back to when your
    /// blyg first imported it (`observed_at`) only when neither exists or
    /// parses. `edited` = `updated` is meaningfully later than `created`
    /// (more than [`EDIT_GRACE_MS`]), so the UI says "edited …".
    pub fn post_time(&self) -> PostTime {
        let ms = |s: &Option<String>| s.as_deref().and_then(crate::util::parse_ts_ms);
        let (created, updated) = (ms(&self.created), ms(&self.updated));
        let edited = matches!((created, updated), (Some(c), Some(u)) if u - c > EDIT_GRACE_MS);
        match updated.or(created) {
            Some(t) => PostTime {
                at: crate::util::iso_from_ms(t),
                edited,
                observed: false,
            },
            None => PostTime {
                at: crate::util::parse_ts_ms(&self.observed_at)
                    .map(crate::util::iso_from_ms)
                    .unwrap_or_else(|| self.observed_at.clone()),
                edited: false,
                observed: true,
            },
        }
    }

    /// The reading list's sort key, newest first: the studio's
    /// chronological `at` ([`crate::order::chrono_at`]). Stored in
    /// `reading.sort_at`.
    pub fn sort_at(&self) -> String {
        crate::order::chrono_at(self)
    }

    /// Read before, and the author has published a newer version since.
    pub fn edited_since_read(&self) -> bool {
        self.read_version.is_some_and(|v| v < self.version)
    }

    /// The public pin document backing a retained tombstone, for attribution.
    pub fn pin_url(&self) -> Option<String> {
        self.pinned_version_retained
            .and_then(|v| pin_doc_url(&self.origin, &self.remote_id, v))
    }
}

// --- responses --- (issue #7) who quoted, stubbed or forked a post.

/// One post pointing at another: its `stub_of`, `forked_from`, or a
/// `transclusions[]` entry. `origin` is normalized
/// ([`crate::profile::normalize_origin`]) and `id` lowercased, so two
/// spellings of the same post compare equal.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PostRef {
    pub origin: String,
    pub id: String,
    pub relation: crate::profile::Relation,
    pub version: Option<u32>,
    /// A quote of a passage (a transclusion with a `selector`), not the
    /// whole post. "Quote selection" is a stub whose quote is partial.
    pub partial: bool,
}

/// A post in your reading list that quotes, stubs or forks another post
/// ("seen in your network"), or one of your own published posts that does.
/// A list entry, never a count.
#[derive(Debug, Clone, PartialEq)]
pub struct Response {
    /// The responding post. One of yours has an empty `subscription_id`
    /// and your blyg's origin.
    pub item: ReadingItem,
    pub relation: crate::profile::Relation,
    /// The version of the target it responds to, when it says.
    pub version: Option<u32>,
    /// It quotes a passage of the target, not all of it.
    pub partial: bool,
}

/// `(origin, id)` as [`PostRef`] keys them.
pub fn post_key(origin: &str, id: &str) -> (String, String) {
    (
        crate::profile::normalize_origin(origin)
            .unwrap_or_else(|| origin.trim().trim_end_matches('/').to_lowercase()),
        id.trim().to_lowercase(),
    )
}

/// Add `r` to `out`, one reference per target: a stub thread both stubs
/// and quotes its target, which is one act, not two. The stronger relation
/// wins (fork > stub > quote, [`crate::profile::Relation`]'s order), and a
/// partial quote marks the reference partial.
fn add_ref(out: &mut Vec<PostRef>, r: PostRef) {
    match out
        .iter_mut()
        .find(|p| p.origin == r.origin && p.id == r.id)
    {
        None => out.push(r),
        Some(p) => {
            p.partial |= r.partial;
            if r.relation > p.relation {
                p.version = r.version.or(p.version);
                p.relation = r.relation;
            } else {
                p.version = p.version.or(r.version);
            }
        }
    }
}

impl ReadingItem {
    /// --- studio 0.71 --- The post's generation disclosure (`generated`),
    /// one entry per generated scope, its posts and web pages read apart.
    /// An entry that doesn't parse is left out; none served, empty.
    pub fn generation(&self) -> Vec<ScopeProvenance> {
        self.generated
            .iter()
            .flatten()
            .filter_map(ScopeProvenance::from_served)
            .collect()
    }

    /// The posts this one points at, one reference per target (see
    /// [`add_ref`]). A quote without an origin is from the quoting post's
    /// own blyg; a `stub_of` that's only a URL is left out.
    pub fn references(&self) -> Vec<PostRef> {
        use crate::profile::Relation;
        let mut out = Vec::new();
        let mut push = |origin: &str, id: &str, relation, version, partial| {
            if id.trim().is_empty() || origin.trim().is_empty() {
                return;
            }
            let (origin, id) = post_key(origin, id);
            add_ref(
                &mut out,
                PostRef {
                    origin,
                    id,
                    relation,
                    version,
                    partial,
                },
            );
        };
        if let Some(s) = &self.stub_of
            && let (Some(o), Some(id)) = (&s.origin, &s.id)
        {
            push(o, id, Relation::Stubs, s.version, false);
        }
        if let Some(f) = &self.forked_from {
            push(&f.origin, &f.id, Relation::Forks, Some(f.version), false);
        }
        for t in &self.transclusions {
            let o = t.origin.as_deref().unwrap_or(&self.origin);
            push(o, &t.id, Relation::Quotes, t.version, t.selector.is_some());
        }
        out
    }
}

impl Item {
    /// The posts this one of yours points at, one reference per target (see
    /// [`add_ref`]): its `stub_of`, `forked_from` and `![[id]]` quotes. A
    /// quote names no origin: it's the held post with that id, else one of
    /// yours (`own_origin`). Partial quotes aren't told apart here.
    pub fn references<R: std::borrow::Borrow<ReadingItem>>(
        &self,
        own_origin: &str,
        held: &[R],
    ) -> Vec<PostRef> {
        use crate::profile::Relation;
        let mut out = Vec::new();
        let mut push = |origin: &str, id: &str, relation, version| {
            if id.trim().is_empty() || origin.trim().is_empty() {
                return;
            }
            let (origin, id) = post_key(origin, id);
            add_ref(
                &mut out,
                PostRef {
                    origin,
                    id,
                    relation,
                    version,
                    partial: false,
                },
            );
        };
        if let Some(s) = &self.stub_of {
            push(&s.origin, &s.id, Relation::Stubs, Some(s.version));
        }
        if let Some(f) = &self.forked_from {
            push(&f.origin, &f.id, Relation::Forks, Some(f.version));
        }
        for q in crate::profile::transclusion_ids(&self.content_md) {
            let origin = held
                .iter()
                .map(std::borrow::Borrow::<ReadingItem>::borrow)
                .find(|r| r.remote_id.eq_ignore_ascii_case(&q))
                .map_or(own_origin, |r| r.origin.as_str());
            push(origin, &q, Relation::Quotes, None);
        }
        out
    }
}

/// Your published posts that quote, stub or fork `(origin, id)`, one per
/// post with the stronger relation (as [`add_ref`]), newest first. A quote
/// (`![[id]]`) names no origin, so it matches by id. Partial quotes aren't
/// told apart here.
pub fn own_responses(items: &[Item], own_origin: &str, origin: &str, id: &str) -> Vec<Response> {
    use crate::profile::Relation;
    let target = post_key(origin, id);
    let is_target = |o: &str, i: &str| post_key(o, i) == target;
    let mut out: Vec<(String, Response)> = Vec::new();
    for it in items {
        let Some(sid) = it.server_id.as_ref() else {
            continue;
        };
        if it.version == 0 || it.status != Status::Public {
            continue;
        }
        let mut refs = Vec::new();
        let mut push = |relation, version| {
            add_ref(
                &mut refs,
                PostRef {
                    origin: target.0.clone(),
                    id: target.1.clone(),
                    relation,
                    version,
                    partial: false,
                },
            )
        };
        if let Some(s) = it.stub_of.as_ref().filter(|s| is_target(&s.origin, &s.id)) {
            push(Relation::Stubs, Some(s.version));
        }
        if let Some(f) = it
            .forked_from
            .as_ref()
            .filter(|f| is_target(&f.origin, &f.id))
        {
            push(Relation::Forks, Some(f.version));
        }
        if crate::profile::transclusion_ids(&it.content_md)
            .iter()
            .any(|q| q.eq_ignore_ascii_case(&target.1))
        {
            push(Relation::Quotes, None);
        }
        let Some(r) = refs.pop() else { continue };
        let item = ReadingItem {
            subscription_id: SubId::default(),
            remote_id: RemoteId::from(sid.0.clone()),
            subscription_title: "you".into(),
            origin: own_origin.to_string(),
            kind: it.kind,
            state: "current".into(),
            version: it.version,
            created: Some(it.created.clone()),
            updated: Some(it.updated.clone()),
            observed_at: it.updated.clone(),
            content_md: it.content_md.clone(),
            content_html: String::new(),
            author: None,
            page: it.permalink.clone(),
            thumb: None,
            hoppers: vec![],
            pinned_version_retained: None,
            read_version: None,
            stub_of: None,
            forked_from: it.forked_from.clone(),
            transclusions: vec![],
            lineage_known: false,
            source_url: None,
            generated: None,
            background: None,
        };
        out.push((
            it.updated.clone(),
            Response {
                item,
                relation: r.relation,
                version: r.version,
                partial: false,
            },
        ));
    }
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().map(|(_, r)| r).collect()
}

/// How much later than `created` an `updated` must be to count as an edit
/// ("edited 3d ago" in the reading list): ten minutes, so a quick fix right
/// after publishing doesn't.
pub const EDIT_GRACE_MS: i64 = 10 * 60 * 1000;

/// A reading item's date as the UI shows it (see [`ReadingItem::post_time`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostTime {
    /// Normalized UTC RFC 3339 (`…T…Z`), or `observed_at` as given when even
    /// that doesn't parse.
    pub at: String,
    /// The author edited it after publishing: show "edited …".
    pub edited: bool,
    /// The post carried no usable date: this is when it was imported.
    pub observed: bool,
}

/// `"sha256:" + hex(SHA-256(content_md as UTF-8))`, the protocol's
/// `content_hash` (digest §1.3; upstream `util.ts::contentHash`). It covers
/// `content_md` only: not author, media or HTML.
pub fn content_hash(content_md: &str) -> String {
    format!(
        "sha256:{}",
        crate::util::hex(&crate::util::sha256(content_md.as_bytes()))
    )
}

/// Resolve an origin-relative path of the public surface against `origin`,
/// which may be mounted anywhere (`https://x.example/`, `https://x.example/blyg/`).
/// A missing trailing slash on the origin is tolerated. `None` unless the
/// origin is an absolute http(s) URL.
pub fn origin_url(origin: &str, path: &str) -> Option<String> {
    let base = if origin.ends_with('/') {
        origin.to_string()
    } else {
        format!("{origin}/")
    };
    let base = url::Url::parse(&base).ok()?;
    if !matches!(base.scheme(), "http" | "https") || base.cannot_be_a_base() {
        return None;
    }
    base.join(path).ok().map(|u| u.to_string())
}

/// One path segment, percent-encoded so an id can't climb out of `items/`.
fn path_segment(id: &str) -> Option<String> {
    if id.is_empty() || id == "." || id == ".." {
        return None;
    }
    Some(
        url::form_urlencoded::byte_serialize(id.as_bytes())
            .collect::<String>()
            .replace('+', "%20"),
    )
}

/// `{origin}items/{id}.json`, the public item document.
pub fn item_doc_url(origin: &str, id: &str) -> Option<String> {
    origin_url(origin, &format!("items/{}.json", path_segment(id)?))
}

/// `{origin}items/{id}/v{n}.json`, a pinned version.
pub fn pin_doc_url(origin: &str, id: &str, version: u32) -> Option<String> {
    origin_url(
        origin,
        &format!("items/{}/v{version}.json", path_segment(id)?),
    )
}

/// One row of someone else's post's public `changelog` (spec §5.2). Metadata
/// only: an unpinned, non-current row has no content anywhere, and the UI must
/// not offer, imply or hint at any (§8.4). Only `current` and `pinned` rows
/// can be opened (`Backend::remote_pinned` for pins).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteVersion {
    pub version: u32,
    pub at: String,
    pub note: Option<String>,
    pub pinned: bool,
    /// The version the item document currently serves.
    pub current: bool,
    /// On the current row only: the images the item document attaches
    /// (`media[]`, §5.4), which public pages show after the text but which
    /// are not part of `content_html`. Resolved against the origin the
    /// document was fetched from; only http(s) URLs are kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub media: Vec<RemoteMedia>,
    /// On the current row only: the item document's `stub_of`,
    /// `forked_from` and `transclusions`, which the owner reading API
    /// doesn't send. Cached with the changelog.
    #[serde(default, skip_serializing_if = "Lineage::is_empty")]
    pub lineage: Lineage,
}

/// An image attached to someone else's post (an item document's `media[]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteMedia {
    /// Absolute http(s) URL.
    pub url: String,
    #[serde(default)]
    pub alt: Option<String>,
}

impl RemoteVersion {
    /// Has public content: the current version or a pinned one.
    pub fn openable(&self) -> bool {
        self.current || self.pinned
    }
}

/// What the version browser lists for someone else's post: only the current
/// and pinned versions, oldest first. Unpinned history doesn't appear at all
/// (the full changelog stays available for the reading list's notes).
pub fn shown_versions(changelog: &[RemoteVersion]) -> Vec<RemoteVersion> {
    changelog.iter().filter(|v| v.openable()).cloned().collect()
}

/// A pinned version of someone else's post, from `{origin}items/{id}/v{n}.json`.
/// Pins are immutable, so these are cached forever.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PinnedVersion {
    pub version: u32,
    pub at: String,
    pub note: Option<String>,
    pub content_md: String,
    pub content_html: String,
    /// As served (`"sha256:<hex>"`).
    pub content_hash: String,
    pub origin: String,
    pub id: String,
    /// Carried verbatim (spec §5.5).
    #[serde(default)]
    pub author: Option<Author>,
    /// The served `content_hash` doesn't match `content_hash(content_md)`.
    /// A flag, not a failure (spec §13: adopt the content anyway).
    #[serde(default)]
    pub hash_mismatch: bool,
}

impl PinnedVersion {
    /// The pin document URL, for "retained via a pinned version" attribution.
    pub fn url(&self) -> Option<String> {
        pin_doc_url(&self.origin, &self.id, self.version)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mention {
    pub id: String,
    pub target_item_id: String,
    /// "pending" | "verified" | "failed" | "gone"
    pub status: String,
    /// "stub" | "transclusion" | "fork"
    pub relation: Option<String>,
    pub source: String,
    pub source_origin: Option<String>,
    pub source_id: Option<String>,
    pub source_kind: Option<String>,
    pub source_version: Option<u32>,
    pub source_author: Option<Author>,
    pub first_seen: String,
    pub verified_at: Option<String>,
    pub hidden: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuthorLink {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub site_title: Option<String>,
    pub author_name: Option<String>,
    pub author_bio: Option<String>,
    pub site_url: Option<String>,
    pub theme: Option<String>,
    pub avatar_media_id: Option<String>,
    /// `None` names no links: read from a blyg it is always `Some`, and a
    /// write (`api::settings_body`) leaves the blyg's links alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_links: Option<Vec<AuthorLink>>,
    /// Whether the blyg receives webmentions (protocol 0.3; on by default).
    /// `None` when the server doesn't report it, and then never sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accept_mentions: Option<bool>,
    /// IANA zone the blyg renders dates in (studio 0.8); rendering only.
    /// `None` when unset or unreported, and then never sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    /// Whether items without a choice of their own show their responses
    /// (studio 0.8). `None` when the server doesn't report it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_responses_default: Option<bool>,
    /// Whether public pages highlight generated (`[TK]`) text unless a post
    /// chose otherwise (studio 0.27). `None` when the server doesn't report it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight_generated_default: Option<bool>,
    /// Where the `[[` / `![[` picker's query is typed (studio 0.29).
    /// `None` when the server doesn't report it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picker_typing: Option<PickerTyping>,
    /// --- private items --- What a publish that names no visibility does to
    /// an item that was never public (contract 7.0.0). Read to label the
    /// publish button before the author presses it, and written when they
    /// change it. `None` when the server doesn't report it, and then never
    /// sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_visibility: Option<Visibility>,
    /// --- private items --- The newest studio release whose own walk-through
    /// the owner has finished or dismissed (`setupSeenVersion`). Carried so a
    /// round trip through Burrow doesn't clear what the web studio set, and
    /// moved on by Burrow's walk of the blyg's settings (--- parity WP11 ---,
    /// `crate::setup_walk`). `None` when the server doesn't report it, and
    /// then never sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup_seen_version: Option<String>,
    /// --- parity WP11 --- The blyg's setup walk-through (`setup`). `None`
    /// when the server doesn't report it, and then never sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<SetupState>,
}

/// A `Settings` is also a write: `PATCH /api/settings` sends the keys that
/// are `Some` and leaves the others as the blyg has them
/// (`api::settings_body`). So a write names only what it changes: settings
/// read a while ago, written back whole, would undo whatever changed on the
/// blyg since (the studio on another device, Site Settings during the setup
/// walk). Each function lists every field, so a new one is a compile error
/// here until it is handled.
impl Settings {
    /// The write that makes `base` into `self`: the fields that differ, as
    /// `self` has them; the rest `None`. A text cleared is `Some("")` in
    /// `self` (a `None` there names nothing, so it clears nothing).
    pub fn changes_from(&self, base: &Settings) -> Settings {
        fn diff<T: Clone + PartialEq>(new: &Option<T>, old: &Option<T>) -> Option<T> {
            if new != old { new.clone() } else { None }
        }
        let Settings {
            site_title,
            author_name,
            author_bio,
            site_url,
            theme,
            avatar_media_id,
            author_links,
            accept_mentions,
            timezone,
            show_responses_default,
            highlight_generated_default,
            picker_typing,
            default_visibility,
            setup_seen_version,
            setup,
        } = self;
        Settings {
            site_title: diff(site_title, &base.site_title),
            author_name: diff(author_name, &base.author_name),
            author_bio: diff(author_bio, &base.author_bio),
            site_url: diff(site_url, &base.site_url),
            theme: diff(theme, &base.theme),
            avatar_media_id: diff(avatar_media_id, &base.avatar_media_id),
            author_links: diff(author_links, &base.author_links),
            accept_mentions: diff(accept_mentions, &base.accept_mentions),
            timezone: diff(timezone, &base.timezone),
            show_responses_default: diff(show_responses_default, &base.show_responses_default),
            highlight_generated_default: diff(
                highlight_generated_default,
                &base.highlight_generated_default,
            ),
            picker_typing: diff(picker_typing, &base.picker_typing),
            default_visibility: diff(default_visibility, &base.default_visibility),
            setup_seen_version: diff(setup_seen_version, &base.setup_seen_version),
            setup: diff(setup, &base.setup),
        }
    }

    /// `write` applied, as the blyg applies it: each field it names
    /// replaces this one's, and the others stay.
    pub fn apply(&mut self, write: &Settings) {
        fn put<T: Clone>(to: &mut Option<T>, from: &Option<T>) {
            if from.is_some() {
                to.clone_from(from);
            }
        }
        let Settings {
            site_title,
            author_name,
            author_bio,
            site_url,
            theme,
            avatar_media_id,
            author_links,
            accept_mentions,
            timezone,
            show_responses_default,
            highlight_generated_default,
            picker_typing,
            default_visibility,
            setup_seen_version,
            setup,
        } = write;
        put(&mut self.site_title, site_title);
        put(&mut self.author_name, author_name);
        put(&mut self.author_bio, author_bio);
        put(&mut self.site_url, site_url);
        put(&mut self.theme, theme);
        put(&mut self.avatar_media_id, avatar_media_id);
        put(&mut self.author_links, author_links);
        put(&mut self.accept_mentions, accept_mentions);
        put(&mut self.timezone, timezone);
        put(&mut self.show_responses_default, show_responses_default);
        put(
            &mut self.highlight_generated_default,
            highlight_generated_default,
        );
        put(&mut self.picker_typing, picker_typing);
        put(&mut self.default_visibility, default_visibility);
        put(&mut self.setup_seen_version, setup_seen_version);
        put(&mut self.setup, setup);
    }
}

/// --- hoppers --- One of the owner's hoppers: a named collection of posts,
/// theirs and yours (studio's `Hopper`). Private unless `public`, when the
/// blyg gives it a page of its own (`{blyg}/h/{slug}/`) and lists it under
/// Collections on the homepage and archive; it never appears in the feed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hopper {
    pub id: String,
    pub name: String,
    pub slug: Option<String>,
    pub public: bool,
    /// How many posts it holds (the server's `total`, your own included).
    pub count: u32,
    /// A one-line description (at most 280 characters), shown on its public
    /// page and in Collections.
    #[serde(default)]
    pub description: Option<String>,
    /// Once made public, the page's address stays put when it's renamed.
    #[serde(default)]
    pub slug_frozen: bool,
}

/// --- hoppers --- What `Backend::update_hopper` changes; `None` leaves a
/// field alone. An empty description clears it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HopperEdit {
    pub name: Option<String>,
    pub public: Option<bool>,
    pub description: Option<String>,
}

/// --- hoppers --- The longest description a hopper takes (studio's limit).
pub const HOPPER_DESCRIPTION_MAX: usize = 280;

/// --- hoppers --- The subscription id that addresses one of your own posts
/// in a hopper (studio 0.45): `PUT /api/hoppers/{id}/items/~own/{itemId}`.
pub const OWN_SUBSCRIPTION: &str = "~own";

// --- reader folders ---

/// A folder of subscriptions in the Reader's sources pane. Local only: kept
/// in this Mac's store, never sent to the blyg (unlike the server's
/// hoppers, which are for posts). A subscription is in at most one folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    pub id: String,
    pub name: String,
    /// Display order, 0-based, dense.
    pub position: u32,
}

// --- end reader folders ---

/// A published fragment a generated TK scope drew on (`![[id]]` inside it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ProvenanceSource {
    pub id: String,
    /// The version used; `None` lets the server record the current one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    /// The source's blyg, for a remote source (an imported post; studio
    /// 0.41+, protocol §16.3). `None` for this blyg's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    /// A remote source's frozen human half (`Citation`: source, author,
    /// url, retrieved), composed by the studio when the scope was generated.
    /// Kept as served, so a push never drops it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cited: Option<serde_json::Value>,
    /// Fields Burrow doesn't know, kept as served and written back.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// A web page a generated scope's model read (studio 0.70, decision #117,
/// spec 0.4 §16.16): `{url, cited}`, §10.6's plain-web shape. Disclosed with
/// the scope, never a post reference: it has no version, no lineage, and
/// tells no one (no mention).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PageSource {
    pub url: String,
    /// When and as what it was read (`Citation`: `source`, `url`,
    /// `retrieved`, maybe `author`, `excerpt`). Kept as served. Required,
    /// and an object: a page without one isn't read as a page (it stays a
    /// source Burrow doesn't read, `ScopeProvenance::other`).
    #[serde(deserialize_with = "citation")]
    pub cited: serde_json::Value,
    /// Fields Burrow doesn't know, kept as served and written back.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// A `Citation`: an object (present; a missing one fails the page).
fn citation<'de, D: serde::Deserializer<'de>>(d: D) -> Result<serde_json::Value, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    if v.is_object() {
        Ok(v)
    } else {
        Err(serde::de::Error::custom("a citation is an object"))
    }
}

impl PageSource {
    /// The `cited.source` the studio recorded (the site's name), else the
    /// URL's host.
    pub fn site(&self) -> String {
        self.cited
            .get("source")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                url::Url::parse(&self.url)
                    .ok()?
                    .host_str()
                    .map(str::to_string)
            })
            .unwrap_or_else(|| self.url.clone())
    }
}

/// Who generated one TK scope's output, recorded when the app generates it
/// (docs/SPEC.md § Client-recorded provenance), or as the blyg recorded it.
/// Never holds the instruction.
///
/// On the wire the scope's `sources` is one array of `GenerationSource`s
/// (contract 6.3.0): a post (`{id, version, origin?, cited?}`) or a web
/// page (`{url, cited}`). Here the posts are `sources`, the pages `pages`,
/// and any source Burrow can't read as either `other`, kept as served;
/// written back, posts come first, then pages, then the others (the studio
/// gives the order no meaning). Nothing a scope holds is dropped on the way
/// back: a source of a new kind, or a field Burrow doesn't know, would
/// otherwise null the scope's whole disclosure on the next push (the 0.27.3
/// class).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(from = "WireScope", into = "WireScope")]
pub struct ScopeProvenance {
    /// The model that answered (`GenResult::model`).
    pub model: String,
    /// The posts it drew on (`![[id]]` in the scope).
    pub sources: Vec<ProvenanceSource>,
    /// --- studio 0.71 --- The web pages its model read (studio 0.70+).
    pub pages: Vec<PageSource>,
    /// ISO-8601 generation time; `None` = now.
    pub at: Option<String>,
    /// --- private items --- `GenerationProvenance.private` (contract
    /// 7.0.0): this scope's output drew on a private item, so the working
    /// copy reads like a private item and publishes only privately. The
    /// studio writes it; a client only ever reads it, and it goes back as
    /// the contract spells it (the literal `true`; never `false`).
    pub private: bool,
    /// Sources Burrow can't read as a post or a page (a newer kind, a page
    /// without its citation, a post whose version isn't a number), as
    /// served.
    pub other: Vec<serde_json::Value>,
    /// The scope's fields Burrow doesn't know, as served.
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl ScopeProvenance {
    /// The sources the blyg tells when it publishes (a mention, relation
    /// `source`): the posts on other blygs. A web page, or a post of your
    /// own, tells no one.
    pub fn notifies(&self) -> impl Iterator<Item = &ProvenanceSource> {
        self.sources.iter().filter(|s| s.origin.is_some())
    }

    /// One served `generated[]` / `provenance[]` entry. An entry without a
    /// model reads as `"unknown"`; one that doesn't parse is `None`.
    pub fn from_served(v: &serde_json::Value) -> Option<ScopeProvenance> {
        let mut v = v.clone();
        let o = v.as_object_mut()?;
        if !o.get("model").is_some_and(serde_json::Value::is_string) {
            o.insert("model".into(), "unknown".into());
        }
        serde_json::from_value(v).ok()
    }

    /// Without the posts it cited (a refused citation's first retry): the
    /// pages, which cite nothing that must resolve, and the rest stay.
    pub fn without_posts(&self) -> ScopeProvenance {
        ScopeProvenance {
            sources: vec![],
            ..self.clone()
        }
    }

    /// With the web pages as its only sources.
    pub fn only_pages(&self) -> ScopeProvenance {
        ScopeProvenance {
            sources: vec![],
            other: vec![],
            ..self.clone()
        }
    }

    /// Without any source: who generated it, and when.
    pub fn bare(&self) -> ScopeProvenance {
        ScopeProvenance {
            sources: vec![],
            pages: vec![],
            other: vec![],
            ..self.clone()
        }
    }
}

/// `GenerationProvenance` as served: one `sources` array of either shape,
/// and whatever else the scope holds.
#[derive(Serialize, Deserialize)]
struct WireScope {
    model: String,
    #[serde(default)]
    sources: Vec<WireSource>,
    /// A string as the studio writes it; anything else is kept in `extra`
    /// as served.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at: Option<serde_json::Value>,
    /// --- private items --- The contract's enum is `[true]`, so an unmarked
    /// scope carries no key at all rather than `false`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    private: bool,
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
}

/// `GenerationSource`: a post (has `id`), a web page (`url` and `cited`),
/// or anything else, kept as it came.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum WireSource {
    Post(ProvenanceSource),
    Page(PageSource),
    Other(serde_json::Value),
}

impl From<WireScope> for ScopeProvenance {
    fn from(w: WireScope) -> Self {
        let (mut sources, mut pages, mut other) = (vec![], vec![], vec![]);
        for s in w.sources {
            match s {
                WireSource::Post(p) => sources.push(p),
                WireSource::Page(p) => pages.push(p),
                WireSource::Other(v) => other.push(v),
            }
        }
        let mut extra = w.extra;
        let at = match w.at {
            Some(serde_json::Value::String(s)) => Some(s),
            Some(v) => {
                extra.insert("at".into(), v);
                None
            }
            None => None,
        };
        ScopeProvenance {
            model: w.model,
            sources,
            pages,
            at,
            private: w.private,
            other,
            extra,
        }
    }
}

impl From<ScopeProvenance> for WireScope {
    fn from(p: ScopeProvenance) -> Self {
        let sources = p
            .sources
            .into_iter()
            .map(WireSource::Post)
            .chain(p.pages.into_iter().map(WireSource::Page))
            .chain(p.other.into_iter().map(WireSource::Other))
            .collect();
        WireScope {
            model: p.model,
            sources,
            at: p.at.map(serde_json::Value::String),
            private: p.private,
            extra: p.extra,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncStatus {
    /// Everything local is on the server.
    Synced,
    /// Local changes waiting for the debounce.
    Saving,
    /// A push to the server is in flight right now. (Additive: the live
    /// backend emits it while an outbox op runs.)
    Syncing,
    /// Network unreachable; `pending` outbox entries are waiting.
    Offline { pending: usize },
    /// Last attempt failed for a non-network reason (auth).
    Error,
    /// The blyg answered 5xx (its Worker or database failed): Burrow waits
    /// longer and longer before trying again (issue #71). `quota`: the
    /// database said its daily limit is spent (Cloudflare D1's free tier).
    Unavailable { pending: usize, quota: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    KeepMine,
    TakeServer,
    /// Keep the server copy on the item; put mine in a new local draft.
    KeepBoth,
}

/// One reading row a local read mark raised (`CoreEvent::ReadMarked`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadMarked {
    pub sub: SubId,
    pub remote_id: RemoteId,
    /// The version it's now read at (its current one).
    pub version: u32,
}

/// Pushed from the core to the UI (from a background thread).
#[derive(Debug, Clone, PartialEq)]
pub enum CoreEvent {
    /// Items list changed (sync pulled something, an id was assigned, …).
    /// Coarse on purpose, and here for good: it means "read the list
    /// again", which is all a sync that merged rows it didn't diff can
    /// honestly say.
    ItemsChanged,
    /// --- precise changes --- Exactly these item rows changed, each with
    /// what the row was and what it became
    /// ([`RowChange`](crate::RowChange)).
    ///
    /// It is [`Self::ItemsChanged`] with the rows in it, so a consumer
    /// that reads the list again handles the two alike
    /// ([`Self::coarse`]), and one that keeps a view
    /// (`crates/blyg-ivm`) builds its deltas from the rows and reads
    /// nothing. Only the emitters that hold the changed row send it: a
    /// path that also moves something an [`Item`] doesn't carry, or that
    /// can move a row this one doesn't name, keeps saying
    /// [`Self::ItemsChanged`].
    ItemRows(Vec<crate::row_change::ItemChange>),
    SyncStatus(SyncStatus),
    Conflict {
        local_id: LocalId,
        mine: String,
        theirs: String,
    },
    ReadingChanged,
    /// A local read mark (`Backend::mark_read`: a post opened, a stream card
    /// seen) raised these rows' read state to these versions; nothing else
    /// in the reading list changed. The UI updates the rows in place rather
    /// than reading the list again. A read state from sync (another device)
    /// is a `ReadingChanged`.
    ReadMarked(Vec<ReadMarked>),
    /// A background operation failed; human-readable.
    Error(String),
    /// The server turned out to be older than blygger-studio 0.47 (sent
    /// once per session, when first noticed). See `Backend::server_outdated`.
    ServerOutdated,
    /// The server speaks a contract newer than this Burrow knows (its
    /// `contractVersion`, as served): sync goes on, but removes nothing held
    /// here until Burrow is updated (`api::Contract::Newer`). Sent once per
    /// session, when first noticed.
    ServerNewer(String),
    /// --- private items --- This blyg takes no provenance from a client
    /// (contract 7.0.0 dropped `provenance` from item create and edit) and,
    /// as a save's answer showed, doesn't read the sources an `impyrt` scope
    /// names (a studio before 0.83). Text generated in the app from other
    /// posts or pages publishes here with no model and no sources, so the
    /// author is told while they are still writing rather than at publish
    /// time; text from its instruction alone is still disclosed with its
    /// model. Sent once per local database (`sync::SOURCES_UNREAD_SAID`),
    /// and again only after an answer has shown the names read. Never for
    /// the refusal alone: a contract 7 blyg discloses the `impyrt` form.
    ProvenanceUnavailable,
    /// --- private items --- This sign-in hasn't got `owner:private`, so
    /// the blyg leaves its private items out of every list rather than
    /// refusing them, and Burrow removes nothing on a list's word
    /// (`api::hides_items`). Sent once per session, and only where the
    /// blyg's authorization server advertises the scope, so the owner is
    /// told something they can act on: sign in again, or make a token with
    /// the private permission. Updating Burrow does nothing for it.
    PrivateItemsHidden,
    /// The server turned out to be a stock blygger-studio, without the
    /// extensions in docs/SERVER.md (sent once per local database). See
    /// `Backend::server_extensions`.
    ServerLimited,
    /// The blyg refused the stored credential with a 401 (a revoked or
    /// expired token, an ended sign-in, or an owner token the server no
    /// longer takes). Sent once per session; nothing syncs on its own until
    /// a new sign-in (queued changes stay queued). The UI asks to sign in.
    SignedOut,
}

impl CoreEvent {
    /// The coarse "read that list again" event this one also means, or
    /// `None` when it isn't about a whole list.
    ///
    /// --- precise changes --- A precise change is also the coarse one, so
    /// a consumer that re-reads matches on this and never has to know
    /// which of the two it was handed; one that keeps a view reads the
    /// rows instead. [`Self::ReadMarked`] is not one: it names rows the UI
    /// updates in place, and asking for a re-pull on it is the cost it was
    /// added to avoid.
    pub fn coarse(&self) -> Option<CoreEvent> {
        match self {
            Self::ItemsChanged | Self::ItemRows(_) => Some(Self::ItemsChanged),
            Self::ReadingChanged => Some(Self::ReadingChanged),
            _ => None,
        }
    }
}

#[cfg(test)]
mod len_tests {
    use super::*;

    #[test]
    fn strips_tk_to_output() {
        assert_eq!(strip_tk("a [TK]say hi[=]hello[/TK] b"), "a hello b");
        assert_eq!(strip_tk("a [TK]not yet[/TK] b"), "a  b");
        assert_eq!(strip_tk("a [TK]unterminated"), "a [TK]unterminated");
    }

    #[test]
    fn content_hash_is_sha256_of_content_md() {
        assert_eq!(
            content_hash("abc"),
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn public_urls_resolve_against_any_mount() {
        assert_eq!(
            item_doc_url("https://x.example/", "abc").as_deref(),
            Some("https://x.example/items/abc.json")
        );
        assert_eq!(
            item_doc_url("https://x.example/blyg/", "abc").as_deref(),
            Some("https://x.example/blyg/items/abc.json")
        );
        assert_eq!(
            pin_doc_url("https://x.example/deep/mount", "abc", 2).as_deref(),
            Some("https://x.example/deep/mount/items/abc/v2.json"),
            "missing trailing slash tolerated"
        );
        assert_eq!(
            item_doc_url("https://x.example/b/", "../up").as_deref(),
            Some("https://x.example/b/items/..%2Fup.json"),
            "an id can't climb out of items/"
        );
        assert_eq!(item_doc_url("https://x.example/", ".."), None);
        assert_eq!(item_doc_url("file:///tmp/", "abc"), None);
        assert_eq!(item_doc_url("not a url", "abc"), None);
    }

    #[test]
    fn counts_like_javascript() {
        assert_eq!(published_len("🎺"), 2);
        assert_eq!(published_len("é"), 1);
        assert_eq!(published_len("x [TK]long instruction here[=]yz[/TK]"), 4);
    }
}

/// A list-row title from Markdown: the first line with readable text, TK
/// markup reduced to its output, and Markdown syntax removed. A leading
/// heading is the title (studio 0.8: items stay titleless on the wire; this
/// is derivation). The title is the author's own words, never quoted text,
/// so transclusion lines (`![[id]]`), the `>` quote run attached to one (a
/// partial transclusion) and blockquote lines generally are skipped, as are
/// image-only lines; links keep their text, and an internal link (`[[id]]`)
/// shows as "↗"; emphasis and code marks go. `None` when no line has any
/// text of the author's own.
pub fn plain_title(md: &str) -> Option<String> {
    title_as(md, false)
}

/// [`plain_title`] as a reader sees it: each formula as the text it says
/// (`e^(iπ)`, `∫₀¹`; [`crate::maths_text::tex_text`]), for list rows and
/// pickers. What is written into a post (a quote's label) keeps the TeX.
pub fn plain_title_read(md: &str) -> Option<String> {
    title_as(md, true)
}

fn title_as(md: &str, read: bool) -> Option<String> {
    strip_tk(md)
        .lines()
        .filter(|l| !l.trim_start().starts_with('>'))
        .map(|l| plain_line(l, read))
        .find(|l| !l.is_empty())
}

/// --- title marks --- [`plain_title`] as styled runs: struck (`~~a~~`),
/// raised (`^a^`), lowered (`~a~`) and highlighted (`==a==`) words as
/// span styles, the marks gone, as studio 0.80 shows a title ("views render
/// posts as written"). markdown-it's rules decide what is a mark: a strike
/// or highlight opens before a word and closes after one, raised and
/// lowered text has no spaces inside (markdown-it-sup/-sub); code keeps
/// its marks as text, and a formula is one piece. Formulas as their TeX;
/// [`title_spans_read`] for the text they say. For drawing only: what is
/// written into a post is [`plain_title`], marks as typed.
pub fn title_spans(md: &str) -> Option<Vec<blyg_render::Span>> {
    title_spans_as(md, false)
}

/// [`title_spans`] with each formula as the text it says, as
/// [`plain_title_read`].
pub fn title_spans_read(md: &str) -> Option<Vec<blyg_render::Span>> {
    title_spans_as(md, true)
}

fn title_spans_as(md: &str, read: bool) -> Option<Vec<blyg_render::Span>> {
    #[cfg(any(test, feature = "test-support"))]
    TITLE_PARSES.with(|n| n.set(n.get() + 1));
    strip_tk(md)
        .lines()
        .filter(|l| !l.trim_start().starts_with('>'))
        .map(|l| line_chars(l, read, true))
        .find(|l| !l.is_empty())
        .map(|chars| runs_of(&chars))
}

#[cfg(any(test, feature = "test-support"))]
thread_local! {
    static TITLE_PARSES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Titles parsed into spans on this thread ([`title_spans`],
/// [`title_spans_read`]): tests count the work a cache in front saves.
#[cfg(any(test, feature = "test-support"))]
pub fn title_parses() -> usize {
    TITLE_PARSES.with(std::cell::Cell::get)
}

/// Whether a block's text (its marks already styles, as blyg-render's
/// blocks have them) reads as `title`, which may still show its `~~`, `^`,
/// `~` and `==` as typed ([`plain_title`]): a view that shows the title
/// on its own drops the block it came from.
pub fn reads_as_title(block: &str, title: &str) -> bool {
    let words = |s: &str| {
        s.split_whitespace()
            .flat_map(|w| w.chars().chain([' ']))
            .filter(|c| !matches!(c, '~' | '^' | '='))
            .collect::<String>()
    };
    words(block) == words(title)
}

/// A title character's marks (bits).
const STRIKE: u8 = 1;
const SUP: u8 = 2;
const SUB: u8 = 4;
const MARK: u8 = 8;

/// Characters with their marks as spans, one span a run of one style.
fn runs_of(chars: &[(char, u8)]) -> Vec<blyg_render::Span> {
    let mut out: Vec<(String, u8)> = Vec::new();
    for &(ch, style) in chars {
        match out.last_mut() {
            Some((text, s)) if *s == style => text.push(ch),
            _ => out.push((ch.to_string(), style)),
        }
    }
    out.into_iter()
        .map(|(text, s)| blyg_render::Span {
            text,
            strike: s & STRIKE != 0,
            sup: s & SUP != 0,
            sub: s & SUB != 0,
            mark: s & MARK != 0,
            ..Default::default()
        })
        .collect()
}

/// All of a post's readable text on one line (TK markup reduced to its
/// output, Markdown syntax removed, transclusions dropped), for excerpts
/// and search.
pub fn plain_text(md: &str) -> String {
    text_as(md, false)
}

/// [`plain_text`] with each formula as the text it says (excerpts shown in
/// a list), as [`plain_title_read`].
pub fn plain_text_read(md: &str) -> String {
    text_as(md, true)
}

fn text_as(md: &str, read: bool) -> String {
    strip_tk(md)
        .lines()
        .map(|l| plain_line(l.trim_start().trim_start_matches('>'), read))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// One line as plain text; `read`: formulas as the text they say, else as
/// their TeX.
fn plain_line(line: &str, read: bool) -> String {
    line_chars(line, read, false)
        .into_iter()
        .map(|(c, _)| c)
        .collect()
}

/// One line's readable characters, whitespace collapsed; `marks`: with the
/// struck, raised, lowered and highlighted words as marks
/// ([`title_spans`]), else with those marks as typed.
fn line_chars(line: &str, read: bool, marks: bool) -> Vec<(char, u8)> {
    let t = line.trim();
    let t = t.trim_start_matches('#').trim_start();
    let t = t
        .strip_prefix("- ")
        .or_else(|| t.strip_prefix("* "))
        .unwrap_or(t);
    let mut out: Vec<(char, u8)> = Vec::new();
    // A labelled link reads as its label, as upstream's plain text has it
    // (studio 0.47, #70); the label's own Markdown goes like the rest.
    // An unlabelled one is an arrow, as the list has no titles.
    let t =
        crate::grammar::replace_links(t, |r| Some(r.label.clone().unwrap_or_else(|| "↗".into())));
    let c: Vec<char> = t.chars().collect();
    // A formula reads as its TeX, dollars dropped, its marks kept (user
    // testing, W7/R5); money stays money. (char start, char end, TeX).
    let formulas: Vec<(usize, usize, String)> = blyg_render::math::formula_spans(&t)
        .into_iter()
        .map(|(a, b, tex)| (t[..a].chars().count(), t[..b].chars().count(), tex))
        .collect();
    // --- title marks --- the marks open now, and where each one closes
    // (char index, delimiter length, mark); a link's `](url)` is a "mark"
    // of no style that is skipped.
    let mut style = 0u8;
    let mut closers: Vec<(usize, usize, u8)> = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if let Some(k) = closers.iter().position(|&(at, ..)| at == i) {
            let (_, len, mark) = closers.remove(k);
            style &= !mark;
            i += len;
            continue;
        }
        if let Some((_, end, tex)) = formulas.iter().find(|f| f.0 == i) {
            let text = if read {
                crate::maths_text::tex_text(tex)
            } else {
                tex.clone()
            };
            out.extend(text.chars().map(|ch| (ch, style)));
            i = *end;
            continue;
        }
        // ![[id]] (a transclusion): dropped.
        if c[i] == '!'
            && c.get(i + 1) == Some(&'[')
            && c.get(i + 2) == Some(&'[')
            && let Some(end) = find(&c, i + 3, &[']', ']'])
        {
            i = end + 2;
            continue;
        }
        // [[id]] (an internal link): an arrow, as the list has no titles.
        if c[i] == '['
            && c.get(i + 1) == Some(&'[')
            && let Some(end) = find(&c, i + 2, &[']', ']'])
            && end > i + 2
            && c[i + 2..end].iter().all(char::is_ascii_alphanumeric)
        {
            out.push(('↗', style));
            i = end + 2;
            continue;
        }
        // ![alt](url) → alt; [text](url) → text.
        let img = c[i] == '!' && c.get(i + 1) == Some(&'[');
        let open = if img { i + 1 } else { i };
        if c[open] == '['
            && let Some(close) = find(&c, open + 1, &[']', '('])
            && let Some(paren) = find(&c, close + 2, &[')'])
        {
            if marks {
                // The text's own marks are read; `](url)` is skipped.
                closers.push((close, paren + 1 - close, 0));
                i = open + 1;
            } else {
                out.extend(c[open + 1..close].iter().map(|&ch| (ch, style)));
                i = paren + 1;
            }
            continue;
        }
        if marks {
            // Code keeps its marks as text.
            if c[i] == '`' {
                let n = c[i..].iter().take_while(|&&ch| ch == '`').count();
                if let Some(end) = code_end(&c, i + n, n) {
                    out.extend(c[i + n..end].iter().map(|&ch| (ch, style)));
                    i = end + n;
                } else {
                    i += n;
                }
                continue;
            }
            if let Some((len, close, mark)) = mark_at(&c, i) {
                closers.push((close, len, mark));
                style |= mark;
                i += len;
                continue;
            }
        }
        match c[i] {
            '*' | '`' => {}
            // `_` marks emphasis at a word edge; inside a word it's a character.
            '_' => {
                let prev = i.checked_sub(1).map(|j| c[j]);
                let next = c.get(i + 1).copied();
                let word = |ch: Option<char>| ch.is_some_and(char::is_alphanumeric);
                if word(prev) && word(next) {
                    out.push(('_', style));
                }
            }
            ch => out.push((ch, style)),
        }
        i += 1;
    }
    collapse_whitespace(out)
}

/// `chars` trimmed, each run of whitespace one space (with the style of
/// the run's first character).
fn collapse_whitespace(chars: Vec<(char, u8)>) -> Vec<(char, u8)> {
    let mut out = Vec::with_capacity(chars.len());
    let mut space: Option<u8> = None;
    for (ch, style) in chars {
        if ch.is_whitespace() {
            space = space.or(Some(style));
            continue;
        }
        if let Some(s) = space.take()
            && !out.is_empty()
        {
            out.push((' ', s));
        }
        out.push((ch, style));
    }
    out
}

/// The index of the run of exactly `n` backticks that closes a code span
/// whose content starts at `from`.
fn code_end(c: &[char], from: usize, n: usize) -> Option<usize> {
    let mut j = from;
    while j < c.len() {
        if c[j] == '`' {
            let run = c[j..].iter().take_while(|&&ch| ch == '`').count();
            if run == n {
                return Some(j);
            }
            j += run;
        } else {
            j += 1;
        }
    }
    None
}

/// A mark opening at `i`: (delimiter length, where it closes, the mark),
/// by markdown-it's rules. `~~a~~` and `==a==` open before a non-space and
/// close after one; `^a^` and `~a~` take no whitespace inside. Code spans
/// are stepped over when looking for the closer.
fn mark_at(c: &[char], i: usize) -> Option<(usize, usize, u8)> {
    let ch = c[i];
    let next = c.get(i + 1).copied();
    let space = |ch: Option<char>| ch.is_none_or(char::is_whitespace);
    // Where the next `pat` starts from `from` that `ok` accepts, code
    // stepped over.
    let seek = |from: usize, pat: &[char], ok: &dyn Fn(usize) -> bool| -> Option<usize> {
        let mut j = from;
        while j + pat.len() <= c.len() {
            if c[j] == '`' && !pat.contains(&'`') {
                let n = c[j..].iter().take_while(|&&ch| ch == '`').count();
                j = code_end(c, j + n, n).map_or(j + n, |e| e + n);
                continue;
            }
            if c[j..j + pat.len()] == *pat && ok(j) {
                return Some(j);
            }
            j += 1;
        }
        None
    };
    match (ch, next) {
        ('~', Some('~')) | ('=', Some('=')) => {
            let after = c.get(i + 2).copied();
            if space(after) || after == Some(ch) {
                return None;
            }
            let pat = [ch, ch];
            let close = seek(i + 3, &pat, &|j| !c[j - 1].is_whitespace())?;
            Some((2, close, if ch == '~' { STRIKE } else { MARK }))
        }
        ('^', _) | ('~', _) => {
            if space(next) {
                return None;
            }
            let close = (i + 1..c.len()).find(|&j| c[j] == ch || c[j].is_whitespace())?;
            (c[close] == ch && close > i + 1).then_some((
                1,
                close,
                if ch == '^' { SUP } else { SUB },
            ))
        }
        _ => None,
    }
}

/// Index of the first occurrence of `pat` in `c` at or after `from`.
fn find(c: &[char], from: usize, pat: &[char]) -> Option<usize> {
    (from..c.len().saturating_sub(pat.len() - 1)).find(|&j| c[j..j + pat.len()] == *pat)
}

#[cfg(test)]
mod title_tests {
    use super::plain_title;

    #[test]
    fn titles_are_plain_text() {
        let t = |s: &str| plain_title(s).unwrap_or_default();
        assert_eq!(
            t("![[0a1b2c3d4e5f6g7h8j9k0m1n2p]]\n_tap tap_ is this on?"),
            "tap tap is this on?"
        );
        assert_eq!(
            t("Mira's [talk](https://example.com/t) was **great**"),
            "Mira's talk was great"
        );
        assert_eq!(t("# Heading"), "Heading");
        assert_eq!(
            t("![](https://example.com/a.png)\n\nAfter the image"),
            "After the image"
        );
        assert_eq!(t("![A harbour](x.png)"), "A harbour");
        assert_eq!(
            t("[TK]write an opener[=]The opener.[/TK] more"),
            "The opener. more"
        );
        assert_eq!(
            t("snake_case stays, `code` loses ticks"),
            "snake_case stays, code loses ticks"
        );
        assert_eq!(plain_title("![[0a1b2c3d4e5f6g7h8j9k0m1n2p]]\n\n"), None);
        assert_eq!(t("See [[0a1b2c3d4e5f6g7h8j9k0m1n2p]] too"), "See ↗ too");
        assert_eq!(t("[[not an id]]"), "[[not an id]]");
        assert_eq!(
            t("See [[0a1b2c3d4e5f6g7h8j9k0m1n2p | the *earlier* post]], yes"),
            "See the earlier post, yes"
        );
        assert_eq!(t("é [[0a1b2c3d4e5f6g7h8j9k0m1n2p |  ]] é"), "é ↗ é");
        assert_eq!(
            t("Mine\n![[0a1b2c3d4e5f6g7h8j9k0m1n2p | a note]]\nmore"),
            "Mine"
        );
    }

    /// Studio 0.8.2: a thread is named in its author's own words, never in
    /// the words it quotes.
    #[test]
    fn titles_are_never_quoted_text() {
        let t = |s: &str| plain_title(s).unwrap_or_default();
        // A partial transclusion: the directive and its attached quote run,
        // a paragraph break inside the selection included.
        assert_eq!(
            t(
                "![[0a1b2c3d4e5f6g7h8j9k0m1n2p]]\n> Their sentence.\n>\n> More of theirs.\n\nMy reply."
            ),
            "My reply."
        );
        // The empty quote line a long-target stub starts with.
        assert_eq!(t("![[0a1b2c3d4e5f6g7h8j9k0m1n2p]]\n> \n\nMine"), "Mine");
        // A detached blockquote is still someone's quote.
        assert_eq!(
            t("![[0a1b2c3d4e5f6g7h8j9k0m1n2p]]\n\n> a quote\n\n# My heading\nbody"),
            "My heading"
        );
        assert_eq!(t("  > indented quote\nOwn words"), "Own words");
        // Quotes and nothing of one's own: no title (the caller names it).
        assert_eq!(plain_title("> quoted line"), None);
        assert_eq!(
            plain_title("![[0a1b2c3d4e5f6g7h8j9k0m1n2p]]\n> theirs\n"),
            None
        );
        // A leading heading is the title, whatever follows.
        assert_eq!(t("## On Protocols\n\nProtocols are thin."), "On Protocols");
    }

    /// User testing (W7, R5): a formula in a row title reads as its TeX,
    /// without the dollars; money stays money.
    #[test]
    fn titles_flatten_formulas() {
        let t = |s: &str| plain_title(s).unwrap_or_default();
        assert_eq!(
            t("Euler's identity, $e^{i\\pi} + 1 = 0$, ties five constants together."),
            "Euler's identity, e^{i\\pi} + 1 = 0, ties five constants together."
        );
        assert_eq!(t("$$\\int_0^1 x^2\\,dx$$"), "\\int_0^1 x^2\\,dx");
        // Markdown's own marks inside a formula are TeX, not emphasis.
        assert_eq!(t("Let $x_{n} * y_1$ be"), "Let x_{n} * y_1 be");
        assert_eq!(
            t("It cost $5 and $10 to print."),
            "It cost $5 and $10 to print."
        );
        assert_eq!(t("A \\$5 note and $x$"), "A \\$5 note and x");
    }
}

#[cfg(test)]
#[path = "title_marks_tests.rs"]
mod title_marks_tests;

#[cfg(test)]
mod lineage_tests {
    use super::*;
    use crate::profile::Relation;

    fn row(extra: serde_json::Value) -> ReadingItem {
        let mut v = serde_json::json!({
            "subscription_id": "S", "remote_id": "R", "subscription_title": "Them",
            "origin": "https://them.example/", "kind": "thread", "state": "current",
            "version": 1, "created": null, "updated": null,
            "observed_at": "2030-01-01T00:00:00Z", "content_md": "", "content_html": "",
            "author": null, "page": null, "thumb": null, "hoppers": [],
        });
        v.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn one_reference_per_target_the_strongest_relation_winning() {
        let r = row(serde_json::json!({
            "stub_of": { "origin": "https://ada.example/", "id": "X", "version": 2 },
            "forked_from": { "origin": "https://bo.example/", "id": "Y", "version": 1 },
            "transclusions": [
                { "id": "X", "version": 2, "origin": "https://ada.example/",
                  "selector": { "type": "TextQuoteSelector", "exact": "a line" } },
                { "id": "Y", "version": 1, "origin": "https://bo.example/" },
                { "id": "Z", "version": 3 },
            ],
        }));
        let refs = r.references();
        let got: Vec<(&str, Relation, Option<u32>, bool)> = refs
            .iter()
            .map(|p| (p.id.as_str(), p.relation, p.version, p.partial))
            .collect();
        assert_eq!(
            got,
            [
                // A stub whose quote is of a passage: "quote selection".
                ("x", Relation::Stubs, Some(2), true),
                ("y", Relation::Forks, Some(1), false),
                // No origin: the quoting post's own blyg.
                ("z", Relation::Quotes, Some(3), false),
            ]
        );
        assert_eq!(refs[2].origin, "https://them.example/");
    }

    #[test]
    fn your_published_posts_respond_too() {
        let item = |id: &str, md: &str, status: Status, version: u32| Item {
            local_id: LocalId(format!("L{id}")),
            server_id: Some(ServerId(id.into())),
            kind: Kind::Thread,
            status,
            version,
            dirty: false,
            content_md: md.into(),
            created: "2030-01-01T00:00:00Z".into(),
            updated: format!("2030-01-0{version}T00:00:00Z"),
            server_updated: None,
            permalink: None,
            stub_of: None,
            forked_from: None,
            show_responses: true,
            responses_mode: None,
            pending_sync: false,
            conflict: false,
            highlight: false,
            highlight_mode: None,
        };
        let target = "01ARZ3NDEKTSV4RRFFQ69G5FAV";
        // A labelled quote (studio 0.47) responds by its id.
        let quote = item(
            "Q",
            &format!("Mine\n![[{target} | their post]]"),
            Status::Public,
            1,
        );
        let mut stub = item("S", &format!("Re\n![[{target}]]"), Status::Public, 2);
        stub.stub_of = Some(RemoteRef {
            origin: "https://ada.example/".into(),
            id: target.into(),
            version: 4,
            cited: None,
        });
        let draft = item("D", &format!("![[{target}]]"), Status::Draft, 0);
        let other = item("O", "nothing here", Status::Public, 3);
        let r = own_responses(
            &[quote, stub, draft, other],
            "https://me.example/",
            "https://ADA.example",
            &target.to_lowercase(),
        );
        let got: Vec<(&str, Relation, Option<u32>)> = r
            .iter()
            .map(|x| (x.item.remote_id.as_str(), x.relation, x.version))
            .collect();
        assert_eq!(
            got,
            [
                ("S", Relation::Stubs, Some(4)),
                ("Q", Relation::Quotes, None)
            ]
        );
        assert_eq!(r[0].item.subscription_title, "you");
        assert_eq!(r[0].item.origin, "https://me.example/");
    }
}
