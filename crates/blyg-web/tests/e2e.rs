//! A contract test of Burrow in a browser against a REAL local studio
//! (`wrangler dev`): its Rust read path (`Pager` → `live_items` /
//! `live_reading` → `reading_view`), run natively over HTTP exactly as
//! `www/live.js` drives it, must list Reading in native Burrow's order
//! (`LiveBackend` → `blyg_core::own::merge` → `vm::order`), the one order of
//! `blyg_core::order`.
//!
//! `#[ignore]`d: run it with `scripts/e2e-local.sh`, which starts two
//! Workers and sets `BLYG_E2E_URL`, `BLYG_E2E_TOKEN`, `BLYG_E2E_URL_B` and
//! `BLYG_E2E_TOKEN_B`. It publishes on both: never point it at a real blyg.

use std::time::Duration;

use blyg_core::api::Api;
use blyg_core::api::auth::Credential;
use blyg_core::{Backend, Kind, LiveBackend, LocalId, SubId, SyncOptions};
use blyg_web::Burrow;
use blyg_web::live::Pager;
use serde_json::Value;

fn local(var: &str) -> String {
    let url = std::env::var(var)
        .unwrap_or_else(|_| panic!("{var} not set: run scripts/e2e-local.sh"))
        .trim_end_matches('/')
        .to_string();
    assert!(
        url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost"),
        "e2e tests only ever run against a local Worker, not {url}"
    );
    url
}

fn token(var: &str) -> String {
    std::env::var(var).unwrap_or_else(|_| panic!("{var} not set: run scripts/e2e-local.sh"))
}

fn backend(dir: &std::path::Path, url: &str, tok: &str) -> LiveBackend {
    let opts = SyncOptions {
        start_worker: false,
        reading_pages: 50,
        reading_gap: Duration::ZERO,
        ..SyncOptions::default()
    };
    LiveBackend::open_with(dir, url, Credential::Token(tok.to_string()), opts)
        .expect("open LiveBackend")
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .build()
}

/// `GET path` as the page's `call` does it: (status, body, Retry-After).
fn get(base: &str, tok: &str, path: &str) -> (u16, String, Option<String>) {
    let res = agent()
        .get(&format!("{base}{path}"))
        .set("authorization", &format!("Bearer {tok}"))
        .call();
    match res {
        Ok(r) => {
            let ra = r.header("retry-after").map(str::to_string);
            (r.status(), r.into_string().unwrap_or_default(), ra)
        }
        Err(ureq::Error::Status(c, r)) => {
            let ra = r.header("retry-after").map(str::to_string);
            (c, r.into_string().unwrap_or_default(), ra)
        }
        Err(e) => panic!("GET {path}: {e}"),
    }
}

/// `readAll` in `www/live.js`: every page of a cursor-paged list.
fn read_all(base: &str, tok: &str, path: &str) -> String {
    let mut p = Pager::new(path, "", 100);
    while let Some(next) = p.next_path() {
        let (st, body, ra) = get(base, tok, &next);
        let err = p.feed(st, &body, ra);
        assert_eq!(err, "null", "GET {next}: {err}");
    }
    p.items()
}

fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as f64
}

/// Burrow in a browser, started and refreshed as `www/live.js` does.
struct Web {
    b: Burrow,
    base: String,
    tok: String,
}

impl Web {
    fn start(base: &str, tok: &str) -> Web {
        let (st, settings, _) = get(base, tok, "/api/settings");
        assert_eq!(st, 200, "{settings}");
        let public = Burrow::public_base(&settings, base);
        let mut w = Web {
            b: Burrow::new_live(now_ms(), None, None, &public),
            base: base.into(),
            tok: tok.into(),
        };
        // As `live.js` `start`: the settings (and with them the Feed's
        // `readerOrder`), then the lists.
        w.b.w_set_settings(&settings);
        // The capabilities `detect` read, as `start` hands them over: the
        // Background lens is read only on a blyg that serves it.
        let (st, caps, _) = get(base, tok, "/api/capabilities");
        assert_eq!(st, 200, "{caps}");
        let out: Value = serde_json::from_str(&w.b.wr_loaded("capabilities", &caps)).unwrap();
        assert!(out.get("error").is_none(), "{out}");
        w.refresh();
        w
    }

    /// The Feed in the list's own order, chronological, as chosen in the
    /// sources pane (shown at once; the PATCH it asks for isn't sent, so
    /// the blyg's setting stays as it was).
    fn chronological(&mut self) {
        let r: Value =
            serde_json::from_str(&self.b.wr_set_reader_order("newest")).expect("an answer");
        assert!(r.get("error").is_none(), "{r}");
    }

