//! --- agentic feed --- Reading's Agentic feed tab draws the edition an
//! assistant wrote (studio 0.69, contract 6.2.0; `blyg_core::agentic`): a
//! masthead (its title, who wrote it, when, and its lede), then sections,
//! each a heading, the assistant's note and a card per post. A card's
//! headline, summary and reason are the assistant's words, set in the
//! assistant's style and marked "✦"; the post's own title and opening
//! words are the author's. Entries of a group, and folded ones, are listed
//! under their card. The tab's name is the blyg's `agenticTitle` (Blyg › AI
//! on Your Blyg…), else "Agentic feed".
//!
//! The tab lists the edition's posts held here, in the edition's order, so
//! j/k, ⏎ and space move through them as through any list. With no post
//! open the edition is a page across the reading pane, as the studio sets
//! it; a card (or j/k) opens its post, the edition narrows to the list
//! column beside it, and esc puts the page back. Formulas in a card read
//! as text (`maths_text`). The edition is read when the tab is chosen and
//! whenever Reading refreshes while it's shown; Burrow's own AI may write
//! one (`agentic_writer.rs`).
//! A blyg without editions (its capabilities don't list `getAgentic`) shows
//! the tab empty, saying what it's for.
//!
//! --- agentic driver --- Studio 0.75: the blyg's `agenticDriver` says who
//! writes the feed. While the built-in digest does, the masthead (and the
//! empty tab) has "Regenerate now" (⇧⌘E, `RegenerateAgentic`), which asks
//! the blyg for a fresh edition and says "Regenerating…" while it works
//! (the studio runs its discovery first). While the feed is off the tab
//! says so, and the sources pane leaves it out when the owner also chose
//! to hide it (`agenticHidden`). The digest also writes entries from
//! outside what the reader holds: a verified mention of your post, drawn
//! from its receipt (it opens the page that mentioned you, and "your post"
//! opens yours), and the latest on a blyg the digest met (it opens the
//! post, read live from its blyg, and offers Subscribe…, ⇧⌘U,
//! `SubscribeToThisBlyg`). Those cards aren't reading rows; j/k stop on
//! them all the same (`Agentic::steps`), and ⏎ opens the one selected.
//!
//! --- parity WP6 --- An edition the blyg also composed as a private draft
//! thread (`Edition::draft`) offers "Open as a Thread" under its masthead,
//! which opens that draft in Posts, as the studio's link opens it in its
//! editor (blygger-studio v0.83.0 `src/ui/agentic.tsx:301-306`).

use std::collections::HashMap;

use blyg_core::ReadingItem;
use blyg_core::agentic::{
    DEFAULT_FEED, Driver, Edition, Layout, Mention, Placed, Present, Regenerate, Remote,
    SectionKind, Target, grouped, title_or_default,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::sources_vm::{Smart, Source};
use super::vm::{self, Key};
use crate::a11y::A11y as _;
use crate::a11y::GrowHit as _;
use crate::a11y::Scrolls as _;
use crate::app::MainView;
use crate::theme_ext::Round as _;
use crate::theme_ext::Selected;
use crate::type_scale::{TextSize, UiText as _};

gpui_kit::actions!(
    blygger,
    [
        /// --- agentic driver --- The built-in digest writes a fresh edition now.
        RegenerateAgentic,
        /// --- agentic driver --- Subscribe to the blyg of the post peeked at,
        /// or of the Agentic feed's selected remote card.
        SubscribeToThisBlyg
    ]
);

/// --- parity WP6 --- The masthead's link to the edition's draft thread,
/// and what the studio says beside it (`agentic.tsx:303-304`).
pub const OPEN_AS_THREAD: &str = "Open as a Thread";
pub const OPEN_AS_THREAD_HINT: &str = "a private draft until you publish it";

/// The masthead's mark on the assistant's words.
pub const ASSISTANT_BADGE: &str = "✦ written by your assistant";

/// What the tab says with no edition: how one gets made.
pub fn empty_note(title: &str) -> String {
    crate::keymap::hint_owned(format!(
        "No edition yet. {title} is a digest of your reading in sections, written by an \
         assistant. Burrow's own AI can write it: ⌥⌘E writes one now, and Settings › Agentic \
         feed (⌘,) writes one after each sync that brings new posts. An assistant on your blyg \
         can write it too; its brief is the Agentic feed prompt in Blyg › AI on Your Blyg…"
    ))
}

/// --- agentic driver --- The control's words, and while it works.
pub const REGENERATE: &str = "Regenerate now";
pub const REGENERATING: &str = "Regenerating…";

/// The empty tab while the built-in digest writes the feed (the studio's
/// words).
pub fn empty_note_resident() -> String {
    "No edition yet. The built-in digest finds nothing to put in it yet: no long new posts, \
     conversations, mentions or newly active blygs."
        .into()
}

/// The empty tab while an outside agent writes it (the studio's words;
/// Burrow's own AI is one such agent).
pub fn empty_note_external() -> String {
    crate::keymap::hint_owned(
        "No edition yet. An external agent with a token writes it (PUT /api/agentic/default), \
         or choose the built-in digest in Blyg › AI on Your Blyg…. Burrow's own AI is one such \
         agent: ⌥⌘E writes one now, and Settings › Agentic feed (⌘,) writes one after each \
         sync that brings new posts."
            .to_string(),
    )
}

/// The tab while the feed is off.
pub fn off_note() -> String {
    "The Agentic feed is off. Turn it on, or hide this tab, in Blyg › AI on Your Blyg…".into()
}

/// What the empty tab says, by who writes it (an older studio: how one
/// gets made).
pub fn empty_words(a: &Agentic) -> String {
    match a.driver {
        Some(Driver::Resident) => empty_note_resident(),
        Some(Driver::External) => empty_note_external(),
        Some(Driver::Off) => off_note(),
        None => empty_note(&tab_label(a)),
    }
}

/// What the tab says when "Regenerate now" didn't write an edition.
pub fn regenerate_failed_words(r: &Regenerate) -> String {
    match r {
        Regenerate::NotResident => "The built-in digest doesn't write this feed: choose it in \
                                    Blyg › AI on Your Blyg…"
            .into(),
        Regenerate::NotOffered => {
            "Your blyg's studio doesn't offer Regenerate now (studio 0.75).".into()
        }
        Regenerate::Written(_) => String::new(),
    }
}

/// "Regenerate now", as it stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Regen {
    #[default]
    Idle,
    /// Asked, not yet answered.
    Busy,
    /// The last ask didn't write one, in words.
    Failed(String),
}

