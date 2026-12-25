//! Local SQLite store (WAL, FTS5 trigram). The UI reads only from here.
//!
//! One connection behind a mutex: every method is a short transaction, and no
//! method ever holds the lock across network I/O.
//!
//! The outbox is an ordered op log (`create`, `save`, `recreate`, plus
//! `delete_remote` to retire a recreated draft, and `read` for read-state
//! sync, see `read_sync`). Edit ops carry no
//! content: the content pushed is the item's working copy *at push time*, which
//! is what makes coalescing trivial (50 keystrokes = one pending `save` whose
//! `not_before` keeps moving).

mod background; // --- background ---
mod browse; // --- browse ---
mod contacts; // --- contacts ---
mod folders; // --- reader folders ---
mod fts; // text-index upkeep
pub use fts::FtsUpkeep;
mod hoppers; // --- hoppers ---
mod in_response_to; // --- in response to --- (studio 0.79)
pub use hoppers::{FetchedHopper, HOPPERS_KNOWN, HopperOp, hopper_key};
mod lineage; // --- lineage counts ---
mod nearby; // --- nearby ---
pub use lineage::Served as LineageServed;
mod loose; // --- loose ends ---
mod pick;
mod private; // --- private items ---
mod provenance;
mod shelf; // --- shelf ---
pub use shelf::{SHELF_OP_KEY, ShelfRow};
mod syndication; // --- syndication ---
pub use syndication::ReadingSyndication;
mod signals; // issue #71: thumbs without a reading walk
mod trails; // --- trails ---
mod trash; // --- trash --- the unsubscribe trash (studio 0.78)
pub use provenance::Tracked;
mod read_sync;
mod reading;
mod remote;
mod schema;
// Counting work, for tests that guard an algorithm: only in blyg-core's
// own tests and under the `test-support` feature (dev-dependencies only).
#[cfg(any(test, feature = "test-support"))]
mod work;
#[cfg(any(test, feature = "test-support"))]
pub use work::Work;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::api::wire::{WireItem, kind_str, parse_kind, parse_status, status_str};
use crate::api::{Held, Prune};
use crate::backend::{CoreError, Result};
use crate::model::*;
use crate::util::{lower_contains, new_local_id, now_iso, now_ms};

impl From<rusqlite::Error> for CoreError {
    fn from(e: rusqlite::Error) -> Self {
        CoreError::Storage(e.to_string())
    }
}

/// What the WAL is truncated to after a checkpoint (`journal_size_limit`).
const WAL_LIMIT: i64 = 16 * 1024 * 1024;

/// The `items()` snapshot: every post in list order, the stamp it was
/// read at, and each row id's place in it (for `Store::fts_in`).
#[derive(Clone)]
struct Snapshot {
    stamp: u64,
    items: Arc<Vec<Item>>,
    at: Arc<HashMap<i64, usize>>,
}

pub struct Store {
    conn: Mutex<Connection>,
    /// A second, read-only connection to the same file (WAL: its reads
    /// never wait for a write, and see every commit made before they
    /// start), for the reads of your own posts the UI makes: the list,
    /// search, one item, the picker, the sync status. A pull's long merge
    /// holds `conn`, not this. `None` for an in-memory database, which
    /// can't be shared: everything uses `conn`.
    read: Option<Mutex<Connection>>,
    /// `items()` snapshot, stamped (`Store::stamp`) when it was built: any
    /// commit since invalidates it.
    items_cache: Mutex<Option<Snapshot>>,
    /// `public_origin()`, stamped the same way.
    origin_cache: Mutex<Option<(u64, Option<String>)>>,
    /// The reading rows, parsed, patched row by row as they're written
    /// (`reading::Cache`): parsing every post's JSON on each read cost a
    /// quarter of a second at a few thousand posts.
    reading_cache: Mutex<reading::Cache>,
    /// The `reading` rowids written since the cache last looked, from the
    /// connection's update hook.
    reading_dirty: Arc<Mutex<reading::Dirty>>,
    /// Whether the blyg's lists may remove what's held here ([`Lists`]).
    /// Every removal on a list's word asks it: `merge_all`,
    /// `prune_reading`, `replace_thumbs`, `replace_hoppers`,
    /// `reconcile_read_state`'s clears and `merge_reading_page`'s re-keys.
    lists: Mutex<Lists>,
}

/// --- newer contract --- What the blyg's contract lets its lists remove
/// here, as sync last checked it (`Engine::check_server`,
/// `Engine::recheck_contract`).
#[derive(Debug, Clone, Copy, Default)]
struct Lists {
    /// `None`: not checked yet this session (nothing is removed, and it
    /// isn't a newer contract either). `Some(Withheld)`: a newer contract.
    checked: Option<Prune>,
    /// The check was made this pull. A removal on an older check is held
    /// back (`held_back`) until sync reads the contract again: a studio
    /// upgraded since would otherwise prune on its word.
    fresh: bool,
    /// A removal was held back for a stale check since sync last asked.
    held_back: bool,
}

/// May a list's word remove something now ([`Store::lists_prune_now`])?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Removal {
    Now,
    /// Allowed as of an earlier pull: held back, and noted for sync to read
    /// the contract again (`Store::take_held_back`).
    Recheck,
    Never,
}

