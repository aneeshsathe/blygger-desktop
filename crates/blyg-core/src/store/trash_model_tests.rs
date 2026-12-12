//! --- trash --- A model-based property test of the unsubscribe trash
//! (studio 0.78), in the manner of `sync/walk_model_tests.rs` and the
//! blyg-ivm oracle: random histories against the real store, judged by an
//! independent model.
//!
//! Three parts, kept apart:
//!
//! - **The world** ([`World`]): the studio, as its `src/importer/trash.ts`
//!   behaves (other repo: blygger-studio). Unsubscribing moves a
//!   subscription and its marks to the trash and deletes its imported
//!   items; restoring (or subscribing to the same source again) brings it
//!   back under its own id with its marks, and its items return only when
//!   the deferred poll lands ([`Ev::Import`]); "delete now" and the 30-day
//!   tick ([`Ev::Expire`]) end it. Another client can unsubscribe or
//!   restore too ([`Ev::Elsewhere`], [`Ev::ElsewhereRestore`]).
//! - **The driver** ([`Real`]): Burrow's store, driven the way `LiveBackend`
//!   and `Engine::pull_locked` drive it: the studio's answer first, then
//!   `Store::unsubscribed`, `restore_trashed`, `purge_trashed`; a sync lays
//!   the subscription list, then the trash list (`Store::hold_trash`), then
//!   a reading walk (`merge_reading_rows`, and `prune_reading_except` only
//!   at the end of a whole one).
//! - **The model** ([`Model`]): what Burrow should hold after each step,
//!   written from the rules alone. It reads nothing of the store: it is
//!   the judge, never the code under test.
//!
//! The laws, checked after every step:
//!
//! - **(a) a restore returns the marks**: every row shown carries the read
//!   mark and thumb the model says (a restored source's rows come back with
//!   the marks they had when trashed), and so does every row the trash
//!   keeps;
//! - **(b) nothing in the trash shows**: no trashed source is in Sources
//!   (`Store::subscriptions`) or has a row in Reading (`Store::reading`),
//!   and the trash holds exactly the model's sources;
//! - **(c) a purge or an expiry removes it everywhere**: a source the model
//!   has forgotten for good has no subscription, no row, no trash entry and
//!   no kept row left;
//! - **(d) prunes happen only on a whole walk**: a row leaves Reading only
//!   at the end of a whole walk, or by moving into the trash;
//! - **(e) after a whole sync, Burrow holds what the model holds**.
//!
//! Each runs over fixed seeds plus one random seed; a failure prints the
//! shrunk history and the line that replays it (`TRASH_MODEL_SEED`). The
//! controls ([`AlwaysTrue`]: holds everything it ever saw; [`AlwaysFalse`]:
//! holds nothing; [`Deletes`]: today's unsubscribe, which deletes) must each
//! fail some law over the fixed seeds, or the laws are not looking.
//!
//! What is not modelled: hopper picks (their sync is `replace_hoppers`'s;
//! `trash_tests.rs` covers the picks the trash moves), paging past one
//! page, a contract that withholds prunes (`trash_tests.rs`), and a restore
//! answered 409 (the world refuses it, and both sides leave it alone).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestCaseError, TestError, TestRng, TestRunner};

use super::Store;
use crate::api::Prune;
use crate::model::*;
use crate::trash::{Kept, TrashedSubscription};

/// Sources a history follows, and posts each has.
const SOURCES: u8 = 3;
const POSTS: u8 = 3;
/// Rows a partial walk reads (its first page).
const PAGE: usize = 2;
const NOW: i64 = 1_796_000_000_000;

/// The seeds every run uses; one random seed is added to them.
const FIXED_SEEDS: [u64; 5] = [1, 7, 42, 2026, 6196153678202088113];
/// Histories per seed.
const CASES: u32 = 48;

/// A read mark and a thumb on one post.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Mark {
    read: bool,
    thumb: Option<i8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ev {
    /// Burrow subscribes to the source (restoring it, if the studio's
    /// trash has it).
    Subscribe(u8),
    Unsubscribe(u8),
    /// *restore* on the source's entry in Burrow's trash.
    Restore(u8),
    /// *delete now* on it.
    Purge(u8),
    /// The studio's daily tick: the source's trash entry is past 30 days.
    Expire(u8),
    /// Another client unsubscribes it, or restores it.
    Elsewhere(u8),
    ElsewhereRestore(u8),
    /// The studio's deferred poll imports the source's posts.
    Import(u8),
    /// Burrow marks a post read and thumbs it.
    Mark(u8, u8, i8),
    /// A pull: subscriptions, trash, then a reading walk, whole or not.
    Sync {
        whole: bool,
    },
}

