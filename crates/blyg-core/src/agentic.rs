//! --- agentic feed --- The Agentic feed's edition (blygger-studio 0.69.0,
//! contract 6.2.0; blygger-spec `docs/agentic-feed-plan.md`): a digest an
//! assistant writes of what the reader already holds, in sections, which
//! Reading's "Agentic feed" tab draws.
//!
//! - `GET /api/agentic` → `{feeds: [{id, title, revision, updatedAt}]}`: one
//!   feed, [`DEFAULT_FEED`], until the studio offers more. Its title is the
//!   `agenticTitle` setting, else [`DEFAULT_TITLE`].
//! - `GET /api/agentic/{feed}` → `{revision, updatedAt, mode, edition,
//!   layout, draft}`. `layout` is what the tab draws: sections whose entries
//!   are references (`sub`, `remoteId`; `~own` for your own posts) resolved
//!   to their reading entries, the assistant's words beside each. A
//!   reference that no longer resolves is left out by the studio, and a
//!   section left empty is dropped. `null` before the first edition.
//! - `PUT /api/agentic/{feed}` writes one: an outside assistant's, or
//!   Burrow's own AI when the owner turns its writer on
//!   (`crate::agentic_write`), gated on [`PUT_OPERATION`] ([`serves_writes`]).
//! - The feed list follows [`LIST_OPERATION`] ([`serves_feeds`]), an
//!   edition [`GET_OPERATION`] ([`serves`]), in `GET /api/capabilities`;
//!   never judged by the contract version.
//! - An edition is an outside assistant's writing, so [`parse_edition`]
//!   bounds it: each text clipped ([`SHORT_MAX`], [`TEXT_MAX`]), at most
//!   [`SECTIONS_MAX`] sections of [`ENTRIES_MAX`] entries.
//!
//! --- agentic driver --- Studio 0.72-0.75 (contract 7.3.0): who writes
//! the default feed ([`Driver`], `agenticDriver`), how often the built-in
//! digest writes it ([`Frequency`]), hiding the tab while it's off
//! ([`tab_shown`]), "Regenerate now" (`POST /api/agentic/{feed}/regenerate`,
//! gated on [`REGENERATE_OPERATION`], answered as [`Regenerate`]), and two
//! entry kinds from outside what the reader holds ([`Target`]): a verified
//! mention, drawn from its receipt, and an item on a blyg the digest met,
//! read live when opened.
//!
//! Every word the assistant wrote (headlines, summaries, notes, reasons,
//! the lede) is shown as the assistant's own and disclosed as generated.
//! The entries themselves are the reader's own posts, opened as any other,
//! or the outside ones above.
//! Shapes and rules only, no I/O: `api::agentic` reads (and writes), the
//! app draws.

use serde_json::Value;

use crate::model::{RemoteId, SubId};

/// The capabilities' operation names: listing the feeds, reading one.
pub const LIST_OPERATION: &str = "listAgenticFeeds";
pub const GET_OPERATION: &str = "getAgentic";
/// --- agentic writer --- writing an edition (owner:manage today).
pub const PUT_OPERATION: &str = "putAgentic";
/// --- agentic driver --- "Regenerate now" (owner:manage and owner:private).
pub const REGENERATE_OPERATION: &str = "regenerateAgentic";

/// The default feed's id (studio's `DEFAULT_FEED`).
pub const DEFAULT_FEED: &str = "default";
/// The tab's name when `agenticTitle` is empty.
pub const DEFAULT_TITLE: &str = "Agentic feed";
/// The longest `agenticTitle` the studio keeps.
pub const TITLE_MAX: usize = 40;

/// Whether a `GET /api/capabilities` answer offers editions to read.
pub fn serves(capabilities: &Value) -> bool {
    crate::api::offers(capabilities, GET_OPERATION)
}

/// Whether it lets this sign-in write an edition (`PUT /api/agentic/{feed}`).
pub fn serves_writes(capabilities: &Value) -> bool {
    crate::api::offers(capabilities, PUT_OPERATION)
}

