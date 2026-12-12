//! Laws of the one list order, each judged by an independent model of the
//! studio's comparator. The model is written from blygger-studio 0.78's
//! `reading-data.ts` (`identitySql` and `readingData`'s `order`), never
//! from [`crate::order`]: it reads each row's true times as the generator
//! made them (whole numbers, not the strings Burrow parses), and says
//!
//! - an own post is at its `updated` on the blyg, which a publish sets and
//!   a saved working copy doesn't move (`model.ts` `publish`,
//!   `updateWorkingCopy`'s `CASE WHEN version = 0`);
//! - an imported post is at the earlier of its `updated` and its
//!   `observed_at` (`CASE WHEN updated < observed THEN updated ELSE
//!   observed END`), its `observed_at` alone when it has no `updated`;
//! - both to the whole second (`strftime('%Y-%m-%dT%H:%M:%SZ', …)`);
//! - ties: `at DESC, source ASC, sub ASC, id ASC`, `'imported' < 'own'`.
//!
//! Each law runs over fixed seeds and one random seed; a failure names the
//! seed and the line that replays it. The two controls at the end are the
//! mistakes Burrow shipped (ties broken descending; your posts dated by when
//! the draft was made), each shown to break a law.

use std::collections::HashMap;

use crate::model::{Item, Kind, LocalId, OWN_SUBSCRIPTION, ReadingItem, ServerId, Status};

const ORIGIN: &str = "https://blyg.example.com";
/// 2026-11-15T10:00:00Z.
const BASE_MS: i64 = 1_763_200_800_000;
const FIXED_SEEDS: std::ops::RangeInclusive<u64> = 1..=48;
const SEED_VAR: &str = "ORDER_ORACLE_SEED";

/// xorshift64*: small, and the same on every platform.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

/// `ms` written the way one of the studio's, a feed's or Burrow's own
/// clocks writes it. The instant is `ms` exactly: a style without
/// milliseconds is only used for a whole second.
fn written(ms: i64, rng: &mut Rng) -> String {
    let iso = crate::util::iso_from_ms(ms); // 2026-11-15T10:00:00.123Z
    let whole = ms.rem_euclid(1000) == 0;
    match rng.below(4) {
        0 if whole => format!("{}Z", &iso[..19]),
        1 => iso.replace('Z', "+00:00"),
        2 => {
            let ahead = crate::util::iso_from_ms(ms + 2 * 3_600_000);
            ahead.replace('Z', "+02:00")
        }
        _ => iso,
    }
}

/// What the model knows of a row: its true time, in milliseconds.
#[derive(Debug, Clone, Copy)]
enum Truth {
    Imported { updated: Option<i64>, observed: i64 },
    Own { published: i64 },
}

#[derive(Debug, Clone)]
struct World {
    theirs: Vec<ReadingItem>,
    items: Vec<Item>,
    truth: HashMap<(String, String), Truth>,
}

fn reading_row(sub: &str, id: &str, updated: Option<String>, observed: String) -> ReadingItem {
    ReadingItem {
        subscription_id: sub.into(),
        remote_id: id.into(),
        subscription_title: sub.into(),
        origin: format!("https://{}.example.com/", sub.to_lowercase()),
        kind: Kind::Fragment,
        state: "current".into(),
        version: 1,
        created: updated.clone(),
        updated,
        observed_at: observed,
        content_md: format!("Sample note {id}"),
        content_html: String::new(),
        author: None,
        page: None,
        thumb: None,
        hoppers: vec![],
        pinned_version_retained: None,
        read_version: None,
        stub_of: None,
        forked_from: None,
        transclusions: vec![],
        lineage_known: true,
        source_url: None,
        generated: None,
        background: None,
    }
}

