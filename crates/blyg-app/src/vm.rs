//! View-model logic, free of GPUI so it can be unit-tested: the omnibar/list
//! state machine, status-bar rules, publish decisions, highlight ranges,
//! relative time, image placeholders and the conflict word diff.

use std::cmp::Reverse;
use std::ops::Range;

use blyg_core::{FRAGMENT_LIMIT, Item, ItemChange, Kind, LocalId, Status, SyncStatus};
use blyg_ivm::delta::{Batch, Delta};
use blyg_ivm::ops::Ordered;
use blyg_ivm::overlay::{Ask, Overlay, Shown, Ticket, Txn};
// `Work` is named in full where it is returned: only a test reads it.

// ---------------------------------------------------------------- list / omnibar

/// What ⏎ in the omnibar should do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnterAction {
    Open(LocalId),
    /// No matches for a non-empty query: create a draft seeded with it.
    Create(String),
    /// --- capture --- a lone web address with no matches: start a
    /// fragment with that link (`capture_link`).
    LinkFragment(String),
    Nothing,
}

/// --- capture --- `q` as one web address (`https://…`), else `None`.
pub fn lone_web_url(q: &str) -> Option<String> {
    let t = q.trim();
    let lower = t.to_ascii_lowercase();
    let ok = (lower.starts_with("https://") || lower.starts_with("http://"))
        && !t.chars().any(char::is_whitespace)
        && url_host(t).is_some_and(|h| h.contains('.') || h == "localhost");
    ok.then(|| t.to_string())
}

/// The NV list: current query, the backend's results for it, and the selection.
/// Shelved posts (`Backend::shelf`) that match come first, in your order;
/// the rest keep the backend's order.
#[derive(Debug, Default)]
pub struct ListModel {
    query: String,
    results: Vec<Item>,
    selected: Option<LocalId>,
    // --- shelf ---
    shelf: Vec<LocalId>,
    shelf_len: usize,
    /// --- precise changes --- `results` as an ordered index, so one
    /// changed row can be patched in rather than the list read again
    /// ([`Self::step`]). `None` whenever it isn't known to hold exactly
    /// the rows listed, which is every state but "patched by `step`".
    kept: Option<Kept>,
    /// --- optimistic overlay --- The writes the user has asked for and
    /// the store hasn't confirmed, laid over the rows listed. Empty
    /// except while a write is out, and emptied by every whole read
    /// ([`Self::arrange`]), which is every authoritative value arriving
    /// at once.
    overlay: Overlay<LocalId, Item>,
}

/// --- precise changes --- Where the Posts list puts a row, as the
/// ascending key [`Ordered`] files it under.
///
/// The list's own comparison is `blyg_core::order::own_cmp`, newest
/// first, so every part after the shelf is a [`Reverse`]:
///
/// 1. the shelf's own order (`usize::MAX` for a row off the shelf), which
///    is what [`ListModel::arrange`] does to a whole read;
/// 2. `updated` as an instant, and — only for a date that doesn't parse —
///    its text. `own_cmp` compares the text only when *neither* side
///    parses, so a row whose date parses carries `None` here and the
///    comparison falls through to the server id, exactly as it does
///    there. Carrying the text unconditionally would order two rows whose
///    different texts mean the same instant by their spelling;
/// 3. the server id, so a post the blyg hasn't numbered ties last;
/// 4. the local id, standing in for the store's `rid DESC`. Both run in
///    creation order (`blyg_core::util::new_local_id` is the clock in
///    hex), and having it here means no two rows ever compare equal, so
///    `Ordered`'s own trailing key never settles anything — its point 1.
///    Where the two disagree (a clock that went backwards between two
///    posts sharing an instant and both unnumbered) the patched list and
///    a whole read can put those two rows the other way round; they are
///    rows nothing else can tell apart either.
type Place = (
    usize,
    Reverse<(Option<i64>, Option<String>)>,
    Reverse<Option<String>>,
    Reverse<String>,
);

/// What the index holds per row: enough to place it, and nothing else.
///
/// Not the [`Item`]: the row the list shows comes from the event that
/// moved it, so the index never holds a second copy of your text.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Placed {
    /// Its place in the shelf's order, or `None` when it's off the shelf.
    /// It comes from the index, because an event carries the post and not
    /// the shelf.
    shelf: Option<usize>,
    at: Option<i64>,
    raw: Option<String>,
    server: Option<String>,
    id: String,
}

impl Placed {
    fn of(item: &Item, shelf: Option<usize>) -> Self {
        let at = blyg_core::order::parse_ts_ms(&item.updated);
        Self {
            shelf,
            at,
            raw: at.is_none().then(|| item.updated.clone()),
            server: item.server_id.as_ref().map(|s| s.0.clone()),
            id: item.local_id.0.clone(),
        }
    }
}

fn place(row: &Placed) -> Place {
    (
        row.shelf.unwrap_or(usize::MAX),
        Reverse((row.at, row.raw.clone())),
        Reverse(row.server.clone()),
        Reverse(row.id.clone()),
    )
}

/// The rows listed, as an ordered index.
struct Kept(Ordered<LocalId, Placed, Place, fn(&Placed) -> Place>);

impl std::fmt::Debug for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Kept({} rows)", self.0.len())
    }
}

impl Kept {
    /// The index of `results`, which must already be in the order the
    /// list shows them (shelved rows first, `shelf_len` of them).
    ///
    /// Built one row at a time, in that order: each row's place is then
    /// the end of the order so far, so the sorted `Vec` behind it only
    /// ever pushes. Fed as one batch it would insert into the middle of a
    /// growing `Vec` n times over.
    fn of(results: &[Item], shelf_len: usize) -> Self {
        let mut index: Ordered<LocalId, Placed, Place, fn(&Placed) -> Place> =
            Ordered::new(place as fn(&Placed) -> Place);
        for (ix, item) in results.iter().enumerate() {
            let row = Placed::of(item, (ix < shelf_len).then_some(ix));
            // Legal by construction: one arrival per key, and the keys of
            // a listed set of rows are distinct.
            let _ = index.step(&Batch::from_deltas(vec![Delta::arrive(
                item.local_id.clone(),
                row,
            )]));
        }
        Self(index)
    }
}

impl ListModel {
    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn trimmed_query(&self) -> &str {
        self.query.trim()
    }

    pub fn results(&self) -> &[Item] {
        &self.results
    }

    pub fn selected(&self) -> Option<&LocalId> {
        self.selected.as_ref()
    }

    pub fn selected_index(&self) -> Option<usize> {
        let sel = self.selected.as_ref()?;
        self.results.iter().position(|i| &i.local_id == sel)
    }

    pub fn selected_item(&self) -> Option<&Item> {
        self.selected_index().map(|ix| &self.results[ix])
    }

    /// A new query was typed: the selection jumps to the first match (NV).
    pub fn set_query(&mut self, query: &str, results: Vec<Item>) {
        let results = self.arrange(results);
        self.query = query.to_string();
        self.selected = results.first().map(|i| i.local_id.clone());
        self.results = results;
    }

    // --- shelf ---

    /// The shelf changed: re-order what's listed, keeping the selection.
    /// A post taken off stays where it is until the next `refresh` /
    /// `set_query` puts it back in the backend's order.
    pub fn set_shelf(&mut self, shelf: Vec<LocalId>) {
        self.shelf = shelf;
        let results = std::mem::take(&mut self.results);
        self.results = self.arrange(results);
    }

    pub fn is_on_shelf(&self, id: &LocalId) -> bool {
        self.shelf.contains(id)
    }

    /// How many rows at the top are on the shelf.
    pub fn shelf_len(&self) -> usize {
        self.shelf_len
    }

    /// Shelved matches first, in shelf order; the rest in the order given.
    ///
    /// --- precise changes --- The funnel every whole read goes through
    /// ([`Self::set_query`], [`Self::set_shelf`], [`Self::refresh`]), and
    /// so the one place a kept index is dropped for a whole read: the
    /// index is built again on the next [`Self::step`], from these rows.
    fn arrange(&mut self, mut results: Vec<Item>) -> Vec<Item> {
        self.kept = None;
        // --- optimistic overlay --- and the one place a pending change
        // is retired by a read: these rows are the authoritative answer,
        // so there is nothing left for the overlay to lay over them.
        self.overlay.forget();
        let mut top = Vec::new();
        for id in &self.shelf {
            if let Some(ix) = results.iter().position(|i| &i.local_id == id) {
                top.push(results.remove(ix));
            }
        }
        self.shelf_len = top.len();
        top.extend(results);
        top
    }

    /// Same query, fresh results (sync pulled something). Keeps the selection
    /// if it's still there, else falls back to the first row.
    pub fn refresh(&mut self, results: Vec<Item>) {
        let results = self.arrange(results);
        let keep = self
            .selected
            .as_ref()
            .is_some_and(|s| results.iter().any(|i| &i.local_id == s));
        if !keep {
            self.selected = results.first().map(|i| i.local_id.clone());
        }
        self.results = results;
    }

    /// Replace one row in place (after a local edit). Doesn't re-filter: an
    /// item you're editing doesn't vanish because it stopped matching.
    ///
    /// --- precise changes --- And doesn't re-order, which is why it drops
    /// a kept index rather than stepping it: the row you're typing into
    /// stays where it is until the next whole read, and an index stepped
    /// with it would move it to the top of the list on a keystroke.
    pub fn update_item(&mut self, item: Item) {
        self.kept = None;
        if let Some(row) = self
            .results
            .iter_mut()
            .find(|i| i.local_id == item.local_id)
        {
            *row = item;
        }
    }