/// Whether it offers the feed list (`GET /api/agentic`).
pub fn serves_feeds(capabilities: &Value) -> bool {
    crate::api::offers(capabilities, LIST_OPERATION)
}

/// --- agentic driver --- Whether it lets this sign-in ask the built-in
/// digest for a fresh edition (`POST /api/agentic/{feed}/regenerate`).
pub fn serves_regenerate(capabilities: &Value) -> bool {
    crate::api::offers(capabilities, REGENERATE_OPERATION)
}

/// Who writes the default feed (`agenticDriver`; studio `src/model.ts`:
/// anything else reads as external).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Driver {
    /// The studio's built-in digest, by rule.
    Resident,
    /// An outside agent with a token (Burrow's own AI is one).
    #[default]
    External,
    /// No Agentic feed.
    Off,
}

impl Driver {
    /// In the studio's order (`AGENTIC_DRIVER_OPTIONS`).
    pub const ALL: [Driver; 3] = [Driver::Resident, Driver::External, Driver::Off];

    pub fn wire(self) -> &'static str {
        match self {
            Driver::Resident => "resident",
            Driver::External => "external",
            Driver::Off => "off",
        }
    }

    /// The contract's name for it; `None` for a name it doesn't have.
    pub fn from_wire(s: &str) -> Option<Driver> {
        Driver::ALL.into_iter().find(|d| d.wire() == s)
    }

    /// The studio's words for the choice (`src/ui/settings.tsx`).
    pub fn label(self) -> &'static str {
        match self {
            Driver::Resident => "The built-in digest",
            Driver::External => "An external agent",
            Driver::Off => "Off",
        }
    }

    /// The studio's hint beside [`Driver::label`].
    pub fn hint(self) -> &'static str {
        match self {
            Driver::Resident => {
                "highlights and happening conversations from what you follow, by rule"
            }
            Driver::External => "a program of yours, or someone else’s, writes it with a token",
            Driver::Off => "no Agentic feed",
        }
    }
}

/// How often the built-in digest writes (`agenticFrequency`, in the owner's
/// timezone; anything else reads as daily).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Frequency {
    Hourly,
    #[default]
    Daily,
    Weekly,
}

impl Frequency {
    /// In the studio's order (`AGENTIC_FREQUENCY_OPTIONS`).
    pub const ALL: [Frequency; 3] = [Frequency::Hourly, Frequency::Daily, Frequency::Weekly];

    pub fn wire(self) -> &'static str {
        match self {
            Frequency::Hourly => "hourly",
            Frequency::Daily => "daily",
            Frequency::Weekly => "weekly",
        }
    }

    /// The contract's name for it; `None` for a name it doesn't have.
    pub fn from_wire(s: &str) -> Option<Frequency> {
        Frequency::ALL.into_iter().find(|f| f.wire() == s)
    }

    /// The studio's words for the choice.
    pub fn label(self) -> &'static str {
        match self {
            Frequency::Hourly => "Every hour",
            Frequency::Daily => "Every day, at 7:00",
            Frequency::Weekly => "Every Monday, at 7:00",
        }
    }
}

/// Whether Reading lists the Agentic feed tab: hidden only while the feed
/// is off and the owner chose to hide it (studio `src/ui/reading.tsx`). A
/// studio without the keys keeps it.
pub fn tab_shown(driver: Option<Driver>, hidden: Option<bool>) -> bool {
    !(driver == Some(Driver::Off) && hidden == Some(true))
}

/// What "Regenerate now" came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Regenerate {
    /// The edition the built-in digest just wrote.
    Written(Box<Edition>),
    /// 409: the built-in digest doesn't write this feed (another driver).
    NotResident,
    /// Not offered here: the capabilities don't list it, or no such route.
    NotOffered,
}