    /// A whole refresh: the items, then the reading list and hoppers.
    fn refresh(&mut self) {
        let items = read_all(&self.base, &self.tok, "/api/items");
        let out: Value = serde_json::from_str(&self.b.live_items(&items)).unwrap();
        assert!(out.get("error").is_none(), "{out}");
        let rows = read_all(&self.base, &self.tok, "/api/reading/imported");
        let hops = read_all(&self.base, &self.tok, "/api/hoppers");
        self.b.live_reading(&rows, &hops);
        // The studio's Background lens, read again after the list, as
        // `web-reading.js` `bgEnsure` does when Rust says it's wanted.
        if self.b.wr_bg_wanted() {
            let spec: Value = serde_json::from_str(&self.b.wr_list("background")).unwrap();
            let path = spec["path"].as_str().expect("a lens path");
            let query = spec["query"].as_str().unwrap_or_default();
            let limit = spec["limit"].as_u64().expect("a page size") as u32;
            let mut p = Pager::new(path, query, limit);
            while let Some(next) = p.next_path() {
                let (st, body, ra) = get(&self.base, &self.tok, &next);
                let err = p.feed(st, &body, ra);
                assert_eq!(err, "null", "GET {next}: {err}");
            }
            let out: Value =
                serde_json::from_str(&self.b.wr_loaded("background", &p.items())).unwrap();
            assert!(out.get("error").is_none(), "{out}");
            assert!(!self.b.wr_bg_wanted(), "the lens was just read");
        }
    }

