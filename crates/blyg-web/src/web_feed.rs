//! --- reader order --- Reading's tabs as studio 0.68 has them, in a
//! browser: the Feed (the All smart feed, renamed) in the blyg's
//! `readerOrder`, pace-layered or chronological; Raw (everything that came
//! in, withdrawn posts too, newest first); the Agentic feed (a placeholder,
//! as upstream); Saved (the shelf, renamed: the `/shelf` API keeps its
//! name). The rules are the app's `reading/feed_vm.rs`, compiled unchanged
//! (`crate::reading::feed`), over blyg-core's pace-layered replay.
//!
//! - The order is the blyg's `Settings.readerOrder` (studio 0.68), read
//!   with the settings at start; a choice here is shown at once and sent
//!   (`PATCH /api/settings {readerOrder}`), and a refused one goes back to
//!   what the blyg keeps. Without the setting (an older blyg, the demo) it
//!   is the studio's default, pace-layered (`ReaderOrder::default`, as
//!   native's), and a choice stays
//!   in this tab.
//! - Pace-layered, the Feed takes the blyg's rank: the order
//!   `GET /api/reading?order=pace-layered` gives (its first pages, as many
//!   as the list shows, read again after the reading list changed), and the
//!   Background lens's when it was read in that order. The studio ranks
//!   with facts this page lacks (every version's changelog, pins), so its
//!   rank is the order, not a replay of it here ([`ranked_arrange`]).
//!   Sources, Background, a subscription, Mentions and Private keep that
//!   rank's order among their rows. A row that came in after the rank was
//!   read goes on top until the next read; one held then but below the
//!   pages read follows them, in the app's replay over the held rows (no
//!   cached pins: the page keeps no changelogs). Chronological stays
//!   sorted here (`blyg_core::order`).
//! - Hoppers, Saved, Raw and the Agentic feed keep their own order
//!   (`feed::follows_feed`), as the studio's do. Raw lists from every held
//!   row, withdrawn ones too, which the other sources never show.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

use blyg_core::ReadingItem;
use blyg_core::order::ReaderOrder;
use blyg_core::pace::RowFacts;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use crate::reading::feed::{self, Feed};
use crate::reading::sources_vm::{Smart, Source};
use crate::reading::stream_vm::ReadMode;
use crate::reading::vm::key as vm_key;
use crate::{Burrow, json};

/// How the page shows the stream: beside its sources pane, the app's
/// Reader (Raw and hoppers keep their own order there).
const MODE: ReadMode = ReadMode::Reader;

/// How many rows one page of `GET /api/reading` holds at most.
pub const RANK_PAGE: usize = 50;

/// The blyg's pace-layered rank as last read: the first pages of
/// `GET /api/reading?order=pace-layered`, top first, and every row held
/// when it was read (a row that isn't among those came in since).
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ranked {
    /// Reading keys (`sub|remoteId`), top first.
    pub keys: Vec<String>,
    /// The Background lens's keys, in the order it was read pace-layered
    /// (empty until it is).
    #[serde(default)]
    pub background: Vec<String>,
    /// Every row held when the rank was read.
    pub known: HashSet<String>,
    /// The pages read reached the list's end.
    pub complete: bool,
}

impl Ranked {
    /// Each ranked key's place: the Feed's first, then Background's (the
    /// two never share a row, nor a list).
    fn index(&self) -> HashMap<&str, usize> {
        let mut at: HashMap<&str, usize> =
            HashMap::with_capacity(self.keys.len() + self.background.len());
        for (i, k) in self.background.iter().enumerate() {
            at.insert(k, i);
        }
        for (i, k) in self.keys.iter().enumerate() {
            at.insert(k, i);
        }
        at
    }
}

/// `shown` (in the order the page would show it without a rank) in the
/// rank's order: rows that came in since the rank was read (neither ranked
/// nor known then) on top, as they come; then the ranked rows, in the
/// rank's order; then the rest (held, but below the pages read), as they
/// come. Filtering `shown` first or after gives the same order, and an
/// arrival never moves the rows that were there before it
/// (`ranked_tests.rs`).
pub fn ranked_arrange<T>(mut shown: Vec<T>, key: impl Fn(&T) -> String, rank: &Ranked) -> Vec<T> {
    let at = rank.index();
    // Stable: equal keys keep their order.
    shown.sort_by_cached_key(|t| {
        let k = key(t);
        match at.get(k.as_str()) {
            Some(&i) => (1u8, i),
            None if rank.known.contains(&k) => (2, 0),
            None => (0, 0),
        }
    });
    shown
}