/// `POST /api/agentic/{feed}/regenerate`'s answer as [`Regenerate`]
/// (studio `src/api.ts`: 409 `conflict` unless the feed is the default one
/// and the driver is resident). Any other error is returned as it is.
pub fn regenerate_answer(r: crate::backend::Result<Value>) -> crate::backend::Result<Regenerate> {
    use crate::backend::CoreError;
    match r {
        Ok(v) => parse_edition(&v)
            .map(|e| Regenerate::Written(Box::new(e)))
            .ok_or_else(|| {
                CoreError::Other("unexpected response from /api/agentic regenerate".into())
            }),
        Err(CoreError::Rejected { status: 409, .. }) => Ok(Regenerate::NotResident),
        Err(CoreError::NotFound) => Ok(Regenerate::NotOffered),
        Err(e) => Err(e),
    }
}

/// A title, name, headline or model's most characters, as read.
pub const SHORT_MAX: usize = 200;
/// A lede, note, summary or reason's most characters, as read.
pub const TEXT_MAX: usize = 1_000;
/// An edition's most sections, as read.
pub const SECTIONS_MAX: usize = 40;
/// A section's most entries, as read.
pub const ENTRIES_MAX: usize = 200;

/// The tab's name from `agenticTitle`: empty restores [`DEFAULT_TITLE`].
pub fn title_or_default(title: &str) -> String {
    match title.trim() {
        "" => DEFAULT_TITLE.to_string(),
        t => t.to_string(),
    }
}

/// One agentic feed, as `GET /api/agentic` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feed {
    pub id: String,
    /// The tab's label and the heading of its editions.
    pub title: String,
    pub revision: u64,
    pub updated_at: Option<String>,
}

/// `GET /api/agentic`'s feeds. `None` when it isn't that answer.
pub fn parse_feeds(v: &Value) -> Option<Vec<Feed>> {
    let feeds = v.get("feeds")?.as_array()?;
    Some(
        feeds
            .iter()
            .filter_map(|f| {
                Some(Feed {
                    id: f.get("id")?.as_str()?.to_string(),
                    title: f
                        .get("title")
                        .and_then(Value::as_str)
                        .map(title_or_default)
                        .unwrap_or_else(|| DEFAULT_TITLE.into()),
                    revision: f.get("revision").and_then(Value::as_u64).unwrap_or(0),
                    updated_at: str_of(f, "updatedAt"),
                })
            })
            .collect(),
    )
}

/// How the edition was written: laid out in sections, or scored entries
/// the studio laid out as one section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Sections,
    Scores,
}

/// A section's layout hint (studio's `AGENTIC_SECTION_KINDS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectionKind {
    /// The lead story.
    Lead,
    /// An ordinary section (the default).
    #[default]
    Section,
    /// A column of briefs.
    Briefs,
}

impl SectionKind {
    fn parse(s: Option<&str>) -> SectionKind {
        s.and_then(SectionKind::from_wire).unwrap_or_default()
    }

    /// The contract's name for it; `None` for a name it doesn't have.
    pub fn from_wire(s: &str) -> Option<SectionKind> {
        match s {
            "lead" => Some(SectionKind::Lead),
            "section" => Some(SectionKind::Section),
            "briefs" => Some(SectionKind::Briefs),
            _ => None,
        }
    }

    pub fn wire(self) -> &'static str {
        match self {
            SectionKind::Lead => "lead",
            SectionKind::Section => "section",
            SectionKind::Briefs => "briefs",
        }
    }
}

/// How much of an entry to show (studio's `AGENTIC_PRESENTS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Present {
    /// The whole text.
    Full,
    /// An excerpt (the default).
    #[default]
    Excerpt,
    /// Only its title.
    Title,
    /// Folded under the entry above it.
    Folded,
}

impl Present {
    fn parse(s: Option<&str>) -> Present {
        s.and_then(Present::from_wire).unwrap_or_default()
    }

    /// The contract's name for it; `None` for a name it doesn't have.
    pub fn from_wire(s: &str) -> Option<Present> {
        match s {
            "full" => Some(Present::Full),
            "excerpt" => Some(Present::Excerpt),
            "title" => Some(Present::Title),
            "folded" => Some(Present::Folded),
            _ => None,
        }
    }