impl Removal {
    /// Whether to remove the one thing at hand. Asked only where something
    /// would go, so a held-back note means a list really dropped something.
    pub(crate) fn may(self, store: &Store) -> bool {
        match self {
            Removal::Now => true,
            Removal::Recheck => {
                store.lists().held_back = true;
                false
            }
            Removal::Never => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpKind {
    Create,
    Save,
    /// Pre-publish kind change of a draft that already exists server-side
    /// (`PATCH {content_md, kind}`; the name predates studio 0.9, when it
    /// meant a new draft plus retiring the old one).
    Recreate,
    /// Delete a server draft; payload = server id. Ops queued by older
    /// builds for retired drafts still run.
    DeleteRemote,
    /// Send a reading row's read state (extension 5); payload = a `ReadMark`,
    /// `local_id` = `read_sync::read_key`, not an item.
    Read,
    /// Clear a reading row's read state (mark unread, upstream's
    /// `read_state_clear`); same key as `Read`, payload an `UnreadMark`.
    /// A row has at most one waiting `Read` or `Unread` op: the last action
    /// replaces the other (`read_sync::queue_read` / `queue_unread`).
    Unread,
    /// --- hoppers --- Put a post in a hopper or take it out; payload a
    /// `hoppers::HopperOp`, `local_id` = `hoppers::hopper_key`. One waits
    /// per (hopper, post): the last action replaces it.
    Hopper,
    /// --- syndication --- Write one post's copies-elsewhere list in place;
    /// payload a `syndication::SyndicationOp`, `local_id` =
    /// `syndication::op_key`. One waits per post: the last edit replaces it.
    Syndication,
    /// --- shelf sync --- Send the shelf (`PUT /api/shelf`, merged with
    /// the blyg's); `local_id` = `shelf::SHELF_OP_KEY`, payload `{}`. One
    /// waits at a time: it sends the shelf as it is when it runs.
    Shelf,
}

impl OpKind {
    fn as_str(self) -> &'static str {
        match self {
            OpKind::Create => "create",
            OpKind::Save => "save",
            OpKind::Recreate => "recreate",
            OpKind::DeleteRemote => "delete_remote",
            OpKind::Read => "read",
            OpKind::Unread => "unread",
            OpKind::Hopper => "hopper",
            OpKind::Syndication => "syndication", // --- syndication ---
            OpKind::Shelf => "shelf",             // --- shelf sync ---
        }
    }
    fn parse(s: &str) -> OpKind {
        match s {
            "create" => OpKind::Create,
            "recreate" => OpKind::Recreate,
            "delete_remote" => OpKind::DeleteRemote,
            "read" => OpKind::Read,
            "unread" => OpKind::Unread,
            "hopper" => OpKind::Hopper,
            "syndication" => OpKind::Syndication, // --- syndication ---
            "shelf" => OpKind::Shelf,             // --- shelf sync ---
            _ => OpKind::Save,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Op {
    pub seq: i64,
    pub local_id: LocalId,
    pub kind: OpKind,
    pub not_before: i64,
    pub in_flight: bool,
    pub payload: String,
}

/// An item plus the sync bookkeeping the worker needs.
#[derive(Debug, Clone)]
pub struct SyncRow {
    pub item: Item,
    /// --- private items --- `items.status` as the blyg wrote it, `private`
    /// included. `item.status` cannot say that (a private item parses as
    /// [`Status::Draft`]), so comparing the parsed one against a served
    /// `private` would call the item changed on every pull. Compared here,
    /// never shown: what a surface asks is `Store::private_state`.
    pub served_status: String,
    pub server_kind: Option<Kind>,
    pub base_content: Option<String>,
    pub theirs: Option<String>,
}

/// (local_id, mine, theirs)
pub type ConflictInfo = (LocalId, String, String);

#[derive(Debug, Default)]
pub struct MergeOutcome {
    pub changed: bool,
    /// (local_id, mine, theirs) for items that just entered conflict.
    pub conflicts: Vec<ConflictInfo>,
}

const ITEM_COLS: &str = "local_id, server_id, kind, status, version, dirty, content_md, created, updated, \
     permalink, stub_of, forked_from, show_responses, conflict, \
     EXISTS(SELECT 1 FROM outbox o WHERE o.local_id = items.local_id AND o.op <> 'delete_remote'), \
     server_kind, base_content, theirs_content, responses_mode, highlight, highlight_mode, base_updated";

fn row_to_sync(r: &Row) -> rusqlite::Result<SyncRow> {
    let json_ref = |s: Option<String>| s.and_then(|s| serde_json::from_str::<RemoteRef>(&s).ok());
    let item = Item {
        local_id: LocalId(r.get(0)?),
        server_id: r.get::<_, Option<String>>(1)?.map(ServerId),
        kind: parse_kind(&r.get::<_, String>(2)?),
        status: parse_status(&r.get::<_, String>(3)?),
        version: r.get::<_, i64>(4)? as u32,
        dirty: r.get(5)?,
        content_md: r.get(6)?,
        created: r.get(7)?,
        updated: r.get(8)?,
        server_updated: r.get(21)?,
        permalink: r.get(9)?,
        stub_of: json_ref(r.get(10)?),
        forked_from: json_ref(r.get(11)?),
        show_responses: r.get(12)?,
        responses_mode: r
            .get::<_, Option<String>>(18)?
            .and_then(|m| ResponsesMode::parse(&m)),
        conflict: r.get(13)?,
        pending_sync: r.get(14)?,
        highlight: r.get(19)?,
        highlight_mode: r
            .get::<_, Option<String>>(20)?
            .and_then(|m| ResponsesMode::parse(&m)),
    };
    Ok(SyncRow {
        item,
        served_status: r.get(3)?,
        server_kind: r.get::<_, Option<String>>(15)?.map(|k| parse_kind(&k)),
        base_content: r.get(16)?,
        theirs: r.get(17)?,
    })
}

fn row_to_item(r: &Row) -> rusqlite::Result<Item> {
    row_to_sync(r).map(|s| s.item)
}

fn get_row(tx: &Connection, id: &LocalId) -> rusqlite::Result<Option<SyncRow>> {
    tx.prepare_cached(&format!(
        "SELECT {ITEM_COLS} FROM items WHERE local_id = ?1"
    ))?
    .query_row([&id.0], row_to_sync)
    .optional()
}

fn has_ops(tx: &Connection, id: &LocalId) -> rusqlite::Result<bool> {
    tx.prepare_cached(
        "SELECT EXISTS(SELECT 1 FROM outbox WHERE local_id = ?1 AND op <> 'delete_remote')",
    )?
    .query_row([&id.0], |r| r.get(0))
}

fn raw_json(v: &Option<serde_json::Value>) -> Option<String> {
    v.as_ref().filter(|v| !v.is_null()).map(|v| v.to_string())
}

/// A revision to store: 0 (not reported) is NULL, read again later.
fn nonzero(revision: u64) -> Option<i64> {
    (revision > 0).then_some(revision as i64)
}

fn max_str(a: &str, b: &str) -> String {
    if a >= b { a.to_string() } else { b.to_string() }
}

/// `item` as `Store::save` of `content` leaves it (its working copy; the
/// outbox and provenance aside): the text, a newer `updated`, and, unless
/// it's a scratch note, unpublished edits waiting to sync. Unchanged when
/// the text is.
pub fn saved_locally(item: &Item, content: &str) -> Item {
    let content = &*crate::text::for_save(content);
    let mut it = item.clone();
    if item.content_md == content {
        return it;
    }
    it.content_md = content.to_string();
    it.updated = max_str(&now_iso(), &item.updated);
    if item.status != Status::Scratch {
        it.dirty = true;
        it.pending_sync = true;
    }
    it
}

impl Store {
    pub fn open(path: &Path) -> Result<Store> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| CoreError::Storage(e.to_string()))?;
        }
        let mut store = Self::init(Connection::open(path)?)?;
        let read = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
                | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX
                | rusqlite::OpenFlags::SQLITE_OPEN_URI,
        )?;
        read.busy_timeout(std::time::Duration::from_secs(5))?;
        read.set_prepared_statement_cache_capacity(64);
        store.read = Some(Mutex::new(read));
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Store> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Store> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        // A big write (a blyg importing its archive) grows the WAL, and a
        // WAL never shrinks by itself: cut it back to this whenever a
        // checkpoint has emptied it.
        conn.pragma_update(None, "journal_size_limit", WAL_LIMIT)?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        // Room for every statement a pull repeats per row (the default 16
        // evicts some of them on each row).
        conn.set_prepared_statement_cache_capacity(64);
        // Purged content (withdrawn posts, dropped snapshots) is overwritten
        // on disk, not just unlinked: "local hoarding past withdrawal is
        // nonconforming" (spec §13.4).
        conn.pragma_update(None, "secure_delete", "ON")?;
        if schema::migrate(&mut conn)? {
            reading::backfill_sort_at(&mut conn)?;
            reading::backfill_refs(&mut conn)?;
            // Don't leave pre-migration pages sitting in the WAL.
            conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        }
        // Anything marked in flight belonged to a previous process that died mid-push.
        conn.execute("UPDATE outbox SET in_flight = 0", [])?;
        // Text the last session left unindexed (`flush_fts`).
        flush_fts(&mut conn)?;
        let reading_dirty = Arc::new(Mutex::new(reading::Dirty::All));
        let dirty = reading_dirty.clone();
        conn.update_hook(Some(
            move |_: rusqlite::hooks::Action, _: &str, table: &str, rowid: i64| {
                if table == "reading" {
                    dirty.lock().unwrap_or_else(|p| p.into_inner()).mark(rowid);
                }
            },
        ))?;
        Ok(Store {
            read: None,
            items_cache: Mutex::new(None),
            origin_cache: Mutex::new(None),
            reading_cache: Mutex::new(reading::Cache::default()),
            reading_dirty,
            // Nothing is removed on a list's word before the contract is known.
            lists: Mutex::new(Lists::default()),
            conn: Mutex::new(conn),
        })
    }

    fn lists(&self) -> MutexGuard<'_, Lists> {
        self.lists.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Whether the blyg's lists may remove what's held here, as last
    /// checked, and when they may not, why ([`Held`]).
    pub fn lists_prune(&self) -> Prune {
        self.lists()
            .checked
            .unwrap_or(Prune::Withheld(Held::Unchecked))
    }

    /// Why the blyg's lists may remove nothing held here, as last checked
    /// (`None`: they may). What a surface reads to say the true thing: the
    /// two reasons want different words, and only one of them is mended by
    /// updating Burrow.
    pub fn lists_held(&self) -> Option<Held> {
        match self.lists_prune() {
            Prune::Allowed => None,
            Prune::Withheld(why) => Some(why),
        }
    }

    /// What the blyg's contract lets its lists remove (sync's contract
    /// check, made just now).
    pub fn set_lists_prune(&self, prune: Prune) {
        let mut l = self.lists();
        l.checked = Some(prune);
        l.fresh = true;
    }

    /// The contract is no longer known (it proved too old): nothing is
    /// removed, and it isn't called newer either.
    pub fn forget_contract(&self) {
        *self.lists() = Lists::default();
    }

    /// Whether sync checked the contract this session (and it wasn't too
    /// old).
    pub fn contract_known(&self) -> bool {
        self.lists().checked.is_some()
    }

    /// Whether a check found a contract newer than this Burrow knows (not
    /// merely none made yet, and not a sign-in that can't see every item).
    ///
    /// Not "prunes are withheld": that was the same thing until contract
    /// 7.0.0 gave withholding a second reason ([`Held::HiddenItems`]), and
    /// reading it as this one told the owner to update Burrow when what
    /// they needed was to grant their sign-in a scope.
    pub fn newer_contract(&self) -> bool {
        self.lists_held() == Some(Held::NewerContract)
    }

    /// A new pull: the last check is from before it. A removal it would
    /// allow is held back until sync reads the contract again.
    pub fn contract_stale(&self) {
        self.lists().fresh = false;
    }

    /// Whether a removal was held back for a stale check since last asked.
    pub fn take_held_back(&self) -> bool {
        std::mem::take(&mut self.lists().held_back)
    }

    /// May a list's word remove something now?
    pub(crate) fn lists_prune_now(&self) -> Removal {
        match *self.lists() {
            Lists {
                checked: Some(Prune::Allowed),
                fresh: true,
                ..
            } => Removal::Now,
            Lists {
                checked: Some(Prune::Allowed),
                ..
            } => Removal::Recheck,
            _ => Removal::Never,
        }
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The read-only connection (`conn` for an in-memory database). Never
    /// for a read that must see a write still in progress.
    fn rconn(&self) -> MutexGuard<'_, Connection> {
        match &self.read {
            Some(r) => r.lock().unwrap_or_else(|p| p.into_inner()),
            None => self.conn(),
        }
    }

    /// Changes whenever anything is committed: on the read-only connection
    /// its `data_version` (every commit is another connection's), on the
    /// only connection its `total_changes`. `c` is `rconn()`.
    fn stamp(&self, c: &Connection) -> u64 {
        if self.read.is_some() {
            c.query_row("PRAGMA data_version", [], |r| r.get::<_, i64>(0))
                .map(|v| v as u64)
                // Unreadable: never matches a cached stamp.
                .unwrap_or(u64::MAX)
        } else {
            c.total_changes()
        }
    }

    /// Re-index the items whose text changed since they were last indexed
    /// (`items_fts_stale`, schema v18). Searches are right without it (they
    /// check those rows' text directly); this keeps that set small. Called
    /// after a typing pause and after a pull.
    pub fn flush_fts(&self) -> Result<()> {
        flush_fts(&mut self.conn())?;
        Ok(())
    }

    pub fn schema_version(&self) -> Result<usize> {
        let v: i64 = self
            .conn()
            .query_row("PRAGMA user_version", [], |r| r.get(0))?;
        debug_assert!(v as usize <= schema::latest());
        Ok(v as usize)
    }

    // ---------------------------------------------------------------- reads

    pub fn items(&self) -> Vec<Item> {
        self.try_items().unwrap_or_default()
    }

    fn try_items(&self) -> Result<Vec<Item>> {
        Ok(self.items_snapshot()?.to_vec())
    }

    fn items_snapshot(&self) -> Result<Arc<Vec<Item>>> {
        Ok(self.snapshot()?.items)
    }

    /// Your posts in list order, read once per stamp (`Store::stamp`) and
    /// shared, with where each row id sits in them.
    fn snapshot(&self) -> Result<Snapshot> {
        let c = self.rconn();
        let stamp = self.stamp(&c);
        let mut cache = self.items_cache.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(s) = cache.as_ref()
            && s.stamp == stamp
        {
            return Ok(s.clone());
        }
        let mut st = c.prepare_cached(&format!(
            "SELECT {ITEM_COLS}, rid FROM items ORDER BY updated DESC, rid DESC"
        ))?;
        let mut rids = HashMap::new();
        let mut v = st
            .query_map([], |r| Ok((row_to_item(r)?, r.get::<_, i64>(22)?)))?
            .map(|r| {
                r.map(|(item, rid)| {
                    rids.insert(item.local_id.clone(), rid);
                    item
                })
            })
            .collect::<rusqlite::Result<Vec<_>>>()?;
        // The list's order is `crate::order`'s (dates as instants, then the
        // server id); `rid DESC` only settles posts it can't tell apart.
        crate::order::sort_own(&mut v);
        let at = v
            .iter()
            .enumerate()
            .filter_map(|(i, item)| Some((*rids.get(&item.local_id)?, i)))
            .collect();
        let s = Snapshot {
            stamp,
            items: Arc::new(v),
            at: Arc::new(at),
        };
        *cache = Some(s.clone());
        Ok(s)
    }

    /// Case-insensitive substring match over content, in the list's order
    /// (`crate::order`).
    /// Three or more chars uses the FTS5 trigram index; shorter queries (which trigrams
    /// can't index) scan in Rust, as do rows whose text changed since they
    /// were indexed (`flush_fts`).
    pub fn search(&self, query: &str) -> Vec<Item> {
        let q = query.trim();
        if q.is_empty() {
            return self.items();
        }
        if q.chars().count() < 3 {
            let needle = q.to_lowercase();
            let all = self.items_snapshot().unwrap_or_default();
            return all
                .iter()
                .filter(|i| lower_contains(&i.content_md, &needle))
                .cloned()
                .collect();
        }
        self.try_fts(q).unwrap_or_default()
    }

    /// The trigram search: against the snapshot when it's current, else
    /// reading the matching rows (reading every post to make a snapshot
    /// would cost more than the search).
    fn try_fts(&self, q: &str) -> Result<Vec<Item>> {
        match self.current_snapshot() {
            Some(snap) => self.fts_in(q, &snap),
            None => self.fts_rows(q),
        }
    }

    /// The snapshot, if one was read at the current stamp.
    fn current_snapshot(&self) -> Option<Snapshot> {
        let c = self.rconn();
        let stamp = self.stamp(&c);
        let cache = self.items_cache.lock().unwrap_or_else(|p| p.into_inner());
        cache.as_ref().filter(|s| s.stamp == stamp).cloned()
    }

    /// The trigram search, as row ids resolved against `snap` (which
    /// holds every post, in list order): only the ids are read, not each
    /// match's columns. The hits come out in `snap`'s order, which is what
    /// sorting the matching rows themselves gives (`snap` is that sort of
    /// all of them, and `sort_own` is stable over the same SQL order).
    ///
    /// `snap` must be the store as the query sees it. When it isn't (a
    /// commit came between them, so the stamp differs, or an id isn't in
    /// it), nothing is dropped: the search reads the matching rows
    /// themselves instead (`fts_rows`).
    fn fts_in(&self, q: &str, snap: &Snapshot) -> Result<Vec<Item>> {
        let phrase = format!("\"{}\"", q.replace('"', "\"\""));
        let needle = q.to_lowercase();
        let c = self.rconn();
        let mut hits = Vec::new();
        let mut whole = true;
        {
            let mut st = c.prepare_cached(
                "SELECT rowid, rowid IN (SELECT rid FROM items_fts_stale) FROM items_fts \
                 WHERE items_fts MATCH ?1",
            )?;
            for r in st.query_map([&phrase], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, bool>(1)?))
            })? {
                let (rid, stale) = r?;
                // A stale row is decided below, by what it says now.
                if stale {
                    continue;
                }
                match snap.at.get(&rid) {
                    Some(&i) => hits.push(i),
                    None => whole = false,
                }
            }
            let mut st = c.prepare_cached("SELECT rid FROM items_fts_stale")?;
            for r in st.query_map([], |r| r.get::<_, i64>(0))? {
                let rid = r?;
                match snap.at.get(&rid) {
                    // Indexed under its old text: what it says now decides.
                    Some(&i) if lower_contains(&snap.items[i].content_md, &needle) => hits.push(i),
                    Some(_) => {}
                    None => whole = false,
                }
            }
        }
        if !whole || self.stamp(&c) != snap.stamp {
            drop(c);
            return self.fts_rows(q);
        }
        hits.sort_unstable();
        hits.dedup();
        Ok(hits.into_iter().map(|i| snap.items[i].clone()).collect())
    }

    /// The trigram search reading each matching row (`fts_in` when its
    /// snapshot doesn't match the store).
    fn fts_rows(&self, q: &str) -> Result<Vec<Item>> {
        let phrase = format!("\"{}\"", q.replace('"', "\"\""));
        let needle = q.to_lowercase();
        let c = self.rconn();
        let mut st = c.prepare_cached(&format!(
            "SELECT {ITEM_COLS}, rid IN (SELECT rid FROM items_fts_stale) FROM items WHERE rid IN \
             (SELECT rowid FROM items_fts WHERE items_fts MATCH ?1) \
             OR rid IN (SELECT rid FROM items_fts_stale) ORDER BY updated DESC, rid DESC"
        ))?;
        let mut v = st
            .query_map([phrase], |r| Ok((row_to_item(r)?, r.get::<_, bool>(22)?)))?
            .filter(|r| match r {
                // Indexed under its old text: what it says now decides.
                Ok((item, true)) => lower_contains(&item.content_md, &needle),
                _ => true,
            })
            .map(|r| r.map(|(item, _)| item))
            .collect::<rusqlite::Result<Vec<_>>>()?;
        crate::order::sort_own(&mut v);
        Ok(v)
    }

    pub fn item(&self, id: &LocalId) -> Option<Item> {
        self.row(id).map(|r| r.item)
    }

    pub fn row(&self, id: &LocalId) -> Option<SyncRow> {
        get_row(&self.rconn(), id).ok().flatten()
    }

    pub fn local_id_for_server(&self, sid: &str) -> Option<LocalId> {
        self.rconn()
            .query_row(
                "SELECT local_id FROM items WHERE server_id = ?1",
                [sid],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten()
            .map(LocalId)
    }

    // ------------------------------------------------------- local mutations

    pub fn create_draft(&self, kind: Kind, content: &str, debounce_ms: i64) -> Result<LocalId> {
        let content = &*crate::text::for_save(content);
        let id = new_local_id();
        let now = now_iso();
        let mut c = self.conn();
        let tx = c.transaction()?;
        tx.execute(
            "INSERT INTO items (local_id, kind, status, version, dirty, content_md, created, updated) \
             VALUES (?1, ?2, 'draft', 0, 1, ?3, ?4, ?4)",
            params![id.0, kind_str(kind), content, now],
        )?;
        enqueue(&tx, &id, OpKind::Create, now_ms() + debounce_ms)?;
        tx.commit()?;
        Ok(id)
    }

    /// A local-only scratch note: no outbox op, now or ever (until `promote_scratch`).
    pub fn create_scratch(&self, kind: Kind, content: &str) -> Result<LocalId> {
        let content = &*crate::text::for_save(content);
        let id = new_local_id();
        let now = now_iso();
        self.conn().execute(
            "INSERT INTO items (local_id, kind, status, version, dirty, content_md, created, updated) \
             VALUES (?1, ?2, 'scratch', 0, 1, ?3, ?4, ?4)",
            params![id.0, kind_str(kind), content, now],
        )?;
        Ok(id)
    }

    /// Scratch → draft with `kind`, keeping the local id, and queue its
    /// `create` (due now). `false` when the item isn't scratch (nothing done).
    pub fn promote_scratch(&self, id: &LocalId, kind: Kind) -> Result<bool> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        let row = get_row(&tx, id)?.ok_or(CoreError::NotFound)?;
        if row.item.status != Status::Scratch {
            return Ok(false);
        }
        tx.execute(
            "UPDATE items SET status = 'draft', kind = ?2, updated = ?3 WHERE local_id = ?1",
            params![id.0, kind_str(kind), max_str(&now_iso(), &row.item.updated)],
        )?;
        enqueue(&tx, id, OpKind::Create, now_ms())?;
        tx.commit()?;
        Ok(true)
    }

    /// Swap uploaded local images into the working copy (`blyg-local:<name>`
    /// → its blyg URL, `crate::scratch_media::rewrite`). Queues nothing: it
    /// runs just before the text is pushed (promotion, or the outbox op that
    /// is about to send it). `false` when nothing changed.
    pub(crate) fn rewrite_media(
        &self,
        id: &LocalId,
        uploaded: &[(String, String)],
    ) -> Result<bool> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        let row = get_row(&tx, id)?.ok_or(CoreError::NotFound)?;
        let new = crate::scratch_media::rewrite(&row.item.content_md, uploaded);
        if new == row.item.content_md {
            return Ok(false);
        }
        provenance::follow_tx(&tx, id, &new)?;
        tx.execute(
            "UPDATE items SET content_md = ?2, updated = ?3 WHERE local_id = ?1",
            params![id.0, new, max_str(&now_iso(), &row.item.updated)],
        )?;
        tx.commit()?;
        Ok(true)
    }

    /// A draft thread replying to `of` (`stub_of`); the outbox's create op
    /// sends the item's `stub_of` with `POST /api/items`.
    pub fn create_stub(&self, of: &RemoteRef, content: &str, debounce_ms: i64) -> Result<LocalId> {
        let content = &*crate::text::for_save(content);
        let id = new_local_id();
        let now = now_iso();
        let stub = serde_json::to_string(of).map_err(|e| CoreError::Storage(e.to_string()))?;
        let mut c = self.conn();
        let tx = c.transaction()?;
        tx.execute(
            "INSERT INTO items (local_id, kind, status, version, dirty, content_md, created, updated, stub_of) \
             VALUES (?1, 'thread', 'draft', 0, 1, ?2, ?3, ?3, ?4)",
            params![id.0, content, now, stub],
        )?;
        enqueue(&tx, &id, OpKind::Create, now_ms() + debounce_ms)?;
        tx.commit()?;
        Ok(id)
    }

    pub fn save(&self, id: &LocalId, content: &str, debounce_ms: i64) -> Result<()> {
        self.save_inner(id, content, None, debounce_ms)
    }

    /// `save`, but only when the working copy's `content_hash` is still
    /// `base_hash`: checked and written in one transaction under the
    /// connection lock, so no other save can slip in between. A mismatch is
    /// `Rejected{409}` (`backend::stale`) and changes nothing.
    pub fn save_if_base(
        &self,
        id: &LocalId,
        content: &str,
        base_hash: &str,
        debounce_ms: i64,
    ) -> Result<()> {
        self.save_checked(id, content, None, Some(base_hash), debounce_ms)
    }

    /// `save`, optionally replacing the tracked TK provenance (already
    /// validated against `content`). Without it, tracked provenance follows
    /// its scopes (`tk::remap`).
    pub(crate) fn save_inner(
        &self,
        id: &LocalId,
        content: &str,
        provenance: Option<&[Option<ScopeProvenance>]>,
        debounce_ms: i64,
    ) -> Result<()> {
        self.save_checked(id, content, provenance, None, debounce_ms)
    }

    fn save_checked(
        &self,
        id: &LocalId,
        content: &str,
        provenance: Option<&[Option<ScopeProvenance>]>,
        base_hash: Option<&str>,
        debounce_ms: i64,
    ) -> Result<()> {
        // The author's text as a publisher may send it (§5, decision #103):
        // no C0 controls but tab/LF/CR, no U+FFFE/U+FFFF, and NFC. Cleaned
        // here, so the store, the outbox and the server all hold one text.
        let content = &*crate::text::for_save(content);
        let mut c = self.conn();
        let tx = c.transaction()?;
        let row = get_row(&tx, id)?.ok_or(CoreError::NotFound)?;
        if let Some(base) = base_hash {
            let current = content_hash(&row.item.content_md);
            if current != base {
                return Err(crate::backend::stale(current));
            }
        }
        match provenance {
            Some(p) => provenance::set_tx(&tx, id, content, p)?,
            None if row.item.content_md == content => return Ok(()),
            None => provenance::follow_tx(&tx, id, content)?,
        }
        if row.item.status == Status::Scratch {
            // Local-only: the text changes here and goes nowhere.
            if row.item.content_md != content {
                tx.execute(
                    "UPDATE items SET content_md = ?2, updated = ?3 WHERE local_id = ?1",
                    params![id.0, content, max_str(&now_iso(), &row.item.updated)],
                )?;
            }
            tx.commit()?;
            return Ok(());
        }
        if row.item.content_md == content {
            // Provenance only: still needs a push.
            let due = now_ms() + debounce_ms;
            if !has_ops(&tx, id)? {
                let op = if row.item.server_id.is_some() {
                    OpKind::Save
                } else {
                    OpKind::Create
                };
                enqueue(&tx, id, op, due)?;
            }
            tx.commit()?;
            return Ok(());
        }
        tx.execute(
            "UPDATE items SET content_md = ?2, dirty = 1, updated = ?3 WHERE local_id = ?1",
            params![id.0, content, max_str(&now_iso(), &row.item.updated)],
        )?;
        let due = now_ms() + debounce_ms;
        // Coalesce into the newest not-yet-in-flight op for this item: all of
        // them push the working copy as it is when they run.
        let pending: Option<i64> = tx
            .query_row(
                "SELECT seq FROM outbox WHERE local_id = ?1 AND in_flight = 0 AND op <> 'delete_remote' ORDER BY seq DESC LIMIT 1",
                [&id.0],
                |r| r.get(0),
            )
            .optional()?;
        match pending {
            Some(seq) => {
                tx.execute(
                    "UPDATE outbox SET not_before = ?2 WHERE seq = ?1",
                    params![seq, due],
                )?;
            }
            None if row.item.server_id.is_none() && !has_ops(&tx, id)? => {
                // Never reached the server and nothing queued (e.g. lost server copy).
                enqueue(&tx, id, OpKind::Create, due)?;
            }
            None => enqueue(&tx, id, OpKind::Save, due)?,
        }
        tx.commit()?;
        Ok(())
    }

    /// Pre-publish fragment ⇄ thread.
    pub fn set_kind(&self, id: &LocalId, kind: Kind, debounce_ms: i64) -> Result<()> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        let row = get_row(&tx, id)?.ok_or(CoreError::NotFound)?;
        if row.item.kind == kind {
            return Ok(());
        }
        if row.item.status == Status::Scratch {
            tx.execute(
                "UPDATE items SET kind = ?2, updated = ?3 WHERE local_id = ?1",
                params![id.0, kind_str(kind), max_str(&now_iso(), &row.item.updated)],
            )?;
            tx.commit()?;
            return Ok(());
        }
        if row.item.version > 0 || row.item.status != Status::Draft {
            return Err(CoreError::Rejected {
                status: 409,
                message: "a published item's kind can't be changed".into(),
                details: vec![],
            });
        }
        tx.execute(
            "UPDATE items SET kind = ?2, updated = ?3 WHERE local_id = ?1",
            params![id.0, kind_str(kind), max_str(&now_iso(), &row.item.updated)],
        )?;
        let ops = ops_for(&tx, id)?;
        let pending_create = ops.iter().any(|o| o.kind == OpKind::Create && !o.in_flight);
        if !pending_create {
            // A recreate copies the current working copy, so pending saves are redundant.
            tx.execute(
                "DELETE FROM outbox WHERE local_id = ?1 AND op = 'save' AND in_flight = 0",
                [&id.0],
            )?;
            let due = now_ms() + debounce_ms;
            match ops
                .iter()
                .find(|o| o.kind == OpKind::Recreate && !o.in_flight)
            {
                Some(o) => {
                    tx.execute(
                        "UPDATE outbox SET not_before = ?2 WHERE seq = ?1",
                        params![o.seq, due],
                    )?;
                }
                None => enqueue(&tx, id, OpKind::Recreate, due)?,
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Insert an item that already exists server-side (fork, KeepBoth never uses this).
    pub fn insert_from_server(&self, w: &WireItem) -> Result<LocalId> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        let id = insert_wire(&tx, w)?;
        tx.commit()?;
        Ok(id)
    }

    pub fn delete_item(&self, id: &LocalId) -> Result<()> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        tx.execute(
            "DELETE FROM outbox WHERE local_id = ?1 AND op <> 'delete_remote'",
            [&id.0],
        )?;
        tx.execute("DELETE FROM versions WHERE local_id = ?1", [&id.0])?;
        tx.execute("DELETE FROM items WHERE local_id = ?1", [&id.0])?;
        tx.commit()?;
        Ok(())
    }

    // ---------------------------------------------------------------- outbox

    pub fn ops(&self) -> Result<Vec<Op>> {
        let c = self.conn();
        let mut st = c.prepare_cached(
            "SELECT seq, local_id, op, not_before, in_flight, payload FROM outbox ORDER BY seq",
        )?;
        let v = st
            .query_map([], op_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(v)
    }

    pub fn conflicted(&self) -> Result<HashSet<LocalId>> {
        let c = self.conn();
        let mut st = c.prepare_cached("SELECT local_id FROM items WHERE conflict = 1")?;
        let v = st
            .query_map([], |r| r.get::<_, String>(0).map(LocalId))?
            .collect::<rusqlite::Result<HashSet<_>>>()?;
        Ok(v)
    }

    pub fn pending_count(&self) -> usize {
        self.rconn()
            .query_row("SELECT COUNT(*) FROM outbox", [], |r| r.get::<_, i64>(0))
            .unwrap_or(0) as usize
    }

    /// Earliest `not_before` among ops whose item isn't in conflict. Walks
    /// the outbox in due order (`outbox_due`, v18) and stops at the first
    /// such op, rather than joining every op to its item.
    pub fn earliest_due(&self) -> Option<i64> {
        self.rconn()
            .prepare_cached(
                "SELECT o.not_before FROM outbox o WHERE NOT EXISTS \
                 (SELECT 1 FROM items i WHERE i.local_id = o.local_id AND i.conflict <> 0) \
                 ORDER BY o.not_before LIMIT 1",
            )
            .and_then(|mut st| st.query_row([], |r| r.get::<_, i64>(0)).optional())
            .ok()
            .flatten()
    }

    pub fn set_in_flight(&self, seq: i64, flag: bool) -> Result<()> {
        self.conn().execute(
            "UPDATE outbox SET in_flight = ?2, attempts = attempts + ?2 WHERE seq = ?1",
            params![seq, flag as i64],
        )?;
        Ok(())
    }

    pub fn drop_op(&self, seq: i64) -> Result<()> {
        self.conn()
            .execute("DELETE FROM outbox WHERE seq = ?1", [seq])?;
        Ok(())
    }

    /// `create` succeeded: `sid` now holds `sent` with `kind`, at `revision`.
    pub fn op_created(
        &self,
        seq: i64,
        id: &LocalId,
        sid: &str,
        sent: &str,
        kind: Kind,
        revision: u64,
    ) -> Result<()> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        tx.execute(
            "UPDATE items SET server_id = ?2, base_content = ?3, server_kind = ?4, revision = ?5 \
             WHERE local_id = ?1",
            params![id.0, sid, sent, kind_str(kind), nonzero(revision)],
        )?;
        tx.execute("DELETE FROM outbox WHERE seq = ?1", [seq])?;
        tx.commit()?;
        Ok(())
    }

    /// A `Recreate` landed: the server holds `sent` as `kind`, at `revision`.
    pub fn op_kind_saved(
        &self,
        seq: i64,
        id: &LocalId,
        sent: &str,
        kind: Kind,
        revision: u64,
    ) -> Result<()> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        tx.execute(
            "UPDATE items SET base_content = ?2, server_kind = ?3, revision = ?4 WHERE local_id = ?1",
            params![id.0, sent, kind_str(kind), nonzero(revision)],
        )?;
        tx.execute("DELETE FROM outbox WHERE seq = ?1", [seq])?;
        tx.commit()?;
        Ok(())
    }

    /// A `save` landed: the server holds `sent`, at `revision`.
    pub fn op_saved(&self, seq: i64, id: &LocalId, sent: &str, revision: u64) -> Result<()> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        tx.execute(
            "UPDATE items SET base_content = ?2, revision = ?3 WHERE local_id = ?1",
            params![id.0, sent, nonzero(revision)],
        )?;
        tx.execute("DELETE FROM outbox WHERE seq = ?1", [seq])?;
        tx.commit()?;
        Ok(())
    }

    /// The server no longer has this item (404 on PUT): it becomes a local-only
    /// draft again and the op turns into a `create`.
    pub fn op_lost_server(&self, seq: i64, id: &LocalId) -> Result<()> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        tx.execute(
            "UPDATE items SET server_id = NULL, server_kind = NULL, base_content = NULL, base_updated = NULL, \
             status = 'draft', version = 0, permalink = NULL, revision = NULL WHERE local_id = ?1",
            [&id.0],
        )?;
        tx.execute(
            "UPDATE outbox SET op = 'create', in_flight = 0 WHERE seq = ?1",
            [seq],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// The item's revision as the blyg last reported it with what this Mac
    /// holds (`None`: not known yet; read it before the next command).
    pub fn revision(&self, id: &LocalId) -> Option<u64> {
        self.conn()
            .query_row(
                "SELECT revision FROM items WHERE local_id = ?1",
                [&id.0],
                |r| r.get::<_, Option<i64>>(0),
            )
            .ok()
            .flatten()
            .map(|r| r as u64)
    }

    /// A command on the item landed and the blyg reported its new revision.
    /// Only after a command that leaves the text alone; a command that
    /// rewrites the text lets the merge store the revision (see
    /// `generate_on_blyg`).
    /// --- writing additions --- Clear Reply: the item replies to nothing.
    /// `dirty` is the blyg's word on its working copy after the change
    /// (`None`: not on the blyg yet, so its create sends no `stub_of`).
    pub fn clear_stub(&self, id: &LocalId, dirty: Option<bool>) -> Result<()> {
        self.conn().execute(
            "UPDATE items SET stub_of = NULL, dirty = COALESCE(?2, dirty) WHERE local_id = ?1",
            params![id.0, dirty],
        )?;
        Ok(())
    }

    pub fn set_revision(&self, id: &LocalId, revision: u64) -> Result<()> {
        self.conn().execute(
            "UPDATE items SET revision = ?2 WHERE local_id = ?1",
            params![id.0, nonzero(revision)],
        )?;
        Ok(())
    }

    /// --- studio 0.71 --- A keystroke landed while the blyg generated, and
    /// the writer merged it with the generated text: the blyg's text
    /// (`generated`) and the revision it answered with become the base, and
    /// the queued save carries `merged`, so it goes through at that revision
    /// with neither side lost. False, changing nothing, once the item is in
    /// conflict (the typed edit's push was refused first): the writer
    /// chooses there.
    pub fn keep_generated(
        &self,
        id: &LocalId,
        generated: &str,
        revision: u64,
        merged: &str,
    ) -> Result<bool> {
        let merged = &*crate::text::for_save(merged);
        let mut c = self.conn();
        let tx = c.transaction()?;
        let row = get_row(&tx, id)?.ok_or(CoreError::NotFound)?;
        if row.item.conflict {
            return Ok(false);
        }
        tx.execute(
            "UPDATE items SET base_content = ?2, revision = ?3 WHERE local_id = ?1",
            params![id.0, generated, nonzero(revision)],
        )?;
        if row.item.content_md != merged {
            provenance::follow_tx(&tx, id, merged)?;
            tx.execute(
                "UPDATE items SET content_md = ?2, dirty = 1, updated = ?3 WHERE local_id = ?1",
                params![id.0, merged, max_str(&now_iso(), &row.item.updated)],
            )?;
        }
        if merged != generated {
            Self::ensure_push(&tx, id, row.item.server_id.is_some())?;
            tx.execute(
                "UPDATE outbox SET not_before = ?2 WHERE local_id = ?1 AND in_flight = 0 AND op <> 'delete_remote'",
                params![id.0, now_ms()],
            )?;
        }
        tx.commit()?;
        Ok(true)
    }

    /// --- studio 0.71 --- After a generate on the blyg (`answer`: the text
    /// it answered with, when it said): an edit waiting for `id` was typed
    /// during the request (the generate needs a synced item), so hold its
    /// push until `until` (unix ms) for the writer's merge
    /// (`keep_generated`) to land first. Without one, the push goes when the
    /// hold ends, at the revision before the generate, and is refused and
    /// read again as a conflict. Nothing is held when the edit already reads
    /// as the answer. True when it held.
    pub fn hold_for_merge(&self, id: &LocalId, answer: Option<&str>, until: i64) -> Result<bool> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        let Some(row) = get_row(&tx, id)? else {
            return Ok(false);
        };
        if !has_ops(&tx, id)? || answer == Some(row.item.content_md.as_str()) {
            return Ok(false);
        }
        tx.execute(
            "UPDATE outbox SET not_before = MAX(not_before, ?2) \
             WHERE local_id = ?1 AND in_flight = 0 AND op <> 'delete_remote'",
            params![id.0, until],
        )?;
        tx.commit()?;
        Ok(true)
    }

    /// Make sure a push is queued for `id` (KeepMine).
    fn ensure_push(tx: &Transaction, id: &LocalId, server_id: bool) -> rusqlite::Result<()> {
        if !has_ops(tx, id)? {
            let op = if server_id {
                OpKind::Save
            } else {
                OpKind::Create
            };
            enqueue(tx, id, op, now_ms())?;
        }
        Ok(())
    }

    // ------------------------------------------------------ server → local

    /// Merge a full `GET /api/items` listing. Applies the conflict rule and
    /// removes local copies of items the server no longer has (unless they
    /// carry unpushed edits, which will recreate them, or the contract is
    /// newer than Burrow's: `lists_prune`).
    pub fn merge_all(&self, wires: &[WireItem]) -> Result<MergeOutcome> {
        let removal = self.lists_prune_now();
        let mut out = MergeOutcome::default();
        let mut c = self.conn();
        let tx = c.transaction()?;
        let mut by_sid: HashMap<String, SyncRow> = HashMap::new();
        {
            let mut st = tx.prepare(&format!(
                "SELECT {ITEM_COLS} FROM items WHERE server_id IS NOT NULL"
            ))?;
            for r in st.query_map([], row_to_sync)? {
                let r = r?;
                if let Some(sid) = &r.item.server_id {
                    by_sid.insert(sid.0.clone(), r);
                }
            }
        }
        let retiring: HashSet<String> = {
            let mut st = tx.prepare("SELECT payload FROM outbox WHERE op = 'delete_remote'")?;
            st.query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        };
        let mut seen = HashSet::new();
        for w in wires {
            if retiring.contains(&w.id) {
                continue;
            }
            seen.insert(w.id.clone());
            match by_sid.get(&w.id) {
                None => {
                    insert_wire(&tx, w)?;
                    out.changed = true;
                }
                Some(row) => {
                    let (changed, conflict) = merge_one(&tx, row, w, true)?;
                    out.changed |= changed;
                    if let Some(c) = conflict {
                        out.conflicts.push(c);
                    }
                }
            }
        }
        for (sid, row) in &by_sid {
            if !seen.contains(sid)
                && !row.item.pending_sync
                && !row.item.conflict
                && removal.may(self)
            {
                tx.execute(
                    "DELETE FROM versions WHERE local_id = ?1",
                    [&row.item.local_id.0],
                )?;
                tx.execute(
                    "DELETE FROM items WHERE local_id = ?1",
                    [&row.item.local_id.0],
                )?;
                out.changed = true;
            }
        }
        tx.commit()?;
        Ok(out)
    }

    /// Merge one server copy *with* conflict detection (pre-push check).
    pub fn check_server(&self, id: &LocalId, w: &WireItem) -> Result<Option<ConflictInfo>> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        let Some(row) = get_row(&tx, id)? else {
            return Ok(None);
        };
        let (_, conflict) = merge_one(&tx, &row, w, true)?;
        tx.commit()?;
        Ok(conflict)
    }

    /// Refresh one item from the server without conflict detection (after
    /// publish, withdraw, …). Local unpushed content is kept.
    pub fn apply_server(&self, id: &LocalId, w: &WireItem) -> Result<()> {
        let removal = self.lists_prune_now();
        let mut c = self.conn();
        let tx = c.transaction()?;
        if let Some(row) = get_row(&tx, id)? {
            merge_one(&tx, &row, w, false)?;
            if let Some(v) = &w.versions {
                put_versions(&tx, id, v, || removal.may(self))?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Server copy wins outright: drop local edits and conflict (restore).
    pub fn replace_from_server(&self, id: &LocalId, w: &WireItem) -> Result<()> {
        let removal = self.lists_prune_now();
        let mut c = self.conn();
        let tx = c.transaction()?;
        tx.execute(
            "DELETE FROM outbox WHERE local_id = ?1 AND op <> 'delete_remote'",
            [&id.0],
        )?;
        tx.execute(
            "UPDATE items SET conflict = 0, theirs_content = NULL WHERE local_id = ?1",
            [&id.0],
        )?;
        // A restore clears the server's provenance cache too.
        provenance::forget_tx(&tx, id)?;
        if let Some(row) = get_row(&tx, id)? {
            merge_one(&tx, &row, w, false)?;
            if let Some(v) = &w.versions {
                put_versions(&tx, id, v, || removal.may(self))?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn after_publish(
        &self,
        id: &LocalId,
        version: u32,
        permalink: &str,
        published: &str,
    ) -> Result<()> {
        self.conn().execute(
            "UPDATE items SET status = 'public', version = ?2, permalink = ?3, base_content = ?4, \
             dirty = (content_md <> ?4) WHERE local_id = ?1",
            params![id.0, version, permalink, published],
        )?;
        Ok(())
    }

    pub fn set_status_version(&self, id: &LocalId, status: Status, version: u32) -> Result<()> {
        self.conn().execute(
            "UPDATE items SET status = ?2, version = ?3 WHERE local_id = ?1",
            params![id.0, status_str(status), version],
        )?;
        Ok(())
    }

    /// `mode` = `None` keeps the stored choice (a pre-0.8 server).
    pub fn set_responses(
        &self,
        id: &LocalId,
        show: bool,
        mode: Option<ResponsesMode>,
    ) -> Result<()> {
        self.conn().execute(
            "UPDATE items SET show_responses = ?2, responses_mode = COALESCE(?3, responses_mode) \
             WHERE local_id = ?1",
            params![id.0, show, mode.map(ResponsesMode::as_str)],
        )?;
        Ok(())
    }

    /// `mode` = `None` keeps the stored choice (a server before 0.27).
    pub fn set_highlight(
        &self,
        id: &LocalId,
        on: bool,
        mode: Option<crate::model::HighlightMode>,
    ) -> Result<()> {
        self.conn().execute(
            "UPDATE items SET highlight = ?2, highlight_mode = COALESCE(?3, highlight_mode) \
             WHERE local_id = ?1",
            params![id.0, on, mode.map(ResponsesMode::as_str)],
        )?;
        Ok(())
    }

    // -------------------------------------------------------------- conflicts

    /// Returns the new draft's id for `KeepBoth`.
    pub fn resolve(&self, id: &LocalId, how: Resolution) -> Result<Option<LocalId>> {
        let mut c = self.conn();
        let tx = c.transaction()?;
        let row = get_row(&tx, id)?.ok_or(CoreError::NotFound)?;
        if !row.item.conflict {
            return Err(CoreError::Other("no conflict to resolve".into()));
        }
        let theirs = row.theirs.clone().unwrap_or_default();
        let mut new_id = None;
        match how {
            Resolution::KeepMine => {
                // The server's copy becomes the base, so the next pull sees no
                // divergence; the queued push then overwrites it with mine.
                tx.execute(
                    "UPDATE items SET conflict = 0, theirs_content = NULL, base_content = ?2 WHERE local_id = ?1",
                    params![id.0, theirs],
                )?;
                Self::ensure_push(&tx, id, row.item.server_id.is_some())?;
                // The server's provenance was keyed to their text.
                provenance::mark_dirty_tx(&tx, id)?;
                tx.execute(
                    "UPDATE outbox SET not_before = ?2 WHERE local_id = ?1 AND op <> 'delete_remote'",
                    params![id.0, now_ms()],
                )?;
            }
            Resolution::TakeServer | Resolution::KeepBoth => {
                if how == Resolution::KeepBoth {
                    let nid = new_local_id();
                    let now = now_iso();
                    tx.execute(
                        "INSERT INTO items (local_id, kind, status, version, dirty, content_md, created, updated) \
                         VALUES (?1, ?2, 'draft', 0, 1, ?3, ?4, ?4)",
                        params![nid.0, kind_str(row.item.kind), row.item.content_md, now],
                    )?;
                    enqueue(&tx, &nid, OpKind::Create, now_ms())?;
                    new_id = Some(nid);
                }
                tx.execute(
                    "DELETE FROM outbox WHERE local_id = ?1 AND op <> 'delete_remote'",
                    [&id.0],
                )?;
                provenance::forget_tx(&tx, id)?;
                tx.execute(
                    "UPDATE items SET conflict = 0, theirs_content = NULL, content_md = ?2, base_content = ?2, \
                     kind = COALESCE(server_kind, kind) WHERE local_id = ?1",
                    params![id.0, theirs],
                )?;
            }
        }
        tx.commit()?;
        Ok(new_id)
    }

    // --------------------------------------------------------------- versions

    /// Lay an item's version list (`GET /api/items/:id/versions`) over the
    /// rows held for it; one it lacks goes only when the blyg's lists may
    /// remove (`lists_prune`).
    pub fn put_versions(&self, id: &LocalId, v: &[Version]) -> Result<()> {
        let removal = self.lists_prune_now();
        let mut c = self.conn();
        let tx = c.transaction()?;
        put_versions(&tx, id, v, || removal.may(self))?;
        tx.commit()?;
        Ok(())
    }

    pub fn versions(&self, id: &LocalId) -> Vec<Version> {
        let c = self.conn();
        let Ok(mut st) = c.prepare_cached(
            "SELECT version, published_at, note, pinned, endcap FROM versions WHERE local_id = ?1 ORDER BY version",
        ) else {
            return vec![];
        };
        st.query_map([&id.0], |r| {
            Ok(Version {
                version: r.get::<_, i64>(0)? as u32,
                published_at: r.get(1)?,
                note: r.get(2)?,
                pinned: r.get(3)?,
                endcap: r.get(4)?,
            })
        })
        .and_then(|it| it.collect())
        .unwrap_or_default()
    }

    // ---------------------------------------------------------------- reading
    // See `reading.rs`.

    // ---------------------------------------------------------- subscriptions

    /// Hold the subscription list the blyg served. `prune`: whether its
    /// lists may remove what's held here. Unless that's allowed, the
    /// subscriptions it lacks stay, after it. Returns whether the store
    /// changed, and the list now held. A listed subscription held in the
    /// trash was restored elsewhere: its rows come back (`trash.rs`).
    pub fn take_served_subscriptions(
        &self,
        subs: &[Subscription],
        prune: Prune,
    ) -> Result<(bool, Vec<Subscription>)> {
        let subs = if prune == Prune::Allowed {
            subs.to_vec()
        } else {
            let held = self.subscriptions();
            crate::sync::newer::keep_held(&held, subs.to_vec(), |a, b| a.id == b.id)
        };
        let mut changed = self.write_subscriptions(&subs)?;
        // --- trash --- listed again: restored elsewhere.
        changed |= self.restore_listed(&subs)?;
        Ok((changed, subs))
    }

    /// A subscription made here that the blyg's list doesn't show yet.
    pub fn add_subscription(&self, sub: &Subscription) -> Result<()> {
        let mut subs = self.subscriptions();
        subs.push(sub.clone());
        self.write_subscriptions(&subs)?;
        Ok(())
    }

    /// Write the table whole: every row not in `subs` goes.
    fn write_subscriptions(&self, subs: &[Subscription]) -> Result<bool> {
        if self.subscriptions() == subs {
            return Ok(false);
        }
        let mut c = self.conn();
        let tx = c.transaction()?;
        tx.execute("DELETE FROM subscriptions", [])?;
        {
            let mut st =
                tx.prepare("INSERT INTO subscriptions (pos, id, json) VALUES (?1, ?2, ?3)")?;
            for (i, s) in subs.iter().enumerate() {
                let json =
                    serde_json::to_string(s).map_err(|e| CoreError::Storage(e.to_string()))?;
                st.execute(params![i as i64, s.id, json])?;
            }
        }
        tx.commit()?;
        Ok(true)
    }

    pub fn subscriptions(&self) -> Vec<Subscription> {
        let c = self.conn();
        let Ok(mut st) = c.prepare_cached("SELECT json FROM subscriptions ORDER BY pos") else {
            return vec![];
        };
        st.query_map([], |r| r.get::<_, String>(0))
            .map(|it| {
                it.filter_map(|s| s.ok())
                    .filter_map(|s| serde_json::from_str(&s).ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Edit one cached subscription in place (or remove it when `f` returns false).
    pub fn edit_subscription(
        &self,
        id: &str,
        f: impl FnOnce(&mut Subscription) -> bool,
    ) -> Result<()> {
        let mut subs = self.subscriptions();
        if let Some(pos) = subs.iter().position(|s| s.id == id) {
            if !f(&mut subs[pos]) {
                subs.remove(pos);
            }
            self.write_subscriptions(&subs)?;
        }
        Ok(())
    }

    /// The blyg's public origin (with its mount, trailing `/`), from any
    /// permalink the server gave us (`{origin}f/{id}`).
    pub fn public_origin(&self) -> Option<String> {
        // Asked on every preview render: cached until the next commit.
        let c = self.rconn();
        let stamp = self.stamp(&c);
        let mut cache = self.origin_cache.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((s, o)) = cache.as_ref()
            && *s == stamp
        {
            return o.clone();
        }
        let o = Self::read_public_origin(&c);
        *cache = Some((stamp, o.clone()));
        o
    }

    fn read_public_origin(c: &Connection) -> Option<String> {
        let p: String = c
            .query_row(
                "SELECT permalink FROM items WHERE permalink IS NOT NULL AND permalink <> '' LIMIT 1",
                [],
                |r| r.get(0),
            )
            .ok()?;
        let p = p.trim_end_matches('/');
        let (rest, _id) = p.rsplit_once('/')?;
        let (origin, kind) = rest.rsplit_once('/')?;
        matches!(kind, "f" | "t").then(|| format!("{origin}/"))
    }

    pub fn meta(&self, key: &str) -> Option<String> {
        self.conn()
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    }

    pub fn delete_meta(&self, key: &str) -> Result<()> {
        self.conn()
            .execute("DELETE FROM meta WHERE key = ?1", [key])?;
        Ok(())
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.conn().execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }
}

fn op_from_row(r: &Row) -> rusqlite::Result<Op> {
    Ok(Op {
        seq: r.get(0)?,
        local_id: LocalId(r.get(1)?),
        kind: OpKind::parse(&r.get::<_, String>(2)?),
        not_before: r.get(3)?,
        in_flight: r.get(4)?,
        payload: r.get(5)?,
    })
}

/// Re-index `items_fts_stale`'s rows: out with the text the index holds,
/// in with the text the item has now (gone for a deleted item: its delete
/// trigger already took it out).
fn flush_fts(c: &mut Connection) -> rusqlite::Result<()> {
    let any: bool = c.query_row("SELECT EXISTS(SELECT 1 FROM items_fts_stale)", [], |r| {
        r.get(0)
    })?;
    if !any {
        return Ok(());
    }
    let tx = c.transaction()?;
    tx.execute_batch(
        "INSERT INTO items_fts(items_fts, rowid, content_md) \
             SELECT 'delete', rid, old FROM items_fts_stale; \
         INSERT INTO items_fts(rowid, content_md) \
             SELECT s.rid, i.content_md FROM items_fts_stale s JOIN items i ON i.rid = s.rid; \
         DELETE FROM items_fts_stale;",
    )?;
    tx.commit()
}

fn ops_for(tx: &Connection, id: &LocalId) -> rusqlite::Result<Vec<Op>> {
    let mut st =
        tx.prepare_cached("SELECT seq, local_id, op, not_before, in_flight, payload FROM outbox WHERE local_id = ?1 ORDER BY seq")?;
    st.query_map([&id.0], op_from_row)?.collect()
}

fn enqueue(tx: &Connection, id: &LocalId, op: OpKind, not_before: i64) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO outbox (local_id, op, not_before) VALUES (?1, ?2, ?3)",
        params![id.0, op.as_str(), not_before],
    )?;
    Ok(())
}

fn insert_wire(tx: &Connection, w: &WireItem) -> rusqlite::Result<LocalId> {
    let id = new_local_id();
    let kind = kind_str(w.local_kind());
    tx.execute(
        "INSERT INTO items (local_id, server_id, kind, server_kind, status, version, dirty, content_md, created, \
         updated, permalink, stub_of, forked_from, show_responses, base_updated, base_content, \
         responses_mode, highlight, highlight_mode, revision) \
         VALUES (?1, ?2, ?3, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?9, ?7, ?14, ?15, ?16, ?17)",
        params![
            id.0,
            w.id,
            kind,
            w.status,
            w.version,
            w.dirty,
            w.content_md,
            w.created,
            w.updated,
            w.permalink,
            raw_json(&w.stub_of),
            raw_json(&w.forked_from),
            w.shows_responses(),
            w.responses_mode().map(ResponsesMode::as_str),
            w.highlights(),
            w.highlight.map(ResponsesMode::as_str),
            revision_of(w),
        ],
    )?;
    if let Some(v) = &w.versions {
        // A new row: nothing held to remove.
        add_versions(tx, &id, v)?;
    }
    // --- private items --- the blyg's mark on a generated scope, which bars
    // a public publish. Taken on both intake paths, or an item that arrives
    // marked would publish publicly until its next edit.
    private::follow_taint_tx(tx, &id, w)?;
    Ok(id)
}

/// An item's version rows from its version list: replaced whole, or, when
/// the list lacks a version held here and `may_drop` says no, only added to
/// and updated (a newer contract's list, or one read before any check or on
/// a stale one, may read short or empty). `may_drop` is asked only then.
fn put_versions(
    tx: &Connection,
    id: &LocalId,
    v: &[Version],
    may_drop: impl FnOnce() -> bool,
) -> rusqlite::Result<()> {
    let held: Vec<u32> = tx
        .prepare_cached("SELECT version FROM versions WHERE local_id = ?1")?
        .query_map([&id.0], |r| Ok(r.get::<_, i64>(0)? as u32))?
        .collect::<rusqlite::Result<_>>()?;
    let drops = held.iter().any(|h| !v.iter().any(|x| x.version == *h));
    if !drops || may_drop() {
        tx.execute("DELETE FROM versions WHERE local_id = ?1", [&id.0])?;
    }
    add_versions(tx, id, v)
}

/// Add or update an item's version rows; none is removed.
fn add_versions(tx: &Connection, id: &LocalId, v: &[Version]) -> rusqlite::Result<()> {
    let mut st = tx.prepare_cached(
        "INSERT OR REPLACE INTO versions (local_id, version, published_at, note, pinned, endcap) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for x in v {
        st.execute(params![
            id.0,
            x.version,
            x.published_at,
            x.note,
            x.pinned,
            x.endcap
        ])?;
    }
    Ok(())
}

/// Merge one server copy into an existing local row.
///
/// Conflict rule: the item has unpushed local edits, and the server's content
/// differs both from what we last synced against (`base_content`) and from our
/// working copy. Content, not `updated`, is the signal: the Worker doesn't bump
/// `updated` when a published item's working copy is saved, and does bump it
/// on our own draft saves, so `updated` alone gives false negatives and
/// positives. `base_updated` is still tracked for diagnostics.
/// The revision a server copy reports (`None`: not reported).
fn revision_of(w: &WireItem) -> Option<i64> {
    (w.revision > 0).then_some(w.revision as i64)
}

fn merge_one(
    tx: &Connection,
    row: &SyncRow,
    w: &WireItem,
    detect: bool,
) -> rusqlite::Result<(bool, Option<ConflictInfo>)> {
    let it = &row.item;
    let id = &it.local_id;
    let pending = has_ops(tx, id)?;
    let server_kind = kind_str(w.local_kind());
    let updated = max_str(&it.updated, &w.updated);

    // Metadata the server owns, applied in every case.
    tx.execute(
        "UPDATE items SET status = ?2, version = ?3, permalink = COALESCE(?4, permalink), stub_of = ?5, forked_from = ?6, \
         show_responses = ?7, server_kind = ?8, base_updated = ?9, updated = ?10, \
         responses_mode = COALESCE(?11, responses_mode), highlight = ?12, \
         highlight_mode = COALESCE(?13, highlight_mode), \
         created = CASE WHEN ?14 <> '' THEN ?14 ELSE created END WHERE local_id = ?1",
        params![
            id.0,
            w.status,
            w.version,
            w.permalink,
            raw_json(&w.stub_of),
            raw_json(&w.forked_from),
            w.shows_responses(),
            server_kind,
            w.updated,
            updated,
            w.responses_mode().map(ResponsesMode::as_str),
            w.highlights(),
            w.highlight.map(ResponsesMode::as_str),
            // The blyg's date (studio 0.82.3 sets it at the first publish).
            w.created,
        ],
    )?;
    // --- private items --- the blyg's mark on a generated scope, which bars
    // a public publish, and the private counter of an item no longer private.
    private::follow_taint_tx(tx, id, w)?;
    let meta_changed = row.served_status != w.status
        || it.version != w.version
        || (!w.created.is_empty() && it.created != w.created)
        || (w.permalink.is_some() && it.permalink != w.permalink)
        || it.show_responses != w.shows_responses()
        || w.responses_mode()
            .is_some_and(|m| it.responses_mode != Some(m))
        || it.highlight != w.highlights()
        || w.highlight.is_some_and(|m| it.highlight_mode != Some(m))
        || it.updated != updated;

    // The server's revision goes with the text it accounts for. It is kept
    // whenever this copy has taken the server's text in: as its base, as
    // the conflict's "theirs", or because it holds those words already. A
    // merge without conflict detection that leaves a moved server text
    // unseen under a local edit keeps the old revision instead, so the
    // edit's push is refused (409) and read again with detection, rather
    // than overwriting what it never saw.
    let server_moved = row.base_content.as_deref() != Some(w.content_md.as_str());
    let unseen =
        pending && !detect && !it.conflict && server_moved && w.content_md != it.content_md;
    if !unseen && let Some(r) = revision_of(w) {
        tx.execute(
            "UPDATE items SET revision = ?2 WHERE local_id = ?1",
            params![id.0, r],
        )?;
    }

    if it.conflict {
        if row.theirs.as_deref() != Some(w.content_md.as_str()) {
            tx.execute(
                "UPDATE items SET theirs_content = ?2 WHERE local_id = ?1",
                params![id.0, w.content_md],
            )?;
        }
        return Ok((meta_changed, None));
    }

    if !pending {
        let changed = meta_changed
            || it.content_md != w.content_md
            || it.dirty != w.dirty
            || kind_str(it.kind) != server_kind;
        if it.content_md != w.content_md {
            // Someone else's text: its provenance is whatever the server holds.
            provenance::forget_tx(tx, id)?;
        }
        tx.execute(
            "UPDATE items SET content_md = ?2, base_content = ?2, dirty = ?3, kind = ?4 WHERE local_id = ?1",
            params![id.0, w.content_md, w.dirty, server_kind],
        )?;
        return Ok((changed, None));
    }

    if detect && server_moved && w.content_md != it.content_md {
        tx.execute(
            "UPDATE items SET conflict = 1, theirs_content = ?2 WHERE local_id = ?1",
            params![id.0, w.content_md],
        )?;
        return Ok((
            true,
            Some((id.clone(), it.content_md.clone(), w.content_md.clone())),
        ));
    }
    if w.content_md == it.content_md {
        tx.execute(
            "UPDATE items SET base_content = ?2 WHERE local_id = ?1",
            params![id.0, w.content_md],
        )?;
    }
    Ok((meta_changed, None))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod reading_tests;

#[cfg(test)]
mod pick_tests;

#[cfg(test)]
mod folders_tests; // --- reader folders ---

#[cfg(test)]
mod shelf_tests; // --- shelf ---

#[cfg(test)]
mod trails_tests; // --- trails ---

#[cfg(test)]
mod trash_tests;

#[cfg(test)]
mod trash_model_tests;

#[cfg(test)]
mod speed_tests; // lazy re-indexing, the read-only connection

#[cfg(test)]
mod read_state_tests; // --- read/unread ---

#[cfg(test)]
mod hoppers_tests; // --- hoppers ---

#[cfg(test)]
mod nearby_tests; // --- nearby ---

#[cfg(test)]
mod loose_tests; // --- loose ends ---

#[cfg(test)]
mod fts_tests; // text-index upkeep

#[cfg(test)]
mod created_tests;
#[cfg(test)]
mod newer_tests; // an item is dated from its first publish (studio 0.82.3)

#[cfg(test)]
mod private_tests;

#[cfg(test)]
mod in_response_to_tests;