/// The Feed's order and places, and whether the blyg keeps the order.
#[derive(Debug)]
pub struct WebFeed {
    feed: RefCell<Feed>,
    /// The rows changed since the places were worked out.
    stale: Cell<bool>,
    /// The blyg's settings carry `readerOrder` (studio 0.68).
    kept_on_blyg: bool,
    /// The blyg's pace-layered rank, once read.
    pub(crate) ranked: Option<Ranked>,
    /// The reading list was read again since the rank was.
    pub(crate) rank_stale: bool,
    /// How many times the reading list came in: a rank read is fresh only
    /// if no list came in after it was planned (`wr_rank_loaded_at`).
    rank_gen: u32,
}

impl Default for WebFeed {
    fn default() -> Self {
        WebFeed {
            feed: RefCell::new(Feed::new(ReaderOrder::default())),
            stale: Cell::new(true),
            kept_on_blyg: false,
            ranked: None,
            rank_stale: false,
            rank_gen: 0,
        }
    }
}

impl WebFeed {
    /// The rows changed: the places are worked out again when next asked.
    pub(crate) fn rows_changed(&self) {
        self.stale.set(true);
    }

    pub(crate) fn order(&self) -> ReaderOrder {
        self.feed.borrow().order
    }
}

impl Burrow {
    /// `GET /api/settings` (or a save's answer): the blyg's `readerOrder`,
    /// when it has one, is the Feed's.
    pub(crate) fn feed_settings(&mut self, settings: &Value) {
        self.parity_settings(settings); // --- web reading ---
        let Some(order) = ReaderOrder::from_settings(settings) else {
            return;
        };
        self.wr.feed.kept_on_blyg = true;
        let f = self.wr.feed.feed.get_mut();
        // The blyg's word, not a choice made here: a save in flight still
        // lands (its answer is the blyg's word too).
        f.order = order;
        f.confirmed = order;
        f.loaded = true;
        self.wr.feed.stale.set(true);
    }

    /// `shown` (the list's rows, in its order) in the Feed's order: by
    /// each row's place when the Feed is pace-layered and `source` follows
    /// it; a row with no place yet (it arrived since) above every place, as
    /// the studio's does (`feed::arrange`, whose rule this is, over
    /// references rather than indices). Otherwise as they are.
    pub(crate) fn feed_arrange<'a>(
        &self,
        shown: Vec<&'a ReadingItem>,
        source: &Source,
    ) -> Vec<&'a ReadingItem> {
        if !feed::follows_feed(MODE, source) {
            return shown;
        }
        self.feed_order(shown)
    }

    /// `shown` in the Feed's reader order, whatever the source: kept as it
    /// is when chronological (the list's own order); pace-layered, in the
    /// blyg's rank, with the app's replay for what the rank doesn't place.
    /// Mentions and Private follow it too, as the studio's do
    /// (`reading-data.ts` `identitySql`, other repo: blygger-studio).
    pub(crate) fn feed_order<'a>(&self, mut shown: Vec<&'a ReadingItem>) -> Vec<&'a ReadingItem> {
        if self.wr.feed.order() != ReaderOrder::PaceLayered {
            return shown;
        }
        self.feed_places(&self.rd.rows);
        {
            let f = self.wr.feed.feed.borrow();
            // Stable: rows with no place keep the list's order.
            shown.sort_by_key(|r| f.place(&vm_key(r)).map_or(0, |p| p + 1));
        }
        match &self.wr.feed.ranked {
            Some(rank) => ranked_arrange(shown, |r| crate::read_api::key_of(r), rank),
            None => shown,
        }
    }

    /// Raw: every row that came in (withdrawn ones too; yours aren't),
    /// one per post, in Raw's own order (`feed::raw_order`).
    pub(crate) fn raw_rows(&self, now: chrono::DateTime<chrono::Utc>) -> Vec<&ReadingItem> {
        let rows = &self.rd.rows;
        let raw = Source::Smart(Smart::Raw);
        let filed = Default::default();
        let mut seen = std::collections::HashSet::new();
        let mut idx: Vec<usize> = (0..rows.len())
            .filter(|&i| {
                let r = &rows[i];
                crate::reading::sources_vm::in_source(r, &raw, &filed, now)
                    && seen.insert(vm_key(r))
            })
            .collect();
        feed::raw_order(rows, &mut idx);
        idx.into_iter().filter_map(|i| rows.get(i)).collect()
    }

    /// Work the Feed's places out again if the rows changed since.
    fn feed_places(&self, rows: &[ReadingItem]) {
        let mut f = self.wr.feed.feed.borrow_mut();
        if !self.wr.feed.stale.get() && !f.held() {
            return;
        }
        let facts = rows
            .iter()
            .map(|r| RowFacts::of(r, feed::is_l0(r, &self.rd.subs)))
            .collect();
        let ticket = f.start_rebuild();
        f.land(ticket, feed::places(facts, &Default::default()));
        self.wr.feed.stale.set(false);
    }

    /// What the order control shows: `{value, label, shown, options}`;
    /// shown where the list follows the Feed.
    pub(crate) fn feed_control(&self) -> Value {
        let order = self.wr.feed.order();
        json!({
            "value": order.as_str(),
            "label": order.label(),
            "note": order_note(order),
            "shown": feed::follows_feed(MODE, &self.wr.source),
            "options": ReaderOrder::ALL.iter().map(|o| json!({
                "value": o.as_str(),
                "label": o.label(),
                "on": *o == order,
            })).collect::<Vec<_>>(),
        })
    }
}