    pub fn wire(self) -> &'static str {
        match self {
            Present::Full => "full",
            Present::Excerpt => "excerpt",
            Present::Title => "title",
            Present::Folded => "folded",
        }
    }
}

/// Who wrote the edition.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Agent {
    /// "resident" for the studio's own assistant, else the outside one's name.
    pub name: String,
    pub model: Option<String>,
}

/// --- agentic driver --- What an entry names: exactly one of a post the
/// reader holds, a verified mention receipt, or an item on a met blyg
/// (`AgenticEntry`'s `sub`+`remoteId`, `mention`, `remote`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A reading entry: the subscription it's held under (`~own` for your
    /// own post) and its id.
    Reading { sub: SubId, remote_id: RemoteId },
    /// A mention from a blyg the reader may not follow.
    Mention(Mention),
    /// An item on a blyg the reader has met but doesn't follow.
    Remote(Remote),
}

impl Target {
    pub fn reading(sub: SubId, remote_id: RemoteId) -> Target {
        Target::Reading { sub, remote_id }
    }
}

/// A verified mention entry: the receipt's id and what the receiver stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    pub id: String,
    pub receipt: Receipt,
}

/// `AgenticResolvedEntry.receipt`: remote input, bounded as read (pages
/// and origins only http(s), texts clipped).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Receipt {
    /// The page that mentioned yours (http(s) only).
    pub source_page: Option<String>,
    /// Its blyg (http(s) only).
    pub source_origin: Option<String>,
    pub source_id: Option<String>,
    pub source_kind: Option<String>,
    /// stub, transclusion or fork.
    pub relation: Option<String>,
    pub author: Option<String>,
    pub verified_at: Option<String>,
    /// Your item it answers (its server id).
    pub target_item_id: Option<String>,
}

impl Receipt {
    /// Its blyg's host, as the card's byline names it.
    pub fn host(&self) -> String {
        self.source_origin
            .as_deref()
            .map(host_of)
            .unwrap_or_default()
    }

    /// The card's words without the assistant's headline: "<author, else
    /// its host> answered/quoted/forked/mentioned your post".
    pub fn said(&self) -> String {
        let who = self.author.clone().unwrap_or_else(|| self.host());
        let how = match self.relation.as_deref() {
            Some("stub") => "answered",
            Some("transclusion") => "quoted",
            Some("fork") => "forked",
            _ => "mentioned",
        };
        format!("{who} {how} your post")
    }
}

/// An item on a met blyg: nothing of it is held; opening reads it live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    /// The blyg's origin (http(s) only).
    pub origin: String,
    pub id: String,
    pub site: Site,
}

/// `AgenticResolvedEntry.site`: the met origin, as the last discovery saw
/// it. Absent reads as untitled and unlisted.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Site {
    pub title: Option<String>,
    /// Listed in the blygger.com directory.
    pub listed: bool,
}

impl Remote {
    /// The site's title, else its host.
    pub fn name(&self) -> String {
        self.site
            .title
            .clone()
            .unwrap_or_else(|| host_of(&self.origin))
    }

    /// The card's words without the assistant's headline.
    pub fn said(&self) -> String {
        format!("The latest from {}", self.name())
    }

    /// Where the digest met it.
    pub fn where_met(&self) -> &'static str {
        if self.site.listed {
            "in the blygger.com directory"
        } else {
            "met in your reading"
        }
    }
}

/// A URL's host (`https://a.example.com/x` → `a.example.com`), else the text.
pub fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#'])
        .next()
        .unwrap_or(rest)
        .to_string()
}

/// `s` when it's an http(s) URL.
fn http_only(s: Option<String>) -> Option<String> {
    s.filter(|u| {
        let l = u.trim_start().to_ascii_lowercase();
        l.starts_with("https://") || l.starts_with("http://")
    })
}