/// The edition and the tab's name, as last read.
#[derive(Debug, Default)]
pub struct Agentic {
    edition: Option<Edition>,
    /// `agenticTitle` as the blyg names the feed; `None` until read.
    title: Option<String>,
    /// The edition's keys, in its order (what the tab lists).
    keys: Vec<Key>,
    /// The blyg doesn't offer editions (as last asked).
    pub unoffered: bool,
    /// The last read failed, in words.
    pub error: Option<String>,
    /// Bumped by each read: only the latest one's answer lands.
    reads: u64,
    /// Each entry's card, by section then entry, built when the edition or
    /// the rows change ([`Agentic::refresh_cards`]), never while drawing.
    cards: Vec<Vec<Card>>,
    /// Where each key's first card is.
    card_at: HashMap<Key, (usize, usize)>,
    /// Cards built so far (tests count work by it).
    built: usize,
    // --- agentic driver ---
    /// Who writes the feed (`agenticDriver`); `None`: not said (an older
    /// studio, or not read yet).
    pub driver: Option<Driver>,
    /// `agenticHidden`: the tab is left out while the feed is off.
    pub hidden: Option<bool>,
    /// The driver has been asked for once this session.
    driver_read: bool,
    /// Bumped by each driver read: only the latest one's answer lands.
    driver_reads: u64,
    /// "Regenerate now".
    pub regen: Regen,
    /// The outside card selected (j/k or a click), as (section, entry);
    /// `None` while a held post, or nothing, is.
    outside_sel: Option<(usize, usize)>,
}

/// --- agentic driver --- A stop of j/k in the tab: a held post the list
/// shows, or an outside card (section, entry), which isn't a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Held(Key),
    Outside(usize, usize),
}

impl Agentic {
    pub fn set_edition(&mut self, e: Option<Edition>) {
        self.keys = e.as_ref().map(Edition::keys).unwrap_or_default();
        self.edition = e;
        self.cards.clear();
        self.card_at.clear();
        self.outside_sel = None;
    }

    /// --- agentic driver --- "Regenerate now" is offered: the built-in
    /// digest writes the feed.
    pub fn regenerates(&self) -> bool {
        self.driver == Some(Driver::Resident)
    }

    /// No "Regenerate now" is out.
    pub fn regen_idle(&self) -> bool {
        self.regen != Regen::Busy
    }

    /// The sources pane lists the tab.
    pub fn tab_shown(&self) -> bool {
        blyg_core::agentic::tab_shown(self.driver, self.hidden)
    }

    /// Select the outside card at (section, entry), or none.
    pub fn select_outside(&mut self, at: Option<(usize, usize)>) {
        self.outside_sel = at;
    }

    /// The outside card selected, as (section, entry).
    pub fn selected_outside(&self) -> Option<(usize, usize)> {
        self.outside_sel
    }

    /// The selected card's blyg when it's a remote card (what ⇧⌘U follows).
    pub fn selected_remote(&self) -> Option<String> {
        let (si, ei) = self.outside_sel?;
        let l = self.edition.as_ref()?.layout.as_ref()?;
        match &l.sections.get(si)?.entries.get(ei)?.target {
            Target::Remote(r) => Some(r.origin.clone()),
            _ => None,
        }
    }

    /// Every stop of j/k, in the edition's order: each held post `shown`
    /// lists (once), and each outside card.
    pub fn steps(&self, shown: &[Key]) -> Vec<Step> {
        let Some(l) = self.edition.as_ref().and_then(|e| e.layout.as_ref()) else {
            return Vec::new();
        };
        let listed: std::collections::HashSet<&Key> = shown.iter().collect();
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for (si, s) in l.sections.iter().enumerate() {
            for (ei, p) in s.entries.iter().enumerate() {
                match p.key() {
                    Some(k) => {
                        if listed.contains(&k) && seen.insert(k.clone()) {
                            out.push(Step::Held(k));
                        }
                    }
                    None => out.push(Step::Outside(si, ei)),
                }
            }
        }
        out
    }