fn event() -> impl Strategy<Value = Ev> {
    let src = 0..SOURCES;
    prop_oneof![
        3 => src.clone().prop_map(Ev::Subscribe),
        3 => src.clone().prop_map(Ev::Unsubscribe),
        3 => src.clone().prop_map(Ev::Restore),
        2 => src.clone().prop_map(Ev::Purge),
        1 => src.clone().prop_map(Ev::Expire),
        1 => src.clone().prop_map(Ev::Elsewhere),
        1 => src.clone().prop_map(Ev::ElsewhereRestore),
        3 => src.clone().prop_map(Ev::Import),
        4 => (src, 0..POSTS, prop_oneof![Just(1i8), Just(-1i8)]).prop_map(|(s, p, t)| Ev::Mark(s, p, t)),
        4 => any::<bool>().prop_map(|whole| Ev::Sync { whole }),
    ]
}

fn history() -> impl Strategy<Value = Vec<Ev>> {
    proptest::collection::vec(event(), 1..40)
}

// ------------------------------------------------------------------ world

fn origin(src: u8) -> String {
    format!("https://s{src}.blyg.example.com/")
}

/// A post's remote id: one per subscription, so a source followed again
/// under a new id never shares a post with its old copy.
fn rid(sid: &SubId, post: u8) -> RemoteId {
    format!("{sid}-p{post}").into()
}

fn subscription(sid: &SubId, src: u8) -> Subscription {
    Subscription {
        id: sid.clone(),
        kind: SubscriptionKind::Blyg,
        origin: origin(src),
        feed_url: format!("{}feed.json", origin(src)),
        title: format!("Source {src}"),
        status: "active".into(),
        in_blogroll: false,
        title_follows_source: true,
        poll: Default::default(),
    }
}

#[derive(Debug, Clone)]
struct LiveSub {
    id: SubId,
    imported: bool,
}

#[derive(Debug, Clone)]
struct TrashedThere {
    src: u8,
    at: u32,
    marks: BTreeMap<u8, Mark>,
}

/// The studio (`src/importer/trash.ts`).
#[derive(Debug, Default)]
struct World {
    live: BTreeMap<u8, LiveSub>,
    trash: BTreeMap<SubId, TrashedThere>,
    marks: BTreeMap<(SubId, u8), Mark>,
    /// Every subscription id ever minted, and its source.
    minted: BTreeMap<SubId, u8>,
    next: u32,
    clock: u32,
}

#[derive(Debug, PartialEq)]
enum Refusal {
    NotFound,
    Conflict,
}

impl World {
    fn subs(&self) -> Vec<Subscription> {
        self.live
            .iter()
            .map(|(s, l)| subscription(&l.id, *s))
            .collect()
    }

    fn take_marks(&mut self, sid: &SubId) -> BTreeMap<u8, Mark> {
        let keys: Vec<(SubId, u8)> = self
            .marks
            .keys()
            .filter(|(s, _)| s == sid)
            .cloned()
            .collect();
        keys.into_iter()
            .filter_map(|k| self.marks.remove(&k).map(|m| (k.1, m)))
            .collect()
    }

    /// `POST /subscriptions {confirm}`: refused while followed; a source in
    /// the trash comes back under its own id; otherwise a new one.
    fn subscribe(&mut self, src: u8) -> Result<SubId, Refusal> {
        if self.live.contains_key(&src) {
            return Err(Refusal::Conflict);
        }
        let trashed = self
            .trash
            .iter()
            .filter(|(_, t)| t.src == src)
            .max_by_key(|(_, t)| t.at)
            .map(|(id, _)| id.clone());
        if let Some(id) = trashed {
            return self.restore(&id).map(|_| id);
        }
        self.next += 1;
        let id: SubId = format!("S{}", self.next).into();
        self.minted.insert(id.clone(), src);
        self.live.insert(
            src,
            LiveSub {
                id: id.clone(),
                imported: false,
            },
        );
        Ok(id)
    }

    /// `DELETE /subscriptions/{id}`: to the trash with its marks; its
    /// imported items are deleted.
    fn unsubscribe(&mut self, src: u8) -> Option<SubId> {
        let live = self.live.remove(&src)?;
        let marks = self.take_marks(&live.id);
        self.clock += 1;
        self.trash.insert(
            live.id.clone(),
            TrashedThere {
                src,
                at: self.clock,
                marks,
            },
        );
        Some(live.id)
    }