    /// The Reading stream's keys, in the order shown.
    fn reading(&self) -> Vec<String> {
        let v: Value = serde_json::from_str(&self.b.reading_view(now_ms(), "", false)).unwrap();
        v["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["key"].as_str().unwrap().to_string())
            .collect()
    }

    /// The Posts list's ids (server ids, live), in the order shown.
    fn posts(&self) -> Vec<String> {
        let v: Value = serde_json::from_str(&self.b.view(now_ms())).unwrap();
        v["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["id"].as_str().unwrap().to_string())
            .collect()
    }
}

/// Native Burrow's Reading list (`reading/own.rs` `reading_with_own`, less
/// the hopper-only rows this test makes none of), as keys, in its stream
/// (no Background).
///
/// The core e2e, run first, leaves on `a` what this has to model:
/// - private posts: your rows are your published AND private posts
///   (`own::reading_rows`);
/// - posts the studio places in Background: each row is placed by its
///   lens, as `reading_with_own` places it;
/// - a withdrawn post of yours given the Foreground choice: listed in its
///   place, as `with_background` lists it (and the studio's reader does).
fn native_reading(me: &LiveBackend) -> Vec<String> {
    use blyg_web::reading::sources_vm::is_background;
    me.sync_now().unwrap();
    let origin = me.base_url().expect("a live backend has a base");
    let items = me.items();
    let key = |r: &blyg_core::ReadingItem| format!("{}|{}", r.subscription_id, r.remote_id);
    let mut rows =
        blyg_core::own::merge(me.reading(), blyg_core::own::reading_rows(&items, &origin));
    // `background_rows`: the blygs' tombstones and your withdrawn posts.
    let mut background = me.background_reading();
    background.extend(
        items
            .iter()
            .filter_map(|i| blyg_core::own::withdrawn_row(i, &origin)),
    );
    if let Some(set) = me.background_set() {
        set.annotate(&mut rows);
        set.annotate(&mut background);
    }
    // `with_background`: the stream, then the withdrawn posts placed in
    // the foreground, once each, merged into it.
    let rows: Vec<_> = blyg_web::reading::vm::order(rows)
        .into_iter()
        .filter(|r| !is_background(r))
        .collect();
    let mut seen: std::collections::HashSet<String> = rows.iter().map(key).collect();
    let foreground: Vec<_> = background
        .into_iter()
        .filter(|r| r.background.is_some() && !is_background(r))
        .filter(|r| seen.insert(key(r)))
        .collect();
    blyg_core::own::merge(rows, foreground)
        .iter()
        .map(key)
        .collect()
}

fn wait_until(what: &str, timeout: Duration, f: impl FnMut() -> bool) {
    blyg_core::wait::until_within(timeout, what, f);
}

fn sid(b: &LiveBackend, id: &LocalId) -> String {
    b.item(id).and_then(|i| i.server_id).expect("a server id").0
}

fn publish(b: &LiveBackend, text: &str) -> (LocalId, String) {
    let id = b.create_draft(Kind::Fragment, text).unwrap();
    b.sync_now().unwrap();
    b.publish(&id, None).expect("publish");
    let s = sid(b, &id);
    (id, s)
}

fn tag() -> String {
    format!(
        "{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    )
}

/// Unsubscribes when dropped, so a test that panics first doesn't leave the
/// subscription behind for the next one to meet as a 409 "already
/// subscribed". Both tests here share blyg `a` and subscribe to the same
/// blyg `b`, so one left behind fails whatever runs next. blyg-core's e2e
/// has its own (`e2e/mod.rs`); this file is a separate test binary in
/// another crate, so it keeps one here, and
/// `crates/blyg-core/tests/it/e2e/subscribe_guard.rs` checks that every
/// subscribe in this file is bound to it.
struct Unsub<'a>(&'a LiveBackend, SubId);

impl Drop for Unsub<'_> {
    fn drop(&mut self) {
        let _ = self.0.unsubscribe(&self.1);
        // --- web 0.78 --- and out of the trash (studio 0.78), so the next
        // subscribe to the same source starts fresh, not restored. Before
        // 0.78 there's no trash: this fails, and nothing is left.
        let _ = self.0.purge_subscription(&self.1);
    }
}

/// The studio's Background rules turned off on a blyg while a test runs,
/// and back as they were when it's dropped (a panic included). These tests
/// publish many posts seconds apart, which the rules (`burst`,
/// `superseded`, …) put in Background, so which of them the Feed lists
/// would be the rules' call, not the one these tests check. An explicit
/// placement and a withdrawal still count.
struct RulesOff(Api, Vec<(String, bool)>);

impl RulesOff {
    fn on(url: &str, tok: &str) -> RulesOff {
        let api = Api::new(url, Credential::Token(tok.to_string()));
        let was = api
            .background_rules()
            .unwrap()
            .map(|r| r.rules)
            .unwrap_or_default();
        for (rule, on) in &was {
            if *on {
                api.put_background_rule(rule, false).unwrap();
            }
        }
        RulesOff(api, was)
    }
}

impl Drop for RulesOff {
    fn drop(&mut self) {
        for (rule, on) in &self.1 {
            if *on {
                let _ = self.0.put_background_rule(rule, true);
            }
        }
    }
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn web_reading_and_posts_follow_native_order() {
    let (url_a, url_b) = (local("BLYG_E2E_URL"), local("BLYG_E2E_URL_B"));
    let tok_a = token("BLYG_E2E_TOKEN");
    let _rules = RulesOff::on(&url_a, &tok_a);
    let tok_b = std::env::var("BLYG_E2E_TOKEN_B").unwrap_or_else(|_| tok_a.clone());
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = backend(d1.path(), &url_a, &tok_a);
    let source = backend(d2.path(), &url_b, &tok_b);
    let t = tag();

    // `b` publishes 30 posts, a few to each second (ties included).
    let mut posts = Vec::new();
    for i in 0..30 {
        posts.push(publish(&source, &format!("Sample note {i:02} ({t})")));
        if i % 3 == 2 {
            blyg_core::wait::wall_clock(Duration::from_millis(1100));
        }
    }

    // `a` subscribes: the backfill imports them all in about one second.
    let sub = me.subscribe(&url_b, Some("Sample notes")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    let held = |me: &LiveBackend| {
        me.sync_now().unwrap();
        let reading = me.reading();
        posts
            .iter()
            .all(|(_, rid)| reading.iter().any(|r| &r.remote_id == rid))
    };
    wait_until("the backfill", Duration::from_secs(60), || held(&me));

    let mut web = Web::start(&url_a, &tok_a);
    // The list's order (native's `vm::order`), not the pace-layered places
    // laid over it, which `studio69_tests.rs` checks against blyg-core's.
    web.chronological();
    let native = native_reading(&me);
    let shown = web.reading();
    assert_eq!(shown, native, "Burrow web lists Reading as native Burrow");
    // And your own rows are the ones the studio's reader lists (its
    // default lens, which a token holding `owner:private` sees whole):
    // the reference, so the two Burrows can't agree on a list it doesn't
    // show.
    let own_keys = |keys: Vec<String>| {
        let mut v: Vec<String> = keys
            .into_iter()
            .filter(|k| k.starts_with(&format!("{}|", blyg_core::OWN_SUBSCRIPTION)))
            .collect();
        v.sort();
        v
    };
    let studio_own = own_keys(
        studio_lens(&url_a, &tok_a, "")
            .into_iter()
            .map(|(s, r)| format!("{s}|{r}"))
            .collect(),
    );
    assert_eq!(
        own_keys(shown.clone()),
        studio_own,
        "your rows in Reading are the studio reader's"
    );
    // Newest first by the posts' own dates, whatever the import order.
    // Only this test's posts: `b` may hold others (the core e2e, run first
    // by e2e-local.sh, publishes there too).
    let want_keys: Vec<String> = posts
        .iter()
        .map(|(_, rid)| format!("{}|{rid}", sub.id))
        .collect();
    let ours: Vec<&String> = shown.iter().filter(|k| want_keys.contains(k)).collect();
    assert_eq!(ours.len(), 30);
    let want: Vec<String> = posts
        .iter()
        .rev()
        .map(|(_, rid)| format!("{}|{rid}", sub.id))
        .collect();
    let mut by_date = me.reading();
    by_date.retain(|r| want_keys.contains(&format!("{}|{}", r.subscription_id, r.remote_id)));
    blyg_core::order::sort_reading(&mut by_date);
    let by_date: Vec<String> = by_date
        .iter()
        .map(|r| format!("{}|{}", r.subscription_id, r.remote_id))
        .collect();
    assert_eq!(ours, by_date.iter().collect::<Vec<_>>());
    // Published one after another: at worst ties within a second, never
    // an older post above a newer one's second.
    let pos = |k: &String| ours.iter().position(|x| *x == k).unwrap();
    assert!(pos(&want[0]) < 3, "the newest post is in the top second");
    assert!(
        pos(&want[29]) >= 27,
        "the oldest post is in the last second"
    );

    // `b` republishes an old post; once `a` polls, it tops both lists.
    let (old_id, old_rid) = &posts[4];
    blyg_core::wait::wall_clock(Duration::from_millis(1100));
    source
        .save(old_id, &format!("Sample note 04, revised ({t})"))
        .unwrap();
    source.sync_now().unwrap();
    source.publish(old_id, Some("revised")).unwrap();
    let api = Api::new(&url_a, Credential::Token(tok_a.clone()));
    let key = format!("{}|{old_rid}", sub.id);
    wait_until("the republish to arrive", Duration::from_secs(60), || {
        api.resync_subscription(&sub.id).unwrap();
        me.sync_now().unwrap();
        me.reading()
            .iter()
            .any(|r| &r.remote_id == old_rid && r.version >= 2)
    });
    web.refresh();
    let shown = web.reading();
    assert_eq!(shown[0], key, "the republished post moves to the top");
    assert_eq!(shown, native_reading(&me));

    // `a` publishes three posts inside one second: `updated DESC, id DESC`
    // in Posts, the studio reader's order among the Reading rows, on the
    // web as natively.
    let mut mine = Vec::new();
    for attempt in 0..5 {
        // Start just after a second turns over.
        let ms = now_ms() as u64 % 1000;
        blyg_core::wait::wall_clock(Duration::from_millis(1000 - ms + 20));
        let ids: Vec<LocalId> = (0..3)
            .map(|i| {
                me.create_draft(Kind::Fragment, &format!("Own post {i} ({t}, {attempt})"))
                    .unwrap()
            })
            .collect();
        me.sync_now().unwrap();
        for id in &ids {
            me.publish(id, None).expect("publish");
        }
        me.sync_now().unwrap();
        let updated: Vec<String> = ids.iter().map(|i| me.item(i).unwrap().updated).collect();
        if updated.iter().all(|u| *u == updated[0]) {
            mine = ids.iter().map(|i| sid(&me, i)).collect();
            break;
        }
    }
    assert_eq!(mine.len(), 3, "three publishes landed in one second");
    let mut want = mine.clone();
    want.sort_by(|a, b| b.cmp(a));
    web.refresh();
    let posts_shown: Vec<String> = web
        .posts()
        .into_iter()
        .filter(|id| mine.contains(id))
        .collect();
    assert_eq!(posts_shown, want, "Posts: updated DESC, id DESC");
    let native_posts: Vec<String> = me
        .items()
        .iter()
        .filter_map(|i| i.server_id.as_ref().map(|s| s.0.clone()))
        .filter(|id| mine.contains(id))
        .collect();
    assert_eq!(native_posts, want, "native Posts: the same");
    // `/api/items` (the studio's own order) agrees.
    let server: Vec<String> =
        serde_json::from_str::<Vec<Value>>(&read_all(&url_a, &tok_a, "/api/items"))
            .unwrap()
            .iter()
            .filter_map(|v| v["id"].as_str().map(str::to_string))
            .filter(|id| mine.contains(id))
            .collect();
    assert_eq!(server, want, "the studio's order");
    let shown = web.reading();
    let own_rows: Vec<String> = shown
        .iter()
        .filter_map(|k| k.strip_prefix("~own|"))
        .filter(|id| mine.iter().any(|m| m == id))
        .map(str::to_string)
        .collect();
    // Reading breaks a tie its own way (`id ASC`, `order::tie_cmp`), not
    // Posts' `id DESC`: the studio's chronological reader is the reference.
    let studio_rows: Vec<String> = studio_lens(&url_a, &tok_a, "order=newest")
        .into_iter()
        .filter(|(s, r)| s == blyg_core::OWN_SUBSCRIPTION && mine.contains(r))
        .map(|(_, r)| r)
        .collect();
    assert_eq!(studio_rows.len(), 3, "the studio's reader lists all three");
    assert_eq!(
        own_rows, studio_rows,
        "Reading: yours in the studio's order"
    );
    assert_eq!(shown, native_reading(&me), "and the whole list as native");
    eprintln!(
        "web order: {} reading rows, {} posts, matched native",
        shown.len(),
        web.posts().len()
    );
    me.unsubscribe(&sub.id).unwrap();
}

// ------------------------------------------------- shelf × background

/// A `GET /api/reading` entry's key, as Burrow keys rows: `(sub, id)`,
/// your own posts as `("~own", id)`.
fn entry_key(v: &Value) -> Option<(String, String)> {
    if let Some(own) = v.get("own").filter(|o| o.is_object()) {
        return Some((
            blyg_core::OWN_SUBSCRIPTION.to_string(),
            own.get("id")?.as_str()?.to_string(),
        ));
    }
    let imp = v.get("imported").filter(|o| o.is_object())?;
    Some((
        imp.get("subscriptionId")?.as_str()?.to_string(),
        imp.get("remoteId")?.as_str()?.to_string(),
    ))
}

/// One studio lens, every page, in its order (`query`: `shelf=true`,
/// `background=true`, or "" for the default).
fn studio_lens(base: &str, tok: &str, query: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let mut path = String::from("/api/reading?limit=50");
        if !query.is_empty() {
            path.push_str(&format!("&{query}"));
        }
        if let Some(c) = &cursor {
            let esc: String = c
                .bytes()
                .map(|b| match b {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                        (b as char).to_string()
                    }
                    _ => format!("%{b:02X}"),
                })
                .collect();
            path.push_str(&format!("&cursor={esc}"));
        }
        let (st, body, _) = get(base, tok, &path);
        assert_eq!(st, 200, "{path}: {body}");
        let page: Value = serde_json::from_str(&body).unwrap();
        out.extend(
            page["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(entry_key),
        );
        match page["page"]["nextCursor"].as_str() {
            Some(c) => cursor = Some(c.to_string()),
            None => return out,
        }
    }
}

/// Native Burrow's three lenses, built as the app builds them: the rows of
/// `reading/own.rs` `reading_with_own` (the reading list, your posts, the
/// withdrawn ones, each placed by the studio's Background lens), then
/// `sources_vm::in_source` for All and Background, and the shelf's keys
/// over those rows for Shelf (`State::refilter`).
struct Lenses {
    all: Vec<(String, String)>,
    background: Vec<(String, String)>,
    shelf: Vec<(String, String)>,
}

fn native_lenses(me: &LiveBackend) -> Lenses {
    use blyg_web::reading::sources_vm::{Smart, Source, in_source};
    let origin = me.base_url().expect("connected");
    let items = me.items();
    let mut rows = blyg_core::own::merge(me.reading(), blyg_core::own::rows(&items, &origin));
    rows.extend(me.background_reading());
    rows.extend(
        items
            .iter()
            .filter_map(|i| blyg_core::own::withdrawn_row(i, &origin)),
    );
    if let Some(set) = me.background_set() {
        set.annotate(&mut rows);
    }
    let key = |r: &blyg_core::ReadingItem| (r.subscription_id.to_string(), r.remote_id.to_string());
    let now = chrono::Utc::now();
    let filed = std::collections::HashMap::new();
    let lens = |s: Smart| {
        rows.iter()
            .filter(|r| in_source(r, &Source::Smart(s), &filed, now))
            .map(key)
            .collect::<Vec<_>>()
    };
    let held: std::collections::HashSet<_> = rows.iter().map(key).collect();
    Lenses {
        all: lens(Smart::All),
        background: lens(Smart::Background),
        shelf: me
            .shelf_entries()
            .into_iter()
            .map(|e| (e.sub.to_string(), e.remote_id.to_string()))
            .filter(|k| held.contains(k))
            .collect(),
    }
}

/// --- shelf sync × background --- (studio 0.61) A post both on the shelf
/// and in Background, one only shelved, one only in Background and one
/// neither, theirs and yours: Burrow's Shelf, Background and All lenses
/// list each of them as the studio's own `GET /api/reading?shelf=true`,
/// `?background=true` and default do, and the Shelf in the studio's order.
/// Then the shelved Background post is withdrawn.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn shelf_and_background_lenses_match_the_studio() {
    use blyg_core::background::Placement;
    use blyg_core::shelf::Entry;
    let (url_a, url_b) = (local("BLYG_E2E_URL"), local("BLYG_E2E_URL_B"));
    let tok_a = token("BLYG_E2E_TOKEN");
    let tok_b = std::env::var("BLYG_E2E_TOKEN_B").unwrap_or_else(|_| tok_a.clone());
    let api = Api::new(&url_a, Credential::Token(tok_a.clone()));
    if !api.serves_background().unwrap() {
        eprintln!("skipped: this studio doesn't serve Background");
        return;
    }
    // Background here is the placements this test makes, not the rules'.
    let _rules = RulesOff::on(&url_a, &tok_a);
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = backend(d1.path(), &url_a, &tok_a);
    let source = backend(d2.path(), &url_b, &tok_b);
    let t = tag();
    let (both_local, both) = publish(&source, &format!("Shelved and in Background ({t})"));
    let (_, shelved) = publish(&source, &format!("Shelved only ({t})"));
    let (_, backed) = publish(&source, &format!("In Background only ({t})"));
    let (_, plain) = publish(&source, &format!("Neither ({t})"));
    let (_, mine) = publish(&me, &format!("Mine, shelved and in Background ({t})"));
    let sub = me.subscribe(&url_b, Some("Sample tide notes")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    wait_until("the backfill", Duration::from_secs(60), || {
        me.sync_now().unwrap();
        let r = me.reading();
        [&both, &shelved, &backed, &plain]
            .iter()
            .all(|id| r.iter().any(|x| &&x.remote_id == id))
    });
    me.sync_now().unwrap();
    assert!(me.background_served(), "studio 0.61 serves Background");

    let theirs = |id: &str| (sub.id.to_string(), id.to_string());
    let own = (blyg_core::OWN_SUBSCRIPTION.to_string(), mine.clone());
    // Shelved in this order: mine, both, shelved.
    for k in [&own, &theirs(&both), &theirs(&shelved)] {
        me.set_entry_on_shelf(&Entry::new(k.0.clone(), k.1.clone()), true)
            .unwrap();
    }
    me.sync_now().unwrap();
    for k in [&own, &theirs(&both), &theirs(&backed)] {
        me.set_reading_placement(
            &(k.0.as_str().into(), k.1.as_str().into()),
            false,
            Some(Placement::Background),
        )
        .unwrap();
    }
    me.sync_now().unwrap();

    let ours = [
        theirs(&both),
        theirs(&shelved),
        theirs(&backed),
        theirs(&plain),
        own.clone(),
    ];
    let check = |what: &str| {
        let studio_shelf = studio_lens(&url_a, &tok_a, "shelf=true");
        let studio_bg = studio_lens(&url_a, &tok_a, "background=true");
        let studio_all = studio_lens(&url_a, &tok_a, "");
        let n = native_lenses(&me);
        let only = |v: &[(String, String)]| -> Vec<(String, String)> {
            v.iter().filter(|k| ours.contains(k)).cloned().collect()
        };
        assert_eq!(
            only(&n.shelf),
            only(&studio_shelf),
            "{what}: Shelf, in order"
        );
        let set = |v: Vec<(String, String)>| {
            let mut v = v;
            v.sort();
            v
        };
        assert_eq!(
            set(only(&n.background)),
            set(only(&studio_bg)),
            "{what}: Background"
        );
        assert_eq!(set(only(&n.all)), set(only(&studio_all)), "{what}: All");
        eprintln!(
            "{what}: shelf {:?}, background {}, all {} of ours: Burrow = studio",
            only(&n.shelf).len(),
            only(&n.background).len(),
            only(&n.all).len()
        );
        (only(&studio_shelf), only(&studio_bg), only(&studio_all))
    };
    let (shelf, bg, all) = check("placed and shelved");
    // What the studio says (so the comparison can't pass vacuously): the
    // Shelf holds its posts whatever their placement.
    assert_eq!(shelf, vec![own.clone(), theirs(&both), theirs(&shelved)]);
    assert_eq!(bg.len(), 3, "{bg:?}");
    assert!(!all.contains(&theirs(&both)) && all.contains(&theirs(&shelved)));

    // The shelved Background post is withdrawn on `b`.
    source.withdraw(&both_local, Some("retracted")).unwrap();
    api.resync_subscription(&sub.id).unwrap();
    wait_until("the withdrawal", Duration::from_secs(60), || {
        me.sync_now().unwrap();
        me.background_reading()
            .iter()
            .chain(me.reading().iter())
            .any(|r| r.remote_id == both && r.state == "tombstone")
    });
    check("withdrawn");

    // Clean up for the next test: choices cleared, shelf emptied.
    for k in &ours {
        let _ = me.set_reading_placement(&(k.0.as_str().into(), k.1.as_str().into()), false, None);
        let _ = me.set_entry_on_shelf(&Entry::new(k.0.clone(), k.1.clone()), false);
    }
    me.sync_now().unwrap();
    me.unsubscribe(&sub.id).unwrap();
}

// ------------------------------------------------------------ studio 0.78

/// A `{req}` the page would `call`: (status, body).
fn send(base: &str, tok: &str, req: &Value) -> (u16, String) {
    let method = req["method"].as_str().expect("a method");
    let url = format!("{base}{}", req["path"].as_str().expect("a path"));
    let r = agent()
        .request(method, &url)
        .set("authorization", &format!("Bearer {tok}"));
    let res = match req.get("body").filter(|b| !b.is_null()) {
        Some(b) => r.send_json(b.clone()),
        None => r.call(),
    };
    match res {
        Ok(r) => (r.status(), r.into_string().unwrap_or_default()),
        Err(ureq::Error::Status(c, r)) => (c, r.into_string().unwrap_or_default()),
        Err(e) => panic!("{method} {url}: {e}"),
    }
}

fn val(s: String) -> Value {
    serde_json::from_str(&s).unwrap_or_else(|e| panic!("{e}: {s}"))
}

/// `socialAvatar` and `linksBlogroll` (studio 0.78): reported, switched
/// one at a time by the web's Settings sheet and by the desktop's Site
/// sheet (`SiteConfig::patch`), each write naming that key alone, and put
/// back as they were.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn settings_0_78_switch_on_the_web_and_the_desktop() {
    let url = local("BLYG_E2E_URL");
    let tok = token("BLYG_E2E_TOKEN");
    let mut w = Web::start(&url, &tok);
    let form = val(w.b.w_settings_form());
    if form["form"]["socialAvatar"].is_null() {
        eprintln!("skipped: this studio doesn't report socialAvatar (before 0.78)");
        return;
    }
    let was_avatar = form["form"]["socialAvatar"].as_bool().unwrap();
    let was_roll = form["form"]["linksBlogroll"]
        .as_bool()
        .expect("linksBlogroll too");