    /// Drop a deleted row. If it was selected, the row after it (or, at the
    /// end, the one before) becomes the selection, so the list moves on.
    pub fn remove(&mut self, id: &LocalId) {
        self.kept = None;
        let Some(ix) = self.results.iter().position(|i| &i.local_id == id) else {
            return;
        };
        self.results.remove(ix);
        if ix < self.shelf_len {
            self.shelf_len -= 1;
        }
        if self.selected.as_ref() == Some(id) {
            self.selected = self
                .results
                .get(ix)
                .or_else(|| self.results.last())
                .map(|i| i.local_id.clone());
        }
    }

    // --- precise changes ---

    /// Patch one changed row (`CoreEvent::ItemRows`) into the rows listed,
    /// without reading the list again.
    ///
    /// `false` when it couldn't, and the caller must read the list again:
    /// a typed query (which the index isn't of), or an index that turns
    /// out not to describe the rows listed. It is never a guess — a
    /// `false` leaves the index dropped, so the next call says `false`
    /// too until a whole read has been through [`Self::arrange`].
    ///
    /// The index is built on the first call after a whole read, from the
    /// rows already listed, which costs the collection once. Every call
    /// after that costs the change: a `BTreeMap` lookup and a binary
    /// search for the rank the row leaves, the same for the rank it
    /// takes, and one `Vec` splice. The splice's `memmove` is not in that
    /// bound, for the reason [`Ordered`]'s own docs give.
    ///
    /// `MainView::posts_for_core_event` is the one place that calls this
    /// or reads the list again; nothing else decides.
    pub fn step(&mut self, change: &ItemChange) -> bool {
        if !self.query.trim().is_empty() {
            return false;
        }
        // --- optimistic overlay --- every authoritative change goes
        // through the layer, pending or not: a key with nothing pending
        // comes back unaltered, and one with a pending change has it
        // retired here (agreeing or not) and the view put right.
        match self
            .overlay
            .confirmed(change.key.clone(), change.old.clone(), change.new.clone())
        {
            Ok((_, batch)) => self.publish(batch),
            Err(_) => {
                self.kept = None;
                false
            }
        }
    }

    /// One change into the rows listed, through the index. The query is
    /// the caller's to check: every door into this one
    /// ([`Self::step`], [`Self::publish`]) has already done it.
    fn patch(&mut self, change: &ItemChange) -> bool {
        let kept = self
            .kept
            .get_or_insert_with(|| Kept::of(&self.results, self.shelf_len));
        let from = kept.0.rank(&change.key);
        let held = from.and_then(|r| kept.0.at(r)).map(|(_, row)| row.clone());
        // The index has to be of the rows listed, and it and the event
        // have to agree on whether the row was there. When they don't, a
        // patch would be a quiet wrong answer rather than a slow right
        // one, so the index goes and the caller reads the list again.
        let describes = kept.0.len() == self.results.len()
            && match from {
                Some(r) => self.results.get(r).map(|i| &i.local_id) == Some(&change.key),
                None => true,
            };
        if !describes || held.is_some() != change.old.is_some() {
            self.kept = None;
            return false;
        }
        let shelf = held.as_ref().and_then(|row| row.shelf);
        let new = change.new.as_ref().map(|item| Placed::of(item, shelf));
        let Some(delta) = Delta::new(change.key.clone(), held, new) else {
            // Nothing arrived and nothing left: not a change at all.
            return true;
        };
        if kept.0.step(&Batch::from_deltas(vec![delta])).is_err() {
            self.kept = None;
            return false;
        }
        let to = change
            .new
            .clone()
            .map(|item| (kept.0.rank(&change.key).unwrap_or(0), item, shelf));
        self.splice(from, to);
        true
    }

    // --- optimistic overlay ---

    /// Show `id` deleted now, before the write that deletes it has
    /// landed, and answer the ticket to quote when it returns
    /// ([`Self::rolled_back`], [`Self::settled`]).
    ///
    /// `None` when the list can't show it optimistically and the caller
    /// must do the waiting kind of delete instead: a typed query (whose
    /// results are the backend's answer, not the index's), a row that
    /// isn't listed, a change already pending on it, or an index that
    /// turns out not to describe the rows listed.
    ///
    /// Also `None` for a row in the **shelf block**, and that one is a
    /// named limit rather than caution: a row's place among the shelved
    /// ones is a rank [`Self::arrange`] computes over the whole block, so
    /// [`Self::patch`] has no shelf rank to give a row coming back — the
    /// same reason a precise *arrival* lands below the block today. The
    /// delete still happens; it waits. Giving the index a shelf rank for
    /// an arriving row would also shift the stored `Place` of every
    /// shelved row below it, which is why [`Self::set_shelf`] drops the
    /// index rather than stepping it.
    ///
    /// On every `None` the
    /// overlay is left holding nothing, so there is no ticket anyone has
    /// to remember — which is what keeps the leak law true of this door
    /// as well as of the three outcomes.
    pub fn propose_delete(&mut self, id: &LocalId) -> Option<Ticket<LocalId>> {
        let txn = self.propose_deletes(std::slice::from_ref(id))?;
        txn.tickets().next()
    }

    /// Show several rows deleted now, as **one transaction**: they leave
    /// the list in one batch, and one [`Self::rolled_back`] puts back
    /// every one of them whose write hasn't been answered yet.
    ///
    /// The door [`Self::propose_delete`] is a single ask of, so there is
    /// one path and not two. Nothing in the Posts screen asks to delete
    /// more than one post today — no multi-row action is wired — so the
    /// window only ever passes one id; `two_deletes_as_one_transaction_go_and_come_back_together`
    /// is what drives several.
    ///
    /// `None` on everything [`Self::propose_delete`] refuses, for any of
    /// the ids, and nothing is shown: a typed query, a row that isn't
    /// listed, a row in the shelf block, a row with a change already
    /// pending (`blyg_ivm`'s overlay refuses the whole transaction), or
    /// an index that turns out not to describe the rows listed. On every
    /// `None` the overlay is left holding nothing, so there is no ticket
    /// anyone has to remember.
    pub fn propose_deletes(&mut self, ids: &[LocalId]) -> Option<Txn<LocalId>> {
        if !self.query.trim().is_empty() || ids.is_empty() {
            return None;
        }
        let mut asks = Vec::with_capacity(ids.len());
        let mut at = Vec::with_capacity(ids.len());
        for id in ids {
            if self.is_on_shelf(id) {
                return None;
            }
            let ix = self.results.iter().position(|i| &i.local_id == id)?;
            at.push(ix);
            asks.push(Ask::new(
                id.clone(),
                Some(self.results[ix].clone()),
                Shown::Gone,
            ));
        }
        // Where the list moves on to, worked out before the rows go.
        let was_selected = self.selected.as_ref().and_then(|sel| {
            ids.iter()
                .position(|id| id == sel)
                .map(|which| at[which] - at.iter().filter(|&&other| other < at[which]).count())
        });
        let (txn, batch) = self.overlay.transact(asks).ok()?;
        if !self.publish(batch) {
            self.overlay.forget();
            return None;
        }
        if let Some(ix) = was_selected {
            // A delete moves the list **on**, to the row after the one
            // that went (or, at the end, the one before) — which is
            // [`Self::remove`]'s rule and the one the Posts screen has
            // always had. [`Self::splice`] can't know it: for a row that
            // left because the *collection* changed, falling back to the
            // first row is right, because that is what a whole read
            // would select. So the delete says so here rather than
            // bending the general rule.
            self.selected = self
                .results
                .get(ix)
                .or_else(|| self.results.last())
                .map(|i| i.local_id.clone());
        }
        Some(txn)
    }

    /// A write of this ticket's transaction failed: put back every row of
    /// it that is still pending, exactly as it was. `false` when the list
    /// has to be read again instead.
    pub fn rolled_back(&mut self, ticket: &Ticket<LocalId>) -> bool {
        match self.overlay.rolled_back(ticket) {
            Ok((_, batch)) => self.publish(batch),
            Err(_) => {
                self.kept = None;
                false
            }
        }
    }

    /// The write returned without failing and nothing has retired the
    /// change yet: `now` is the row as the store has it, read back. See
    /// [`blyg_ivm::overlay::Overlay::settled`] for why this door exists
    /// at all — a write whose success no event announces would otherwise
    /// leave its change pending for ever.
    pub fn settled(&mut self, ticket: &Ticket<LocalId>, now: Option<Item>) -> bool {
        match self.overlay.settled(ticket, now) {
            Ok((_, batch)) => self.publish(batch),
            Err(_) => {
                self.kept = None;
                false
            }
        }
    }

    /// How many writes the rows listed are showing the result of without
    /// the store having confirmed them. Zero once every write has been
    /// answered, which is the overlay's leak law — and the one figure a
    /// test can read it off, which is why only a test does.
    #[cfg(test)]
    pub fn pending(&self) -> usize {
        self.overlay.pending()
    }

    /// Whether this row is showing a write that hasn't landed — what
    /// keeps a pending change distinguishable from confirmed state, and
    /// what stops a second delete of a row whose first is still out.
    pub fn is_pending(&self, id: &LocalId) -> bool {
        self.overlay.is_pending(id)
    }

    /// Every change the overlay published, into the rows listed. A batch
    /// whose first changes land and whose third doesn't still answers
    /// `false`, and the caller reads the list again — which puts back
    /// exactly what a whole read would have.
    fn publish(&mut self, batch: Batch<LocalId, Item>) -> bool {
        for delta in batch {
            let change = ItemChange {
                key: delta.key,
                old: delta.old,
                new: delta.new,
            };
            if !self.patch(&change) {
                return false;
            }
        }
        true
    }