    /// `POST /subscription-trash/{id}/restore`.
    fn restore(&mut self, id: &SubId) -> Result<(), Refusal> {
        let t = self.trash.get(id).ok_or(Refusal::NotFound)?;
        if self.live.contains_key(&t.src) {
            return Err(Refusal::Conflict);
        }
        let t = self.trash.remove(id).expect("held");
        for (post, m) in t.marks {
            self.marks.insert((id.clone(), post), m);
        }
        self.live.insert(
            t.src,
            LiveSub {
                id: id.clone(),
                imported: false,
            },
        );
        Ok(())
    }

    /// `DELETE /subscription-trash/{id}`.
    fn purge(&mut self, id: &SubId) -> Result<(), Refusal> {
        self.trash.remove(id).map(|_| ()).ok_or(Refusal::NotFound)
    }

    fn expire(&mut self, src: u8) {
        self.trash.retain(|_, t| t.src != src);
    }

    fn import(&mut self, src: u8) {
        if let Some(l) = self.live.get_mut(&src) {
            l.imported = true;
        }
    }

    fn mark(&mut self, sid: &SubId, post: u8, thumb: i8) {
        self.marks.insert(
            (sid.clone(), post),
            Mark {
                read: true,
                thumb: Some(thumb),
            },
        );
    }

    /// The imported reading list: every post of every imported live
    /// subscription, with its marks, in key order.
    fn rows(&self) -> Vec<((SubId, u8), Mark)> {
        let mut v = Vec::new();
        for l in self.live.values().filter(|l| l.imported) {
            for p in 0..POSTS {
                let m = self
                    .marks
                    .get(&(l.id.clone(), p))
                    .copied()
                    .unwrap_or_default();
                v.push(((l.id.clone(), p), m));
            }
        }
        v.sort();
        v
    }

    /// `GET /subscription-trash`, as the studio lists it.
    fn trash_list(&self) -> Vec<TrashedSubscription> {
        self.trash
            .iter()
            .map(|(id, t)| TrashedSubscription {
                id: id.clone(),
                kind: SubscriptionKind::Blyg,
                origin: origin(t.src),
                feed_url: format!("{}feed.json", origin(t.src)),
                hopper_feed_url: None,
                title: format!("Source {}", t.src),
                trashed_at: format!("2026-12-01T10:00:{:02}.000Z", t.at % 60),
                purge_after: format!("2026-12-31T10:00:{:02}.000Z", t.at % 60),
                kept: Kept {
                    hopper_items: 0,
                    signals: t.marks.values().filter(|m| m.thumb.is_some()).count() as u32,
                    read_marks: t.marks.values().filter(|m| m.read).count() as u32,
                },
            })
            .collect()
    }
}

// ------------------------------------------------------------ observation

/// What Burrow shows and keeps, read through the store's public surface.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Obs {
    subs: BTreeSet<SubId>,
    reading: BTreeMap<(SubId, u8), Mark>,
    trash: BTreeSet<SubId>,
    kept: BTreeMap<(SubId, u8), Mark>,
}

/// A Burrow that can be driven through a history: the real one, or a
/// control.
trait Client {
    fn new() -> Self;
    /// After the studio trashed `sid` on Burrow's unsubscribe.
    fn unsubscribed(&mut self, sid: &SubId);
    /// After the studio answered a subscribe with `sid` (`subs`: its list
    /// then, which `LiveBackend::subscribe` reads and holds).
    fn subscribed(&mut self, sid: &SubId, src: u8, subs: &[Subscription]);
    /// After the studio answered a restore of `sid`: done, or not found.
    fn restored(&mut self, sid: &SubId, src: u8, found: bool);
    /// After the studio answered a delete-now of `sid` (done or not found).
    fn purged(&mut self, sid: &SubId);
    fn mark(&mut self, sid: &SubId, post: u8, thumb: i8);
    fn sync(&mut self, world: &World, whole: bool);
    fn observe(&self) -> Obs;
}

fn post_of(r: &RemoteId) -> u8 {
    r.rsplit("-p")
        .next()
        .and_then(|p| p.parse().ok())
        .unwrap_or(u8::MAX)
}

fn mark_of(it: &ReadingItem) -> Mark {
    Mark {
        read: it.read_version.is_some(),
        thumb: it.thumb,
    }
}