    /// The stop `delta` from the one selected (the outside card, else
    /// `sel`; neither: before the first). `None`: no move.
    pub fn step(&self, shown: &[Key], sel: Option<&Key>, delta: isize) -> Option<Step> {
        let steps = self.steps(shown);
        let cur = match self.outside_sel {
            Some((si, ei)) => steps.iter().position(|s| *s == Step::Outside(si, ei)),
            None => sel.and_then(|k| {
                steps
                    .iter()
                    .position(|s| matches!(s, Step::Held(h) if h == k))
            }),
        };
        let next = match cur {
            None if delta > 0 => 0,
            None => return None,
            Some(i) => i.checked_add_signed(delta)?,
        };
        if Some(next) == cur {
            return None;
        }
        steps.get(next).cloned()
    }

    /// Build every card from the rows held now: once per edition or rows
    /// change. The rows are indexed once, so it's linear in both.
    pub fn refresh_cards(&mut self, rows: &[ReadingItem]) {
        self.cards.clear();
        self.card_at.clear();
        let Some(l) = self.edition.as_ref().and_then(|e| e.layout.as_ref()) else {
            return;
        };
        let held: HashMap<Key, &ReadingItem> = rows.iter().map(|r| (vm::key(r), r)).collect();
        for (si, s) in l.sections.iter().enumerate() {
            let mut out = Vec::with_capacity(s.entries.len());
            for (ei, p) in s.entries.iter().enumerate() {
                let k = p.key();
                out.push(card(p, k.as_ref().and_then(|k| held.get(k).copied())));
                if let Some(k) = k {
                    self.card_at.entry(k).or_insert((si, ei));
                }
            }
            self.built += out.len();
            self.cards.push(out);
        }
    }

    /// The card for `key` as last built.
    #[cfg(test)]
    pub fn card_for(&self, key: &Key) -> Option<&Card> {
        let (si, ei) = *self.card_at.get(key)?;
        self.cards.get(si)?.get(ei)
    }

    /// The card at a section's entry, as last built.
    fn card_at(&self, si: usize, ei: usize) -> Option<&Card> {
        self.cards.get(si)?.get(ei)
    }

    /// Cards built so far (tests count work by it).
    #[cfg(test)]
    pub fn cards_built(&self) -> usize {
        self.built
    }

    pub fn set_title(&mut self, t: Option<String>) {
        self.title = t;
    }

    pub fn edition(&self) -> Option<&Edition> {
        self.edition.as_ref().filter(|e| !e.is_empty())
    }

    /// What the tab lists, in the edition's order.
    pub fn keys(&self) -> &[Key] {
        &self.keys
    }
}

/// The tab's name: the blyg's `agenticTitle`, else "Agentic feed".
pub fn tab_label(a: &Agentic) -> String {
    title_or_default(a.title.as_deref().unwrap_or(""))
}

/// What a card says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub headline: String,
    /// The headline is the assistant's (else the post's own title).
    pub headline_generated: bool,
    /// "Ada's harbour · 20 Nov", and whether it moved on since.
    pub byline: String,
    /// The assistant's dek.
    pub summary: Option<String>,
    /// The post's own opening words (excerpt, or more for "full").
    pub excerpt: Option<String>,
    /// Why the reader is seeing it (the assistant's).
    pub reason: Option<String>,
    /// The post is on this computer (it opens on a click).
    pub held: bool,
    /// --- agentic driver --- What a click on it opens.
    pub opens: Opens,
    /// A remote card's blyg, offered to subscribe to.
    pub subscribe: Option<String>,
    /// A mention card's own post it answers (its server id): "your post".
    pub your_post: Option<String>,
}

/// What a card opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opens {
    /// The post held here, in the reader.
    Reading,
    /// A page, where links go (the browser pane, or the default browser).
    Page(String),
    /// A post that isn't held, read live from its blyg.
    Original { origin: String, id: String },
    /// Nothing (not held yet, or no page).
    Nothing,
}

/// The post's own title and its text after the title, on one line, with
/// formulas as text (a card is plain text: `\int_0^1` reads as markup).
fn title_and_words(md: &str) -> (Option<String>, String) {
    let held = super::maths_text::hold_maths(md);
    let all = blyg_core::plain_text(&held.md);
    let title = blyg_core::plain_title(&held.md);
    let after = match &title {
        Some(t) => all.strip_prefix(t.as_str()).unwrap_or(&all).trim(),
        None => all.as_str(),
    };
    (title.map(|t| held.back(&t)), held.back(after))
}

fn clip(s: &str, n: usize) -> String {
    let c = blyg_core::text::clip(s, n);
    c.into_owned()
}

/// A card for `p`, from the post as held here (`None`: not held yet, or an
/// outside entry).
pub fn card(p: &Placed, held: Option<&ReadingItem>) -> Card {
    match &p.target {
        Target::Mention(m) => return mention_card(p, m),
        Target::Remote(r) => return remote_card(p, r),
        Target::Reading { .. } => {}
    }
    let (own_title, after) = match held.map(|r| title_and_words(&r.content_md)) {
        Some((t, a)) => (t.filter(|t| !t.is_empty()), Some(a)),
        None => (None, None),
    };
    // The assistant's words may hold formulas too.
    let said = |s: &Option<String>| s.as_deref().map(super::maths_text::plain_maths);
    let (headline, headline_generated) = match (&p.headline, own_title) {
        (Some(h), _) => (super::maths_text::plain_maths(h), true),
        (None, Some(t)) => (t, false),
        (None, None) => match after.as_deref().filter(|a| !a.is_empty()) {
            Some(a) => (clip(a, 90), false),
            None => ("untitled".to_string(), false),
        },
    };
    let Some(r) = held else {
        return Card {
            headline,
            headline_generated,
            byline: "Not on this computer yet · it arrives with the next sync".into(),
            summary: said(&p.summary),
            excerpt: None,
            reason: said(&p.reason),
            held: false,
            opens: Opens::Nothing,
            subscribe: None,
            your_post: None,
        };
    };
    let mut byline = format!(
        "{} · {}",
        source_name(r),
        vm::when_label(r, chrono::Utc::now())
    );
    if p.changed_since() || p.version.is_some_and(|v| r.version > v) {
        byline.push_str(" · changed since the assistant read it");
    }
    let excerpt = match p.present {
        Present::Full => after.filter(|a| !a.is_empty()),
        Present::Excerpt if p.summary.is_none() => {
            after.filter(|a| !a.is_empty()).map(|a| clip(&a, 280))
        }
        _ => None,
    };
    Card {
        headline,
        headline_generated,
        byline,
        summary: said(&p.summary),
        excerpt,
        reason: said(&p.reason),
        held: true,
        opens: Opens::Reading,
        subscribe: None,
        your_post: None,
    }
}