    /// Whether the rows listed are kept as an index [`Self::step`] can
    /// patch. Only a test reads it: the window asks [`Self::step`] and
    /// takes its answer, so nothing in the app has to know.
    #[cfg(test)]
    pub fn is_kept(&self) -> bool {
        self.kept.is_some()
    }

    /// The kept index's own account of the rows it has touched
    /// ([`blyg_ivm::work::Work`]), or `None` when there is no index. The
    /// figure is counted inside `Ordered`, not here — which is why this
    /// is a read-through and not a counter of its own.
    #[cfg(test)]
    pub fn kept_work(&self) -> Option<blyg_ivm::work::Work> {
        self.kept.as_ref().map(|k| k.0.work())
    }

    /// Move one row among those listed: the row at `from` leaves, and the
    /// row in `to` lands at the rank it took, on the shelf or off it.
    /// Both ranks come from the index, so this only splices; it decides
    /// nothing, and it is the one change to `results` that keeps the
    /// index (every other one drops it).
    ///
    /// The selection is kept by id, and falls back to the first row when
    /// the row it was on left — which is what [`Self::refresh`] does with
    /// the same situation, so a patched list and a re-read one select the
    /// same row.
    fn splice(&mut self, from: Option<usize>, to: Option<(usize, Item, Option<usize>)>) {
        let out_shelf = from.is_some_and(|ix| ix < self.shelf_len);
        let left = from.map(|ix| self.results.remove(ix).local_id);
        let mut in_shelf = false;
        let mut landed = None;
        if let Some((ix, item, shelf)) = to {
            in_shelf = shelf.is_some();
            landed = Some(item.local_id.clone());
            self.results.insert(ix.min(self.results.len()), item);
        }
        self.shelf_len = self.shelf_len - usize::from(out_shelf) + usize::from(in_shelf);
        let lost = left.is_some() && left == self.selected && left != landed;
        if lost || self.selected.is_none() {
            self.selected = self.results.first().map(|i| i.local_id.clone());
        }
    }

    /// No row selected (a new post that isn't in the list is open).
    pub fn clear_selection(&mut self) {
        self.selected = None;
    }

    pub fn select(&mut self, id: &LocalId) {
        if self.results.iter().any(|i| &i.local_id == id) {
            self.selected = Some(id.clone());
        }
    }

    /// ↑/↓. Clamped, no wrap. Returns the newly selected id if it changed.
    pub fn move_selection(&mut self, delta: isize) -> Option<LocalId> {
        if self.results.is_empty() {
            return None;
        }
        let last = self.results.len() as isize - 1;
        let cur = self.selected_index().map(|i| i as isize).unwrap_or(-1);
        let next = if cur < 0 {
            0
        } else {
            (cur + delta).clamp(0, last)
        };
        let id = self.results[next as usize].local_id.clone();
        if Some(&id) == self.selected.as_ref() {
            return None;
        }
        self.selected = Some(id.clone());
        Some(id)
    }

    pub fn enter(&self) -> EnterAction {
        let q = self.trimmed_query();
        if !q.is_empty() && self.results.is_empty() {
            // --- capture --- a pasted address starts a fragment with it.
            if let Some(url) = lone_web_url(q) {
                return EnterAction::LinkFragment(url);
            }
            // --- loose ends --- operators alone start nothing.
            if blyg_core::loose::is_operator_only(q) {
                return EnterAction::Nothing;
            }
            return EnterAction::Create(q.to_string());
        }
        match &self.selected {
            Some(id) => EnterAction::Open(id.clone()),
            None => EnterAction::Nothing,
        }
    }

    /// The omnibar's right-hand hint.
    pub fn hint(&self) -> String {
        let q = self.trimmed_query();
        match (q.is_empty(), self.results.len()) {
            (true, _) => String::new(),
            (false, 0) if lone_web_url(q).is_some() => {
                crate::keymap::hint("⏎ start a fragment with this link").into()
            } // --- capture ---
            (false, 0) if blyg_core::loose::is_operator_only(q) => "nothing loose".into(), // --- loose ends ---
            (false, 0) => crate::keymap::hint("⏎ new draft").into(),
            (false, n) => crate::keymap::hint_owned(format!("{n} found · ⏎ open")),
        }
    }

    /// What the empty list says (`None`: the query is empty).
    pub fn empty_message(&self) -> Option<String> {
        let q = self.trimmed_query();
        Some(match self.enter() {
            _ if q.is_empty() => return None,
            EnterAction::LinkFragment(_) => {
                crate::keymap::hint("Press ⏎ to start a fragment with this link.").into()
            }
            EnterAction::Create(_) => {
                crate::keymap::hint_owned(format!("No matches. Press ⏎ to start “{q}”."))
            }
            _ => "Nothing loose here.".into(),
        })
    }

    /// No matches for words worth starting a post with (not operators
    /// alone, not a lone web address: those have their own ⏎).
    pub fn wants_create(&self) -> bool {
        matches!(self.enter(), EnterAction::Create(_))
    }
}

// ---------------------------------------------------------------- status bar

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Normal,
    Warn,
    Over,
}

pub fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Fragment => "◦ fragment",
        Kind::Thread => "≡ thread",
    }
}

/// `214 / 1000` (amber >900, red >1000) for fragments; threads have no limit.
pub fn counter(kind: Kind, chars: usize) -> (String, Level) {
    match kind {
        Kind::Fragment => {
            let level = if chars > FRAGMENT_LIMIT {
                Level::Over
            } else if chars > 900 {
                Level::Warn
            } else {
                Level::Normal
            };
            (format!("{chars} / {FRAGMENT_LIMIT}"), level)
        }
        Kind::Thread => (
            format!("{} chars · no limit", group_thousands(chars)),
            Level::Normal,
        ),
    }
}

/// [`counter`] in words: "214 of 1,000 characters".
pub fn counter_words(kind: Kind, chars: usize) -> String {
    let n = group_thousands(chars);
    let of = |limit: usize| format!("{n} of {} characters", group_thousands(limit));
    match kind {
        Kind::Fragment if chars > FRAGMENT_LIMIT => format!(
            "{}, {} over",
            of(FRAGMENT_LIMIT),
            group_thousands(chars - FRAGMENT_LIMIT)
        ),
        Kind::Fragment => of(FRAGMENT_LIMIT),
        Kind::Thread => format!(
            "{n} character{}, no limit",
            if chars == 1 { "" } else { "s" }
        ),
    }
}

pub fn banner(kind: Kind, chars: usize) -> Option<&'static str> {
    (kind == Kind::Fragment && chars > FRAGMENT_LIMIT).then_some(crate::keymap::hint(
        "Too long for a fragment · ⌃⌘T makes it a thread",
    ))
}

pub fn group_thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// The list's dot: a *published* post whose working copy has changed since.
/// A draft is unpublished by definition (the Worker reports every draft,
/// and a withdrawn post, as `dirty`), so it gets no dot.
pub fn has_unpublished_edits(item: &Item) -> bool {
    item.status == Status::Public && item.dirty
}

/// The two ways out of "unpublished edits", for the status bar's version
/// and the row's edit marker: "⌘⏎ publishes them as v2 · ⌥⌘Z discards
/// them". On Windows Discard has no key (`keymap::WINDOWS_KEYLESS`), so it
/// names the menu item. `None` without unpublished edits.
pub fn edits_tip(item: &Item) -> Option<String> {
    has_unpublished_edits(item).then(|| {
        let spelling = crate::platform_text::Platform::spelling();
        let discard = if crate::keymap::keyless_on("DiscardChanges", spelling) {
            "Discard Changes in the Post menu"
        } else {
            crate::keymap::hint("⌥⌘Z discards them")
        };
        crate::keymap::hint_owned(format!(
            "⌘⏎ publishes them as v{} · {discard}",
            item.version + 1
        ))
    })
}

/// The published marks in a Posts row (the `vN` pill and `marker.pinned`,
/// Fortress's ☼): "Published: v2 is public on your blyg".
pub fn published_tip(item: &Item) -> String {
    format!("Published: v{} is public on your blyg", item.version)
}

/// `marker.pinned` beside a pinned version in ⌘Y.
pub const PINNED_TIP: &str = "Pinned: this version stays public, for others to quote or fork";

pub fn version_label(item: &Item) -> String {
    match item.status {
        Status::Public => {
            if item.dirty {
                format!("public v{} · unpublished edits", item.version)
            } else {
                format!("public v{}", item.version)
            }
        }
        Status::Withdrawn => format!("withdrawn · v{}", item.version),
        Status::Draft => "draft".into(),
        Status::Scratch => crate::keymap::hint("scratch · only on this Mac").into(),
        // --- private items --- no public version to name. How far its
        // private history has got is `PrivateState::latest_label`, which the
        // label can't reach from an `Item` (`private_version_label`).
        Status::Private => PRIVATE_LABEL.into(),
    }
}

/// --- private items --- What a private post's status says on its own:
/// "private". [`private_version_label`] adds the p-number where the surface
/// has asked the backend for it.
pub const PRIVATE_LABEL: &str = "private";

/// --- private items --- `version_label` with the item's private history:
/// "private · p2". `state` is `Backend::private_state`'s answer.
pub fn private_version_label(item: &Item, state: &blyg_core::PrivateState) -> String {
    match (item.status, state.latest_label()) {
        (Status::Private, Some(p)) => format!("{PRIVATE_LABEL} · {p}"),
        _ => version_label(item),
    }
}