fn wire_row(sid: &SubId, post: u8, m: Mark, src: u8) -> ReadingItem {
    let r = rid(sid, post);
    ReadingItem {
        subscription_id: sid.clone(),
        remote_id: r.clone(),
        subscription_title: format!("Source {src}"),
        origin: origin(src),
        kind: Kind::Fragment,
        state: "current".into(),
        version: 1,
        created: None,
        updated: None,
        observed_at: format!("2026-12-01T10:{:02}:00.000Z", post),
        content_md: format!("Post {post} of {sid}."),
        content_html: String::new(),
        author: None,
        page: Some(format!("{}f/{r}", origin(src))),
        thumb: m.thumb,
        hoppers: vec![],
        pinned_version_retained: None,
        read_version: m.read.then_some(1),
        stub_of: None,
        forked_from: None,
        transclusions: vec![],
        lineage_known: false,
        source_url: None,
        generated: None,
        background: None,
    }
}

/// Burrow's store, driven as `LiveBackend` and `Engine::pull_locked` drive
/// it, on a blyg that keeps a trash.
struct Real {
    store: Store,
    /// Whether the blyg keeps a trash (`Engine::trash_served`).
    keeps_trash: bool,
}

impl Real {
    fn with_trash(keeps_trash: bool) -> Real {
        let store = Store::open_in_memory().unwrap();
        store.set_lists_prune(Prune::Allowed);
        Real { store, keeps_trash }
    }
}

impl Client for Real {
    fn new() -> Self {
        Real::with_trash(true)
    }

    fn unsubscribed(&mut self, sid: &SubId) {
        self.store.unsubscribed(sid, self.keeps_trash, NOW).unwrap();
    }

    fn subscribed(&mut self, sid: &SubId, src: u8, subs: &[Subscription]) {
        self.store
            .take_served_subscriptions(subs, Prune::Allowed)
            .unwrap();
        self.store.restore_trashed(&subscription(sid, src)).unwrap();
    }

    fn restored(&mut self, sid: &SubId, src: u8, found: bool) {
        if found {
            self.store.restore_trashed(&subscription(sid, src)).unwrap();
        } else {
            self.store.purge_trashed(sid).unwrap();
        }
    }

    fn purged(&mut self, sid: &SubId) {
        self.store.purge_trashed(sid).unwrap();
    }

    fn mark(&mut self, sid: &SubId, post: u8, thumb: i8) {
        let r = rid(sid, post);
        self.store.mark_read(sid, &r).unwrap();
        self.store.set_thumb(sid, &r, Some(thumb)).unwrap();
    }

    fn sync(&mut self, world: &World, whole: bool) {
        let s = &self.store;
        s.take_served_subscriptions(&world.subs(), Prune::Allowed)
            .unwrap();
        if self.keeps_trash {
            s.hold_trash(&world.trash_list(), s.lists_prune()).unwrap();
        }
        let src_of: HashMap<SubId, u8> = world
            .live
            .iter()
            .map(|(src, l)| (l.id.clone(), *src))
            .collect();
        let mut rows: Vec<ReadingItem> = world
            .rows()
            .into_iter()
            .map(|((sid, p), m)| wire_row(&sid, p, m, src_of[&sid]))
            .collect();
        if !whole {
            rows.truncate(PAGE);
        }
        let keys: HashSet<(SubId, RemoteId)> = rows
            .iter()
            .map(|r| (r.subscription_id.clone(), r.remote_id.clone()))
            .collect();
        let kinds: HashMap<SubId, SubscriptionKind> = src_of
            .keys()
            .map(|k| (k.clone(), SubscriptionKind::Blyg))
            .collect();
        s.merge_reading_rows(&rows, &keys, &kinds).unwrap();
        if whole {
            s.prune_reading_except(&keys).unwrap();
        }
    }

    fn observe(&self) -> Obs {
        let s = &self.store;
        let trash: BTreeSet<SubId> = s.trash().into_iter().map(|t| t.id).collect();
        let mut kept = BTreeMap::new();
        // Every subscription id a history can mint.
        for n in 0..=80u32 {
            let sid: SubId = format!("S{n}").into();
            for it in s.trashed_rows(&sid) {
                kept.insert((sid.clone(), post_of(&it.remote_id)), mark_of(&it));
            }
        }
        Obs {
            subs: s.subscriptions().into_iter().map(|x| x.id).collect(),
            reading: s
                .reading()
                .into_iter()
                .map(|it| {
                    (
                        (it.subscription_id.clone(), post_of(&it.remote_id)),
                        mark_of(&it),
                    )
                })
                .collect(),
            trash,
            kept,
        }
    }
}