/// One entry of a section: what it names, and the assistant's words about
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub target: Target,
    /// The version the assistant judged.
    pub version: Option<u32>,
    /// The version the post is at now (its resolved reading entry's).
    pub held_version: Option<u32>,
    pub headline: Option<String>,
    pub summary: Option<String>,
    pub reason: Option<String>,
    pub present: Present,
    /// Entries in a section with the same group show together.
    pub group: Option<String>,
}

impl Placed {
    /// The post as Burrow keys a reading row (`(sub, remote id)`); `None`
    /// for an outside entry, which isn't a reading row.
    pub fn key(&self) -> Option<(SubId, RemoteId)> {
        match &self.target {
            Target::Reading { sub, remote_id } => Some((sub.clone(), remote_id.clone())),
            _ => None,
        }
    }

    /// The post moved past the version the assistant judged.
    pub fn changed_since(&self) -> bool {
        matches!((self.version, self.held_version), (Some(v), Some(h)) if h > v)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub title: String,
    pub kind: SectionKind,
    pub note: Option<String>,
    pub entries: Vec<Placed>,
}

/// What the tab draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub title: Option<String>,
    pub lede: Option<String>,
    pub agent: Agent,
    pub generated_at: Option<String>,
    pub sections: Vec<Section>,
}

/// `GET /api/agentic/{feed}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edition {
    /// 0 for a never-written edition.
    pub revision: u64,
    pub updated_at: Option<String>,
    pub mode: Option<Mode>,
    /// `None` before the first edition.
    pub layout: Option<Layout>,
    /// The edition composed as a private draft thread on the blyg.
    pub draft: Option<String>,
}

impl Edition {
    /// Nothing to draw: no edition yet, or every section dropped.
    pub fn is_empty(&self) -> bool {
        self.layout.as_ref().is_none_or(|l| l.sections.is_empty())
    }

    /// Every entry's key, once each, in the edition's order: what the tab lists.
    pub fn keys(&self) -> Vec<(SubId, RemoteId)> {
        let mut seen = std::collections::HashSet::new();
        let mut out: Vec<(SubId, RemoteId)> = Vec::new();
        for s in self.layout.iter().flat_map(|l| &l.sections) {
            for k in s.entries.iter().filter_map(Placed::key) {
                if seen.insert(k.clone()) {
                    out.push(k);
                }
            }
        }
        out
    }
}