/// The list row's pill: `draft`, `scratch` or `vN`.
pub fn pill(item: &Item) -> (String, bool) {
    match item.status {
        Status::Draft => ("draft".into(), false),
        Status::Scratch => ("scratch".into(), false),
        Status::Public => (format!("v{}", item.version), true),
        Status::Withdrawn => ("withdrawn".into(), false),
        // --- private items --- never a `vN`: no public route serves it.
        Status::Private => (PRIVATE_LABEL.into(), false),
    }
}

/// Dot colour for the sync indicator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncDot {
    Green,
    Amber,
    /// Accent, pulsing.
    Busy,
    Grey,
    Red,
}

/// Whether the sync state is news a screen reader should announce: it's
/// offline or failing. Saving and syncing come and go at every autosave.
pub fn sync_is_news(status: SyncStatus) -> bool {
    matches!(
        status,
        SyncStatus::Offline { .. } | SyncStatus::Error | SyncStatus::Unavailable { .. }
    )
}

pub fn sync_label(status: SyncStatus, publishing: bool) -> (String, SyncDot) {
    if publishing {
        return ("publishing…".into(), SyncDot::Busy);
    }
    match status {
        SyncStatus::Synced => ("synced".into(), SyncDot::Green),
        SyncStatus::Saving => (
            crate::keymap::hint("saved on this Mac").into(),
            SyncDot::Amber,
        ),
        SyncStatus::Syncing => ("syncing…".into(), SyncDot::Busy),
        SyncStatus::Offline { pending } => (
            format!(
                "offline · {pending} change{} waiting",
                if pending == 1 { "" } else { "s" }
            ),
            SyncDot::Grey,
        ),
        SyncStatus::Error => ("sync error".into(), SyncDot::Red),
        // A 5xx: the blyg itself failed. Quiet (grey, like offline): Burrow
        // waits longer each time, and nothing here is lost (issue #71).
        SyncStatus::Unavailable { pending, quota } => {
            let what = if quota {
                "blyg over its daily database limit"
            } else {
                "blyg unavailable"
            };
            let label = if pending == 0 {
                format!("{what} · retrying later")
            } else {
                format!(
                    "{what} · {pending} change{} waiting",
                    if pending == 1 { "" } else { "s" }
                )
            };
            (label, SyncDot::Grey)
        }
    }
}

// ---------------------------------------------------------------- publish

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PublishDecision {
    /// Over-limit fragment: shake the status bar, say ⌃⌘T.
    Shake,
    AlreadyPublished(u32),
    Empty,
    Sheet {
        title: String,
        next_version: u32,
    },
}

pub fn publish_decision(item: &Item) -> PublishDecision {
    // A scratch note's kind is chosen when it's promoted (a long one becomes
    // a thread), so its length never blocks the sheet.
    if item.over_limit() && item.status != Status::Scratch {
        return PublishDecision::Shake;
    }
    if item.content_md.trim().is_empty() {
        return PublishDecision::Empty;
    }
    if item.status == Status::Public && !item.dirty {
        return PublishDecision::AlreadyPublished(item.version);
    }
    PublishDecision::Sheet {
        title: truncate_chars(&item_title(item), 48),
        next_version: item.version + 1,
    }
}

/// Why ⌘D (make draft) can't promote `item`, if it can't: only a scratch
/// note with some text becomes a draft.
pub fn make_draft_blocked(item: &Item) -> Option<&'static str> {
    match item.status {
        Status::Scratch if item.content_md.trim().is_empty() => {
            Some("Nothing to save as a draft yet")
        }
        Status::Scratch => None,
        Status::Draft => Some("Already a draft"),
        _ => Some("Already on your blyg"),
    }
}

// ---------------------------------------------------------------- delete / withdraw

/// What getting rid of `item` means (docs/SPEC.md rule 5): drafts and
/// scratch notes are deleted; published work is only ever withdrawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Discard {
    /// A scratch note, or a draft that was never published.
    Delete,
    /// A published post: withdrawn (permanent, visible), never deleted.
    Withdraw,
    AlreadyWithdrawn,
}

pub fn discard(item: &Item) -> Discard {
    match item.status {
        Status::Scratch => Discard::Delete,
        // The server refuses to delete anything with a version (live.rs).
        Status::Draft if item.version == 0 => Discard::Delete,
        Status::Withdrawn => Discard::AlreadyWithdrawn,
        // --- private items --- the blyg deletes it like a draft: its public
        // version is 0, and the studio refuses a delete only above 0
        // (blygger-studio `src/api.ts`, `deleteItemOperation`). Nothing
        // public ever carried it, so there is nothing to withdraw.
        Status::Private => Discard::Delete,
        Status::Draft | Status::Public => Discard::Withdraw,
    }
}

/// The noun for a deletable item, for the sheet and the toast.
pub fn discard_noun(item: &Item) -> &'static str {
    match item.status {
        Status::Scratch => "scratch note",
        // --- private items --- never "draft": it was published, privately.
        Status::Private => "private post",
        _ => "draft",
    }
}

// ---------------------------------------------------------------- discard changes

/// Why Discard changes can't run, when it can't. In the order checked, so
/// the reason names what's actually in the way.
pub const DISCARD_NOT_PUBLISHED: crate::platform_text::Text = crate::platform_text::ui_text(
    "Not published, so there's no version to go back to. ⇧⌘⌫ deletes a draft",
);
pub const DISCARD_WITHDRAWN: &str = "Withdrawn, so there's no published version to go back to";
/// --- private items --- Discard changes on a private post: its versions are
/// private ones (p1, p2, …) and no public version was ever published, so
/// there is nothing for Discard to restore.
pub const DISCARD_PRIVATE: &str = "Published privately, so there's no public version to go back to";
pub const DISCARD_CLEAN: &str = "No unpublished changes to discard";
pub const DISCARD_OFFLINE: &str = "Discard needs the blyg";

/// Discard changes (upstream's "discard changes", blygger-studio
/// `restoreVersion`): restore the *current* published version into the
/// working copy. Only a published post with unpublished edits has any;
/// drafts and scratch notes are deleted instead (`discard`). `Ok` is the
/// version the editor goes back to.
pub fn discard_changes(item: &Item, offline: bool) -> std::result::Result<u32, &'static str> {
    match item.status {
        Status::Scratch | Status::Draft => Err(DISCARD_NOT_PUBLISHED.get()),
        Status::Withdrawn => Err(DISCARD_WITHDRAWN),
        Status::Private => Err(DISCARD_PRIVATE), // --- private items ---
        Status::Public if item.version == 0 || item.server_id.is_none() => {
            Err(DISCARD_NOT_PUBLISHED.get())
        }
        Status::Public if !item.dirty => Err(DISCARD_CLEAN),
        Status::Public if offline => Err(DISCARD_OFFLINE),
        Status::Public => Ok(item.version),
    }
}

pub fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    // Code points, never inside a grapheme cluster (spec §5.3).
    let mut out = blyg_core::text::prefix_graphemes(s, max.saturating_sub(1)).to_string();
    out.truncate(out.trim_end().len());
    out.push('…');
    out
}

/// An image/link URL from the markdown made absolute: `http(s)://…` as is,
/// `media/x.png` (or `/media/x.png`) joined onto the blyg's origin. `None`
/// for a relative URL when no origin is known.
pub fn absolute_url(url: &str, base: Option<&str>) -> Option<String> {
    if url.starts_with("http://") || url.starts_with("https://") {
        return Some(url.to_string());
    }
    let base = base?.trim_end_matches('/');
    Some(format!("{base}/{}", url.trim_start_matches('/')))
}

/// The window title: `Burrow — <host>` for the connected blyg, else `Burrow`.
pub fn window_title(blyg_url: Option<&str>) -> String {
    match blyg_url.and_then(url_host).filter(|h| !h.is_empty()) {
        Some(host) => format!("Burrow — {host}"),
        None => "Burrow".to_string(),
    }
}

/// The host of an http(s) URL, without port or path.
/// Your post's title in the posts list: its own first line (never quoted
/// text); a stub with nothing of its own yet names what it answers.
pub fn item_title(item: &Item) -> String {
    match (blyg_core::plain_title(&item.content_md), &item.stub_of) {
        (Some(t), _) => t,
        (None, Some(of)) => format!(
            "In response to {}",
            url_host(&of.origin).unwrap_or_else(|| of.origin.clone())
        ),
        (None, None) => item.title(),
    }
}

pub fn url_host(url: &str) -> Option<String> {
    let rest = url.split_once("://").map(|(_, r)| r)?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => host.split(':').next().unwrap_or(""),
    };
    Some(host.to_ascii_lowercase())
}

/// `https://blyg.example.com/f/01J…` → `blyg.example.com/f/01J9…`
pub fn short_permalink(url: &str) -> String {
    let bare = url
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    match bare.rsplit_once('/') {
        Some((head, id)) if id.chars().count() > 6 => {
            format!("{head}/{}…", id.chars().take(4).collect::<String>())
        }
        _ => bare.to_string(),
    }
}

// ---------------------------------------------------------------- highlights