// ------------------------------------------------------------------- model

/// What Burrow should hold, from the rules alone.
#[derive(Debug, Clone, Default)]
struct Model {
    subs: BTreeSet<SubId>,
    reading: BTreeMap<(SubId, u8), Mark>,
    trash: BTreeMap<SubId, BTreeMap<u8, Mark>>,
}

impl Model {
    fn obs(&self) -> Obs {
        Obs {
            subs: self.subs.clone(),
            reading: self.reading.clone(),
            trash: self.trash.keys().cloned().collect(),
            kept: self
                .trash
                .iter()
                .flat_map(|(sid, rows)| rows.iter().map(move |(p, m)| ((sid.clone(), *p), *m)))
                .collect(),
        }
    }

    /// The source's rows leave Reading for the trash.
    fn trash_rows(&mut self, sid: &SubId) {
        let rows: BTreeMap<u8, Mark> = self
            .reading
            .iter()
            .filter(|((s, _), _)| s == sid)
            .map(|((_, p), m)| (*p, *m))
            .collect();
        self.reading.retain(|(s, _), _| s != sid);
        self.trash.entry(sid.clone()).or_default().extend(rows);
    }

    /// The trash's rows come back (a row Reading has meanwhile stays as
    /// it is there).
    fn untrash_rows(&mut self, sid: &SubId) {
        for (p, m) in self.trash.remove(sid).unwrap_or_default() {
            self.reading.entry((sid.clone(), p)).or_insert(m);
        }
    }

    /// A row as a walk lays it: the studio's thumb, the read mark only
    /// ever raised.
    fn lay(&mut self, key: (SubId, u8), served: Mark) {
        let read = self.reading.get(&key).is_some_and(|m| m.read) || served.read;
        self.reading.insert(
            key,
            Mark {
                read,
                thumb: served.thumb,
            },
        );
    }
}

// ----------------------------------------------------------------- the run

/// One step for both sides. Returns the sources the model forgot for good
/// at this step (for law (c)) and whether a whole walk ended (for (d)).
fn step<C: Client>(
    ev: Ev,
    world: &mut World,
    model: &mut Model,
    client: &mut C,
) -> (Vec<SubId>, bool) {
    let mut forgotten = Vec::new();
    let mut whole_walk = false;
    // Burrow's own entry for a source: the one in its trash.
    let in_trash_here = |model: &Model, world: &World, src: u8| -> Option<SubId> {
        model
            .trash
            .keys()
            .find(|sid| world.minted.get(*sid) == Some(&src))
            .cloned()
    };
    match ev {
        Ev::Subscribe(src) => {
            if let Ok(sid) = world.subscribe(src) {
                let subs = world.subs();
                client.subscribed(&sid, src, &subs);
                model.subs = subs.iter().map(|s| s.id.clone()).collect();
                // Listed again is restored (here, or elsewhere meanwhile).
                let listed: Vec<SubId> = model.subs.iter().cloned().collect();
                for s in listed {
                    model.untrash_rows(&s);
                }
            }
        }
        Ev::Unsubscribe(src) => {
            let shown = world
                .live
                .get(&src)
                .is_some_and(|l| model.subs.contains(&l.id));
            if shown && let Some(sid) = world.unsubscribe(src) {
                client.unsubscribed(&sid);
                model.subs.remove(&sid);
                model.trash_rows(&sid);
            }
        }
        Ev::Restore(src) => {
            if let Some(sid) = in_trash_here(model, world, src) {
                match world.restore(&sid) {
                    Ok(()) => {
                        client.restored(&sid, src, true);
                        model.subs.insert(sid.clone());
                        model.untrash_rows(&sid);
                    }
                    Err(Refusal::NotFound) => {
                        client.restored(&sid, src, false);
                        model.trash.remove(&sid);
                        forgotten.push(sid);
                    }
                    Err(Refusal::Conflict) => {}
                }
            }
        }
        Ev::Purge(src) => {
            if let Some(sid) = in_trash_here(model, world, src) {
                let _ = world.purge(&sid);
                client.purged(&sid);
                model.trash.remove(&sid);
                forgotten.push(sid);
            }
        }
        Ev::Expire(src) => world.expire(src),
        Ev::Elsewhere(src) => {
            world.unsubscribe(src);
        }
        Ev::ElsewhereRestore(src) => {
            let id = world
                .trash
                .iter()
                .find(|(_, t)| t.src == src)
                .map(|(id, _)| id.clone());
            if let Some(id) = id {
                let _ = world.restore(&id);
            }
        }
        Ev::Import(src) => world.import(src),
        Ev::Mark(src, post, thumb) => {
            let imported = world
                .live
                .get(&src)
                .filter(|l| l.imported)
                .map(|l| l.id.clone());
            if let Some(sid) = imported
                && model.reading.contains_key(&(sid.clone(), post))
            {
                world.mark(&sid, post, thumb);
                client.mark(&sid, post, thumb);
                model.lay(
                    (sid, post),
                    Mark {
                        read: true,
                        thumb: Some(thumb),
                    },
                );
            }
        }
        Ev::Sync { whole } => {
            client.sync(world, whole);
            model.subs = world.live.values().map(|l| l.id.clone()).collect();
            let listed: Vec<SubId> = model.subs.iter().cloned().collect();
            for s in listed {
                model.untrash_rows(&s);
            }
            let listed: BTreeSet<SubId> = world.trash.keys().cloned().collect();
            for sid in &listed {
                if !model.trash.contains_key(sid) {
                    model.trash_rows(sid);
                }
            }
            let held: Vec<SubId> = model.trash.keys().cloned().collect();
            for sid in held.into_iter().filter(|s| !listed.contains(s)) {
                if model.subs.contains(&sid) {
                    model.untrash_rows(&sid);
                } else {
                    model.trash.remove(&sid);
                    forgotten.push(sid);
                }
            }
            let mut rows = world.rows();
            if !whole {
                rows.truncate(PAGE);
            }
            let keys: BTreeSet<(SubId, u8)> = rows.iter().map(|(k, _)| k.clone()).collect();
            for (key, served) in rows {
                model.lay(key, served);
            }
            if whole {
                model.reading.retain(|k, _| keys.contains(k));
                whole_walk = true;
            }
        }
    }
    (forgotten, whole_walk)
}