/// One line under the order control: what the chosen order does
/// (blygger-studio's `src/feeds/reader-order.ts`, other repo: blygger-studio).
fn order_note(order: ReaderOrder) -> &'static str {
    match order {
        ReaderOrder::PaceLayered => {
            "The newest post goes on top and sinks the rest; a new version climbs one place, \
             and pinned posts sink slower."
        }
        ReaderOrder::Newest => "By when each item or version arrived.",
    }
}

/// The keys of `GET /api/reading` entries, in their order: an imported
/// entry is `sub|remoteId`, one of yours `~own|id` (`read_api::key_of`).
pub fn entry_keys(items: &[Value]) -> Vec<String> {
    items
        .iter()
        .filter_map(|e| {
            let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
            if let Some(i) = e.get("imported") {
                return Some(format!("{}|{}", s(i, "subscriptionId")?, s(i, "remoteId")?));
            }
            let o = e.get("own")?;
            Some(format!("{}|{}", blyg_core::OWN_SUBSCRIPTION, s(o, "id")?))
        })
        .collect()
}

impl Burrow {
    /// The list was read again: the rank is read again before it's trusted
    /// for what came in (until then, arrivals go on top).
    pub(crate) fn rank_stale(&mut self) {
        self.wr.feed.rank_stale = true;
        self.wr.feed.rank_gen = self.wr.feed.rank_gen.wrapping_add(1);
    }

    /// The Background lens was read (`order=pace-layered` when the Feed is
    /// pace-layered): its order is the rank among Background's rows.
    pub(crate) fn rank_background(&mut self, items: &[Value], ranked: bool) {
        if !ranked {
            return;
        }
        let keys = entry_keys(items);
        let rank = self.wr.feed.ranked.get_or_insert_with(|| Ranked {
            known: self.rd.rows.iter().map(crate::read_api::key_of).collect(),
            ..Ranked::default()
        });
        if rank.background != keys {
            rank.background = keys;
            self.reading_dirty = true;
        }
    }

    /// The query the Background lens is read with: in the Feed's order.
    pub(crate) fn background_query(&self) -> String {
        let base = blyg_core::background::LENS_QUERY;
        match self.wr.feed.order() {
            ReaderOrder::PaceLayered if self.wr.feed.kept_on_blyg => {
                format!("{base}&order=pace-layered")
            }
            _ => base.to_string(),
        }
    }
}