/// One of your posts: a draft made at `created`, published (its last
/// version) at `published`, and maybe edited here since.
fn own_item(sid: &str, status: Status, version: u32, created: String, published: String) -> Item {
    Item {
        local_id: LocalId(format!("local-{sid}")),
        server_id: Some(ServerId(sid.into())),
        kind: Kind::Fragment,
        status,
        version,
        dirty: false,
        content_md: format!("Own note {sid}"),
        created,
        updated: published.clone(),
        server_updated: Some(published),
        permalink: Some(format!("{ORIGIN}/f/{sid}")),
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

/// Ids drawn from a small alphabet, upper case included (it sorts before
/// lower case, bytewise, as SQLite's BINARY does).
fn some_id(rng: &mut Rng) -> String {
    const A: &[u8] = b"0189ABabyz";
    (0..4)
        .map(|_| A[rng.below(A.len() as u64) as usize] as char)
        .collect()
}

/// A reading list with many rows in the same second, imported and own.
fn world(seed: u64) -> World {
    let mut rng = Rng::new(seed);
    let subs = ["sub-a", "sub-B", "sub-c"];
    let mut w = World {
        theirs: vec![],
        items: vec![],
        truth: HashMap::new(),
    };
    let at = |rng: &mut Rng| {
        let ms = if rng.chance(30) { 0 } else { rng.below(1000) } as i64;
        BASE_MS + rng.below(6) as i64 * 1000 + ms
    };
    for _ in 0..(4 + rng.below(36)) {
        let sub = subs[rng.below(3) as usize];
        let id = some_id(&mut rng);
        if w.truth.contains_key(&(sub.to_string(), id.clone())) {
            continue;
        }
        let observed = at(&mut rng);
        let updated = match rng.below(10) {
            0 => None,
            // Dated ahead of when it came in (a wrong clock, a backfill).
            1 | 2 => Some(observed + rng.below(4000) as i64),
            _ => Some(observed - rng.below(4000) as i64),
        };
        let row = reading_row(
            sub,
            &id,
            updated.map(|u| written(u, &mut rng)),
            written(observed, &mut rng),
        );
        w.truth
            .insert((sub.to_string(), id), Truth::Imported { updated, observed });
        w.theirs.push(row);
    }
    for n in 0..rng.below(9) {
        let sid = format!("{}{n}", some_id(&mut rng));
        let published = at(&mut rng);
        // The draft was made earlier: days before, or the same second.
        let created = if rng.chance(25) {
            published
        } else {
            published - (1 + rng.below(9)) as i64 * 86_400_000
        };
        let (status, version) = if rng.chance(20) {
            (Status::Private, 0)
        } else {
            (Status::Public, 1 + rng.below(3) as u32)
        };
        let mut it = own_item(
            &sid,
            status,
            version,
            written(created, &mut rng),
            written(published, &mut rng),
        );
        if rng.chance(30) {
            // Edited here since, not yet published again.
            it = crate::store::saved_locally(&it, "Own note, edited here");
        }
        w.truth.insert(
            (OWN_SUBSCRIPTION.to_string(), sid),
            Truth::Own { published },
        );
        w.items.push(it);
    }
    w
}

/// The studio's order of `keys`, from the model alone.
fn model(world: &World, keys: &[(String, String)]) -> Vec<(String, String)> {
    let secs = |ms: i64| ms.div_euclid(1000);
    let mut keyed: Vec<_> = keys
        .iter()
        .map(|k| {
            let (at, source, sub) = match world.truth[k] {
                Truth::Own { published } => (secs(published), 1, String::new()),
                Truth::Imported { updated, observed } => {
                    let o = secs(observed);
                    (updated.map_or(o, |u| secs(u).min(o)), 0, k.0.clone())
                }
            };
            (std::cmp::Reverse(at), source, sub, k.1.clone(), k.clone())
        })
        .collect();
    keyed.sort();
    keyed.into_iter().map(|t| t.4).collect()
}

fn keys(rows: &[ReadingItem]) -> Vec<(String, String)> {
    rows.iter()
        .map(|r| (r.subscription_id.to_string(), r.remote_id.to_string()))
        .collect()
}

/// A way of listing a world: Burrow's, or a control's.
struct Lister {
    name: &'static str,
    list: fn(&World) -> Vec<ReadingItem>,
}

/// What every client does: the store's rows in list order, your rows
/// merged in (`own::merge`).
fn burrow(w: &World) -> Vec<ReadingItem> {
    let mut theirs = w.theirs.clone();
    crate::order::sort_reading(&mut theirs);
    crate::own::merge(theirs, crate::own::reading_rows(&w.items, ORIGIN))
}

const BURROW: Lister = Lister {
    name: "burrow",
    list: burrow,
};

fn seeds() -> Vec<u64> {
    let random = std::env::var(SEED_VAR)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(7, |d| d.as_nanos() as u64)
        });
    FIXED_SEEDS.chain([random]).collect()
}

fn replay(law: &str, seed: u64) -> String {
    format!("replay: {SEED_VAR}={seed} cargo test -p blyg-core order::oracle::{law}")
}