/// The laws, after one step. `before`: what was observed before it.
fn laws(
    ev: Ev,
    before: &Obs,
    now: &Obs,
    model: &Model,
    forgotten: &[SubId],
    whole_walk: bool,
) -> Result<(), String> {
    let want = model.obs();
    // (a) a restore returns the marks.
    for (key, m) in &now.reading {
        if let Some(w) = want.reading.get(key)
            && w != m
        {
            return Err(format!("(a) {key:?} shows {m:?}, the model says {w:?}"));
        }
    }
    for (key, w) in &want.kept {
        if now.kept.get(key) != Some(w) {
            return Err(format!(
                "(a) the trash keeps {key:?} as {:?}, the model says {w:?}",
                now.kept.get(key)
            ));
        }
    }
    if matches!(ev, Ev::Restore(_) | Ev::Subscribe(_)) {
        for (key, w) in &want.reading {
            if now.reading.get(key) != Some(w) {
                return Err(format!(
                    "(a) after {ev:?}, {key:?} shows {:?}, the model says {w:?}",
                    now.reading.get(key)
                ));
            }
        }
    }
    // (b) nothing in the trash shows.
    for sid in &now.trash {
        if now.subs.contains(sid) {
            return Err(format!("(b) {sid} is in the trash and in Sources"));
        }
        if now.reading.keys().any(|(s, _)| s == sid) {
            return Err(format!("(b) {sid} is in the trash and has rows in Reading"));
        }
    }
    if now.trash != want.trash {
        return Err(format!(
            "(b) the trash holds {:?}, the model {:?}",
            now.trash, want.trash
        ));
    }
    // (c) a purge or an expiry removes it everywhere.
    for sid in forgotten {
        let trace = now.subs.contains(sid)
            || now.trash.contains(sid)
            || now.reading.keys().any(|(s, _)| s == sid)
            || now.kept.keys().any(|(s, _)| s == sid);
        if trace {
            return Err(format!(
                "(c) {sid} was deleted for good but is still held: {now:?}"
            ));
        }
    }
    // (d) prunes happen only on a whole walk.
    if !whole_walk {
        for key in before.reading.keys() {
            let moved = now.trash.contains(&key.0) && now.kept.contains_key(key);
            if !now.reading.contains_key(key) && !moved {
                return Err(format!(
                    "(d) {key:?} left Reading on {ev:?}, not a whole walk"
                ));
            }
        }
    }
    // (e) after a whole sync, Burrow holds what the model holds.
    if whole_walk && *now != want {
        return Err(format!(
            "(e) after a whole sync Burrow holds {now:?}, the model {want:?}"
        ));
    }
    Ok(())
}