/// The assistant's headline (marked), else `own`.
fn headline_or(p: &Placed, own: String) -> (String, bool) {
    match &p.headline {
        Some(h) => (super::maths_text::plain_maths(h), true),
        None => (own, false),
    }
}

/// A verified mention's card (studio `MentionCard`): who answered how, the
/// far side's host and the day it was verified, and "your post".
fn mention_card(p: &Placed, m: &Mention) -> Card {
    let r = &m.receipt;
    let (headline, headline_generated) = headline_or(p, r.said());
    let mut parts: Vec<String> = Vec::new();
    let host = r.host();
    if !host.is_empty() {
        parts.push(host);
    }
    if let Some(d) = r.verified_at.as_deref().and_then(day_words) {
        parts.push(d);
    }
    if r.target_item_id.is_some() {
        parts.push(YOUR_POST.into());
    }
    let said = |s: &Option<String>| s.as_deref().map(super::maths_text::plain_maths);
    Card {
        headline,
        headline_generated,
        byline: parts.join(" · "),
        summary: said(&p.summary),
        excerpt: None,
        reason: said(&p.reason),
        held: false,
        opens: r.source_page.clone().map_or(Opens::Nothing, Opens::Page),
        subscribe: None,
        your_post: r.target_item_id.clone(),
    }
}

/// A mention card's link to the post it answers.
pub const YOUR_POST: &str = "your post";

/// A met blyg's card (studio `RemoteCard`): "The latest from <site>", where
/// it was met, and Subscribe….
fn remote_card(p: &Placed, r: &Remote) -> Card {
    let (headline, headline_generated) = headline_or(p, r.said());
    let said = |s: &Option<String>| s.as_deref().map(super::maths_text::plain_maths);
    Card {
        headline,
        headline_generated,
        byline: format!("{} · {}", r.name(), r.where_met()),
        summary: said(&p.summary),
        excerpt: None,
        reason: said(&p.reason),
        held: false,
        opens: Opens::Original {
            origin: r.origin.clone(),
            id: r.id.clone(),
        },
        subscribe: Some(r.origin.clone()),
        your_post: None,
    }
}

/// Whose a post is: your blyg, else its subscription's name.
fn source_name(r: &ReadingItem) -> String {
    if super::own::is_own_row(r) {
        super::own::OWN_LABEL.to_string()
    } else {
        r.subscription_title.clone()
    }
}

/// The masthead's line: who wrote it, with what, when, and the mark.
pub fn masthead_meta(l: &Layout, when: Option<String>) -> String {
    let mut s = format!("by {}", l.agent.name);
    if let Some(m) = &l.agent.model {
        // A name with its own brackets ("Codex (local)") takes the model
        // after a dot: "(local) (demo-model)" read as one muddle.
        if l.agent.name.contains('(') {
            s.push_str(&format!(" · {m}"));
        } else {
            s.push_str(&format!(" ({m})"));
        }
    }
    if let Some(w) = when {
        s.push_str(&format!(" · {w}"));
    }
    s.push_str(&format!(" · {ASSISTANT_BADGE}"));
    s
}

/// A day as the masthead shows it: "21 Nov 2026", local time.
fn day_words(iso: &str) -> Option<String> {
    let t = chrono::DateTime::parse_from_rfc3339(iso).ok()?;
    Some(
        t.with_timezone(&chrono::Local)
            .format("%-d %b %Y")
            .to_string(),
    )
}

impl MainView {
    /// The sources pane's name for a smart feed (the Agentic feed wears the
    /// blyg's name for it).
    pub(crate) fn smart_label(&self, s: Smart) -> String {
        match s {
            Smart::Agentic => tab_label(&self.reading.agentic),
            other => other.label().to_string(),
        }
    }