    // The web: one switch, one key.
    let mut f = form["form"].clone();
    f["linksBlogroll"] = Value::Bool(!was_roll);
    let r = val(w.b.w_settings_save(&f.to_string()));
    assert_eq!(
        r["req"]["body"],
        serde_json::json!({ "linksBlogroll": !was_roll })
    );
    let (st, body) = send(&url, &tok, &r["req"]);
    let saved = val(w.b.w_settings_answer(st, &body, &url));
    assert!(saved.get("error").is_none(), "{saved}");
    let (_, now, _) = get(&url, &tok, "/api/settings");
    let now: Value = serde_json::from_str(&now).unwrap();
    assert_eq!(now["linksBlogroll"], !was_roll);
    assert_eq!(
        now["socialAvatar"], was_avatar,
        "the other key is untouched"
    );

    // The desktop: the same through the Site sheet's partial write.
    let api = Api::new(&url, Credential::Token(tok.clone()));
    let base = api.site_config().unwrap().expect("the site settings");
    assert_eq!(base.social_avatar, Some(was_avatar));
    assert_eq!(base.links_blogroll, Some(!was_roll));
    let mut form = base.clone();
    form.social_avatar = Some(!was_avatar);
    let patch = form.patch(&base);
    assert_eq!(patch.keys().collect::<Vec<_>>(), ["socialAvatar"]);
    let after = api.put_site_config(patch).unwrap();
    assert_eq!(after.social_avatar, Some(!was_avatar));
    assert_eq!(after.links_blogroll, Some(!was_roll));