/// Byte ranges of every case-insensitive occurrence of `query` in `text`.
/// Works char-by-char so non-ASCII case folding can't misalign byte offsets.
pub fn highlight_ranges(text: &str, query: &str) -> Vec<Range<usize>> {
    let q: Vec<char> = query.trim().chars().flat_map(char::to_lowercase).collect();
    if q.is_empty() {
        return Vec::new();
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = Vec::new();
    let mut i = 0;
    'outer: while i < chars.len() {
        // Match q against lowercase expansion of chars starting at i.
        let mut qi = 0;
        let mut j = i;
        while qi < q.len() {
            let Some(&(_, c)) = chars.get(j) else {
                break 'outer;
            };
            for lc in c.to_lowercase() {
                if qi >= q.len() || lc != q[qi] {
                    i += 1;
                    continue 'outer;
                }
                qi += 1;
            }
            j += 1;
        }
        let start = chars[i].0;
        let end = chars.get(j).map(|c| c.0).unwrap_or(text.len());
        out.push(start..end);
        i = j.max(i + 1);
    }
    out
}

// ---------------------------------------------------------------- time

/// `now`, `2m`, `3h`, `Sep 22` (or `Sep 22 2024` in another year).
pub fn relative_time(rfc3339: &str, now: chrono::DateTime<chrono::Utc>) -> String {
    use chrono::{DateTime, Datelike, Local};
    let Ok(t) = DateTime::parse_from_rfc3339(rfc3339) else {
        return String::new();
    };
    let t = t.with_timezone(&chrono::Utc);
    let secs = (now - t).num_seconds();
    if secs < 60 {
        return "now".into();
    }
    if secs < 3600 {
        return format!("{}m", secs / 60);
    }
    if secs < 86_400 {
        return format!("{}h", secs / 3600);
    }
    let local = t.with_timezone(&Local);
    if local.year() == now.with_timezone(&Local).year() {
        local.format("%b %-d").to_string()
    } else {
        local.format("%b %-d %Y").to_string()
    }
}

// ---------------------------------------------------------------- image placeholders

pub const PLACEHOLDER: &str = "![uploading…]()";

/// Pasting a link over selected text (as WordPress does): when `sel` is a
/// non-empty selection on one line and the clipboard holds just a web or mail
/// address, the selection becomes `[text](url)`. Returns the new text and the
/// caret (after the link); `None` means an ordinary paste.
pub fn link_paste(text: &str, sel: Range<usize>, clip: &str) -> Option<(String, usize)> {
    let url = clip.trim();
    let is_link = ["https://", "http://", "mailto:"].iter().any(|p| {
        url.len() > p.len()
            && url
                .get(..p.len())
                .is_some_and(|h| h.eq_ignore_ascii_case(p))
    });
    if !is_link || url.chars().any(char::is_whitespace) || url.contains(['<', '>']) {
        return None;
    }
    let label = text.get(sel.clone())?;
    if label.trim().is_empty() || label.contains('\n') {
        return None;
    }
    // Already a link (or an address itself): leave it to a normal paste.
    let before = &text[..sel.start];
    if label.contains("](")
        || label.contains("://")
        || before.ends_with("](")
        || before.ends_with('<')
    {
        return None;
    }
    // Keep the selection's own leading/trailing spaces outside the link.
    let lead = label.len() - label.trim_start().len();
    let core = label.trim();
    let tail = &label[lead + core.len()..];
    let link = format!(
        "{}[{}]({})",
        &label[..lead],
        escape_link_text(core),
        link_destination(url)
    );
    let caret = sel.start + link.len();
    let mut out = String::with_capacity(text.len() + link.len());
    out.push_str(before);
    out.push_str(&link);
    out.push_str(tail);
    out.push_str(&text[sel.end..]);
    Some((out, caret + tail.len()))
}

/// Link text as Markdown needs it inside `[…]`: brackets escaped.
pub fn escape_link_text(text: &str) -> String {
    text.replace('[', "\\[").replace(']', "\\]")
}

/// `[title](url)` for a title and an address from outside (a page's, a
/// feed's, an author's): whitespace in the title (newlines too) folded,
/// and every character of the renderer's inline syntax backslash-escaped
/// ([`escape_outside_title`]), so the title reads as itself; the
/// destination made safe by [`link_destination`]. An empty title shows the
/// URL, escaped the same way. A backtick or a `$` is escaped because a code
/// span or inline math outranks the link: one in the title pairs with one
/// in the address, and the address after it becomes Markdown. A `<` is
/// escaped so `<http://…>` in a page's title isn't an autolink inside the
/// link. The quotes' source lines in both front ends (`notes::link`,
/// blyg-web's `app::notes::link`), the mention, the browser's notes link
/// and the web app's link fragment.
pub fn markdown_link(title: &str, url: &str) -> String {
    let fold = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = match fold(title) {
        t if t.is_empty() => fold(url),
        t => t,
    };
    format!(
        "[{}]({})",
        escape_outside_title(&t),
        link_destination(url.trim())
    )
}

/// A title that isn't the user's Markdown, as link text that reads as
/// itself: a backslash before every character the renderer's inline rules
/// start on (brackets, backslash, backtick, `<`, emphasis, `~sub~`,
/// `^sup^`, `==mark==`, `$math$`, `&entities;`). The user's own link text
/// keeps its Markdown ([`escape_link_text`]).
pub fn escape_outside_title(title: &str) -> String {
    let mut out = String::with_capacity(title.len() + 8);
    for c in title.chars() {
        if matches!(
            c,
            '\\' | '[' | ']' | '`' | '<' | '*' | '_' | '~' | '^' | '=' | '$' | '&'
        ) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A link destination for `(…)`: what could end it early percent-encoded,
/// then wrapped in `<…>` when it has parentheses. Encoded: `<` and `>` (a
/// `<…>` destination ends at the first `>`), `\` (it escapes the close), a
/// backtick (a code span outranks the link), and whitespace and control
/// characters (a space or a line break ends the destination). `$` and `&`
/// are backslash-escaped instead (`\$`, `\&`): a `$` can pair with one in
/// the link's text as inline math, and `&copy;` would be decoded as an
/// entity; the escape leaves the `href` as the address wrote them. The
/// rest, an `%XX` already there included, is written as it was, so a
/// well-formed address without `$` or `&` comes out byte for byte, and one
/// with them reaches the `href` unchanged. The address may be anyone's: a
/// feed's link, a page's, one pasted into the omnibar.
pub fn link_destination(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for c in url.chars() {
        if c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '\\' | '`') {
            let mut buf = [0u8; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        } else if matches!(c, '$' | '&') {
            out.push('\\');
            out.push(c);
        } else {
            out.push(c);
        }
    }
    if out.contains(['(', ')']) {
        format!("<{out}>")
    } else {
        out
    }
}

/// Insert the upload placeholder at byte `cursor`, on its own paragraph (as
/// the mock does). Returns the new text and the byte range of the placeholder.
pub fn insert_placeholder(text: &str, cursor: usize) -> (String, Range<usize>) {
    let cursor = floor_char_boundary(text, cursor.min(text.len()));
    let before = text[..cursor].trim_end();
    let after = text[cursor..].trim_start_matches([' ', '\t']);
    let lead = if before.is_empty() { "" } else { "\n\n" };
    let trail = if after.starts_with("\n\n") {
        ""
    } else if after.starts_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let mut out = String::with_capacity(text.len() + PLACEHOLDER.len() + 4);
    out.push_str(before);
    out.push_str(lead);
    let start = out.len();
    out.push_str(PLACEHOLDER);
    let end = out.len();
    out.push_str(trail);
    out.push_str(after);
    (out, start..end)
}

/// The byte range of the first placeholder, for in-place replacement.
pub fn find_placeholder(text: &str) -> Option<Range<usize>> {
    text.find(PLACEHOLDER).map(|s| s..s + PLACEHOLDER.len())
}

pub fn image_markdown(url: &str) -> String {
    format!("![]({url})")
}

pub fn replace_placeholder(text: &str, url: &str) -> Option<String> {
    let r = find_placeholder(text)?;
    Some(format!(
        "{}{}{}",
        &text[..r.start],
        image_markdown(url),
        &text[r.end..]
    ))
}

fn floor_char_boundary(s: &str, mut i: usize) -> usize {
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

pub fn remove_placeholder(text: &str) -> Option<String> {
    let r = find_placeholder(text)?;
    // Take the paragraph break we added with it.
    let end = if text[r.end..].starts_with("\n\n") {
        r.end + 2
    } else {
        r.end
    };
    Some(format!("{}{}", &text[..r.start], &text[end..]))
}

/// The minimal edit turning `old` into `new`: the byte range of `old` to
/// replace and the text to put there (common prefix/suffix trimmed, on char
/// boundaries).
pub fn splice<'a>(old: &str, new: &'a str) -> (Range<usize>, &'a str) {
    blyg_core::text::splice(old, new)
}

/// Where a caret at `cursor` ends up after replacing `range` with `inserted` bytes.
pub fn shift_cursor(cursor: usize, range: &Range<usize>, inserted: usize) -> usize {
    if cursor <= range.start {
        cursor
    } else if cursor >= range.end {
        cursor + inserted - (range.end - range.start)
    } else {
        range.start + inserted
    }
}

pub fn mime_for_path(path: &std::path::Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "heic" => "image/heic",
        "avif" => "image/avif",
        // --- video clips --- (studio 0.81)
        "mp4" | "webm" => return blyg_core::video_clips::mime_for_ext(&ext),
        _ => return None,
    })
}

// ---------------------------------------------------------------- conflict diff

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffOp {
    Same,
    Insert,
    Delete,
}

/// Word-level diff (LCS over whitespace-preserving tokens). Returns, for the
/// "mine" side and the "theirs" side, token runs tagged Same/Insert/Delete
/// relative to their common ancestor-ish LCS.
pub type DiffRuns = Vec<(DiffOp, String)>;