/// Law 1: the list is the model's order.
fn order_is_the_studios(l: &Lister, seed: u64) -> Result<(), String> {
    let w = world(seed);
    let got = keys(&(l.list)(&w));
    let want = model(&w, &got);
    if got.len() != w.truth.len() {
        return Err(format!(
            "{}: {} rows of {}",
            l.name,
            got.len(),
            w.truth.len()
        ));
    }
    (got == want).then_some(()).ok_or_else(|| {
        format!(
            "{}: listed\n  {got:?}\nthe studio lists\n  {want:?}",
            l.name
        )
    })
}

/// Law 2: listing part of the rows keeps their relative order.
fn filtering_keeps_relative_order(l: &Lister, seed: u64) -> Result<(), String> {
    let w = world(seed);
    let all = keys(&(l.list)(&w));
    type Part = (&'static str, fn(&str) -> bool);
    let parts: [Part; 3] = [
        ("one blyg", |s| s == "sub-a"),
        ("yours", |s| s == OWN_SUBSCRIPTION),
        ("not yours", |s| s != OWN_SUBSCRIPTION),
    ];
    for (what, keep) in parts {
        let mut part = w.clone();
        part.theirs.retain(|r| keep(&r.subscription_id));
        if !keep(OWN_SUBSCRIPTION) {
            part.items.clear();
        }
        let got = keys(&(l.list)(&part));
        let want: Vec<_> = all.iter().filter(|k| keep(&k.0)).cloned().collect();
        if got != want {
            return Err(format!(
                "{}: {what}: {got:?}, in the whole list {want:?}",
                l.name
            ));
        }
    }
    Ok(())
}

/// Law 3: saving one of your posts' working copy moves nothing; publishing
/// it puts it at its publish time.
fn yours_move_on_publish_only(l: &Lister, seed: u64) -> Result<(), String> {
    let mut w = world(seed);
    let before = keys(&(l.list)(&w));
    for i in 0..w.items.len() {
        let mut saved = w.clone();
        saved.items[i] = crate::store::saved_locally(&w.items[i], "Edited again, here");
        let after = keys(&(l.list)(&saved));
        if after != before {
            return Err(format!(
                "{}: saving {:?} moved the list\n  {before:?}\n→ {after:?}",
                l.name, w.items[i].server_id
            ));
        }
    }
    let mut rng = Rng::new(seed ^ 0xA5A5);
    for i in 0..w.items.len() {
        let at = BASE_MS + rng.below(8000) as i64;
        let it = &mut w.items[i];
        let when = crate::util::iso_from_ms(at);
        if it.status == Status::Public {
            it.version += 1;
        }
        it.dirty = false;
        it.updated = when.clone();
        it.server_updated = Some(when);
        let sid = it
            .server_id
            .as_ref()
            .map(|s| s.0.clone())
            .unwrap_or_default();
        w.truth.insert(
            (OWN_SUBSCRIPTION.to_string(), sid),
            Truth::Own { published: at },
        );
        let got = keys(&(l.list)(&w));
        let want = model(&w, &got);
        if got != want {
            return Err(format!(
                "{}: after publishing {:?}\n  {got:?}\nthe studio lists\n  {want:?}",
                l.name, w.items[i].server_id
            ));
        }
    }
    Ok(())
}

/// Law 4: a tie breaks the same way in the store as in `order.rs` (and so
/// in `own::merge`, which law 1 reads).
fn the_store_breaks_ties_alike(seed: u64) -> Result<(), String> {
    let w = world(seed);
    let s = crate::store::Store::open_in_memory().map_err(|e| e.to_string())?;
    let kinds = ["sub-a", "sub-B", "sub-c"]
        .into_iter()
        .map(|k| (k.into(), crate::model::SubscriptionKind::Blyg))
        .collect();
    s.merge_reading(&w.theirs, true, &kinds)
        .map_err(|e| e.to_string())?;
    let mut sorted = w.theirs.clone();
    crate::order::sort_reading(&mut sorted);
    let (got, want) = (keys(&s.reading()), keys(&sorted));
    (got == want)
        .then_some(())
        .ok_or_else(|| format!("the store lists\n  {got:?}\norder.rs\n  {want:?}"))
}

fn holds(law: &str, check: impl Fn(u64) -> Result<(), String>) {
    for seed in seeds() {
        if let Err(e) = check(seed) {
            panic!("{law} fails for seed {seed}: {e}\n{}", replay(law, seed));
        }
    }
}

/// Whether `check` finds a counterexample on some fixed seed.
fn caught(check: impl Fn(u64) -> Result<(), String>) -> bool {
    FIXED_SEEDS.into_iter().any(|s| check(s).is_err())
}

#[test]
fn law_order_is_the_studios() {
    holds("law_order_is_the_studios", |s| {
        order_is_the_studios(&BURROW, s)
    });
}

#[test]
fn law_filtering_keeps_relative_order() {
    holds("law_filtering_keeps_relative_order", |s| {
        filtering_keeps_relative_order(&BURROW, s)
    });
}

#[test]
fn law_yours_move_on_publish_only() {
    holds("law_yours_move_on_publish_only", |s| {
        yours_move_on_publish_only(&BURROW, s)
    });
}

#[test]
fn law_the_store_breaks_ties_alike() {
    holds(
        "law_the_store_breaks_ties_alike",
        the_store_breaks_ties_alike,
    );
}

/// The worlds reach the cases the laws are about: rows in the same second
/// from two blygs, and one of yours in a second a blyg's row shares; a
/// post edited here; one published long after its draft was made.
#[test]
fn the_worlds_reach_the_ties() {
    let (mut two_subs, mut own_tie, mut edited, mut late) = (0, 0, 0, 0);
    for seed in FIXED_SEEDS {
        let w = world(seed);
        let mut by_second: HashMap<i64, Vec<&str>> = HashMap::new();
        for (k, t) in &w.truth {
            let ms = match *t {
                Truth::Own { published } => published,
                Truth::Imported { updated, observed } => {
                    updated.map_or(observed, |u| u.min(observed))
                }
            };
            by_second.entry(ms.div_euclid(1000)).or_default().push(&k.0);
        }
        let groups = by_second.values();
        two_subs += groups
            .clone()
            .filter(|g| g.contains(&"sub-a") && g.contains(&"sub-c"))
            .count();
        own_tie += groups
            .filter(|g| g.contains(&OWN_SUBSCRIPTION) && g.iter().any(|s| *s != OWN_SUBSCRIPTION))
            .count();
        edited += w.items.iter().filter(|i| i.dirty).count();
        late += w.items.iter().filter(|i| i.created < i.updated).count();
    }
    assert!(two_subs >= 20, "same-second rows of two blygs: {two_subs}");
    assert!(own_tie >= 10, "your post in a blyg's second: {own_tie}");
    assert!(edited >= 10, "posts edited here: {edited}");
    assert!(late >= 20, "published after the draft was made: {late}");
}

// ---- the controls: the mistakes Burrow shipped, each caught by a law ----

/// Ties broken descending (Burrow through 0.32: sub, then id, descending).
fn descending_ties(w: &World) -> Vec<ReadingItem> {
    let mut all = w.theirs.clone();
    all.extend(crate::own::reading_rows(&w.items, ORIGIN));
    all.sort_by(|a, b| {
        b.sort_at()
            .cmp(&a.sort_at())
            .then_with(|| b.subscription_id.cmp(&a.subscription_id))
            .then_with(|| b.remote_id.cmp(&a.remote_id))
    });
    all
}

/// Your posts dated by when the draft was made (Burrow through 0.32).
fn dated_by_draft(w: &World) -> Vec<ReadingItem> {
    let mut theirs = w.theirs.clone();
    crate::order::sort_reading(&mut theirs);
    let mine = crate::own::reading_rows(&w.items, ORIGIN)
        .into_iter()
        .zip(w.items.iter().filter(|i| i.status != Status::Draft))
        .map(|(mut r, it)| {
            r.created = Some(it.created.clone());
            r.updated = Some(it.created.clone());
            r.observed_at = it.created.clone();
            r
        })
        .collect();
    crate::own::merge(theirs, mine)
}

#[test]
fn a_descending_tie_break_breaks_the_order_law() {
    let l = Lister {
        name: "descending ties",
        list: descending_ties,
    };
    assert!(caught(|s| order_is_the_studios(&l, s)));
}

#[test]
fn dating_your_posts_by_their_draft_breaks_the_publish_law() {
    let l = Lister {
        name: "dated by draft",
        list: dated_by_draft,
    };
    assert!(caught(|s| yours_move_on_publish_only(&l, s)));
    assert!(caught(|s| order_is_the_studios(&l, s)));
}