/// `GET /api/agentic/{feed}`'s answer (or a `PUT`'s). `None` when it isn't one.
pub fn parse_edition(v: &Value) -> Option<Edition> {
    let revision = v.get("revision")?.as_u64()?;
    let mode = match v.get("mode").and_then(Value::as_str) {
        Some("sections") => Some(Mode::Sections),
        Some("scores") => Some(Mode::Scores),
        _ => None,
    };
    let layout = v.get("layout").filter(|l| l.is_object()).map(layout);
    Some(Edition {
        revision,
        updated_at: str_of(v, "updatedAt"),
        mode,
        layout,
        draft: v
            .get("draft")
            .and_then(|d| d.get("id"))
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

fn layout(l: &Value) -> Layout {
    let agent = l.get("agent");
    Layout {
        title: short(l, "title"),
        lede: text(l, "lede"),
        agent: Agent {
            name: agent
                .and_then(|a| a.get("name"))
                .and_then(Value::as_str)
                .map(|n| clip(n, SHORT_MAX))
                .unwrap_or_default(),
            model: agent.and_then(|a| short(a, "model")),
        },
        generated_at: str_of(l, "generatedAt"),
        sections: l
            .get("sections")
            .and_then(Value::as_array)
            .map(|a| a.iter().take(SECTIONS_MAX).map(section).collect())
            .unwrap_or_default(),
    }
}

fn section(s: &Value) -> Section {
    Section {
        title: short(s, "title").unwrap_or_default(),
        kind: SectionKind::parse(s.get("kind").and_then(Value::as_str)),
        note: text(s, "note"),
        entries: s
            .get("entries")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(placed).take(ENTRIES_MAX).collect())
            .unwrap_or_default(),
    }
}

fn placed(p: &Value) -> Option<Placed> {
    let entry = p.get("entry");
    // The version the entry is at now: an imported entry's, else your own's.
    let held_version = entry.and_then(|e| {
        ["imported", "own"]
            .iter()
            .find_map(|k| e.get(*k)?.get("version")?.as_u64())
    });
    Some(Placed {
        target: target(p)?,
        version: p
            .get("version")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok()),
        held_version: held_version.and_then(|v| u32::try_from(v).ok()),
        headline: short(p, "headline"),
        summary: text(p, "summary"),
        reason: text(p, "reason"),
        present: Present::parse(p.get("present").and_then(Value::as_str)),
        group: str_of(p, "group"),
    })
}

/// What an entry names. `None` when it names nothing Burrow can draw: no
/// reference, a mention without its receipt, or a remote item whose origin
/// isn't http(s).
fn target(p: &Value) -> Option<Target> {
    if let (Some(sub), Some(id)) = (
        p.get("sub").and_then(Value::as_str),
        p.get("remoteId").and_then(Value::as_str),
    ) {
        return Some(Target::reading(SubId::from(sub), RemoteId::from(id)));
    }
    if let Some(id) = p.get("mention").and_then(Value::as_str) {
        let r = p.get("receipt").filter(|r| r.is_object())?;
        return Some(Target::Mention(Mention {
            id: clip(id, SHORT_MAX),
            receipt: Receipt {
                source_page: http_only(str_of(r, "sourcePage")),
                source_origin: http_only(str_of(r, "sourceOrigin")),
                source_id: short(r, "sourceId"),
                source_kind: short(r, "sourceKind"),
                relation: short(r, "relation"),
                author: short(r, "author"),
                verified_at: str_of(r, "verifiedAt"),
                target_item_id: short(r, "targetItemId"),
            },
        }));
    }
    let remote = p.get("remote")?;
    let origin = http_only(str_of(remote, "origin"))?;
    let id = str_of(remote, "id")?;
    let site = p.get("site");
    Some(Target::Remote(Remote {
        origin,
        id: clip(&id, SHORT_MAX),
        site: Site {
            title: site.and_then(|s| short(s, "title")),
            listed: site
                .and_then(|s| s.get("listed"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
        },
    }))
}

/// A short field, clipped to [`SHORT_MAX`].
fn short(v: &Value, k: &str) -> Option<String> {
    str_of(v, k).map(|s| clip(&s, SHORT_MAX))
}

/// A text field, clipped to [`TEXT_MAX`].
fn text(v: &Value, k: &str) -> Option<String> {
    str_of(v, k).map(|s| clip(&s, TEXT_MAX))
}

/// At most `n` characters, a clipped one ending in an ellipsis.
fn clip(s: &str, n: usize) -> String {
    match s.char_indices().nth(n) {
        Some(_) => {
            let keep: String = s.chars().take(n.saturating_sub(1)).collect();
            format!("{keep}…")
        }
        None => s.to_string(),
    }
}

/// A non-empty string field (null, absent and blank read as `None`).
fn str_of(v: &Value, k: &str) -> Option<String> {
    v.get(k)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
}

/// A card and the entries shown under it (indices into the section's
/// entries).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub lead: usize,
    pub also: Vec<usize>,
}

/// A section's entries with each group gathered under its first entry,
/// and a folded entry joining the card above it (studio's `grouped`).
pub fn grouped(entries: &[Placed]) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    let mut by_group: Vec<(&str, usize)> = Vec::new();
    for (i, p) in entries.iter().enumerate() {
        let slot = p
            .group
            .as_deref()
            .and_then(|g| by_group.iter().find(|(n, _)| *n == g).map(|(_, s)| *s));
        if let Some(s) = slot {
            out[s].also.push(i);
        } else if p.present == Present::Folded && !out.is_empty() {
            let last = out.len() - 1;
            out[last].also.push(i);
        } else {
            out.push(Group {
                lead: i,
                also: Vec::new(),
            });
            if let Some(g) = p.group.as_deref() {
                by_group.push((g, out.len() - 1));
            }
        }
    }
    out
}