    // As they were.
    let mut back = after.clone();
    back.social_avatar = Some(was_avatar);
    back.links_blogroll = Some(was_roll);
    api.put_site_config(back.patch(&after)).unwrap();
    let end = api.site_config().unwrap().unwrap();
    assert_eq!(
        (end.social_avatar, end.links_blogroll),
        (Some(was_avatar), Some(was_roll))
    );
}

/// The unsubscribe trash in a browser (studio 0.78, contract 7.5.0):
/// unsubscribing on the web lists the source in the trash with its days
/// left, Restore brings it back to Sources, and Delete now takes it out
/// for good, each through the requests the page sends.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn the_web_trash_restores_and_deletes() {
    let (url_a, url_b) = (local("BLYG_E2E_URL"), local("BLYG_E2E_URL_B"));
    let tok_a = token("BLYG_E2E_TOKEN");
    let tok_b = std::env::var("BLYG_E2E_TOKEN_B").unwrap_or_else(|_| tok_a.clone());
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = backend(d1.path(), &url_a, &tok_a);
    let source = backend(d2.path(), &url_b, &tok_b);
    let t = tag();
    publish(&source, &format!("web trash {t}"));
    let mut w = Web::start(&url_a, &tok_a);
    if w.b.wr_list("trash") == "null" {
        eprintln!("skipped: this studio keeps no unsubscribe trash (before 0.78)");
        return;
    }
    let sub = me
        .subscribe(&url_b, Some(&format!("Web trash {t}")))
        .unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    let id = sub.id.to_string();
    let read_subs = |w: &mut Web| {
        let subs = read_all(&w.base, &w.tok, "/api/subscriptions");
        w.b.wr_loaded("subs", &subs);
    };
    let read_trash = |w: &mut Web| {
        let spec = val(w.b.wr_list("trash"));
        let (st, body, _) = get(&w.base, &w.tok, spec["path"].as_str().unwrap());
        assert_eq!(st, 200, "{body}");
        w.b.wr_loaded("trash", &body);
    };
    let act = |w: &mut Web, action: &str| -> Value {
        let args = serde_json::json!({ "id": id }).to_string();
        let r = val(w.b.wr_do(action, &args, now_ms()));
        let req = r
            .get("req")
            .unwrap_or_else(|| panic!("{action}: {r}"))
            .clone();
        let (st, body) = send(&w.base, &w.tok, &req);
        val(w.b.wr_done(action, &args, st, &body, now_ms()))
    };
    let in_trash = |w: &Web| -> Option<Value> {
        val(w.b.wr_trash_view(now_ms()))["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == id.as_str())
            .cloned()
    };
    read_subs(&mut w);
    assert_eq!(
        val(w.b.wr_subs_view(now_ms()))["confirm"],
        blyg_core::trash::UNSUBSCRIBE_CONFIRM
    );

    let gone = act(&mut w, "unsubscribe");
    assert_eq!(
        gone["toast"],
        blyg_core::trash::UNSUBSCRIBED_TO_TRASH,
        "{gone}"
    );
    read_trash(&mut w);
    let entry = in_trash(&w).expect("the studio lists it in the trash");
    assert!(
        entry["line"].as_str().unwrap().ends_with("30 days left"),
        "{entry}"
    );
    assert_eq!(val(w.b.wr_trash_view(now_ms()))["writes"], true);

    let back = act(&mut w, "trash_restore");
    assert_eq!(
        back["toast"],
        blyg_core::trash::restored_toast(&format!("Web trash {t}")),
        "{back}"
    );
    read_subs(&mut w);
    read_trash(&mut w);
    assert!(in_trash(&w).is_none());
    assert!(
        val(w.b.wr_subs_view(now_ms()))["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == id.as_str()),
        "back in Sources"
    );

    act(&mut w, "unsubscribe");
    read_trash(&mut w);
    assert!(in_trash(&w).is_some());
    let purged = act(&mut w, "trash_purge");
    assert_eq!(purged["toast"], blyg_core::trash::PURGED, "{purged}");
    read_trash(&mut w);
    assert!(in_trash(&w).is_none());
    // Again: it already left.
    let again = act(&mut w, "trash_purge");
    assert_eq!(again["toast"], blyg_core::trash::ALREADY_GONE, "{again}");
}

// ------------------------------------------------------------ studio 0.80

/// Stale Refs in a browser (studio 0.79/0.80): a thread whose quoted
/// fragment moved on is refreshed from its row through the request the
/// page sends, the row says what happened, and the run is listed first
/// under Quote refresh.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_stale_refs_row_refreshes_its_thread() {
    let url = local("BLYG_E2E_URL");
    let tok = token("BLYG_E2E_TOKEN");
    let mut w = Web::start(&url, &tok);
    let paths = val(w.b.sr_paths());
    let Some(runs_path) = paths["runs"].as_str().map(str::to_string) else {
        eprintln!("skipped: this studio has no quote refresh (before 0.79)");
        return;
    };
    let d = tempfile::tempdir().unwrap();
    let me = backend(d.path(), &url, &tok);
    let t = tag();
    let (frag, frag_sid) = publish(
        &me,
        &format!("{t} the pier at low water. It smells of salt."),
    );
    let thread = me
        .create_draft(
            Kind::Thread,
            &format!("{t} on piers\n\n![[{frag_sid}]]\n> It smells of salt.\n\nIt does."),
        )
        .unwrap();
    me.sync_now().unwrap();
    me.publish(&thread, None).expect("publish the thread");
    let thread_sid = sid(&me, &thread);
    me.save(
        &frag,
        &format!("{t} the pier at low water. It smells of salt. Always."),
    )
    .unwrap();
    me.publish(&frag, None).unwrap();

    let r = val(w.b.sr_run_request(&thread_sid));
    let req = r.get("req").unwrap_or_else(|| panic!("{r}")).clone();
    assert_eq!(req["body"]["threads"][0], thread_sid.as_str(), "{req}");
    let (st, body) = send(&url, &tok, &req);
    let ran = val(w.b.sr_ran(&thread_sid, st, &body));
    assert!(ran.get("error").is_none(), "{ran}");
    let said = ran["outcome"]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("{ran}"));
    assert!(!said.is_empty(), "{ran}");