    /// Read the feed's name and, while the tab is shown (or `always`), its
    /// edition, off the UI thread. Only the latest read's answer lands.
    pub(crate) fn agentic_refresh(&mut self, always: bool, cx: &mut Context<Self>) {
        let shown = self.reading.source == Source::Smart(Smart::Agentic);
        // --- agentic driver --- who writes it, read with each edition, and
        // once a session besides (the sources pane hides an off, hidden tab).
        if shown || always || !self.reading.agentic.driver_read {
            self.agentic_driver_refresh(cx);
        }
        if !(shown || always) {
            return;
        }
        self.reading.agentic.reads += 1;
        let ticket = self.reading.agentic.reads;
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move {
            let feeds = backend.agentic_feeds();
            let edition = match &feeds {
                Ok(Some(_)) => backend.agentic_edition(DEFAULT_FEED),
                Ok(None) => Ok(None),
                Err(e) => Err(blyg_core::CoreError::Other(e.to_string())),
            };
            (feeds, edition)
        });
        cx.spawn(async move |this, cx| {
            let (feeds, edition) = task.await;
            let _ = this.update(cx, |v, cx| {
                let a = &mut v.reading.agentic;
                if a.reads != ticket {
                    return;
                }
                match (feeds, edition) {
                    (Ok(feeds), Ok(edition)) => {
                        a.unoffered = feeds.is_none();
                        a.error = None;
                        a.set_title(
                            feeds
                                .as_deref()
                                .and_then(|f| f.iter().find(|f| f.id == DEFAULT_FEED))
                                .map(|f| f.title.clone()),
                        );
                        a.set_edition(edition);
                        let r = &mut v.reading;
                        r.agentic.refresh_cards(&r.rows);
                    }
                    // Keep what was shown; say the read failed.
                    (Err(e), _) | (_, Err(e)) => a.error = Some(e.to_string()),
                }
                v.reading.refilter();
                cx.notify();
            });
        })
        .detach();
    }

    /// --- agentic driver --- Read `agenticDriver` and `agenticHidden` off the
    /// UI thread (a later read's answer wins). A studio without the keys, or
    /// a failed read, leaves them unsaid: the tab stays, with no Regenerate.
    fn agentic_driver_refresh(&mut self, cx: &mut Context<Self>) {
        let a = &mut self.reading.agentic;
        a.driver_read = true;
        a.driver_reads += 1;
        let ticket = a.driver_reads;
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move { backend.server_ai_settings() });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                let a = &mut v.reading.agentic;
                if a.driver_reads != ticket {
                    return;
                }
                match r {
                    Ok(s) => (a.driver, a.hidden) = (s.agentic_driver, s.agentic_hidden),
                    Err(blyg_core::CoreError::NotFound) => (a.driver, a.hidden) = (None, None),
                    // Keep what was read last.
                    Err(_) => return,
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// --- agentic driver --- ⇧⌘E / Regenerate now: the built-in digest
    /// writes a fresh edition, which the tab then shows. Slow (the studio
    /// runs its discovery first); one at a time.
    pub(crate) fn agentic_regenerate(&mut self, cx: &mut Context<Self>) {
        let a = &mut self.reading.agentic;
        if !a.regenerates() || !a.regen_idle() {
            return;
        }
        a.regen = Regen::Busy;
        cx.notify();
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move { backend.regenerate_agentic(DEFAULT_FEED) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                match r {
                    Ok(Regenerate::Written(e)) => {
                        let r = &mut v.reading;
                        r.agentic.regen = Regen::Idle;
                        r.agentic.error = None;
                        r.agentic.set_edition(Some(*e));
                        r.agentic.refresh_cards(&r.rows);
                        r.refilter();
                        // --- notifications --- slow to come: say so if behind.
                        let title = tab_label(&r.agentic);
                        crate::notify_sink::edition_ready(&title, cx);
                    }
                    Ok(other) => {
                        v.reading.agentic.regen = Regen::Failed(regenerate_failed_words(&other));
                        // The blyg's driver may have moved: ask again.
                        v.agentic_driver_refresh(cx);
                    }
                    Err(e) => {
                        v.reading.agentic.regen = Regen::Failed(format!("Couldn't regenerate: {e}"))
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// --- agentic driver --- ⇧⌘U: in the Agentic feed with a card
    /// selected, that card's blyg (a remote card's); else the blyg of the
    /// post peeked at (opened, not held). The Subscribe sheet opens with the
    /// address in it, to preview before following.
    pub(crate) fn subscribe_to_this_blyg(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let in_tab = self.reading.source == Source::Smart(Smart::Agentic);
        let target = if in_tab && self.reading.agentic.selected_outside().is_some() {
            self.reading.agentic.selected_remote()
        } else {
            self.reading
                .opened
                .as_ref()
                .filter(|o| super::original::is_external(&o.key))
                .map(|o| o.item.origin.clone())
        };
        match target {
            Some(origin) => self.subscribe_prefilled(origin, window, cx),
            None => self.show_toast(
                "Nothing here to subscribe to",
                Some(
                    "Select a blyg's card in the Agentic feed (j/k), or peek at a post from a \
                     blyg you don't follow"
                        .into(),
                ),
                cx,
            ),
        }
    }

    /// --- agentic driver --- j/k in the tab: the next stop, a held post
    /// (opened, as any list's) or an outside card (selected; ⏎ opens it).
    /// `false` when the tab isn't shown, so the list moves as usual.
    pub(super) fn agentic_move(
        &mut self,
        delta: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.reading.source != Source::Smart(Smart::Agentic) {
            return false;
        }
        let shown: Vec<Key> = self.reading.shown_rows().map(vm::key).collect();
        let sel = self.reading.sel.clone();
        match self.reading.agentic.step(&shown, sel.as_ref(), delta) {
            Some(Step::Held(key)) => {
                self.reading.agentic.select_outside(None);
                self.reading.site.moving = true;
                self.open_reading(key, window, cx);
                self.reading.site.moving = false;
            }
            Some(Step::Outside(si, ei)) => {
                self.reading.agentic.select_outside(Some((si, ei)));
                // The edition takes the pane again, the card in view.
                self.reading.opened = None;
                self.reading.sel = None;
                self.set_pane(super::sources_vm::Pane::List, cx);
                cx.notify();
            }
            None => {}
        }
        true
    }

    /// --- agentic driver --- ⏎ on a selected outside card opens it.
    pub(super) fn agentic_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.reading.source != Source::Smart(Smart::Agentic) {
            return false;
        }
        let Some((si, ei)) = self.reading.agentic.selected_outside() else {
            return false;
        };
        self.agentic_open(si, ei, window, cx);
        true
    }

    /// Hook: the driver's actions on the main window.
    pub(super) fn agentic_driver_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        d.on_action(cx.listener(|this, _: &RegenerateAgentic, _, cx| this.agentic_regenerate(cx)))
            .on_action(cx.listener(|this, _: &SubscribeToThisBlyg, window, cx| {
                this.subscribe_to_this_blyg(window, cx)
            }))
    }

    /// A click on the card at section `si`'s entry `ei` (a lead or one
    /// under it): what the card opens.
    fn agentic_open(&mut self, si: usize, ei: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(placed) = self
            .reading
            .agentic
            .edition
            .as_ref()
            .and_then(|e| e.layout.as_ref())
            .and_then(|l| l.sections.get(si)?.entries.get(ei))
            .cloned()
        else {
            return;
        };
        let c = self.agentic_card(si, ei, &placed).into_owned();
        let key = placed.key();
        match c.opens {
            Opens::Reading => {
                if let Some(key) = key.filter(|_| c.held) {
                    self.reading.agentic.select_outside(None);
                    self.set_pane(super::sources_vm::Pane::List, cx);
                    self.open_reading(key, window, cx);
                }
            }
            Opens::Page(url) => {
                self.reading.agentic.select_outside(Some((si, ei)));
                self.browse_link(url, false, false, window, cx)
            }
            Opens::Original { origin, id } => {
                self.reading.agentic.select_outside(Some((si, ei)));
                self.set_pane(super::sources_vm::Pane::List, cx);
                self.open_original(origin, id, None, window, cx);
            }
            Opens::Nothing => {}
        }
    }

    /// A mention card's "your post": your post, in Posts.
    fn agentic_open_your_post(
        &mut self,
        server_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let local = self
            .backend
            .items()
            .into_iter()
            .find(|i| i.server_id.as_ref().is_some_and(|s| s.0 == server_id))
            .map(|i| i.local_id);
        match local {
            Some(id) => self.open_mentioned_post(&id, window, cx),
            None => self.show_toast("That post of yours isn't on this computer", None, cx),
        }
    }

    /// --- parity WP6 --- "Open as a Thread": the edition's draft thread,
    /// in Posts.
    fn agentic_open_as_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.reading.agentic.edition().and_then(|e| e.draft.clone()) else {
            return;
        };
        let local = self
            .backend
            .items()
            .into_iter()
            .find(|i| i.server_id.as_ref().is_some_and(|s| s.0 == draft))
            .map(|i| i.local_id);
        match local {
            Some(id) => self.open_mentioned_post(&id, window, cx),
            None => self.show_toast(
                "The edition's thread isn't on this computer yet",
                Some("It arrives with the next sync".into()),
                cx,
            ),
        }
    }

    /// "Open as a Thread" and its hint, when the edition has a draft.
    fn render_agentic_thread_link(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.on_page();
        div()
            .flex()
            .flex_wrap()
            .items_baseline()
            .gap(px(6.))
            .font_family(self.chrome())
            .ui_text(TextSize::Label)
            .child(
                crate::a11y::link("agentic.open-thread", OPEN_AS_THREAD)
                    .debug_selector(|| "agentic-open-thread".into())
                    .hit_tall(16.)
                    .cursor_pointer()
                    .text_color(p.accent_text())
                    .hover(|d| d.underline())
                    .child(OPEN_AS_THREAD)
                    .on_click(
                        cx.listener(|this, _, window, cx| this.agentic_open_as_thread(window, cx)),
                    ),
            )
            .child(div().text_color(p.muted).child(OPEN_AS_THREAD_HINT))
            .into_any_element()
    }

    /// "Regenerate now" (⇧⌘E), or "Regenerating…" while it works, and why
    /// the last one didn't write.
    fn render_agentic_regenerate(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.on_page();
        let a = &self.reading.agentic;
        let busy = a.regen == Regen::Busy;
        let label = if busy {
            REGENERATING.to_string()
        } else {
            format!("{REGENERATE}  {}", crate::keymap::hint("⇧⌘E"))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div().flex().child(
                    // --- a11y --- a button with its key; busy, it says so
                    // and does nothing.
                    crate::a11y::button(
                        "agentic.regenerate",
                        if busy { REGENERATING } else { REGENERATE },
                    )
                    .shortcut_of("RegenerateAgentic")
                    .ax_disabled(busy)
                    .map(|d| self.chip_on(d, label))
                    .debug_selector(|| "agentic-regenerate".into())
                    .font_family(self.chrome())
                    .ui_text(TextSize::Label)
                    .when(!busy, |d| d.cursor_pointer())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !busy {
                            this.agentic_regenerate(cx)
                        }
                    }))
                    .when(busy, |d| d.opacity(0.6)),
                ),
            )
            .when_some(
                match &a.regen {
                    Regen::Failed(w) => Some(w.clone()),
                    _ => None,
                },
                |d, w| {
                    d.child(
                        div()
                            .ui_text(TextSize::Label)
                            .text_color(p.over_text())
                            .child(w),
                    )
                },
            )
            .into_any_element()
    }

    /// The Agentic feed tab's edition, or what the tab is for. `wide`: it
    /// takes the reading pane (no post open), set as a page, as the studio
    /// sets it; else it's the list column beside the open post.
    pub(super) fn render_agentic_edition(&self, wide: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.on_page();
        let a = &self.reading.agentic;
        // --- agentic driver --- off: the tab says so, edition or not.
        if a.driver == Some(Driver::Off) {
            return div()
                .id("agentic-off")
                .debug_selector(|| "agentic-off".into())
                .flex_1()
                .min_w_0()
                .child(self.empty_note(off_note()))
                .into_any_element();
        }
        let Some(ed) = a.edition() else {
            let mut note = empty_words(a);
            if let Some(e) = &a.error {
                note = format!("Couldn't read the edition: {e}");
            } else if a.unoffered {
                note.push_str(" Your blyg's studio doesn't offer editions yet (studio 0.69).");
            }
            if !a.regenerates() {
                return self.empty_note(note);
            }
            return div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(self.empty_note(note))
                .child(div().px(px(16.)).child(self.render_agentic_regenerate(cx)))
                .into_any_element();
        };
        let Some(l) = ed.layout.as_ref() else {
            return div().into_any_element();
        };
        let said = |t: String, size: f32| {
            div()
                .italic()
                .ui_text_pt(size)
                .line_height(relative(1.4))
                .text_color(p.accent_text())
                .child(super::maths_text::plain_maths(&t))
        };
        // The page's type is larger across the pane.
        let k = if wide { 1.25 } else { 1.0 };
        let when = l
            .generated_at
            .as_deref()
            .or(ed.updated_at.as_deref())
            .and_then(day_words);
        let mut col = div()
            .w_full()
            .when(wide, |d| d.max_w(px(760.)).mx_auto().pt(px(18.)))
            .px(px(14.))
            .pb(px(16.))
            .flex()
            .flex_col()
            .gap(px(6. * k))
            .child(
                div()
                    .pt(px(8.))
                    .ui_text(if wide {
                        TextSize::LargeTitle
                    } else {
                        TextSize::Title2
                    })
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .italic()
                    .child(l.title.clone().unwrap_or_else(|| "Your edition".into())),
            )
            .child(
                div()
                    .font_family(self.chrome())
                    .ui_text_pt(11. * k)
                    .text_color(p.muted)
                    .when(wide, |d| d.pb(px(6.)).border_b_1().border_color(p.line))
                    .child(masthead_meta(l, when)),
            )
            .children(l.lede.clone().map(|t| said(t, 13. * k)))
            .when(a.regenerates(), |d| {
                d.child(self.render_agentic_regenerate(cx))
            })
            .when(ed.draft.is_some(), |d| {
                d.child(self.render_agentic_thread_link(cx))
            });
        let mut n = 0usize;
        for (si, s) in l.sections.iter().enumerate() {
            col = col.child(
                div()
                    .mt(px(10.))
                    .pb(px(2.))
                    .border_b_1()
                    .border_color(p.line)
                    .ui_text_pt(
                        if s.kind == SectionKind::Lead {
                            14.
                        } else {
                            12.
                        } * k,
                    )
                    .font_weight(FontWeight::SEMIBOLD)
                    .italic()
                    .text_color(p.accent_text())
                    .child(s.title.clone()),
            );
            if let Some(note) = &s.note {
                col = col.child(said(note.clone(), 12. * k));
            }
            for g in grouped(&s.entries) {
                let lead = (g.lead, &s.entries[g.lead]);
                let also: Vec<(usize, &Placed)> =
                    g.also.iter().map(|&i| (i, &s.entries[i])).collect();
                col = col.child(self.render_agentic_card(
                    (si, n),
                    lead,
                    &also,
                    s.kind == SectionKind::Briefs,
                    k,
                    cx,
                ));
                n += 1;
            }
        }
        div()
            .id("agentic-edition")
            .debug_selector(|| "agentic-edition".into())
            .flex_1()
            .min_w_0()
            .min_h_0()
            .scrolls_y()
            .child(col)
            .into_any_element()
    }

    /// The card at section `si`'s entry `ei`: as built on the last change,
    /// else (an edition that landed before its rows) built here.
    fn agentic_card(&self, si: usize, ei: usize, p: &Placed) -> std::borrow::Cow<'_, Card> {
        match self.reading.agentic.card_at(si, ei) {
            Some(c) => std::borrow::Cow::Borrowed(c),
            None => {
                let k = p.key();
                let row = k.and_then(|k| self.reading.rows.iter().find(|r| vm::key(r) == k));
                std::borrow::Cow::Owned(card(p, row))
            }
        }
    }

    fn render_agentic_card(
        &self,
        id: (usize, usize),
        (lead_ix, lead): (usize, &Placed),
        also: &[(usize, &Placed)],
        brief: bool,
        k: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette.on_page();
        let si = id.0;
        let key = lead.key();
        let c = self.agentic_card(si, lead_ix, lead);
        let outside = self.reading.agentic.selected_outside();
        let selected = match key.as_ref() {
            Some(k) => outside.is_none() && self.reading.sel.as_ref() == Some(k),
            None => outside == Some((si, lead_ix)),
        };
        let opens = |c: &Card| c.held || !matches!(c.opens, Opens::Reading | Opens::Nothing);
        let open = |ei: usize| {
            cx.listener(move |this: &mut MainView, _: &ClickEvent, window, cx| {
                cx.stop_propagation(); // another post's line isn't the card
                this.agentic_open(si, ei, window, cx)
            })
        };
        let byline = match c.your_post.clone() {
            // --- agentic driver --- a mention's "your post" opens yours.
            Some(sid) => {
                let before = c
                    .byline
                    .strip_suffix(YOUR_POST)
                    .unwrap_or(&c.byline)
                    .to_string();
                div()
                    .flex()
                    .flex_wrap()
                    .child(before)
                    .child(
                        crate::a11y::link(
                            SharedString::from(format!("agentic.your-post-{si}-{lead_ix}")),
                            format!("{YOUR_POST}: {}", crate::a11y::brief(&c.headline)),
                        )
                        .cursor_pointer()
                        .underline()
                        .hover(|d| d.text_color(p.accent_text()))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.agentic_open_your_post(&sid, window, cx)
                        }))
                        .child(YOUR_POST),
                    )
                    .into_any_element()
            }
            None => div().child(c.byline.clone()).into_any_element(),
        };
        // --- a11y --- a card opens its post: a link named by its headline.
        // It lies under the whole card instead of being the card, so the
        // links in it aren't inside a link.
        // Those can be all over it, so its press is its own.
        let press = super::on_view(cx, move |this, window, cx| {
            this.agentic_open(si, lead_ix, window, cx)
        });
        let whole = crate::a11y::link_answering(
            crate::a11y::keyed("agentic.card", format_args!("{}-{}", id.0, id.1)),
            c.headline.clone(),
            crate::a11y::Answers::default().press(press),
        )
        // macOS doesn't say a link's selected state: words instead.
        .when(selected, |d| d.aria_description("selected"))
        .absolute()
        .inset_0()
        .when(opens(&c), |d| d.cursor_pointer())
        .on_click(open(lead_ix));
        let mut d = div()
            .id(SharedString::from(format!(
                "agentic.card-box-{}-{}",
                id.0, id.1
            )))
            .relative()
            .px(px(8.))
            .py(px(6.))
            .corner(self.theme.radii().control)
            .flex()
            .flex_col()
            .gap(px(2.))
            .when(selected, |d| d.selected_on(&p, p.sel))
            .when(opens(&c), |d| d.hover(|d| d.bg(p.sel)))
            .child(whole)
            .child(
                div()
                    .ui_text_pt(if brief { 12.5 } else { 13.5 } * k)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if c.headline_generated {
                        p.accent
                    } else {
                        p.ink
                    })
                    .when(c.headline_generated, |d| d.italic())
                    .child(c.headline.clone()),
            )
            .child(
                div()
                    .font_family(self.chrome())
                    .ui_text_pt(10.5 * k)
                    .text_color(p.muted)
                    .child(byline),
            );
        if let Some(s) = &c.summary {
            d = d.child(
                div()
                    .italic()
                    .ui_text_pt(12. * k)
                    .text_color(p.accent_text())
                    .child(s.clone()),
            );
        }
        if let Some(x) = &c.excerpt {
            d = d.child(
                div()
                    .ui_text_pt(12. * k)
                    .line_height(relative(1.4))
                    .text_color(p.ink)
                    .child(x.clone()),
            );
        }
        if let Some(r) = &c.reason {
            d = d.child(
                div()
                    .italic()
                    .ui_text_pt(11. * k)
                    .text_color(p.muted)
                    .child(format!("✦ {r}")),
            );
        }
        // --- agentic driver --- a met blyg: Subscribe… (⇧⌘U), unless it's
        // followed already.
        if let Some(origin) = c.subscribe.clone().filter(|o| {
            !self
                .reading
                .subs
                .iter()
                .any(|s| blyg_core::profile::same_origin(&s.origin, o))
        }) {
            d = d.child(
                div().flex().pt(px(2.)).child(
                    crate::a11y::button(
                        format!("agentic.subscribe-{si}-{lead_ix}"),
                        format!("Subscribe to {}…", vm::host(&origin)),
                    )
                    .shortcut_of("SubscribeToThisBlyg")
                    .map(|d| self.chip_on(d, format!("Subscribe…  {}", crate::keymap::hint("⇧⌘U"))))
                    .debug_selector(|| "agentic-subscribe".into())
                    .font_family(self.chrome())
                    .ui_text_pt(11. * k)
                    .cursor_pointer()
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.reading.agentic.select_outside(Some((si, lead_ix)));
                            this.subscribe_prefilled(origin.clone(), window, cx)
                        },
                    )),
                ),
            );
        }
        for (i, (oi, o)) in also.iter().enumerate() {
            let oc = self.agentic_card(si, *oi, o);
            d = d.child(
                crate::a11y::link(
                    crate::a11y::keyed("agentic.also", format_args!("{}-{}-{i}", id.0, id.1)),
                    oc.headline.clone(),
                )
                .pl(px(10.))
                .ui_text_pt(11.5 * k)
                .text_color(if oc.headline_generated {
                    p.accent
                } else {
                    p.ink
                })
                .when(opens(&oc), |d| d.cursor_pointer())
                .on_click(open(*oi))
                .child(format!(
                    "· {}  {}",
                    oc.headline,
                    oc.byline.split(" · ").next().unwrap_or("")
                )),
            );
        }
        d.into_any_element()
    }
}