fn check<C: Client>(history: &[Ev]) -> Result<(), String> {
    let mut world = World::default();
    let mut model = Model::default();
    let mut client = C::new();
    for (n, ev) in history.iter().enumerate() {
        let before = client.observe();
        let (forgotten, whole_walk) = step(*ev, &mut world, &mut model, &mut client);
        let now = client.observe();
        laws(*ev, &before, &now, &model, &forgotten, whole_walk)
            .map_err(|e| format!("step {n} ({ev:?}): {e}"))?;
    }
    Ok(())
}

/// Runs `C` over `seed`'s histories; on a failure, the law, the shrunk
/// history and the replay line.
fn run_seed<C: Client>(seed: u64) -> Result<(), String> {
    let mut bytes = [0u8; 32];
    bytes[..8].copy_from_slice(&seed.to_le_bytes());
    let mut runner = TestRunner::new_with_rng(
        Config {
            cases: CASES,
            failure_persistence: None,
            ..Config::default()
        },
        TestRng::from_seed(RngAlgorithm::ChaCha, &bytes),
    );
    match runner.run(&history(), |h| check::<C>(&h).map_err(TestCaseError::fail)) {
        Ok(()) => Ok(()),
        Err(TestError::Fail(why, minimal)) => Err(format!(
            "{why}\n  history: {minimal:?}\n  replay: TRASH_MODEL_SEED={seed} cargo test -p blyg-core trash_model"
        )),
        Err(e) => Err(format!("{e}")),
    }
}

/// The fixed seeds and one more: `TRASH_MODEL_SEED` when set (to replay
/// a failure), else a random one.
fn seeds() -> Vec<u64> {
    let extra = std::env::var("TRASH_MODEL_SEED")
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or_else(|| {
            let mut b = [0u8; 8];
            getrandom::getrandom(&mut b).expect("a random seed");
            u64::from_le_bytes(b)
        });
    let mut v = FIXED_SEEDS.to_vec();
    v.push(extra);
    v
}

#[test]
fn trash_model_burrow_keeps_the_laws() {
    for seed in seeds() {
        if let Err(e) = run_seed::<Real>(seed) {
            panic!("seed {seed}: {e}");
        }
    }
}

/// A blyg without a trash: Burrow deletes on unsubscribe, as before, and
/// the world keeps no trash either.
#[test]
fn trash_model_without_a_trash_burrow_still_prunes_only_whole() {
    struct Old(Real);
    impl Client for Old {
        fn new() -> Self {
            Old(Real::with_trash(false))
        }
        fn unsubscribed(&mut self, sid: &SubId) {
            self.0.unsubscribed(sid)
        }
        fn subscribed(&mut self, sid: &SubId, src: u8, subs: &[Subscription]) {
            self.0.subscribed(sid, src, subs)
        }
        fn restored(&mut self, sid: &SubId, src: u8, found: bool) {
            self.0.restored(sid, src, found)
        }
        fn purged(&mut self, sid: &SubId) {
            self.0.purged(sid)
        }
        fn mark(&mut self, sid: &SubId, post: u8, thumb: i8) {
            self.0.mark(sid, post, thumb)
        }
        fn sync(&mut self, world: &World, whole: bool) {
            self.0.sync(world, whole)
        }
        fn observe(&self) -> Obs {
            self.0.observe()
        }
    }
    // Without a trash, nothing is ever in it, here or there.
    let history = [
        Ev::Subscribe(0),
        Ev::Import(0),
        Ev::Sync { whole: true },
        Ev::Unsubscribe(0),
    ];
    let mut world = World::default();
    let mut model = Model::default();
    let mut client = Old::new();
    for ev in history {
        step(ev, &mut world, &mut model, &mut client);
    }
    let now = client.observe();
    assert!(now.trash.is_empty() && now.kept.is_empty(), "{now:?}");
    assert!(now.reading.is_empty(), "deleted at once: {now:?}");
}

// --------------------------------------------------------------- controls

/// Holds everything it ever saw: every subscription, every row, every
/// trash entry, never letting go.
struct AlwaysTrue {
    seen: Obs,
}

impl AlwaysTrue {
    fn see(&mut self, world: &World) {
        for s in world.subs() {
            self.seen.subs.insert(s.id);
        }
        for (k, m) in world.rows() {
            self.seen.reading.insert(k, m);
        }
        for id in world.trash.keys() {
            self.seen.trash.insert(id.clone());
        }
    }
}