    let (st, body, _) = get(&url, &tok, &runs_path);
    let n = val(w.b.sr_runs_loaded(st, &body));
    assert!(n["n"].as_u64().unwrap() >= 1, "{n}");
    let view = val(w.b.sr_view(now_ms()));
    assert_eq!(view["canRun"], true, "{view}");
    assert_eq!(view["outcome"]["text"], said, "the latest outcome on top");
    assert!(!view["runs"].as_array().unwrap().is_empty(), "{view}");
}

/// A passage stub in a browser (studio 0.80.0): the blyg makes the stub
/// from the selection the page sends, quoting just that passage; a
/// passage it can't match is refused, and the whole post is asked for
/// instead with studio's note.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_passage_stub_quotes_just_the_passage() {
    let (url_a, url_b) = (local("BLYG_E2E_URL"), local("BLYG_E2E_URL_B"));
    let tok_a = token("BLYG_E2E_TOKEN");
    let tok_b = std::env::var("BLYG_E2E_TOKEN_B").unwrap_or_else(|_| tok_a.clone());
    let probe = Web::start(&url_a, &tok_a);
    if val(probe.b.sr_paths())["runs"].is_null() {
        eprintln!("skipped: before studio 0.80 a stub can't take a selection");
        return;
    }
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = backend(d1.path(), &url_a, &tok_a);
    let source = backend(d2.path(), &url_b, &tok_b);
    let t = tag();
    let (_, rid) = publish(
        &source,
        &format!("{t} the tide ran high this morning. The gulls came in over the wall."),
    );
    let sub = me
        .subscribe(&url_b, Some(&format!("Passage stub {t}")))
        .unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    wait_until("the post is held", Duration::from_secs(60), || {
        me.sync_now().unwrap();
        me.reading().iter().any(|r| r.remote_id == rid)
    });
    let mut w = Web::start(&url_a, &tok_a);
    let key = format!("{}|{}", sub.id, rid);
    assert!(w.reading().contains(&key), "{key} in Reading");

    let r = val(w
        .b
        .rd_stub_request(&key, " The gulls came in over the wall. "));
    let req = r.get("req").unwrap_or_else(|| panic!("{r}")).clone();
    assert_eq!(req["body"]["selection"], "The gulls came in over the wall.");
    let (st, body) = send(&url_a, &tok_a, &req);
    assert!((200..300).contains(&st), "{st} {body}");
    let made = val(w.b.rd_stub_answer(st, &body));
    let id = made["id"]
        .as_str()
        .unwrap_or_else(|| panic!("{made}"))
        .to_string();
    let (st, item, _) = get(&url_a, &tok_a, &format!("/api/items/{id}"));
    assert_eq!(st, 200, "{item}");
    let item = val(item);
    let md = item["contentMd"]
        .as_str()
        .or_else(|| item["item"]["contentMd"].as_str())
        .unwrap_or_else(|| panic!("{item}"))
        .to_string();
    assert!(md.contains("> The gulls came in over the wall."), "{md}");
    assert!(
        !md.contains(&format!("> {t} the tide")),
        "just the passage: {md}"
    );
    let _ = send(
        &url_a,
        &tok_a,
        &serde_json::json!({ "method": "DELETE", "path": format!("/api/items/{id}") }),
    );

    // Words the post doesn't hold: refused, then the whole post.
    let r = val(w.b.rd_stub_request(&key, "Nothing like this is in it."));
    let (st, body) = send(&url_a, &tok_a, &r["req"]);
    assert!(
        !(200..300).contains(&st),
        "an unmatched passage is refused: {body}"
    );
    let whole = val(w.b.rd_stub_whole_request(&key));
    let toast = whole["toast"].as_str().unwrap_or_default();
    assert!(
        toast.contains("quotes the whole post"),
        "studio's note: {whole}"
    );
    assert!(whole["req"]["body"].get("selection").is_none(), "{whole}");
    let (st, body) = send(&url_a, &tok_a, &whole["req"]);
    assert!((200..300).contains(&st), "{st} {body}");
    let made = val(w.b.rd_stub_answer(st, &body));
    let id = made["id"]
        .as_str()
        .unwrap_or_else(|| panic!("{made}"))
        .to_string();
    let _ = send(
        &url_a,
        &tok_a,
        &serde_json::json!({ "method": "DELETE", "path": format!("/api/items/{id}") }),
    );
}