pub fn word_diff(a: &str, b: &str) -> (DiffRuns, DiffRuns) {
    let ta = tokens(a);
    let tb = tokens(b);
    // Bound the work: huge texts get a coarse diff.
    if ta.len() * tb.len() > 4_000_000 {
        return (
            vec![(DiffOp::Same, a.to_string())],
            vec![(DiffOp::Same, b.to_string())],
        );
    }
    let (n, m) = (ta.len(), tb.len());
    let mut dp = vec![0u32; (n + 1) * (m + 1)];
    let at = |i: usize, j: usize| i * (m + 1) + j;
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[at(i, j)] = if ta[i] == tb[j] {
                dp[at(i + 1, j + 1)] + 1
            } else {
                dp[at(i + 1, j)].max(dp[at(i, j + 1)])
            };
        }
    }
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let push = |v: &mut Vec<(DiffOp, String)>, op: DiffOp, t: &str| match v.last_mut() {
        Some((last, s)) if *last == op => s.push_str(t),
        _ => v.push((op, t.to_string())),
    };
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && ta[i] == tb[j] {
            push(&mut left, DiffOp::Same, ta[i]);
            push(&mut right, DiffOp::Same, tb[j]);
            i += 1;
            j += 1;
        } else if j < m && (i == n || dp[at(i, j + 1)] >= dp[at(i + 1, j)]) {
            push(&mut right, DiffOp::Insert, tb[j]);
            j += 1;
        } else {
            push(&mut left, DiffOp::Insert, ta[i]);
            push(&mut right, DiffOp::Delete, ta[i]);
            i += 1;
        }
    }
    (coalesce(left), coalesce(right))
}

/// Absorb whitespace-only `Same` runs sitting between two runs of the same
/// change, so "part 1" highlights as one span rather than two words.
fn coalesce(runs: DiffRuns) -> DiffRuns {
    // A changed region is a maximal stretch of Insert/Delete runs, allowing
    // whitespace-only Same runs *inside* it (they exist on both sides, so they
    // go to both halves). Each region renders as: what went, then what came.
    let is_gap = |ix: usize| {
        runs[ix].0 == DiffOp::Same
            && runs[ix].1.trim().is_empty()
            && ix > 0
            && runs[ix - 1].0 != DiffOp::Same
            && runs.get(ix + 1).is_some_and(|r| r.0 != DiffOp::Same)
    };
    let mut out: DiffRuns = Vec::with_capacity(runs.len());
    let mut i = 0;
    while i < runs.len() {
        if runs[i].0 == DiffOp::Same {
            push_run(&mut out, DiffOp::Same, &runs[i].1);
            i += 1;
            continue;
        }
        let (mut del, mut ins) = (String::new(), String::new());
        while i < runs.len() && (runs[i].0 != DiffOp::Same || is_gap(i)) {
            match runs[i].0 {
                DiffOp::Delete => del.push_str(&runs[i].1),
                DiffOp::Insert => ins.push_str(&runs[i].1),
                DiffOp::Same => {
                    if !del.is_empty() {
                        del.push_str(&runs[i].1);
                    }
                    ins.push_str(&runs[i].1);
                }
            }
            i += 1;
        }
        if !del.is_empty() {
            push_run(&mut out, DiffOp::Delete, &del);
        }
        if !ins.is_empty() {
            push_run(&mut out, DiffOp::Insert, &ins);
        }
    }
    out
}

fn push_run(v: &mut DiffRuns, op: DiffOp, text: &str) {
    match v.last_mut() {
        Some((prev, s)) if *prev == op => s.push_str(text),
        _ => v.push((op, text.to_string())),
    }
}