impl Client for AlwaysTrue {
    fn new() -> Self {
        AlwaysTrue {
            seen: Obs::default(),
        }
    }
    fn unsubscribed(&mut self, sid: &SubId) {
        self.seen.trash.insert(sid.clone());
    }
    fn subscribed(&mut self, sid: &SubId, _: u8, _: &[Subscription]) {
        self.seen.subs.insert(sid.clone());
    }
    fn restored(&mut self, sid: &SubId, _: u8, _: bool) {
        self.seen.subs.insert(sid.clone());
    }
    fn purged(&mut self, _: &SubId) {}
    fn mark(&mut self, sid: &SubId, post: u8, thumb: i8) {
        self.seen.reading.insert(
            (sid.clone(), post),
            Mark {
                read: true,
                thumb: Some(thumb),
            },
        );
    }
    fn sync(&mut self, world: &World, _: bool) {
        self.see(world);
    }
    fn observe(&self) -> Obs {
        self.seen.clone()
    }
}

/// Holds nothing at all.
struct AlwaysFalse;

impl Client for AlwaysFalse {
    fn new() -> Self {
        AlwaysFalse
    }
    fn unsubscribed(&mut self, _: &SubId) {}
    fn subscribed(&mut self, _: &SubId, _: u8, _: &[Subscription]) {}
    fn restored(&mut self, _: &SubId, _: u8, _: bool) {}
    fn purged(&mut self, _: &SubId) {}
    fn mark(&mut self, _: &SubId, _: u8, _: i8) {}
    fn sync(&mut self, _: &World, _: bool) {}
    fn observe(&self) -> Obs {
        Obs::default()
    }
}

/// Today's unsubscribe on a blyg that does keep a trash: the rows are
/// deleted at once, and the blyg's trash list is never read.
struct Deletes(Real);

impl Client for Deletes {
    fn new() -> Self {
        Deletes(Real::with_trash(false))
    }
    fn unsubscribed(&mut self, sid: &SubId) {
        self.0.unsubscribed(sid)
    }
    fn subscribed(&mut self, sid: &SubId, src: u8, subs: &[Subscription]) {
        self.0.subscribed(sid, src, subs)
    }
    fn restored(&mut self, sid: &SubId, src: u8, found: bool) {
        self.0.restored(sid, src, found)
    }
    fn purged(&mut self, sid: &SubId) {
        self.0.purged(sid)
    }
    fn mark(&mut self, sid: &SubId, post: u8, thumb: i8) {
        self.0.mark(sid, post, thumb)
    }
    fn sync(&mut self, world: &World, whole: bool) {
        self.0.sync(world, whole)
    }
    fn observe(&self) -> Obs {
        self.0.observe()
    }
}

/// Which law a control breaks first, over the fixed seeds: `None` if it
/// passes them all (then the laws are not looking).
fn first_broken<C: Client>() -> Option<String> {
    FIXED_SEEDS.iter().find_map(|s| run_seed::<C>(*s).err())
}

#[test]
fn trash_model_an_always_true_burrow_breaks_a_law() {
    let broke = first_broken::<AlwaysTrue>().expect("holding everything must break a law");
    eprintln!("always true: {broke}");
    assert!(
        broke.contains("(b)") || broke.contains("(c)") || broke.contains("(e)"),
        "{broke}"
    );
}

#[test]
fn trash_model_an_always_false_burrow_breaks_a_law() {
    let broke = first_broken::<AlwaysFalse>().expect("holding nothing must break a law");
    eprintln!("always false: {broke}");
    assert!(
        broke.contains("(a)") || broke.contains("(b)") || broke.contains("(e)"),
        "{broke}"
    );
}

#[test]
fn trash_model_deleting_on_unsubscribe_breaks_a_law() {
    let broke = first_broken::<Deletes>().expect("deleting at once must break a law");
    eprintln!("deletes: {broke}");
}

/// One history written out: unsubscribe a source with marks, and restore
/// it; its rows come back at once, marked as they were.
#[test]
fn trash_model_a_restore_brings_the_marks_back_at_once() {
    let history = [
        Ev::Subscribe(1),
        Ev::Import(1),
        Ev::Sync { whole: true },
        Ev::Mark(1, 0, 1),
        Ev::Mark(1, 2, -1),
        Ev::Unsubscribe(1),
        Ev::Restore(1),
    ];
    check::<Real>(&history).unwrap();
    // And the same history fails a control that deletes.
    assert!(check::<Deletes>(&history).is_err());
}