#[wasm_bindgen]
impl Burrow {
    /// Whether the blyg's rank should be read now, for a list showing
    /// `need` rows: `{path, query, limit, rows, hold}` (read pages until
    /// `rows` are in, or the list ends), or `null`. Due when the Feed is
    /// pace-layered on a blyg that keeps the order, and the rank is
    /// missing, older than the reading list, or shorter than the list.
    /// `hold`: the list moved under a rank already drawn, so the stream
    /// keeps what it shows until this read is in (web-reading.js
    /// `rankEnsure`): drawn at once, what came in went on top and pushed
    /// the page's last cards off, and the rank moved both back a moment
    /// later (flow pass: 25-30 cards at subscribe's confirm).
    pub fn wr_rank_plan(&self, need: usize) -> String {
        let f = &self.wr.feed;
        if !self.is_live() || !f.kept_on_blyg || f.order() != ReaderOrder::PaceLayered {
            return "null".into();
        }
        let have = f.ranked.as_ref().map_or(0, |r| r.keys.len());
        let complete = f.ranked.as_ref().is_some_and(|r| r.complete);
        // A Background-only rank (the lens was read first) has no Feed yet.
        let due = have == 0 && !complete || f.rank_stale || (have < need && !complete);
        if !due {
            return "null".into();
        }
        let rows = need.max(have).max(RANK_PAGE).div_ceil(RANK_PAGE) * RANK_PAGE;
        json(&json!({
            "path": "/api/reading",
            "query": "order=pace-layered",
            "limit": RANK_PAGE,
            "rows": rows,
            "hold": f.rank_stale && have > 0,
            "gen": f.rank_gen,
        }))
    }

    /// The rank's pages, read (`GET /api/reading?order=pace-layered`
    /// entries, a JSON array, top first); `complete`: they reached the
    /// list's end. Returns `{changed}`: whether the order it gives moved.
    pub fn wr_rank_loaded(&mut self, items_json: &str, complete: bool) -> String {
        let generation = self.wr.feed.rank_gen;
        self.wr_rank_loaded_at(items_json, complete, f64::from(generation))
    }

    /// [`Self::wr_rank_loaded`] for a read planned when the list was the
    /// plan's `gen`: a list that came in since (the read was under way)
    /// leaves the rank stale, to be read again, and the stream held.
    /// Taken as fresh, the list was drawn with what came in on top, then
    /// moved a frame later (flow pass: sync-reading on the phone).
    pub fn wr_rank_loaded_at(
        &mut self,
        items_json: &str,
        complete: bool,
        generation: f64,
    ) -> String {
        let items: Vec<Value> = serde_json::from_str(items_json).unwrap_or_default();
        let keys = entry_keys(&items);
        let known: HashSet<String> = self.rd.rows.iter().map(crate::read_api::key_of).collect();
        let background = self
            .wr
            .feed
            .ranked
            .as_ref()
            .map(|r| r.background.clone())
            .unwrap_or_default();
        let next = Ranked {
            keys,
            background,
            known,
            complete,
        };
        let changed = self.wr.feed.ranked.as_ref() != Some(&next);
        self.wr.feed.ranked = Some(next);
        // A small count, sent through the page as a number.
        let asked = generation as u32;
        self.wr.feed.rank_stale = asked != self.wr.feed.rank_gen;
        self.reading_dirty = true;
        json(&json!({ "changed": changed }))
    }

    /// The order control over the list (desk and phone): `{value, label,
    /// note, shown, options}`, shown where the list follows the Feed.
    pub fn wr_order_control(&self) -> String {
        json(&self.feed_control())
    }

    /// Choose the Feed's order (`pace-layered`, `newest`): shown at once.
    /// Returns `{at, req?}`: on a blyg that keeps it, the `PATCH` to send,
    /// whose answer goes to `wr_reader_order_answer` with `at`.
    pub fn wr_set_reader_order(&mut self, value: &str) -> String {
        let Some(order) = ReaderOrder::parse(value) else {
            return json(&json!({ "error": "No such order" }));
        };
        self.wr.feed.stale.set(true);
        let send = self.wr.feed.kept_on_blyg && self.is_live();
        let f = self.wr.feed.feed.get_mut();
        let at = f.choose(order);
        if !send {
            f.answer(at, Some(order));
            return json(&json!({ "at": at }));
        }
        json(&json!({
            "at": at,
            "req": { "method": "PATCH", "path": "/api/settings", "body": order.patch() },
        }))
    }

    /// The answer to the order's `PATCH` for the choice `at`: kept, the
    /// blyg's word stands; refused, back to the order it keeps. A later
    /// choice's own answer decides instead.
    pub fn wr_reader_order_answer(&mut self, at: f64, status: u16, body: &str) {
        let f = self.wr.feed.feed.get_mut();
        let kept = (200..300).contains(&status).then(|| {
            serde_json::from_str::<Value>(body)
                .ok()
                .as_ref()
                .and_then(ReaderOrder::from_settings)
                .unwrap_or(f.order)
        });
        if let Some(order) = f.answer(at as u64, kept) {
            f.order = order;
            self.wr.feed.stale.set(true);
        }
    }
}