/// Word runs, whitespace runs, and each punctuation mark on its own, so
/// "Teams," and "Teams" still share the word.
fn tokens(s: &str) -> Vec<&str> {
    #[derive(PartialEq, Clone, Copy)]
    enum Class {
        Word,
        Space,
        Punct,
    }
    let class = |c: char| {
        if c.is_alphanumeric() || c == '\'' || c == '’' {
            Class::Word
        } else if c.is_whitespace() {
            Class::Space
        } else {
            Class::Punct
        }
    };
    let mut out = Vec::new();
    let mut start = 0;
    let mut prev: Option<Class> = None;
    for (i, c) in s.char_indices() {
        let k = class(c);
        if let Some(p) = prev
            && (p != k || k == Class::Punct)
        {
            out.push(&s[start..i]);
            start = i;
        }
        prev = Some(k);
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

// ---------------------------------------------------------------- quick capture

pub fn capture_counter(chars: usize) -> (String, Level) {
    let (c, level) = counter(Kind::Fragment, chars);
    (format!("fragment · {c}"), level)
}

#[cfg(test)]
mod tests {
    use super::*;
    use blyg_core::LocalId;

    #[test]
    fn a_link_pasted_over_a_selection_wraps_it() {
        let t = "Read the tide tables first.";
        let sel = 9..20; // "tide tables"
        let (out, caret) = link_paste(t, sel.clone(), " https://example.org/tides\n").unwrap();
        assert_eq!(
            out,
            "Read the [tide tables](https://example.org/tides) first."
        );
        assert_eq!(
            &out[..caret],
            "Read the [tide tables](https://example.org/tides)"
        );
        // Spaces caught in the selection stay outside the link.
        let (out, _) = link_paste(t, 8..21, "https://example.org").unwrap();
        assert_eq!(out, "Read the [tide tables](https://example.org) first.");
        // Brackets are escaped; parentheses in the address use <…>.
        let (out, _) = link_paste("a [b] c", 0..7, "https://example.org/a_(b)").unwrap();
        assert_eq!(out, "[a \\[b\\] c](<https://example.org/a_(b)>)");
        assert!(link_paste("mail me", 0..7, "mailto:me@example.org").is_some());
    }

    #[test]
    fn an_ordinary_paste_otherwise() {
        let t = "Read the tide tables first.";
        assert_eq!(
            link_paste(t, 9..9, "https://example.org"),
            None,
            "no selection"
        );
        assert_eq!(link_paste(t, 9..20, "just words"), None, "not a link");
        assert_eq!(link_paste(t, 9..20, "https://a.org and more"), None);
        assert_eq!(link_paste(t, 9..20, "ftp://example.org"), None);
        assert_eq!(
            link_paste("one\ntwo", 0..7, "https://example.org"),
            None,
            "two lines"
        );
        assert_eq!(
            link_paste(t, 8..9, "https://example.org"),
            None,
            "only a space"
        );
        // Already a link, or an address selected: replace it as usual.
        let l = "[tide](https://old.example.org)";
        assert_eq!(link_paste(l, 7..30, "https://example.org"), None);
        assert_eq!(link_paste(l, 0..31, "https://example.org"), None);
    }

    fn item(id: &str, body: &str) -> Item {
        Item {
            local_id: LocalId(id.into()),
            server_id: None,
            kind: Kind::Fragment,
            status: Status::Draft,
            version: 0,
            dirty: false,
            content_md: body.into(),
            created: String::new(),
            updated: String::new(),
            server_updated: None,
            permalink: None,
            stub_of: None,
            forked_from: None,
            show_responses: false,
            responses_mode: None,
            pending_sync: false,
            conflict: false,
            highlight: false,
            highlight_mode: None,
        }
    }

    #[test]
    fn a_stub_is_titled_in_its_authors_words() {
        let id = "0a1b2c3d4e5f6g7h8j9k0m1n2p";
        let mut it = item("a", &format!("![[{id}]]\n> Their sentence.\n\nMine."));
        it.kind = Kind::Thread;
        assert_eq!(item_title(&it), "Mine.");
        it.content_md = format!("![[{id}]]\n> Their sentence.\n");
        assert_eq!(item_title(&it), "Untitled");
        it.stub_of = Some(blyg_core::RemoteRef {
            origin: "https://rue.blyg.example.com/".into(),
            id: id.into(),
            version: 2,
            cited: None,
        });
        assert_eq!(item_title(&it), "In response to rue.blyg.example.com");
    }

    #[test]
    fn the_dot_is_for_published_posts_only() {
        // What a live Worker sends: every draft and withdrawn post is dirty.
        let mut it = item("a", "x");
        it.dirty = true;
        assert!(!has_unpublished_edits(&it), "a draft gets no dot");
        it.status = Status::Withdrawn;
        it.version = 2;
        assert!(!has_unpublished_edits(&it));
        it.status = Status::Public;
        assert!(has_unpublished_edits(&it));
        it.dirty = false;
        assert!(!has_unpublished_edits(&it));
    }

    fn ids(v: &[&str]) -> Vec<Item> {
        v.iter().map(|s| item(s, s)).collect()
    }

    #[test]
    fn shelved_matches_come_first_in_shelf_order() {
        let id = |s: &str| LocalId(s.into());
        let mut m = ListModel::default();
        m.set_shelf(vec![id("d"), id("b")]);
        m.set_query("", ids(&["a", "b", "c", "d"]));
        let order: Vec<_> = m.results().iter().map(|i| i.local_id.0.clone()).collect();
        assert_eq!(order, ["d", "b", "a", "c"]);
        assert_eq!(m.shelf_len(), 2);
        assert_eq!(m.selected(), Some(&id("d")), "the first shelved post");
        assert!(m.is_on_shelf(&id("b")) && !m.is_on_shelf(&id("a")));

        // A query: only shelved matches rank first; the others stay hidden.
        m.set_query("x", ids(&["a", "b", "c"]));
        let order: Vec<_> = m.results().iter().map(|i| i.local_id.0.clone()).collect();
        assert_eq!(order, ["b", "a", "c"]);
        assert_eq!(m.shelf_len(), 1);

        // Taking one off re-orders in place and keeps the selection.
        m.select(&id("c"));
        m.set_shelf(vec![]);
        let order: Vec<_> = m.results().iter().map(|i| i.local_id.0.clone()).collect();
        assert_eq!(order, ["b", "a", "c"], "the backend's order as given");
        assert_eq!(m.shelf_len(), 0);
        assert_eq!(m.selected(), Some(&id("c")));

        // Removing a shelved row shrinks the shelf block.
        m.set_shelf(vec![id("a")]);
        m.refresh(ids(&["a", "b", "c"]));
        assert_eq!(m.shelf_len(), 1);
        m.remove(&id("a"));
        assert_eq!(m.shelf_len(), 0);
    }

    #[test]
    fn query_selects_first_match_and_moves_clamped() {
        let mut m = ListModel::default();
        m.set_query("", ids(&["a", "b", "c"]));
        assert_eq!(m.selected(), Some(&LocalId("a".into())));
        assert_eq!(m.move_selection(1), Some(LocalId("b".into())));
        assert_eq!(m.move_selection(5), Some(LocalId("c".into())));
        assert_eq!(m.move_selection(1), None, "clamped at the end");
        assert_eq!(m.move_selection(-10), Some(LocalId("a".into())));
        assert_eq!(m.move_selection(-1), None);
    }

    #[test]
    fn operators_alone_never_create() {
        // --- loose ends ---
        let mut m = ListModel::default();
        m.set_query("is:orphan", vec![]);
        assert_eq!(m.enter(), EnterAction::Nothing);
        assert!(!m.wants_create());
        assert_eq!(m.hint(), "nothing loose");
        m.set_query("is:draft tide", vec![]);
        assert_eq!(m.enter(), EnterAction::Create("is:draft tide".into()));
    }

    #[test]
    fn a_lone_web_address_starts_a_link_fragment() {
        // --- capture ---
        let mut m = ListModel::default();
        m.set_query(" https://lin.example.org/t/rock-pools ", vec![]);
        assert_eq!(
            m.enter(),
            EnterAction::LinkFragment("https://lin.example.org/t/rock-pools".into())
        );
        assert!(!m.wants_create());
        assert_eq!(
            m.hint(),
            crate::keymap::hint("⏎ start a fragment with this link")
        );
        // Already written about: ⏎ opens it.
        m.set_query("https://lin.example.org/t/rock-pools", ids(&["rock"]));
        assert_eq!(m.enter(), EnterAction::Open(LocalId("rock".into())));
        for q in [
            "lin.example.org",
            "see https://a.example.com",
            "https://",
            "ftp://a.example",
        ] {
            assert_eq!(lone_web_url(q), None, "{q}");
        }
    }

    #[test]
    fn enter_opens_or_creates() {
        let mut m = ListModel::default();
        m.set_query("be", ids(&["bees"]));
        assert_eq!(m.enter(), EnterAction::Open(LocalId("bees".into())));
        assert_eq!(m.hint(), crate::keymap::hint("1 found · ⏎ open"));
        m.set_query("  tide pools ", vec![]);
        assert_eq!(m.enter(), EnterAction::Create("tide pools".into()));
        assert_eq!(m.hint(), crate::keymap::hint("⏎ new draft"));
        assert!(m.wants_create());
        m.set_query("", vec![]);
        assert_eq!(m.enter(), EnterAction::Nothing);
        assert_eq!(m.hint(), "");
    }

    #[test]
    fn refresh_keeps_selection_when_present() {
        let mut m = ListModel::default();
        m.set_query("", ids(&["a", "b"]));
        m.select(&LocalId("b".into()));
        m.refresh(ids(&["new", "a", "b"]));
        assert_eq!(m.selected(), Some(&LocalId("b".into())));
        m.refresh(ids(&["x"]));
        assert_eq!(m.selected(), Some(&LocalId("x".into())));
    }

    #[test]
    fn remove_moves_the_selection_on() {
        let mut m = ListModel::default();
        m.set_query("", ids(&["a", "b", "c"]));
        m.select(&LocalId("b".into()));
        m.remove(&LocalId("b".into()));
        assert_eq!(m.selected(), Some(&LocalId("c".into())), "the next row");
        m.remove(&LocalId("c".into()));
        assert_eq!(
            m.selected(),
            Some(&LocalId("a".into())),
            "at the end: the one before"
        );
        m.remove(&LocalId("zzz".into()));
        assert_eq!(m.results().len(), 1);
        m.remove(&LocalId("a".into()));
        assert_eq!(m.selected(), None);
    }

    #[test]
    fn drafts_are_deleted_published_posts_withdrawn() {
        let mut it = item("a", "x");
        assert_eq!(discard(&it), Discard::Delete);
        assert_eq!(discard_noun(&it), "draft");
        it.status = Status::Scratch;
        assert_eq!(discard(&it), Discard::Delete);
        assert_eq!(discard_noun(&it), "scratch note");
        it.status = Status::Public;
        it.version = 2;
        assert_eq!(discard(&it), Discard::Withdraw);
        it.status = Status::Draft; // a draft with history is still published work
        assert_eq!(discard(&it), Discard::Withdraw);
        it.status = Status::Withdrawn;
        assert_eq!(discard(&it), Discard::AlreadyWithdrawn);
    }

    /// "unpublished edits" names both ways out, through `keymap::hint`.
    #[test]
    fn unpublished_edits_say_how_to_publish_or_discard_them() {
        let mut it = item("a", "x");
        assert_eq!(edits_tip(&it), None, "a draft");
        it.status = Status::Public;
        it.version = 1;
        assert_eq!(edits_tip(&it), None, "clean");
        it.dirty = true;
        use crate::platform_text::{Platform, spelled_as};
        assert_eq!(
            spelled_as(Platform::Mac, || edits_tip(&it)).as_deref(),
            Some("⌘⏎ publishes them as v2 · ⌥⌘Z discards them")
        );
        // Windows' spelling (there Discard has no key).
        assert_eq!(
            spelled_as(Platform::Windows, || edits_tip(&it)).as_deref(),
            Some("Ctrl+Enter publishes them as v2 · Discard Changes in the Post menu")
        );
    }

    /// Discard changes: only a published post with unpublished edits, and
    /// only online; drafts and scratch notes are Delete's.
    #[test]
    fn discard_changes_needs_a_published_post_with_edits() {
        let mut it = item("a", "x");
        assert_eq!(
            discard_changes(&it, false),
            Err(DISCARD_NOT_PUBLISHED.get())
        );
        it.status = Status::Scratch;
        assert_eq!(
            discard_changes(&it, false),
            Err(DISCARD_NOT_PUBLISHED.get())
        );
        it.status = Status::Public;
        it.version = 3;
        it.server_id = Some(blyg_core::ServerId("s".into()));
        it.dirty = false;
        assert_eq!(discard_changes(&it, false), Err(DISCARD_CLEAN));
        assert_eq!(
            discard_changes(&it, true),
            Err(DISCARD_CLEAN),
            "nothing to do anyway"
        );
        it.dirty = true;
        assert_eq!(
            discard_changes(&it, false),
            Ok(3),
            "back to the current version"
        );
        assert_eq!(discard_changes(&it, true), Err(DISCARD_OFFLINE));
        it.status = Status::Withdrawn;
        assert_eq!(discard_changes(&it, false), Err(DISCARD_WITHDRAWN));
        // A draft with history is still Withdraw's, not Discard's.
        it.status = Status::Draft;
        assert_eq!(
            discard_changes(&it, false),
            Err(DISCARD_NOT_PUBLISHED.get())
        );
    }

    #[test]
    fn update_item_does_not_refilter() {
        let mut m = ListModel::default();
        m.set_query("bee", ids(&["bee"]));
        m.update_item(item("bee", "no longer matching"));
        assert_eq!(m.results().len(), 1);
        assert_eq!(m.results()[0].content_md, "no longer matching");
    }

    #[test]
    fn counter_levels_and_banner() {
        assert_eq!(
            counter(Kind::Fragment, 214),
            ("214 / 1000".into(), Level::Normal)
        );
        assert_eq!(counter(Kind::Fragment, 900).1, Level::Normal);
        assert_eq!(counter(Kind::Fragment, 901).1, Level::Warn);
        assert_eq!(counter(Kind::Fragment, 1000).1, Level::Warn);
        assert_eq!(counter(Kind::Fragment, 1001).1, Level::Over);
        assert_eq!(counter(Kind::Thread, 12345).0, "12,345 chars · no limit");
        assert_eq!(counter(Kind::Thread, 5000).1, Level::Normal);
        assert!(banner(Kind::Fragment, 1001).is_some());
        assert!(banner(Kind::Fragment, 1000).is_none());
        assert!(banner(Kind::Thread, 5000).is_none());
    }

    #[test]
    fn the_count_in_words() {
        assert_eq!(
            counter_words(Kind::Fragment, 214),
            "214 of 1,000 characters"
        );
        assert_eq!(
            counter_words(Kind::Fragment, 1204),
            "1,204 of 1,000 characters, 204 over"
        );
        assert_eq!(
            counter_words(Kind::Thread, 12345),
            "12,345 characters, no limit"
        );
        assert_eq!(counter_words(Kind::Thread, 1), "1 character, no limit");
    }

    #[test]
    fn thousands() {
        assert_eq!(group_thousands(0), "0");
        assert_eq!(group_thousands(999), "999");
        assert_eq!(group_thousands(1000), "1,000");
        assert_eq!(group_thousands(1234567), "1,234,567");
    }

    #[test]
    fn version_and_sync_labels() {
        let mut it = item("a", "x");
        assert_eq!(version_label(&it), "draft");
        it.status = Status::Public;
        it.version = 3;
        assert_eq!(version_label(&it), "public v3");
        it.dirty = true;
        assert_eq!(version_label(&it), "public v3 · unpublished edits");
        assert_eq!(pill(&it), ("v3".into(), true));

        assert_eq!(sync_label(SyncStatus::Synced, false).0, "synced");
        assert_eq!(sync_label(SyncStatus::Saving, false).1, SyncDot::Amber);
        assert_eq!(
            sync_label(SyncStatus::Offline { pending: 1 }, false).0,
            "offline · 1 change waiting"
        );
        assert_eq!(
            sync_label(SyncStatus::Offline { pending: 2 }, false).0,
            "offline · 2 changes waiting"
        );
        // A 5xx is quiet (grey), not a red error (issue #71).
        assert_eq!(
            sync_label(
                SyncStatus::Unavailable {
                    pending: 0,
                    quota: false
                },
                false
            ),
            ("blyg unavailable · retrying later".into(), SyncDot::Grey)
        );
        assert_eq!(
            sync_label(
                SyncStatus::Unavailable {
                    pending: 2,
                    quota: true
                },
                false
            )
            .0,
            "blyg over its daily database limit · 2 changes waiting"
        );
        assert_eq!(sync_label(SyncStatus::Synced, true).1, SyncDot::Busy);
        assert_eq!(
            sync_label(SyncStatus::Syncing, false),
            ("syncing…".into(), SyncDot::Busy)
        );
    }

    #[test]
    fn urls_titles_and_hosts() {
        let base = Some("https://blyg.example.com/");
        assert_eq!(
            absolute_url("media/a.png", base).as_deref(),
            Some("https://blyg.example.com/media/a.png")
        );
        assert_eq!(
            absolute_url("/media/a.png", base).as_deref(),
            Some("https://blyg.example.com/media/a.png")
        );
        assert_eq!(
            absolute_url("https://cdn.example.org/x.jpg", None).as_deref(),
            Some("https://cdn.example.org/x.jpg")
        );
        assert_eq!(absolute_url("media/a.png", None), None);

        assert_eq!(
            window_title(Some("https://Blyg.Example.com:8443/sub/")),
            "Burrow — blyg.example.com"
        );
        assert_eq!(
            window_title(Some("http://127.0.0.1:8787")),
            "Burrow — 127.0.0.1"
        );
        assert_eq!(window_title(None), "Burrow");
        assert_eq!(window_title(Some("not a url")), "Burrow");
    }

    #[test]
    fn publish_rules() {
        let mut it = item("a", "A lighthouse keeper's log is mostly weather");
        assert_eq!(
            publish_decision(&it),
            PublishDecision::Sheet {
                title: "A lighthouse keeper's log is mostly weather".into(),
                next_version: 1
            }
        );
        it.content_md = "x".repeat(1001);
        assert_eq!(publish_decision(&it), PublishDecision::Shake);
        it.kind = Kind::Thread;
        assert!(matches!(
            publish_decision(&it),
            PublishDecision::Sheet { .. }
        ));
        it.status = Status::Public;
        it.version = 2;
        assert_eq!(publish_decision(&it), PublishDecision::AlreadyPublished(2));
        it.dirty = true;
        assert!(matches!(
            publish_decision(&it),
            PublishDecision::Sheet {
                next_version: 3,
                ..
            }
        ));
        it.content_md = "   ".into();
        assert_eq!(publish_decision(&it), PublishDecision::Empty);
    }

    #[test]
    fn permalink_shortening() {
        assert_eq!(
            short_permalink("https://blyg.example.com/f/01J9QK3ABCDEF"),
            "blyg.example.com/f/01J9…"
        );
    }

    #[test]
    fn highlights_case_insensitive_and_unicode_safe() {
        assert_eq!(
            highlight_ranges("Band on Harbour Road", "harb"),
            vec![8..12]
        );
        assert_eq!(highlight_ranges("aAa", "a"), vec![0..1, 1..2, 2..3]);
        assert_eq!(highlight_ranges("Café café", "CAFÉ"), vec![0..5, 6..11]);
        assert!(highlight_ranges("abc", "  ").is_empty());
        assert!(highlight_ranges("abc", "abcd").is_empty());
        // Every range must be on char boundaries.
        let t = "Ünïcödé ünï";
        for r in highlight_ranges(t, "ünï") {
            assert!(t.is_char_boundary(r.start) && t.is_char_boundary(r.end));
        }
    }

    #[test]
    fn relative_times() {
        use chrono::{Duration, Utc};
        let now = Utc::now();
        let ago = |d: Duration| (now - d).to_rfc3339();
        assert_eq!(relative_time(&ago(Duration::seconds(10)), now), "now");
        assert_eq!(relative_time(&ago(Duration::minutes(2)), now), "2m");
        assert_eq!(relative_time(&ago(Duration::hours(3)), now), "3h");
        assert!(!relative_time(&ago(Duration::days(40)), now).is_empty());
        assert_eq!(relative_time("garbage", now), "");
    }

    #[test]
    fn placeholder_insert_and_replace() {
        let (t, r) = insert_placeholder("Band on Harbour Road.", 21);
        assert_eq!(t, "Band on Harbour Road.\n\n![uploading…]()\n\n");
        assert_eq!(&t[r.clone()], PLACEHOLDER);
        let (t2, _) = insert_placeholder("one two", 3);
        assert_eq!(t2, "one\n\n![uploading…]()\n\ntwo");
        let (t3, _) = insert_placeholder("", 0);
        assert_eq!(t3, "![uploading…]()\n\n");
        let done = replace_placeholder(&t2, "media/01J9R7W.webp").unwrap();
        assert_eq!(done, "one\n\n![](media/01J9R7W.webp)\n\ntwo");
        assert!(replace_placeholder("nothing here", "x").is_none());
        // cursor mid-codepoint is clamped
        let (t4, _) = insert_placeholder("é", 1);
        assert!(t4.starts_with("![uploading"));
    }

    #[test]
    fn splice_minimal() {
        assert_eq!(splice("abc", "abXc"), (2..2, "X"));
        assert_eq!(splice("hello world", "hello"), (5..11, ""));
        assert_eq!(splice("same", "same"), (4..4, ""));
        assert_eq!(splice("aaa", "aaaa"), (3..3, "a"));
        let (r, ins) = splice("é", "è");
        assert_eq!((r, ins), (0..2, "è"));
        let old = "one\n\n![uploading…]()\n\ntwo";
        let new = replace_placeholder(old, "media/x.png").unwrap();
        let (r, ins) = splice(old, &new);
        let mut rebuilt = old.to_string();
        rebuilt.replace_range(r, ins);
        assert_eq!(rebuilt, new);
    }

    #[test]
    fn cursor_shifting() {
        assert_eq!(shift_cursor(2, &(5..7), 10), 2);
        assert_eq!(shift_cursor(9, &(5..7), 10), 17);
        assert_eq!(shift_cursor(6, &(5..7), 10), 15);
        assert_eq!(
            remove_placeholder("a\n\n![uploading…]()\n\nb").unwrap(),
            "a\n\nb"
        );
    }

    #[test]
    fn mime_types() {
        use std::path::Path;
        assert_eq!(mime_for_path(Path::new("a/b.PNG")), Some("image/png"));
        assert_eq!(mime_for_path(Path::new("x.jpeg")), Some("image/jpeg"));
        assert_eq!(mime_for_path(Path::new("x.txt")), None);
    }

    #[test]
    fn word_diff_marks_changes() {
        let (mine, theirs) = word_diff(
            "Notes on The Field Guide to Small Gardens (A. Gardener)",
            "Notes on Field Guide to Small Gardens, part 1",
        );
        let ins_mine: String = mine
            .iter()
            .filter(|(op, _)| *op == DiffOp::Insert)
            .map(|(_, s)| s.as_str())
            .collect();
        assert!(ins_mine.contains("(A."));
        assert!(ins_mine.contains("The"));
        let del_theirs: String = theirs
            .iter()
            .filter(|(op, _)| *op == DiffOp::Delete)
            .map(|(_, s)| s.as_str())
            .collect();
        assert!(del_theirs.contains("The"));
        let ins_theirs: String = theirs
            .iter()
            .filter(|(op, _)| *op == DiffOp::Insert)
            .map(|(_, s)| s.as_str())
            .collect();
        assert_eq!(ins_theirs, ", part 1", "{theirs:?}");
        // Reassembling each side's non-deleted tokens gives back the text.
        let rebuilt: String = theirs
            .iter()
            .filter(|(op, _)| *op != DiffOp::Delete)
            .map(|(_, s)| s.as_str())
            .collect();
        assert_eq!(rebuilt, "Notes on Field Guide to Small Gardens, part 1");
        let rebuilt_mine: String = mine.iter().map(|(_, s)| s.as_str()).collect();
        assert_eq!(
            rebuilt_mine,
            "Notes on The Field Guide to Small Gardens (A. Gardener)"
        );
    }

    #[test]
    fn capture_counter_text() {
        assert_eq!(capture_counter(0).0, "fragment · 0 / 1000");
        assert_eq!(capture_counter(1200).1, Level::Over);
    }
}
