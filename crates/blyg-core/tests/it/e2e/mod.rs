//! End-to-end tests against a REAL local blyg Worker (`wrangler dev`).
//!
//! Every test is `#[ignore]`, so `cargo test` never needs a Worker. Run them
//! with `scripts/e2e-local.sh`, which starts the Worker(s) and sets:
//!
//! - `BLYG_E2E_URL`   the Worker under test (e.g. `http://127.0.0.1:18787`)
//! - `BLYG_E2E_TOKEN` its `BLYG_OWNER_TOKEN`, or on studio 0.28+ a manual
//!   token minted with every owner scope (`reading:state` too, on 0.39+)
//! - `BLYG_E2E_TOKEN_B` the same for `BLYG_E2E_URL_B` (studio 0.28+ only;
//!   without it, `b` takes `a`'s credential)
//! - `BLYG_E2E_OWNER_PASSWORD` its studio password, always: the browser
//!   sign-in tests act as the owner in a browser with it
//! - `BLYG_E2E_PASSWORD` its studio password; when set, everything signs in
//!   with it instead of the token
//! - `BLYG_E2E_STOCK` set for a stock blygger-studio (no docs/SERVER.md
//!   extensions): the tests of fork-only features say so and skip
//! - `BLYG_E2E_URL_B` a second, independent Worker (the subscription source)
//! - `BLYG_E2E_CTL`   `scripts/e2e-wrangler.sh`, to stop/start instance `a`
//!   mid-test (the offline case)
//!
//! Run with `--test-threads=1`: the offline test takes the Worker down.
//! Never point these at a real blyg: they publish, withdraw and pin.

// Studio 0.64 parity: one file per work package (each may `use super::*`;
// the helpers below are visible to them).
mod agentic_driver; // --- agentic driver ---
mod background;
mod clear_stub; // Clear Reply (studio 0.83 "clear stub")
mod conditional;
mod lens_arming; // --- reading cadence ---
mod links;
mod maths;
mod private_items; // --- private items ---
mod reading_order; // studio 0.78's Reading order, both orders
mod setup_settings; // Set Up Your Blyg… and Mode: PATCH /api/settings (studio 0.83)
mod sign_in_path;
mod studio069;
mod studio071;
mod studio080; // studio 0.79-0.80: quote refresh, the editorial queue, in response to
mod studio083; // studio 0.81-0.83: impyrt sources, video clips, dated at first publish
mod subscribe_guard;
mod tangle;
mod trash; // --- trash --- studio 0.78's unsubscribe trash

use std::collections::HashSet;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use crate::common::contract;

use blyg_core::api::auth::{self, Credential};
use blyg_core::api::{Api, ConnectError, verify_connection};
use blyg_core::browse::{BrowseVia, LinkTarget, NewBrowseStep};
use blyg_core::*;
use serde_json::{Value, json};

// ---------------------------------------------------------------- harness

struct E2e {
    url: String,
    /// How everything signs in: the token, or the password when given.
    cred: Credential,
    /// That credential's secret (to check it never leaks).
    secret: String,
    /// A stock blygger-studio: no fork extensions.
    stock: bool,
}

fn e2e() -> E2e {
    let url = std::env::var("BLYG_E2E_URL")
        .expect("BLYG_E2E_URL not set: run scripts/e2e-local.sh")
        .trim_end_matches('/')
        .to_string();
    assert!(
        url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost"),
        "e2e tests only ever run against a local Worker, not {url}"
    );
    let (cred, secret) = match std::env::var("BLYG_E2E_PASSWORD") {
        Ok(p) => (Credential::Password(p.clone()), p),
        Err(_) => {
            let t = std::env::var("BLYG_E2E_TOKEN").expect("BLYG_E2E_TOKEN not set");
            (Credential::Token(t.clone()), t)
        }
    };
    let stock = std::env::var_os("BLYG_E2E_STOCK").is_some();
    E2e {
        url,
        cred,
        secret,
        stock,
    }
}

fn url_b() -> String {
    let url = std::env::var("BLYG_E2E_URL_B")
        .expect("BLYG_E2E_URL_B not set: run scripts/e2e-local.sh")
        .trim_end_matches('/')
        .to_string();
    assert!(url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost"));
    url
}

/// The credential for `url_b()`: its own minted token, else `a`'s.
fn cred_b() -> Credential {
    std::env::var("BLYG_E2E_TOKEN_B")
        .map(Credential::Token)
        .unwrap_or_else(|_| e2e().cred)
}

fn opts(worker: bool) -> SyncOptions {
    SyncOptions {
        debounce: Duration::from_millis(150),
        pull_interval: Duration::from_secs(3600),
        backoff_initial: Duration::from_millis(200),
        backoff_max: Duration::from_millis(800),
        start_worker: worker,
        reading_pages: 4,
        lineage_fetches: 20,
        reading_gap: Duration::ZERO,
        server_backoff_initial: Duration::from_millis(200),
        server_backoff_max: Duration::from_millis(800),
        ..SyncOptions::default()
    }
}

/// Sync timings for `reading_is_walked_only_when_reading_moves`.
fn walk_opts() -> SyncOptions {
    SyncOptions {
        full_pull_every: Duration::from_secs(1),
        full_pull_max: Duration::from_secs(4),
        ..opts(false)
    }
}

fn backend_at(dir: &Path, url: &str, cred: Credential, worker: bool) -> LiveBackend {
    LiveBackend::open_with(dir, url, cred, opts(worker)).expect("open LiveBackend")
}

fn manual(dir: &Path) -> LiveBackend {
    let e = e2e();
    backend_at(dir, &e.url, e.cred.clone(), false)
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .build()
}

/// Unauthenticated GET → (status, body).
fn public_get(url: &str) -> (u16, String) {
    match agent().get(url).call() {
        Ok(r) => (r.status(), r.into_string().unwrap_or_default()),
        Err(ureq::Error::Status(c, r)) => (c, r.into_string().unwrap_or_default()),
        Err(e) => panic!("GET {url}: {e}"),
    }
}

fn public_json(url: &str) -> Value {
    let (status, body) = public_get(url);
    assert_eq!(status, 200, "GET {url} → {status}: {body}");
    serde_json::from_str(&body).unwrap_or_else(|e| panic!("{url}: {e}: {body}"))
}

/// Owner call made directly (as the web studio or another device would),
/// with the token or a studio session. `/api` is host-rooted.
fn owner(method: &str, base: &str, path: &str, body: Option<Value>) -> (u16, Value) {
    owner_as(&e2e().cred, method, base, path, body)
}

/// [`owner`] with a given credential (`cred_b()` for `url_b()`).
fn owner_as(
    cred: &Credential,
    method: &str,
    base: &str,
    path: &str,
    body: Option<Value>,
) -> (u16, Value) {
    let req = agent().request(method, &format!("{base}{path}"));
    let req = match cred {
        Credential::Token(t) => req.set("authorization", &format!("Bearer {t}")),
        Credential::OAuth(s) => req.set(
            "authorization",
            &format!("Bearer {}", s.access_token().expect("access token")),
        ),
        Credential::Password(p) => {
            let s = studio_login(base, p);
            req.set("cookie", &format!("{}={s}", auth::SESSION_COOKIE))
        }
    };
    let res = match body {
        Some(b) => req.send_json(b),
        None => req.call(),
    };
    let (status, text) = match res {
        Ok(r) => (r.status(), r.into_string().unwrap_or_default()),
        Err(ureq::Error::Status(c, r)) => (c, r.into_string().unwrap_or_default()),
        Err(e) => panic!("{method} {path}: {e}"),
    };
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

/// `GET path` as the owner must answer 200 with a body that matches
/// upstream's OpenAPI contract.
fn conforms(method: &str, base: &str, path: &str) -> Value {
    let (st, v) = owner(method, base, path, None);
    let (p, _) = path.split_once('?').unwrap_or((path, ""));
    let segs: Vec<&str> = p.trim_start_matches('/').split('/').collect();
    if let Err(e) = contract::current().check_response(method, &segs, st, &v) {
        panic!("{method} {path} broke the contract: {e}\n{v}");
    }
    assert_eq!(st, 200, "{method} {path}: {v}");
    v
}

fn server_item(sid: &str) -> Value {
    let e = e2e();
    conforms("GET", &e.url, &format!("/api/items/{sid}"))
}

/// The item's private revision on the server now.
fn server_rev(sid: &str) -> u64 {
    server_item(sid)["revision"]
        .as_u64()
        .expect("contract 5 items carry a revision")
}

fn wait_until(what: &str, timeout: Duration, f: impl FnMut() -> bool) {
    wait_every(what, timeout, Duration::from_millis(50), f);
}

/// [`wait_until`], looking every `step` (a slow server-side job).
fn wait_every(what: &str, timeout: Duration, step: Duration, f: impl FnMut() -> bool) {
    assert!(
        wait::poll_until(timeout, step, f),
        "timed out waiting for {what}"
    );
}

fn sid_of(b: &LiveBackend, id: &LocalId) -> String {
    b.item(id)
        .and_then(|i| i.server_id)
        .expect("item has a server id")
        .0
}

/// A unique marker so tests sharing one Worker never match each other's items.
fn tag(name: &str) -> String {
    format!(
        "{name}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )
}

/// A draft pushed to the server and published as v1.
fn published(b: &LiveBackend, kind: Kind, text: &str, note: Option<&str>) -> (LocalId, String) {
    let id = b.create_draft(kind, text).unwrap();
    b.sync_now().unwrap();
    let out = b.publish(&id, note).expect("publish");
    assert_eq!(out.version, 1);
    let sid = sid_of(b, &id);
    (id, sid)
}

fn ctl(args: &[&str]) {
    let ctl = std::env::var("BLYG_E2E_CTL").expect("BLYG_E2E_CTL not set");
    let st = Command::new(ctl).args(args).status().expect("run e2e ctl");
    assert!(st.success(), "ctl {args:?} failed");
}

// ------------------------------------------------------------------ tests

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn connect_and_verify() {
    let e = e2e();
    assert!(verify_connection(&e.url, e.cred.clone()).is_ok());
    match &e.cred {
        Credential::Token(_) => {
            assert_eq!(
                verify_connection(&e.url, "definitely-not-the-token"),
                Err(ConnectError::WrongToken)
            );
            // The API lives under the blyg's mount: under another path
            // there is no contract-5 studio.
            assert_eq!(
                verify_connection(&format!("{}/not-a-blyg", e.url), e.cred.clone()),
                Err(ConnectError::Outdated)
            );
        }
        Credential::Password(_) => {
            assert_eq!(
                verify_connection(&e.url, Credential::Password("definitely not it".into())),
                Err(ConnectError::WrongPassword)
            );
            // No studio under that path (this Worker is mounted at the root).
            assert_eq!(
                verify_connection(&format!("{}/not-a-blyg", e.url), e.cred.clone()),
                Err(ConnectError::NoStudio)
            );
        }
        Credential::OAuth(_) => unreachable!("the suite signs in with a token or password"),
    }
    // Nothing listening.
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = closed.local_addr().unwrap().port();
    drop(closed);
    assert_eq!(
        verify_connection(&format!("http://127.0.0.1:{port}"), e.cred.clone()),
        Err(ConnectError::Unreachable)
    );
    assert!(
        ConnectError::MissingExtensions
            .to_string()
            .contains("docs/SERVER.md")
    );
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn draft_autosaves_to_the_server() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = backend_at(dir.path(), &e.url, e.cred.clone(), true);
    let t = tag("autosave");
    let id = b.create_draft(Kind::Fragment, &t).unwrap();
    let text = format!("{t}\n\nsecond paragraph, typed later");
    b.save(&id, &format!("{t}\n\nsecond")).unwrap();
    b.save(&id, &text).unwrap();
    wait_until("the debounced push", Duration::from_secs(10), || {
        b.item(&id)
            .is_some_and(|i| i.server_id.is_some() && !i.pending_sync)
    });
    let sid = sid_of(&b, &id);
    let v = server_item(&sid);
    assert_eq!(v["contentMd"], text);
    assert_eq!(v["status"], "draft");
    wait_until("synced status", Duration::from_secs(5), || {
        b.sync_status() == SyncStatus::Synced
    });
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn publish_edit_pin_restore() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let t = tag("publish");
    let v1_text = format!("{t} first version");
    let (id, sid) = published(&b, Kind::Fragment, &v1_text, Some("first cut"));

    // The permalink resolves, and the public item document says v1.
    let it = b.item(&id).unwrap();
    assert_eq!(it.status, Status::Public);
    assert_eq!(it.version, 1);
    assert!(!it.dirty, "freshly published");
    let permalink = it.permalink.clone().expect("permalink");
    assert_eq!(permalink, format!("{}/f/{sid}", e.url));
    let (s, html) = public_get(&permalink);
    assert_eq!(s, 200);
    assert!(html.contains(&v1_text), "the page shows the text");
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    assert_eq!(doc["version"], 1);
    assert_eq!(doc["content_md"], v1_text);
    assert_eq!(doc["changelog"][0]["note"], "first cut");

    // Edit → publish v2.
    let v2_text = format!("{t} second version");
    b.save(&id, &v2_text).unwrap();
    assert!(b.item(&id).unwrap().dirty, "unpublished edits");
    let out = b.publish(&id, Some("second cut")).unwrap();
    assert_eq!(out.version, 2);
    assert!(!b.item(&id).unwrap().dirty);
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    assert_eq!(doc["version"], 2);
    assert_eq!(doc["content_md"], v2_text);

    // v1 isn't pinned: no pin document yet.
    let pin_url = format!("{}/items/{sid}/v1.json", e.url);
    assert_eq!(public_get(&pin_url).0, 404);
    b.pin(&id, 1).unwrap();
    let pin = public_json(&pin_url);
    assert_eq!(pin["content_md"], v1_text);
    assert_eq!(pin["pinned"], true);
    assert_eq!(pin["content_hash"], content_hash(&v1_text));
    let versions = b.versions(&id).unwrap();
    assert_eq!(versions.len(), 2);
    assert!(versions[0].pinned && !versions[1].pinned);
    // Pinning again is idempotent.
    b.pin(&id, 1).unwrap();

    // Immutable: a v3 doesn't change v1's pin.
    b.save(&id, &format!("{t} third version")).unwrap();
    b.publish(&id, None).unwrap();
    assert_eq!(public_json(&pin_url)["content_md"], v1_text);

    // Restore v1: working copy only, nothing published, version stays.
    b.restore(&id, 1).unwrap();
    let it = b.item(&id).unwrap();
    assert_eq!(it.content_md, v1_text);
    assert_eq!(it.version, 3);
    assert!(it.dirty, "restored text is an unpublished edit");
    assert!(!it.pending_sync, "the restore happened server-side");
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    assert_eq!(doc["version"], 3);
    assert_eq!(doc["content_md"], format!("{t} third version"));
    assert_eq!(server_item(&sid)["contentMd"], v1_text);
    // A pull agrees (no phantom conflict or edit).
    b.sync_now().unwrap();
    let it = b.item(&id).unwrap();
    assert!(!it.conflict);
    assert_eq!(it.content_md, v1_text);
}

/// The server's `dirty` for an item (a boolean, or 0/1).
fn server_dirty(v: &Value) -> bool {
    v["dirty"] == json!(true) || v["dirty"] == json!(1)
}

/// Discard changes: `restore` of the version the post has published
/// (upstream's "discard changes"), with the sync worker running. An edit
/// already on the blyg and one still waiting in the outbox both go; nothing
/// pushes the old text back afterwards, and the public post never moves.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn discard_changes_goes_back_to_the_published_version() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = backend_at(dir.path(), &e.url, e.cred.clone(), true);
    let t = tag("discard");
    let v1_text = format!("{t} as published");
    let (id, sid) = published(&b, Kind::Fragment, &v1_text, None);

    // An edit that reached the blyg…
    let pushed = format!("{t} an edit on the blyg");
    b.save(&id, &pushed).unwrap();
    b.sync_now().unwrap();
    assert_eq!(server_item(&sid)["contentMd"], pushed);
    assert!(server_dirty(&server_item(&sid)));
    // …then one still waiting for its push.
    b.save(&id, &format!("{t} an edit still on this Mac"))
        .unwrap();
    assert!(b.item(&id).unwrap().pending_sync);

    b.restore(&id, 1).unwrap();
    let it = b.item(&id).unwrap();
    assert_eq!(it.content_md, v1_text, "the editor holds v1 again");
    assert_eq!(it.version, 1, "nothing published");
    assert!(!it.pending_sync, "the waiting save went with the edits");
    let server = server_item(&sid);
    assert_eq!(server["contentMd"], v1_text);
    assert_eq!(
        it.dirty,
        server_dirty(&server),
        "local agrees with the blyg"
    );
    if e.stock {
        // Studio 0.42+: discarding leaves the copy clean.
        assert!(!it.dirty, "clean again");
    }

    // Past the debounce and a pull: the old text never comes back.
    wait::wall_clock(Duration::from_millis(600));
    b.sync_now().unwrap();
    assert_eq!(server_item(&sid)["contentMd"], v1_text);
    let it = b.item(&id).unwrap();
    assert_eq!(it.content_md, v1_text);
    assert!(!it.conflict && !it.pending_sync);
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    assert_eq!(doc["version"], 1);
    assert_eq!(doc["content_md"], v1_text);

    // Typing again after the discard is an ordinary edit.
    let again = format!("{v1_text}, and a second thought");
    b.save(&id, &again).unwrap();
    b.sync_now().unwrap();
    assert_eq!(server_item(&sid)["contentMd"], again);
    assert!(b.item(&id).unwrap().dirty);
}

/// Discard changes on a version that disclosed generated text. Before
/// studio 0.72.3 the published words come back, but upstream leaves
/// `dirty` set (a restore couldn't carry the provenance back), and the
/// local copy says so too. From 0.72.3 (studio#184, migration 0063) each
/// version keeps the working copy it was published from, with its
/// provenance, and discard gives back both, clean, here as on the blyg.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn discard_changes_on_a_generated_version_stays_unpublished() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let t = tag("discard-gen");
    let (_, src) = published(&b, Kind::Fragment, &format!("{t} a source"), None);
    // Text generated in the app: disclosed with its provenance before
    // contract 7, by naming its model and source in the `impyrt` form on a
    // studio that records them (0.83).
    let id = if takes_client_provenance() || studio083::names_impyrt_sources() {
        let text = format!("{t}\n\n[TK]sum up ![[{src}]][=]A short summary.[/TK]");
        let id = b.create_draft(Kind::Fragment, &t).unwrap();
        b.save_with_provenance(&id, &text, &[prov("test-model-1", &[&src])])
            .unwrap();
        b.sync_now().unwrap();
        id
    } else {
        // Contract 7: the blyg records provenance only for text it
        // generates itself.
        let _model = use_stand_in_model();
        let text = format!("{t}\n\n[TK]sum up ![[{src}]][/TK]");
        let id = b.create_draft(Kind::Fragment, &text).unwrap();
        b.sync_now().unwrap();
        if generate_with_model(&b, &id, || {}).is_none() {
            return;
        }
        id
    };
    let working = b.item(&id).unwrap().content_md;
    let out = b.publish(&id, None).unwrap();
    assert_eq!(out.version, 1);
    let sid = sid_of(&b, &id);
    let recorded = server_provenance(&sid);
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    assert_eq!(doc["generated"].as_array().map(Vec::len), Some(1), "{doc}");
    let published_md = doc["content_md"].as_str().unwrap().to_string();

    b.save(&id, &format!("{t} rewritten by hand")).unwrap();
    b.restore(&id, 1).unwrap();
    let it = b.item(&id).unwrap();
    assert!(!it.pending_sync);
    let server = server_item(&sid);
    if studio_version(&e.url).is_some_and(|v| v >= (0, 72, 3)) {
        assert_eq!(it.content_md, working, "the scope, as published from");
        assert_eq!(server["contentMd"], working.as_str());
        assert_eq!(server_provenance(&sid), recorded, "its provenance too");
        assert!(!server_dirty(&server), "{server}");
        assert!(!it.dirty, "clean, here as on the blyg");
    } else {
        assert_eq!(it.content_md, published_md, "the published words");
        assert!(server_dirty(&server));
        assert!(it.dirty, "still unpublished: v1 had generated text");
    }
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn set_kind_before_first_publish() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());

    // Local-only draft: just changes kind; the first POST carries it.
    let t = tag("kind-local");
    let a = b.create_draft(Kind::Fragment, &t).unwrap();
    b.set_kind(&a, Kind::Thread).unwrap();
    b.sync_now().unwrap();
    let sa = sid_of(&b, &a);
    assert_eq!(server_item(&sa)["kind"], "thread");

    // Server-side draft: PATCHed to the new kind under the same id.
    let t2 = tag("kind-remote");
    let c = b.create_draft(Kind::Fragment, &t2).unwrap();
    b.sync_now().unwrap();
    let old = sid_of(&b, &c);
    b.set_kind(&c, Kind::Thread).unwrap();
    b.sync_now().unwrap();
    let new = sid_of(&b, &c);
    assert_eq!(old, new, "the kind changes in place");
    assert_eq!(server_item(&new)["kind"], "thread");
    assert_eq!(server_item(&new)["contentMd"], t2);
    // Publishing it gives a thread permalink.
    let out = b.publish(&c, None).unwrap();
    assert_eq!(out.permalink, format!("{}/t/{new}", e.url));
    assert_eq!(public_get(&out.permalink).0, 200);
    // After publish the kind is fixed.
    assert!(matches!(
        b.set_kind(&c, Kind::Fragment),
        Err(CoreError::Rejected { status: 409, .. })
    ));
    // Only one local item per draft, even after pulls.
    let n = b.items().iter().filter(|i| i.content_md == t2).count();
    assert_eq!(n, 1);
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn fragment_limit_is_enforced_like_the_server() {
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());

    // 1001 plain chars: the server refuses, the client reports Rejected.
    let over = "x".repeat(1001);
    let id = b.create_draft(Kind::Fragment, &over).unwrap();
    assert!(b.item(&id).unwrap().over_limit());
    b.sync_now().unwrap();
    match b.publish(&id, None) {
        Err(CoreError::Rejected {
            status: 400,
            message,
            ..
        }) => assert!(message.contains("1000"), "{message}"),
        other => panic!("expected Rejected 400, got {:?}", other.map(|o| o.version)),
    }
    assert_eq!(b.item(&id).unwrap().version, 0, "nothing was published");

    // An emoji is 2 UTF-16 units on both sides: 998 + 🎺 = 1000 publishes…
    let at_limit = format!("{}🎺", "a".repeat(998));
    let ok = b.create_draft(Kind::Fragment, &at_limit).unwrap();
    let it = b.item(&ok).unwrap();
    assert_eq!(it.char_count(), 1000);
    assert!(!it.over_limit());
    b.sync_now().unwrap();
    assert_eq!(b.publish(&ok, None).unwrap().version, 1);

    // …and 999 + 🎺 = 1001 doesn't.
    let one_over = format!("{}🎺", "a".repeat(999));
    let bad = b.create_draft(Kind::Fragment, &one_over).unwrap();
    let it = b.item(&bad).unwrap();
    assert_eq!(it.char_count(), 1001);
    assert!(it.over_limit());
    b.sync_now().unwrap();
    assert!(matches!(
        b.publish(&bad, None),
        Err(CoreError::Rejected { status: 400, .. })
    ));

    // TK markup doesn't count, only its output (both sides strip it).
    let tk = format!(
        "{}[TK]a long instruction nobody sees[=]yz[/TK]",
        "b".repeat(998)
    );
    let tkid = b.create_draft(Kind::Fragment, &tk).unwrap();
    assert_eq!(b.item(&tkid).unwrap().char_count(), 1000);
    b.sync_now().unwrap();
    assert_eq!(b.publish(&tkid, None).unwrap().version, 1);
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn withdraw_leaves_a_tombstone() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let t = tag("withdraw");
    let (id, sid) = published(&b, Kind::Fragment, &t, None);
    let v = b.withdraw(&id, Some("changed my mind")).unwrap();
    assert_eq!(v, 2, "the endcap is v2");
    let it = b.item(&id).unwrap();
    assert_eq!(it.status, Status::Withdrawn);
    assert_eq!(it.version, 2);
    assert_eq!(it.kind, Kind::Fragment, "authored kind survives");
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    assert_eq!(doc["kind"], "withdrawn");
    assert_eq!(doc["content_md"], "");
    assert_eq!(doc["changelog"][1]["note"], "changed my mind");
    let versions = b.versions(&id).unwrap();
    assert!(versions[1].endcap);
    // Endcaps can't be pinned (refused locally, no request).
    assert!(matches!(
        b.pin(&id, 2),
        Err(CoreError::Rejected { status: 409, .. })
    ));
    // Published work is withdrawn, never deleted.
    assert!(matches!(
        b.delete_draft(&id),
        Err(CoreError::Rejected { status: 409, .. })
    ));
    // Withdrawing twice is refused by the server.
    assert!(matches!(
        b.withdraw(&id, None),
        Err(CoreError::Rejected { status: 409, .. })
    ));
    // A pull keeps it withdrawn.
    b.sync_now().unwrap();
    assert_eq!(b.item(&id).unwrap().status, Status::Withdrawn);
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn delete_draft_removes_it_everywhere() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let id = b.create_draft(Kind::Fragment, &tag("delete")).unwrap();
    b.sync_now().unwrap();
    let sid = sid_of(&b, &id);
    b.delete_draft(&id).unwrap();
    assert!(b.item(&id).is_none());
    assert_eq!(
        owner("GET", &e.url, &format!("/api/items/{sid}"), None).0,
        404
    );
    b.sync_now().unwrap();
    assert!(b.item(&id).is_none(), "a pull doesn't bring it back");

    // A never-synced draft just vanishes, no request.
    let local = b.create_draft(Kind::Fragment, &tag("local")).unwrap();
    b.delete_draft(&local).unwrap();
    assert!(b.item(&local).is_none());
    b.sync_now().unwrap();
    assert!(b.item(&local).is_none());
}

/// A 1×1 PNG.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0,
    0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99, 0x3d, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn image_upload_is_served() {
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let id = b.create_draft(Kind::Fragment, &tag("image")).unwrap();
    // Uploading for a local-only item pushes it first.
    let m = b
        .upload_media(PNG.to_vec(), "image/png", Some(&id), Some("a dot"))
        .unwrap();
    // Contract 5: absolute, under the mount, `media/{id}/{sha256}.{ext}`.
    let base = b.base_url().unwrap();
    assert!(
        m.url.starts_with(&format!("{base}/media/")) && m.url.ends_with(".png"),
        "{}",
        m.url
    );
    assert_eq!(m.mime, "image/png");
    assert!(b.item(&id).unwrap().server_id.is_some());
    let url = m.url.clone();
    // Studio 0.28: media no public version uses yet is private. Anonymous
    // readers get a 404; the owner's credential reads it.
    assert_eq!(public_get(&url).0, 404, "a draft's upload is private");
    let (bytes, mime) = b.fetch_own_media(&url).unwrap();
    assert_eq!(bytes, PNG);
    assert_eq!(mime.as_deref(), Some("image/png"));
    // Published (the attachment shows on the page): anyone can read it.
    b.sync_now().unwrap();
    b.publish(&id, None).unwrap();
    let res = agent().get(&url).call().unwrap();
    assert_eq!(res.status(), 200);
    assert_eq!(res.header("content-type"), Some("image/png"));
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut res.into_reader(), &mut bytes).unwrap();
    assert_eq!(bytes, PNG);
    // Unsupported types are refused by the server with a clear message.
    match b.upload_media(b"hello".to_vec(), "text/plain", None, None) {
        Err(CoreError::Rejected { status: 415, .. }) => {}
        other => panic!("expected 415, got {:?}", other.map(|m| m.url)),
    }
}

/// A second, different 1×1 PNG (one byte of the pixel changed, CRC fixed).
fn other_png() -> Vec<u8> {
    // Build a valid PNG from scratch: 1×1 RGBA, a different colour.
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xffff_ffffu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xedb8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        !c
    }
    fn adler(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for &d in data {
            a = (a + d as u32) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut c = kind.to_vec();
        c.extend_from_slice(data);
        out.extend_from_slice(&c);
        out.extend_from_slice(&crc(&c).to_be_bytes());
    }
    let raw = [0u8, 0x12, 0x34, 0x56, 0xff]; // filter byte + RGBA
    let mut z = vec![
        0x78,
        0x01,
        0x01,
        raw.len() as u8,
        0,
        !(raw.len() as u8),
        0xff,
    ];
    z.extend_from_slice(&raw);
    z.extend_from_slice(&adler(&raw).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&1u32.to_be_bytes());
    ihdr.extend_from_slice(&1u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// `<img>` tags whose src mentions `media_url` (not og:image and the like).
fn count_imgs(html: &str, media_url: &str) -> usize {
    html.split("<img")
        .skip(1)
        .filter(|tag| tag.split('>').next().unwrap_or("").contains(media_url))
        .count()
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn attachments_are_deduplicated_and_removable() {
    // POST /api/media returns the existing row (duplicate: true) for
    // identical bytes on the same item; DELETE /api/media/:id removes it, an
    // attachment at its item's revision; the avatar can't be removed.
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let api = Api::new(&e.url, e.cred.clone());
    let id = b.create_draft(Kind::Fragment, &tag("attach")).unwrap();
    b.sync_now().unwrap();
    let sid = sid_of(&b, &id);

    // Attached "from another device": each bumps the post's revision.
    let first = api
        .upload_media(
            PNG,
            "image/png",
            Some((&sid, server_rev(&sid))),
            Some("a dot"),
        )
        .unwrap();
    assert!(!first.duplicate);
    let again = api
        .upload_media(PNG, "image/png", Some((&sid, server_rev(&sid))), None)
        .unwrap();
    assert!(again.duplicate, "same bytes on the same item");
    assert_eq!(again.id, first.id);
    assert_eq!(again.url, first.url);
    let different = api
        .upload_media(
            &other_png(),
            "image/png",
            Some((&sid, server_rev(&sid))),
            None,
        )
        .unwrap();
    assert!(!different.duplicate);
    assert_ne!(different.id, first.id);
    // The same bytes on another item (or none) are a separate upload.
    let loose = api.upload_media(PNG, "image/png", None, None).unwrap();
    assert!(!loose.duplicate);

    // Burrow's revision is stale now, but only the attachments moved it, not
    // the text: the publish is retried at the fresh revision.
    assert_eq!(b.publish(&id, None).expect("publish").version, 1);

    // Attachments show on the public page and in the item document, once each.
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    let urls: Vec<&str> = doc["media"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| m["url"].as_str())
        .collect();
    assert_eq!(urls.len(), 2, "{doc}");
    // The public item document (the protocol, not the owner API) keeps
    // them relative to the blyg.
    let rel = first
        .url
        .strip_prefix(&format!("{}/", e.url))
        .expect("absolute under the blyg");
    assert!(urls.contains(&rel), "{urls:?}");
    let (_, page) = public_get(&format!("{}/f/{sid}", e.url));
    assert_eq!(count_imgs(&page, rel), 1);

    // The Backend removes an attachment it made, by URL, at its post's
    // revision. Uploading the same bytes through it hits the duplicate guard,
    // which still tells it which post the upload is on.
    let via_app = b
        .upload_media(PNG.to_vec(), "image/png", Some(&id), None)
        .unwrap();
    assert_eq!(via_app.url, first.url, "the duplicate guard answers it too");
    b.delete_media(&first.url).unwrap();
    // v1 was published with it, so the studio detaches it (the file stays
    // for that version) rather than deleting it. A second removal is of a
    // loose upload now, at no revision, and harmless.
    let again = b.delete_media(&first.url);
    assert!(
        matches!(again, Ok(()) | Err(CoreError::NotFound)),
        "{again:?}"
    );
    // One attached elsewhere has no revision here: the studio refuses a
    // blind detach, and it stays.
    assert!(b.delete_media(&different.url).is_err());
    assert_eq!(public_get(&different.url).0, 200, "still served");
    // Uploading it again after removal stores it anew.
    let back = api
        .upload_media(PNG, "image/png", Some((&sid, server_rev(&sid))), None)
        .unwrap();
    assert!(!back.duplicate);

    // The avatar is refused.
    let s = b.settings().unwrap();
    b.save_settings(&Settings {
        avatar_media_id: Some(loose.id.clone()),
        ..s.clone()
    })
    .unwrap();
    assert!(matches!(
        b.delete_media(&loose.url),
        Err(CoreError::Rejected { status: 409, .. })
    ));
    b.save_settings(&Settings {
        avatar_media_id: Some(String::new()),
        ..s
    })
    .unwrap();
    b.delete_media(&loose.url).unwrap();
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn pasted_images_render_once_inline() {
    // Public pages append every *attachment* after the text, so an image the
    // app also puts inline would show twice. The app's paste flow therefore
    // uploads without item_id and inlines it: exactly once, where the author
    // put it. It inlines the absolute URL (base_url + media/…): the Worker
    // renders a relative `media/…` page-relative, which 404s from /f/<id>/.
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let t = tag("inline");
    let id = b.create_draft(Kind::Fragment, &t).unwrap();
    let m = b
        .upload_media(other_png(), "image/png", None, None)
        .unwrap();
    let inline = m.url.clone();
    b.save(&id, &format!("{t}\n\n![]({inline})\n\nafter the picture"))
        .unwrap();
    b.sync_now().unwrap();
    let out = b.publish(&id, None).unwrap();
    let (s, page) = public_get(&out.permalink);
    assert_eq!(s, 200);
    assert_eq!(count_imgs(&page, &m.url), 1, "{page}");
    // The inline src resolves against the page URL.
    let src = page
        .split("src=\"")
        .skip(1)
        .filter_map(|r| r.split('"').next())
        .find(|s| s.contains(&m.url))
        .expect("an <img> for the upload")
        .to_string();
    let page_url = url::Url::parse(&format!("{}/", out.permalink.trim_end_matches('/'))).unwrap();
    let abs = page_url.join(&src).unwrap();
    assert_eq!(
        public_get(abs.as_str()).0,
        200,
        "inline image {src} resolves from {page_url}"
    );

    // For the record: before studio 0.11 a relative `media/…` broke on the
    // page (it resolved against /f/<id>/); 0.11 publishes it absolute against
    // the blyg's origin. Since 0.20 an attachment the text already shows is
    // not appended again ("images belong to the text they are in").
    let rel = b
        .create_draft(Kind::Fragment, &format!("{t} relative"))
        .unwrap();
    b.save(&rel, &format!("{t} relative\n\n![]({})", m.url))
        .unwrap();
    b.sync_now().unwrap();
    let rel_out = b.publish(&rel, None).unwrap();
    let (_, rel_page) = public_get(&rel_out.permalink);
    let rel_src = rel_page
        .split("src=\"")
        .skip(1)
        .filter_map(|r| r.split('"').next())
        .find(|s| s.contains(&m.url))
        .unwrap()
        .to_string();
    assert!(
        rel_src.starts_with("http://") || rel_src.starts_with("https://"),
        "studio 0.11 publishes absolute image URLs: {rel_src}"
    );
    assert_eq!(public_get(&rel_src).0, 200, "{rel_src}");
    let sid = sid_of(&b, &id);
    let api = Api::new(&e.url, e.cred.clone());
    let att = api
        .upload_media(PNG, "image/png", Some((&sid, server_rev(&sid))), None)
        .unwrap();
    b.save(&id, &format!("{t}\n\n![]({})", att.url)).unwrap();
    b.sync_now().unwrap();
    b.publish(&id, None).unwrap();
    let (_, page) = public_get(&out.permalink);
    assert_eq!(count_imgs(&page, &att.url), 1, "attached and inline: once");
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn tk_output_with_dollar_patterns_publishes_verbatim() {
    // Worker patch 9: splicing is $-safe, so `$&`, `$1`, `$$` and `` $` ``
    // in generated text come out exactly as written. Each dollar is escaped
    // (`\$`): since studio 0.62 a bare `$…$` pair is a formula, and an escaped
    // dollar is not, while the text still holds every replacement pattern.
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let t = tag("dollar");
    let output = r"It costs \$& and \$1, or \$\$ and \$` \$' in total.";
    let id = if takes_client_provenance() || studio083::names_impyrt_sources() {
        let text = format!("{t}\n\n[TK]price it[=]{output}[/TK]");
        let id = b.create_draft(Kind::Fragment, &t).unwrap();
        b.save_with_provenance(&id, &text, &[prov("test-model-1", &[])])
            .unwrap();
        b.sync_now().unwrap();
        id
    } else {
        // Contract 7: the blyg generates the text and splices it into the
        // scope itself, the model writing the dollars.
        let _model = use_stand_in_model();
        let id = b
            .create_draft(Kind::Fragment, &format!("{t}\n\n[TK]price it[/TK]"))
            .unwrap();
        b.sync_now().unwrap();
        let Some(g) = generate_writing(&b, &id, output, || {}) else {
            return;
        };
        let body = g.content_md.expect("the spliced body");
        assert!(body.contains(output), "spliced verbatim: {body}");
        id
    };
    let sid = sid_of(&b, &id);
    b.publish(&id, None).unwrap();
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    let md = doc["content_md"].as_str().unwrap();
    assert!(md.contains(output), "{md}");
    let html = doc["content_html"].as_str().unwrap();
    assert!(
        html.contains("It costs $&amp; and $1, or $$ and $` $&#39; in total.")
            || html.contains("It costs $&amp; and $1, or $$ and $` $' in total."),
        "{html}"
    );
    // Disclosure of app-generated text needs studio 0.28's provenance field
    // or the provenance extension; an older stock server publishes it
    // undisclosed (the app warns first). On contract 7 the blyg generated
    // it and recorded the provenance itself.
    let recordable = !e.stock || server_item(&sid).get("provenance").is_some();
    let wrapped = if recordable { 1 } else { 0 };
    assert_eq!(html.matches("blyg-tk-gen").count(), wrapped, "{html}");
    assert!(
        !html.contains("[TK]") && !html.contains("\u{e000}"),
        "{html}"
    );
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn conflict_from_a_direct_api_edit() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let t = tag("conflict");
    let id = b.create_draft(Kind::Fragment, &t).unwrap();
    b.sync_now().unwrap();
    let sid = sid_of(&b, &id);
    let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    {
        let ev = events.clone();
        b.set_event_sink(Box::new(move |e| ev.lock().unwrap().push(e)));
    }
    // A local, unpushed edit…
    b.save(&id, &format!("{t} edited on this Mac")).unwrap();
    // …while the web studio edits the same draft.
    let (s, _) = owner(
        "PATCH",
        &e.url,
        &format!("/api/items/{sid}"),
        Some(json!({
            "contentMd": format!("{t} edited in the studio"),
            "expectedRevision": server_rev(&sid),
        })),
    );
    assert_eq!(s, 200);
    let _ = b.sync_now();
    let it = b.item(&id).unwrap();
    assert!(it.conflict, "entered conflict instead of overwriting");
    assert_eq!(it.content_md, format!("{t} edited on this Mac"));
    assert_eq!(
        server_item(&sid)["contentMd"],
        format!("{t} edited in the studio"),
        "the studio edit wasn't clobbered"
    );
    let saw = events.lock().unwrap().iter().any(|e| {
        matches!(e, CoreEvent::Conflict { local_id, mine, theirs }
            if *local_id == id && mine.contains("this Mac") && theirs.contains("studio"))
    });
    assert!(saw, "a Conflict event reached the UI");
    // Publishing is blocked until it's resolved.
    assert!(matches!(
        b.publish(&id, None),
        Err(CoreError::Rejected { status: 409, .. })
    ));
    // Keep both: the item takes the server's text, mine becomes a new draft.
    b.resolve_conflict(&id, Resolution::KeepBoth).unwrap();
    b.sync_now().unwrap();
    assert_eq!(
        b.item(&id).unwrap().content_md,
        format!("{t} edited in the studio")
    );
    let mine = b
        .items()
        .into_iter()
        .find(|i| i.content_md == format!("{t} edited on this Mac"))
        .expect("my text survives as a draft");
    assert!(mine.server_id.is_some() && !mine.pending_sync);

    // Keep mine on a second round.
    b.save(&id, &format!("{t} mine again")).unwrap();
    owner(
        "PATCH",
        &e.url,
        &format!("/api/items/{sid}"),
        Some(json!({
            "contentMd": format!("{t} studio again"),
            "expectedRevision": server_rev(&sid),
        })),
    );
    let _ = b.sync_now();
    assert!(b.item(&id).unwrap().conflict);
    b.resolve_conflict(&id, Resolution::KeepMine).unwrap();
    b.sync_now().unwrap();
    assert_eq!(server_item(&sid)["contentMd"], format!("{t} mine again"));
    assert!(!b.item(&id).unwrap().conflict);
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn read_extension_shapes() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    b.sync_now().unwrap();
    assert!(b.reading_available(), "GET /api/reading/imported exists");
    let _ = b.reading();
    assert!(b.mentions().is_ok());
    let s = b.settings().unwrap();
    assert!(s.site_title.is_some(), "defaults come back as strings");
    // Settings round-trip (local Worker only; restored afterwards).
    let mut changed = s.clone();
    changed.author_bio = Some("Writes short things.".into());
    b.save_settings(&changed).unwrap();
    assert_eq!(
        b.settings().unwrap().author_bio.as_deref(),
        Some("Writes short things.")
    );
    b.save_settings(&Settings {
        author_bio: Some(String::new()),
        ..s.clone()
    })
    .unwrap();
    assert!(b.server_hoppers().is_ok());

    // Raw shapes against upstream's contract, so a server change shows up
    // here first.
    for path in [
        "/api/items?limit=5",
        "/api/subscriptions?limit=5",
        "/api/mentions?direction=inbound&limit=5",
        "/api/settings",
        "/api/hoppers?limit=5",
        "/api/reading?limit=5",
        "/api/reading/imported?limit=5",
    ] {
        conforms("GET", &e.url, path);
    }
    // Contract 5 pages by cursor only: offset and a forged cursor are refused.
    let (st, _) = owner("GET", &e.url, "/api/items?offset=0&limit=5", None);
    assert_eq!(st, 400, "offset paging is gone");
    let (st, _) = owner(
        "GET",
        &e.url,
        "/api/reading/imported?cursor=%25%25%25",
        None,
    );
    assert_eq!(st, 400, "a bad cursor is refused");
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn show_responses_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let (id, sid) = published(&b, Kind::Fragment, &tag("responses"), None);
    assert!(!b.item(&id).unwrap().show_responses);
    b.set_responses(&id, ResponsesMode::Show).unwrap();
    assert!(b.item(&id).unwrap().show_responses);
    assert_eq!(server_item(&sid)["responses"], "show");
    b.sync_now().unwrap();
    assert!(b.item(&id).unwrap().show_responses, "a pull keeps it");
    b.set_responses(&id, ResponsesMode::Hide).unwrap();
    assert_eq!(server_item(&sid)["responses"], "hide");
}

/// The blyg's settings, restored when the test ends (tests share a Worker).
struct RestoreSettings<'a>(&'a LiveBackend, Settings);

impl Drop for RestoreSettings<'_> {
    fn drop(&mut self) {
        let _ = self.0.save_settings(&self.1);
    }
}

// --- discover --- `Settings.discoverSeenAt` (studio 0.60+), written with a
// partial PATCH only. The directory is an invented fixture served from
// localhost: the tests never reach blygger.com.

/// Serve `body` as JSON on 127.0.0.1 for one request; the URL.
fn serve_json_once(body: &'static str) -> String {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        if let Ok((mut s, _)) = l.accept() {
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            while !got.windows(4).any(|w| w == b"\r\n\r\n") {
                match s.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => got.extend_from_slice(&buf[..n]),
                }
            }
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    format!("http://127.0.0.1:{port}/blygs.json")
}

/// Every settings key but `discoverSeenAt`.
fn settings_but_seen(v: &Value) -> Value {
    let mut v = v.clone();
    if let Some(o) = v.as_object_mut() {
        o.remove("discoverSeenAt");
    }
    v
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn discover_seen_at_round_trips_and_leaves_other_settings() {
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let url = e2e().url;
    let (status, before) = owner("GET", &url, "/api/settings", None);
    assert_eq!(status, 200);
    let Some(original) = before["discoverSeenAt"].as_str().map(str::to_string) else {
        eprintln!("skipped: this studio has no discoverSeenAt (before 0.60)");
        return;
    };
    struct Restore(String, String);
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = owner(
                "PATCH",
                &self.0,
                "/api/settings",
                Some(json!({ "discoverSeenAt": self.1 })),
            );
        }
    }
    let _restore = Restore(url.clone(), original);

    // Round trip through the backend.
    let mark = "2026-11-01T00:00:00.000Z";
    b.set_discover_seen_at(mark).unwrap();
    assert_eq!(b.discover_seen_at().unwrap().as_deref(), Some(mark));
    let (_, raw) = owner("GET", &url, "/api/settings", None);
    assert_eq!(raw["discoverSeenAt"], mark);
    assert_eq!(
        settings_but_seen(&raw),
        settings_but_seen(&before),
        "a partial PATCH: nothing else in the settings changed"
    );

    // A visit: the directory (the fixture, from localhost), and the mark
    // moves to the newest listing it holds.
    let blygs = discover::fetch(&serve_json_once(include_str!(
        "../../fixtures/discover/blygs.json"
    )))
    .unwrap();
    assert_eq!(blygs.len(), 5);
    let visit = discover::open_with(&b, blygs.clone(), b.discover_seen_at().unwrap());
    assert_eq!(
        visit.baseline.as_deref(),
        Some(mark),
        "new is against the old mark"
    );
    assert_eq!(visit.seen_error, None);
    let newest = "2026-11-12T00:00:00.000Z";
    let (_, raw) = owner("GET", &url, "/api/settings", None);
    assert_eq!(raw["discoverSeenAt"], newest);
    assert_eq!(settings_but_seen(&raw), settings_but_seen(&before));
    let new: Vec<&str> = discover::by_listing(&visit.blygs)
        .into_iter()
        .filter(|x| discover::badge_new(x, visit.baseline.as_deref(), false))
        .map(|x| x.title.as_str())
        .collect();
    assert_eq!(new, ["Quiet Blyg", "Followed Again", "Busy Blyg"]);

    // Never backwards: a directory that dropped its newest listing.
    let older: Vec<_> = blygs
        .into_iter()
        .filter(|x| x.listed_at.as_str() < "2026-11-01")
        .collect();
    let again = discover::open_with(&b, older, b.discover_seen_at().unwrap());
    assert_eq!(again.baseline.as_deref(), Some(newest));
    assert_eq!(b.discover_seen_at().unwrap().as_deref(), Some(newest));

    // The studio refuses a mark that isn't a date; nothing is stored.
    assert!(b.set_discover_seen_at("not a date").is_err());
    assert_eq!(b.discover_seen_at().unwrap().as_deref(), Some(newest));
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn highlight_and_picker_settings_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let before = b.settings().unwrap();
    assert_eq!(
        before.highlight_generated_default,
        Some(false),
        "off by default"
    );
    assert_eq!(before.picker_typing, Some(PickerTyping::Auto));
    assert_eq!(b.picker_typing(), PickerTyping::Auto);
    let _restore = RestoreSettings(&b, before.clone());

    b.save_settings(&Settings {
        highlight_generated_default: Some(true),
        picker_typing: Some(PickerTyping::Panel),
        ..before.clone()
    })
    .unwrap();
    let s = b.settings().unwrap();
    assert_eq!(s.highlight_generated_default, Some(true));
    assert_eq!(s.picker_typing, Some(PickerTyping::Panel));
    assert_eq!(b.picker_typing(), PickerTyping::Panel, "remembered locally");
    let (_, raw) = owner("GET", &e2e().url, "/api/settings", None);
    assert_eq!(raw["highlightGeneratedDefault"], true);
    assert_eq!(raw["pickerTyping"], "panel");
    // The other fields came through untouched.
    assert_eq!(s.site_title, before.site_title);
    assert_eq!(s.show_responses_default, before.show_responses_default);
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn highlight_round_trips_and_marks_the_public_page() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let before = b.settings().unwrap();
    let _restore = RestoreSettings(&b, before.clone());
    let (id, sid) = published(&b, Kind::Fragment, &tag("highlight"), None);
    let it = b.item(&id).unwrap();
    assert_eq!(it.highlight_mode, Some(HighlightMode::Default));
    assert!(!it.highlight, "the blyg's default is off");
    let page = || public_get(&b.item(&id).unwrap().permalink.unwrap()).1;
    let article = |html: &str| {
        html.split("<article class=\"")
            .nth(1)
            .and_then(|r| r.split('"').next())
            .unwrap_or_default()
            .split_whitespace()
            // Studio 0.56 marks every post up as microformats.
            .filter(|c| *c != "h-entry")
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert_eq!(article(&page()), "fragment", "no class of its own");

    assert!(b.set_highlight(&id, HighlightMode::Show).unwrap());
    assert_eq!(server_item(&sid)["highlight"], "show");
    assert_eq!(article(&page()), "fragment gen-on");
    let it = b.item(&id).unwrap();
    assert!(it.highlight);
    assert_eq!(it.highlight_mode, Some(HighlightMode::Show));
    b.sync_now().unwrap();
    assert!(b.item(&id).unwrap().highlight, "a pull keeps it");

    assert!(!b.set_highlight(&id, HighlightMode::Hide).unwrap());
    assert_eq!(server_item(&sid)["highlight"], "hide");
    assert_eq!(article(&page()), "fragment gen-off");

    // Back to default, with the blyg's default on: it highlights, through
    // style.css (`article:not(.gen-off)`), not a class of its own.
    b.save_settings(&Settings {
        highlight_generated_default: Some(true),
        ..before.clone()
    })
    .unwrap();
    assert!(b.set_highlight(&id, HighlightMode::Default).unwrap());
    assert_eq!(server_item(&sid)["highlight"], "default");
    assert_eq!(article(&page()), "fragment");
    let (st, css) = public_get(&format!("{}/style.css", e.url));
    assert_eq!(st, 200);
    assert!(
        css.contains("article:not(.gen-off) .blyg-tk-gen"),
        "default rule"
    );
    b.sync_now().unwrap();
    let it = b.item(&id).unwrap();
    assert!(it.highlight && it.highlight_mode == Some(HighlightMode::Default));
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn draft_media_is_read_with_the_owners_credential_only() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let t = tag("private-media");
    // A pasted image: uploaded loose, then placed in the text.
    let m = b
        .upload_media(other_png(), "image/png", None, None)
        .unwrap();
    let url = m.url.clone();
    assert_eq!(public_get(&url).0, 404, "unused upload: private");
    let (bytes, _) = b.fetch_own_media(&url).unwrap();
    assert_eq!(bytes, other_png());
    // Without a credential the same read fails: the bytes really came
    // through the owner's credential.
    let anon = blyg_core::api::public::PublicClient::new().get_bytes(&url, 1 << 20);
    assert!(
        matches!(anon, Err(CoreError::NotFound)),
        "{:?}",
        anon.map(|_| ())
    );

    // The credential never leaves the blyg's own origin: blyg `b`'s private
    // upload, asked for through `a`, is read anonymously, so it 404s.
    let api_b = Api::new(&url_b(), cred_b());
    let mb = api_b.upload_media(PNG, "image/png", None, None).unwrap();
    let url_on_b = mb.url.clone();
    assert!(!Api::new(&e.url, e.cred.clone()).is_own_media(&url_on_b));
    assert!(matches!(
        b.fetch_own_media(&url_on_b),
        Err(CoreError::NotFound)
    ));
    assert!(
        api_b.fetch_own_media(&url_on_b, 1 << 20).is_ok(),
        "b's owner can"
    );

    // Published inline: public, and served the same bytes.
    let id = b.create_draft(Kind::Fragment, &t).unwrap();
    b.save(&id, &format!("{t}\n\n![]({url})")).unwrap();
    b.sync_now().unwrap();
    b.publish(&id, None).unwrap();
    assert_eq!(public_get(&url).0, 200, "used by a public version");
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn offline_queues_then_flushes_after_restart() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = backend_at(dir.path(), &e.url, e.cred.clone(), true);
    let t = tag("offline");
    let id = b.create_draft(Kind::Fragment, &t).unwrap();
    wait_until("the first push", Duration::from_secs(10), || {
        b.item(&id)
            .is_some_and(|i| i.server_id.is_some() && !i.pending_sync)
    });
    let sid = sid_of(&b, &id);

    ctl(&["stop", "a"]);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        b.save(&id, &format!("{t} written offline")).unwrap();
        let other = b
            .create_draft(Kind::Fragment, &format!("{t} new offline"))
            .unwrap();
        wait_until(
            "offline status",
            Duration::from_secs(10),
            || matches!(b.sync_status(), SyncStatus::Offline { pending } if pending >= 2),
        );
        // Nothing blocks: local reads and writes keep working.
        assert_eq!(
            b.item(&id).unwrap().content_md,
            format!("{t} written offline")
        );
        assert!(b.item(&other).unwrap().pending_sync);
        other
    }));
    ctl(&["start", "a", e.url.rsplit(':').next().unwrap()]);
    let other = result.unwrap_or_else(|p| std::panic::resume_unwind(p));

    wait_until("the queue to flush", Duration::from_secs(20), || {
        b.item(&id).is_some_and(|i| !i.pending_sync)
            && b.item(&other).is_some_and(|i| !i.pending_sync)
    });
    assert_eq!(
        server_item(&sid)["contentMd"],
        format!("{t} written offline")
    );
    let osid = sid_of(&b, &other);
    assert_eq!(server_item(&osid)["contentMd"], format!("{t} new offline"));
    wait_until("synced status", Duration::from_secs(10), || {
        b.sync_status() == SyncStatus::Synced
    });
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn owner_token_is_never_sent_to_the_public_surface() {
    // The public client used for other origins holds no token; make sure the
    // owner Api and the public surface agree about the permalink host.
    let e = e2e();
    let api = Api::new(&e.url, e.cred.clone());
    assert_eq!(api.base_url(), e.url);
    assert!(format!("{api:?}").contains("<redacted>"));
    assert!(!format!("{api:?}").contains(&e.secret));
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn publish_right_after_typing_and_republish_after_withdraw() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = backend_at(dir.path(), &e.url, e.cred.clone(), true);
    let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    {
        let ev = events.clone();
        b.set_event_sink(Box::new(move |e| ev.lock().unwrap().push(e)));
    }
    let t = tag("quick");
    // ⌘⏎ straight after the last keystroke: the debounced push hasn't run.
    let id = b.create_draft(Kind::Fragment, &t).unwrap();
    b.save(&id, &format!("{t} final words")).unwrap();
    let out = b.publish(&id, None).unwrap();
    assert_eq!(out.version, 1);
    let sid = sid_of(&b, &id);
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    assert_eq!(
        doc["content_md"],
        format!("{t} final words"),
        "published the latest text"
    );
    let it = b.item(&id).unwrap();
    assert!(!it.dirty && !it.pending_sync);

    // Withdraw, edit, publish again: v3, public again.
    b.withdraw(&id, None).unwrap();
    b.save(&id, &format!("{t} back again")).unwrap();
    let out = b.publish(&id, Some("back")).unwrap();
    assert_eq!(out.version, 3);
    let it = b.item(&id).unwrap();
    assert_eq!(it.status, Status::Public);
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    assert_eq!(doc["kind"], "fragment");
    assert_eq!(doc["content_md"], format!("{t} back again"));

    // Every sync state the UI shows was emitted along the way.
    b.sync_now().unwrap();
    let ev = events.lock().unwrap();
    let saw = |s: SyncStatus| ev.contains(&CoreEvent::SyncStatus(s));
    assert!(saw(SyncStatus::Syncing), "syncing…");
    assert!(saw(SyncStatus::Synced), "synced");
    assert!(ev.contains(&CoreEvent::ItemsChanged));
}

// ------------------------------------------------------------- provenance

fn prov(model: &str, sources: &[&str]) -> Option<ScopeProvenance> {
    Some(ScopeProvenance {
        model: model.into(),
        sources: sources
            .iter()
            .map(|s| ProvenanceSource {
                id: s.to_string(),
                version: None,
                origin: None,
                cited: None,
                ..Default::default()
            })
            .collect(),
        pages: vec![],
        at: None,
        ..Default::default()
    })
}

/// The provenance the server holds for an item: the item's own
/// `provenance` (studio 0.28+), else extension 4's endpoint.
fn server_provenance(sid: &str) -> Value {
    let e = e2e();
    let item = server_item(sid);
    if let Some(p) = item.get("provenance") {
        return p.clone();
    }
    let (s, v) = owner(
        "GET",
        &e.url,
        &format!("/api/items/{sid}/tk-provenance"),
        None,
    );
    assert_eq!(s, 200, "{v}");
    v["scopes"].clone()
}

/// Whether the scopes the server holds for an item disclose nothing: no
/// provenance at all, or `null` for every scope.
fn discloses_nothing(p: &Value) -> bool {
    p.is_null() || p.as_array().is_some_and(|a| a.iter().all(Value::is_null))
}

/// Whether this studio takes provenance from a client on an item edit.
/// Studios before contract 7 do (from 0.28, and `MIN_STUDIO` is older than
/// contract 7, so Burrow still writes it there); contract 7 removed
/// `provenance` from the item create and edit bodies, which are strict, so
/// the key itself is refused (400, `Unrecognized key: "provenance"`) and
/// the studio records generation provenance only when it generates the
/// text itself (`POST /api/items/{id}/generate`). Asked of a throwaway
/// draft, deleted again; `b` runs the same build, so one answer serves
/// both.
fn takes_client_provenance() -> bool {
    static ANSWER: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ANSWER.get_or_init(|| {
        let e = e2e();
        let text = tag("provenance-probe");
        let (st, made) = owner(
            "POST",
            &e.url,
            "/api/items",
            Some(json!({ "mode": "blank", "contentMd": text, "kind": "fragment" })),
        );
        assert!(st == 200 || st == 201, "a draft to probe with: {st} {made}");
        let sid = made["id"].as_str().expect("its id").to_string();
        let (st, v) = owner(
            "PATCH",
            &e.url,
            &format!("/api/items/{sid}"),
            Some(json!({ "provenance": [], "expectedRevision": made["revision"] })),
        );
        let takes = match st {
            200 => true,
            400 if v.to_string().contains("Unrecognized key")
                && v.to_string().contains("provenance") =>
            {
                false
            }
            _ => panic!("PATCH with provenance: neither taken nor refused as a key: {st} {v}"),
        };
        let (st, v) = owner(
            "DELETE",
            &e.url,
            &format!("/api/items/{sid}"),
            Some(json!({ "expectedRevision": server_rev(&sid) })),
        );
        assert!((200..300).contains(&st), "deleting the probe: {st} {v}");
        if !takes {
            eprintln!(
                "this studio records generation provenance itself and takes none from a \
                 client (contract 7): asserting server generation"
            );
        }
        takes
    })
}

// ------------------------------------------------------ the stand-in model

/// The port of the stand-in model: a studio built with a `models.local.json`
/// naming an `openai-chat` provider at `http://127.0.0.1:47871/v1` and the
/// model `e2e-model` generates through it. Any other studio can't reach it,
/// and the tests that need it skip, saying so.
const MODEL_PORT: u16 = 47871;
const MODEL: &str = "e2e-model";

/// What the stand-in model writes.
const GENERATED: &str = "A line the stand-in model wrote.";

/// Answer one Chat Completions request on `l` with `content`, running
/// `during` once the request has arrived and before the answer goes back
/// (the seconds a real model takes). False when what connected wasn't a
/// request (the test unblocking an accept nothing else reached).
fn answer_once(l: &std::net::TcpListener, content: &str, during: impl FnOnce()) -> bool {
    use std::io::{Read, Write};
    let Ok((mut s, _)) = l.accept() else {
        return false;
    };
    let mut got = Vec::new();
    let mut buf = [0u8; 8192];
    let head_end = loop {
        if let Some(at) = got.windows(4).position(|w| w == b"\r\n\r\n") {
            break at + 4;
        }
        match s.read(&mut buf) {
            Ok(0) | Err(_) => return false,
            Ok(n) => got.extend_from_slice(&buf[..n]),
        }
    };
    let head = String::from_utf8_lossy(&got[..head_end]).to_ascii_lowercase();
    let len = head
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"))
        .and_then(|v| v.trim().parse::<usize>().ok())
        .unwrap_or(0);
    while got.len() < head_end + len {
        match s.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => got.extend_from_slice(&buf[..n]),
        }
    }
    during();
    let body = json!({
        "id": "chatcmpl-e2e", "object": "chat.completion", "model": MODEL,
        "choices": [{ "index": 0, "finish_reason": "stop",
                      "message": { "role": "assistant", "content": content } }]
    })
    .to_string();
    let _ = write!(
        s,
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    true
}

/// `generate_on_blyg` of the first scope with the stand-in model answering
/// [`GENERATED`], `during` run while the blyg waits for it. `None` (and
/// why, on stderr) when this studio can't reach the stand-in.
fn generate_with_model(
    b: &LiveBackend,
    id: &LocalId,
    during: impl FnOnce() + Send,
) -> Option<blyg_core::generate::Generated> {
    generate_writing(b, id, GENERATED, during)
}

/// [`generate_with_model`], the stand-in writing `content`.
fn generate_writing(
    b: &LiveBackend,
    id: &LocalId,
    content: &str,
    during: impl FnOnce() + Send,
) -> Option<blyg_core::generate::Generated> {
    use blyg_core::generate::GenerateOutcome;
    let Ok(l) = std::net::TcpListener::bind(("127.0.0.1", MODEL_PORT)) else {
        eprintln!("skipped: port {MODEL_PORT} for the stand-in model is taken");
        return None;
    };
    std::thread::scope(|s| {
        let model = s.spawn(|| answer_once(&l, content, during));
        let out = b.generate_on_blyg(id, 0, true);
        if !model.is_finished() {
            // Nothing reached the model: let the accept return.
            let _ = std::net::TcpStream::connect(("127.0.0.1", MODEL_PORT));
        }
        let asked = model.join().unwrap();
        match out {
            Ok(GenerateOutcome::Generated(g)) if asked => Some(g),
            Ok(other) => panic!("expected text from the stand-in: {other:?}"),
            // A spent budget isn't a studio without the stand-in: skipping
            // would hide every test after it (`scripts/e2e-wrangler.sh`
            // raises the AI budgets for the suite).
            Err(e @ CoreError::RateLimited { .. }) => {
                panic!("the blyg's budget refused the generate: {e}")
            }
            Err(e) => {
                eprintln!(
                    "skipped: this studio doesn't generate with the stand-in model \
                     (a models.local.json naming {MODEL} at 127.0.0.1:{MODEL_PORT}): {e}"
                );
                None
            }
        }
    })
}

/// Puts a blyg's TK model back when dropped ([`use_stand_in_model`]).
struct ModelBack {
    cred: Credential,
    base: String,
    was: Value,
}

impl Drop for ModelBack {
    fn drop(&mut self) {
        let body = json!({ "aiModelTk": self.was });
        let _ = owner_as(&self.cred, "PATCH", &self.base, "/api/settings", Some(body));
    }
}

/// Make the stand-in the blyg's TK model; the old one is back when the
/// guard drops.
fn use_stand_in_model() -> ModelBack {
    let e = e2e();
    use_stand_in_model_on(&e.cred, &e.url)
}

/// [`use_stand_in_model`] on the blyg at `base` (`url_b()` with `cred_b()`).
fn use_stand_in_model_on(cred: &Credential, base: &str) -> ModelBack {
    let (st, v) = owner_as(cred, "GET", base, "/api/settings", None);
    assert_eq!(st, 200, "{v}");
    let back = ModelBack {
        cred: cred.clone(),
        base: base.to_string(),
        was: v["aiModelTk"].clone(),
    };
    let (st, v) = owner_as(
        cred,
        "PATCH",
        base,
        "/api/settings",
        Some(json!({ "aiModelTk": MODEL })),
    );
    assert_eq!(st, 200, "{v}");
    back
}

/// Serve one web page, `title` over `text` in an `<article>`, at the URL
/// returned, to every request (the blyg reads the links a scope names
/// before it generates; `ALLOW_PRIVATE_FETCH` lets it read 127.0.0.1).
fn serve_page(title: &str, text: &str) -> String {
    use std::io::{BufRead, BufReader, Write};
    let html = format!(
        "<!doctype html><html><head><title>{title}</title></head>\
         <body><article><h1>{title}</h1><p>{text}</p></article></body></html>"
    );
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut h = String::new();
            while reader.read_line(&mut h).is_ok_and(|n| n > 2) {
                h.clear();
            }
            let mut s = stream;
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
                html.len()
            );
        }
    });
    format!("http://{addr}/an-invented-story")
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn client_recorded_provenance_is_disclosed() {
    if !takes_client_provenance() {
        if studio083::names_impyrt_sources() {
            return studio083::generated_text_names_its_sources();
        }
        return client_provenance_is_refused_and_the_text_saves();
    }
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let t = tag("prov");
    let (_, src) = published(&b, Kind::Fragment, &format!("{t} a source"), None);

    // Text generated in the app, recorded with its provenance.
    let generated = format!("[TK]sum up ![[{src}]][=]A short summary.[/TK]");
    let text = format!("{t}\n\n{generated}\n\nA hand-written tail.");
    let id = b.create_draft(Kind::Fragment, &t).unwrap();
    // A wrong-length array is refused locally, before anything is queued.
    assert!(matches!(
        b.save_with_provenance(&id, &text, &[]),
        Err(CoreError::Rejected { status: 400, .. })
    ));
    b.save_with_provenance(&id, &text, &[prov("test-model-1", &[&src])])
        .unwrap();
    b.sync_now().unwrap();
    let sid = sid_of(&b, &id);
    let p = server_provenance(&sid);
    assert_eq!(p.as_array().unwrap().len(), 1, "{p}");
    assert_eq!(p[0]["model"], "test-model-1");
    assert_eq!(p[0]["sources"][0]["id"], src.as_str());
    assert_eq!(p[0]["sources"][0]["version"], 1);
    assert_eq!(server_item(&sid)["contentMd"], text);

    // The position-keyed rule: a hand-written scope typed in FRONT of the
    // generated one, with a plain save. The combined push must move the
    // provenance to position 1; a plain PUT would leave it on position 0.
    let text2 = format!(
        "{t}\n\n[TK]note to self[=]typed by hand[/TK]\n\n{generated}\n\nA hand-written tail."
    );
    b.save(&id, &text2).unwrap();
    b.sync_now().unwrap();
    let p = server_provenance(&sid);
    assert_eq!(p.as_array().unwrap().len(), 2, "{p}");
    assert!(
        p[0].is_null(),
        "the hand-written scope isn't disclosed: {p}"
    );
    assert_eq!(p[1]["model"], "test-model-1");

    // Publish: the item document carries `generated`, and the HTML wraps
    // exactly the generated span in blyg-tk-gen.
    b.publish(&id, None).unwrap();
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    let generated_doc = doc["generated"].as_array().expect("generated").clone();
    assert_eq!(generated_doc.len(), 1, "{doc}");
    assert_eq!(generated_doc[0]["model"], "test-model-1");
    assert_eq!(generated_doc[0]["sources"][0]["id"], src.as_str());
    let html = doc["content_html"].as_str().unwrap();
    assert_eq!(html.matches("blyg-tk-gen").count(), 1, "{html}");
    let at = html.find("blyg-tk-gen").unwrap();
    assert!(html[at..].contains("A short summary."), "{html}");
    assert!(html.find("typed by hand").unwrap() < at, "{html}");
    assert!(!doc["content_md"].as_str().unwrap().contains("[TK]"));

    // Removing a scope later keeps the rest aligned too.
    b.save(&id, &format!("{t}\n\n{generated}")).unwrap();
    b.sync_now().unwrap();
    let p = server_provenance(&sid);
    assert_eq!(p.as_array().unwrap().len(), 1, "{p}");
    assert_eq!(p[0]["model"], "test-model-1");
}

/// [`client_recorded_provenance_is_disclosed`] on a studio that records
/// generation provenance itself (contract 7): text generated in the app and
/// saved with its provenance saves as text alone, and nothing is disclosed,
/// in the item or when it publishes. Burrow says so once, as a notice and
/// not an error (`provenance_available` false, one `ProvenanceUnavailable`),
/// and asks once a session: the create offers the key, is refused and goes
/// again without it, and every later push is the text in one write.
fn client_provenance_is_refused_and_the_text_saves() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let proxy = Proxy::start(&e.url);
    let b = backend_at(dir.path(), &proxy.url, e.cred.clone(), false);
    let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    {
        let ev = events.clone();
        b.set_event_sink(Box::new(move |e| ev.lock().unwrap().push(e)));
    }
    let t = tag("prov-refused");
    let (_, src) = published(&b, Kind::Fragment, &format!("{t} a source"), None);
    assert!(b.provenance_available(), "nothing refused yet");

    let generated = format!("[TK]sum up ![[{src}]][=]A short summary.[/TK]");
    let text = format!("{t}\n\n{generated}\n\nA hand-written tail.");
    let id = b.create_draft(Kind::Fragment, &t).unwrap();
    // A wrong-length array is still refused here, before anything is queued.
    assert!(matches!(
        b.save_with_provenance(&id, &text, &[]),
        Err(CoreError::Rejected { status: 400, .. })
    ));
    b.save_with_provenance(&id, &text, &[prov("test-model-1", &[&src])])
        .unwrap();
    // Written in the `impyrt` form, which a studio before 0.83 reads as an
    // ordinary scope when it names a source.
    let text = b.item(&id).unwrap().content_md;
    let generated = text
        .split("\n\n")
        .find(|p| p.starts_with("[TK]"))
        .expect("the scope")
        .to_string();
    proxy.take();
    b.sync_now().unwrap();
    let seen = proxy.take();
    assert_eq!(
        count_of(&seen, "POST /api/items"),
        2,
        "the create offers provenance once, then sends the text alone: {seen:?}"
    );
    let sid = sid_of(&b, &id);
    assert_eq!(server_item(&sid)["contentMd"], text, "the text saved");
    let p = server_provenance(&sid);
    assert!(discloses_nothing(&p), "{p}");
    assert!(!b.provenance_available(), "the writer is told");

    // A later edit is the text alone, in one write: the key isn't offered
    // again this session.
    let text2 = format!(
        "{t}\n\n[TK]note to self[=]typed by hand[/TK]\n\n{generated}\n\nA hand-written tail."
    );
    b.save(&id, &text2).unwrap();
    b.sync_now().unwrap();
    let seen = proxy.take();
    assert_eq!(
        count_of(&seen, &format!("PATCH /api/items/{sid}")),
        1,
        "{seen:?}"
    );
    assert_eq!(server_item(&sid)["contentMd"], text2);
    let p = server_provenance(&sid);
    assert!(discloses_nothing(&p), "{p}");

    // Published: the generated words, undisclosed.
    b.publish(&id, None).unwrap();
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    assert_eq!(doc["generated"].as_array().map_or(0, Vec::len), 0, "{doc}");
    let html = doc["content_html"].as_str().unwrap();
    assert!(html.contains("A short summary."), "{html}");
    assert_eq!(html.matches("blyg-tk-gen").count(), 0, "{html}");

    // Said once, and never as an error.
    let ev = events.lock().unwrap();
    let told = ev
        .iter()
        .filter(|e| matches!(e, CoreEvent::ProvenanceUnavailable))
        .count();
    assert_eq!(told, 1, "{ev:?}");
    assert!(
        !ev.iter().any(|e| matches!(e, CoreEvent::Error(_))),
        "{ev:?}"
    );
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn server_held_provenance_follows_its_scope() {
    // Provenance the app never saw (recorded by another client or the
    // Worker's own generate) still follows its scope when the app edits.
    if !takes_client_provenance() {
        return generated_provenance_stays_through_an_edit();
    }
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let t = tag("prov-server");
    let text = format!("{t}\n\n[TK]write a line[=]A generated line.[/TK]");
    let id = b.create_draft(Kind::Fragment, &text).unwrap();
    b.sync_now().unwrap();
    let sid = sid_of(&b, &id);
    // Recorded by another client, with the item at its revision.
    let (s, v) = owner(
        "PATCH",
        &e.url,
        &format!("/api/items/{sid}"),
        Some(json!({
            "provenance": [{"model": "elsewhere-model", "sources": []}],
            "expectedRevision": server_rev(&sid),
        })),
    );
    assert_eq!(s, 200, "{v}");
    b.sync_now().unwrap();
    b.save(&id, &format!("[TK]opening[=]By hand.[/TK]\n\n{text}"))
        .unwrap();
    b.sync_now().unwrap();
    let p = server_provenance(&sid);
    assert_eq!(p.as_array().unwrap().len(), 2, "{p}");
    assert!(p[0].is_null(), "{p}");
    assert_eq!(p[1]["model"], "elsewhere-model");
}

/// [`server_held_provenance_follows_its_scope`] on a studio that records
/// generation provenance itself (contract 7): what the blyg recorded when
/// it generated the text is held here too, stays with its scope through
/// an edit of the words around it, and is disclosed when the app
/// publishes.
///
/// A scope typed in front of the generated one can't be followed on such a
/// studio: it keys its record by position, documents the misattribution as
/// a known limitation, and takes no realigned record from a client. That
/// part is skipped, saying so.
fn generated_provenance_stays_through_an_edit() {
    let _model = use_stand_in_model();
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let t = tag("prov-generated");
    let id = b
        .create_draft(Kind::Fragment, &format!("{t}\n\n[TK]write a line[/TK]"))
        .unwrap();
    b.sync_now().unwrap();
    let sid = sid_of(&b, &id);
    let Some(g) = generate_with_model(&b, &id, || {}) else {
        return;
    };
    let body = g.content_md.expect("the spliced body");
    assert!(body.contains(GENERATED), "{body}");
    let recorded = server_provenance(&sid);
    assert_eq!(recorded.as_array().map(Vec::len), Some(1), "{recorded}");
    assert_eq!(recorded[0]["model"], MODEL, "{recorded}");
    let (keyed, scopes) = b.tracked_tk_provenance(&id).expect("held here too");
    assert_eq!(keyed, body);
    assert_eq!(scopes.len(), 1, "{scopes:?}");
    assert_eq!(scopes[0].as_ref().map(|s| s.model.as_str()), Some(MODEL));

    // Hand-written words around the scope: the record stays where it is.
    let edited = format!("{body}\n\nA hand-written tail.");
    b.save(&id, &edited).unwrap();
    b.sync_now().unwrap();
    assert_eq!(server_item(&sid)["contentMd"], edited.as_str());
    assert_eq!(server_provenance(&sid), recorded, "kept as recorded");

    b.publish(&id, None).unwrap();
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    let disclosed = doc["generated"].as_array().expect("generated").clone();
    assert_eq!(disclosed.len(), 1, "{doc}");
    assert_eq!(disclosed[0]["model"], MODEL, "{doc}");
    let html = doc["content_html"].as_str().unwrap();
    assert_eq!(html.matches("blyg-tk-gen").count(), 1, "{html}");
    let at = html.find("blyg-tk-gen").unwrap();
    let wrapped = &html[at..at + html[at..].find("</div>").expect("a block scope")];
    assert!(wrapped.contains(GENERATED), "{html}");
    assert!(!wrapped.contains("A hand-written tail."), "{html}");
    assert!(html[..at].contains(&t), "{html}");
    eprintln!(
        "skipped: a scope typed in front of a generated one (this studio keys its \
         record by position and takes none from a client)"
    );
}

// ----------------------------------------------------------- subscriptions

/// Run the Worker's cron handler (`wrangler dev --test-scheduled`).
fn trigger_scheduled(base: &str) {
    let (s, body) = public_get(&format!("{base}/__scheduled?cron=*/15+*+*+*+*"));
    assert_eq!(s, 200, "{body}");
}

fn reading_item(b: &LiveBackend, rid: &str) -> Option<ReadingItem> {
    b.reading().into_iter().find(|r| r.remote_id == rid)
}

/// Pull until these posts are held: a new subscription's backfill runs
/// after the server answers, so the first pull can race it.
fn sync_until_held(b: &LiveBackend, rids: &[&str]) {
    wait_until("the backfill", Duration::from_secs(20), || {
        b.sync_now().unwrap();
        rids.iter().all(|r| reading_item(b, r).is_some())
    });
}

/// Poll the subscription the way the server does on its own: the cron
/// handler first. A subscription polled less than ~30 min ago isn't due, so
/// fall back to the explicit resync the web studio offers. Returns whether
/// the cron handler alone was enough.
fn poll(subscriber: &LiveBackend, sub_id: &str, rid: &str, want_version: u32) -> bool {
    let e = e2e();
    trigger_scheduled(&e.url);
    // The cron handler's own work (wrangler's waitUntil) has no signal.
    wait::wall_clock(Duration::from_millis(300));
    subscriber.sync_now().unwrap();
    if reading_item(subscriber, rid).is_some_and(|r| r.version >= want_version) {
        return true;
    }
    let api = Api::new(&e.url, e.cred.clone());
    api.resync_subscription(sub_id).unwrap();
    subscriber.sync_now().unwrap();
    assert!(
        reading_item(subscriber, rid).is_some_and(|r| r.version >= want_version),
        "resync didn't bring v{want_version}"
    );
    false
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn subscriptions_reading_and_pinned_versions() {
    e2e();
    let src_url = url_b();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let t = tag("sub");

    let (sid, rid) = published(&source, Kind::Fragment, &format!("{t} v1"), Some("first"));

    // Subscribe (the Worker resolves the URL and backfills right away).
    let preview = me.preview_subscription(&src_url).unwrap();
    assert_eq!(preview.kind, SubscriptionKind::Blyg);
    assert_eq!(
        preview.origin.as_deref(),
        Some(format!("{src_url}/").as_str())
    );
    let sub = me.subscribe(&src_url, Some("A neighbour")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    assert_eq!(sub.kind, SubscriptionKind::Blyg);
    assert!(me.subscriptions().iter().any(|s| s.id == sub.id));
    sync_until_held(&me, &[&rid]);
    let r = reading_item(&me, &rid).expect("the post is in the reading list");
    assert_eq!(r.subscription_title, "A neighbour");
    assert_eq!(r.version, 1);
    assert_eq!(r.content_md, format!("{t} v1"));
    assert_eq!(r.kind, Kind::Fragment);
    assert_eq!(r.state, "current");
    assert!(r.is_unread());
    assert_eq!(
        r.page.as_deref(),
        Some(format!("{src_url}/f/{rid}/").as_str()),
        "page resolved against the origin"
    );
    me.mark_read(&sub.id, &RemoteId::from(&rid)).unwrap();
    assert_eq!(reading_item(&me, &rid).unwrap().read_version, Some(1));

    // The author edits and republishes; the subscriber's Worker polls.
    source.save(&sid, &format!("{t} v2")).unwrap();
    source.publish(&sid, Some("second")).unwrap();
    let cron_polled = poll(&me, &sub.id, &rid, 2);
    let r = reading_item(&me, &rid).unwrap();
    assert_eq!(r.version, 2);
    assert!(r.edited_since_read(), "edited since you read it");
    assert_eq!(r.read_version, Some(1), "read state survived the edit");
    assert_eq!(
        me.reading().iter().filter(|x| x.remote_id == rid).count(),
        1,
        "one entry per post"
    );
    // v1 wasn't pinned: the changelog notes only, no diff base.
    assert!(
        me.pinned_diff_base(&sub.id, &RemoteId::from(&rid))
            .is_none()
    );
    let full = me.remote_versions(&sub.id, &RemoteId::from(&rid)).unwrap();
    assert_eq!(
        full.iter().map(|v| v.note.clone()).collect::<Vec<_>>(),
        vec![Some("first".to_string()), Some("second".to_string())]
    );

    // Pin v1 on the source, publish v3: the version browser shows only the
    // current version and the pin; v2 doesn't appear at all.
    source.pin(&sid, 1).unwrap();
    source.save(&sid, &format!("{t} v3")).unwrap();
    source.publish(&sid, None).unwrap();
    poll(&me, &sub.id, &rid, 3);
    let shown = me
        .remote_shown_versions(&sub.id, &RemoteId::from(&rid))
        .unwrap();
    assert_eq!(
        shown
            .iter()
            .map(|v| (v.version, v.pinned, v.current))
            .collect::<Vec<_>>(),
        vec![(1, true, false), (3, false, true)]
    );
    let pin = me.remote_pinned(&sub.id, &RemoteId::from(&rid), 1).unwrap();
    assert_eq!(pin.content_md, format!("{t} v1"));
    assert!(!pin.hash_mismatch);
    assert_eq!(pin.url().unwrap(), format!("{src_url}/items/{rid}/v1.json"));
    assert!(matches!(
        me.remote_pinned(&sub.id, &RemoteId::from(&rid), 2),
        Err(CoreError::Rejected { status: 404, .. })
    ));
    // Read at v1 (pinned) → the diff base is that pin.
    assert_eq!(
        me.pinned_diff_base(&sub.id, &RemoteId::from(&rid))
            .map(|p| p.version),
        Some(1)
    );

    // Signals and withdrawal: a thumbed post stays visible as a tombstone,
    // and only the pinned version's content may be kept.
    me.signal(&sub.id, &RemoteId::from(&rid), Some(1)).unwrap();
    source.withdraw(&sid, Some("gone")).unwrap();
    poll(&me, &sub.id, &rid, 4);
    let r = reading_item(&me, &rid).expect("thumbed tombstones stay listed");
    assert_eq!(r.state, "tombstone");
    assert_eq!(r.thumb, Some(1));
    match r.pinned_version_retained {
        Some(1) => assert_eq!(r.content_md, format!("{t} v1")),
        None => assert!(r.content_md.is_empty(), "no unpinned text kept"),
        other => panic!("unexpected retained version {other:?}"),
    }
    assert!(!r.content_md.contains("v3"), "withdrawn text is gone");

    me.unsubscribe(&sub.id).unwrap();
    assert!(!me.subscriptions().iter().any(|s| s.id == sub.id));
    eprintln!("subscription poll via the cron handler alone: {cron_polled}");
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn reading_items_carry_the_published_html() {
    // What the Reading screen shows is the HTML the author's blyg published:
    // the transclusion snapshot is baked in, and image URLs are as the author
    // wrote them (so a relative `media/…` needs the author's origin as base).
    e2e();
    let src_url = url_b();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let t = tag("html");

    let (_, quoted) = published(&source, Kind::Fragment, &format!("{t} quoted words"), None);
    let m = source
        .upload_media(other_png(), "image/png", None, None)
        .unwrap();
    // The same image, written relative (`media/…`) and absolute.
    let rel = m
        .url
        .strip_prefix(&format!("{src_url}/"))
        .expect("an absolute URL on the source blyg")
        .to_string();
    let text = format!(
        "{t} thread\n\n![[{quoted}]]\n\nA reply.\n\n![]({rel})\n\n![]({})",
        m.url
    );
    let tid = source.create_draft(Kind::Thread, &text).unwrap();
    source.sync_now().unwrap();
    // An attachment: public pages show it after the text, not in content_html.
    let att = source
        .upload_media(PNG.to_vec(), "image/png", Some(&tid), Some("a heron"))
        .unwrap();
    source.publish(&tid, None).unwrap();
    let rid = sid_of(&source, &tid);
    source.pin(&tid, 1).unwrap();

    let sub = me.subscribe(&src_url, Some("html")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&rid]);
    let r = reading_item(&me, &rid).expect("the thread is in the reading list");
    eprintln!("reading content_html = {}", r.content_html);
    let html = &r.content_html;
    assert!(
        html.contains(&format!(
            "<blockquote class=\"blyg-transclusion\" data-blyg-id=\"{quoted}\""
        )),
        "{html}"
    );
    assert!(html.contains("quoted words"), "{html}");
    assert!(!html.contains("![["), "{html}");
    // Studio 0.11 publishes image URLs absolute against the source blyg,
    // the relative `media/…` included.
    assert!(!html.contains(&format!("src=\"{rel}\"")), "{html}");
    assert_eq!(
        html.matches(&format!("src=\"{}\"", m.url)).count(),
        2,
        "{html}"
    );

    let pin = me.remote_pinned(&sub.id, &RemoteId::from(&rid), 1).unwrap();
    eprintln!("pinned content_html = {}", pin.content_html);
    assert_eq!(&pin.content_html, html, "the pin serves the same bytes");
    assert!(!html.contains(&att.url), "attachments aren't in the HTML");
    let vs = me.remote_versions(&sub.id, &RemoteId::from(&rid)).unwrap();
    let cur = vs.iter().find(|v| v.current).unwrap();
    eprintln!("current media = {:?}", cur.media);
    assert_eq!(
        cur.media,
        vec![RemoteMedia {
            url: att.url.clone(),
            alt: Some("a heron".into())
        }]
    );
    me.unsubscribe(&sub.id).unwrap();
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn read_state_syncs_between_two_macs() {
    // Read state (studio 0.39+, or the old extension 5): a post read on one
    // Mac reads as read on another Mac signed in to the same blyg, and the
    // server never lowers it.
    let e = e2e();
    let api = Api::new(&e.url, e.cred.clone());
    let advertised = api.reading_flags().unwrap().is_some_and(|f| f.read_sync());
    if !advertised {
        eprintln!("SKIP: this server doesn't advertise read_state");
        return;
    }
    let src_url = url_b();
    let (d1, d2, d3) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let mac1 = manual(d1.path());
    let mac2 = manual(d2.path());
    let source = backend_at(d3.path(), &src_url, cred_b(), false);
    let t = tag("read");
    let (sid, rid) = published(&source, Kind::Fragment, &format!("{t} v1"), None);
    let sub = mac1.subscribe(&src_url, Some("Read sync")).unwrap();
    let _unsub = Unsub(&mac1, sub.id.clone());
    sync_until_held(&mac1, &[&rid]);
    sync_until_held(&mac2, &[&rid]);
    assert!(reading_item(&mac1, &rid).unwrap().is_unread());
    assert!(reading_item(&mac2, &rid).unwrap().is_unread());

    mac1.mark_read(&sub.id, &RemoteId::from(&rid)).unwrap();
    mac1.sync_now().unwrap(); // flushes the read op
    mac2.sync_now().unwrap();
    let r = reading_item(&mac2, &rid).unwrap();
    assert_eq!(r.read_version, Some(1), "read on the other Mac");
    assert!(!r.is_unread());

    // Edited and read at v2 on the second Mac; a stale write can't lower it.
    source.save(&sid, &format!("{t} v2")).unwrap();
    source.publish(&sid, None).unwrap();
    poll(&mac2, &sub.id, &rid, 2);
    mac2.mark_read(&sub.id, &RemoteId::from(&rid)).unwrap();
    mac2.sync_now().unwrap();
    api.put_read(&sub.id, &RemoteId::from(&rid), 1, None)
        .unwrap();
    mac1.sync_now().unwrap();
    assert_eq!(reading_item(&mac1, &rid).unwrap().read_version, Some(2));
    let page = api.reading(100, None).unwrap().unwrap();
    let row = page.items.iter().find(|i| i.remote_id == rid).unwrap();
    assert_eq!(row.read_version, Some(2), "the server kept the max");

    // A fresh install sees it read.
    let d4 = tempfile::tempdir().unwrap();
    let mac3 = manual(d4.path());
    mac3.sync_now().unwrap();
    assert_eq!(reading_item(&mac3, &rid).unwrap().read_version, Some(2));

    mac1.unsubscribe(&sub.id).unwrap();
    let page = api.reading(100, None).unwrap().unwrap();
    assert!(!page.items.iter().any(|i| i.remote_id == rid));
}

// ------------------------------------------------- change revisions (0.32)

/// A pass-through TCP proxy in front of the Worker that logs every request
/// line (`METHOD /path`) the app sends through it.
struct Proxy {
    url: String,
    log: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

/// Run once, before the first request whose bytes the predicate matches
/// is passed on (to change the blyg between two requests of one walk).
type Hook = Box<dyn FnMut(&str) -> bool + Send>;

impl Proxy {
    fn start(target: &str) -> Proxy {
        Proxy::start_with(target, None)
    }

    fn start_with(target: &str, hook: Option<Hook>) -> Proxy {
        let hook = std::sync::Arc::new(std::sync::Mutex::new(hook));
        use std::io::{Read, Write};
        let upstream = target
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .to_string();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let here = listener.local_addr().unwrap().to_string();
        let url = format!("http://{here}");
        let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let l2 = log.clone();
        std::thread::spawn(move || {
            for client in listener.incoming() {
                let Ok(mut client) = client else { return };
                let Ok(mut server) = std::net::TcpStream::connect(&upstream) else {
                    continue;
                };
                let (mut c2, mut s2) = (client.try_clone().unwrap(), server.try_clone().unwrap());
                std::thread::spawn(move || {
                    let _ = std::io::copy(&mut s2, &mut c2);
                    let _ = c2.shutdown(std::net::Shutdown::Both);
                });
                let log = l2.clone();
                let hook = hook.clone();
                // Tokens are bound to the blyg's origin: the Worker must see
                // its own host, not the proxy's.
                let (from_host, to_host) =
                    (here.clone().into_bytes(), upstream.clone().into_bytes());
                std::thread::spawn(move || {
                    const MARK: &str = " HTTP/1.1\r\n";
                    let mut carry = String::new();
                    let mut buf = [0u8; 16 * 1024];
                    loop {
                        let n = match client.read(&mut buf) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => n,
                        };
                        {
                            let mut h = hook.lock().unwrap();
                            if let Some(f) = h.as_mut()
                                && f(&String::from_utf8_lossy(&buf[..n]))
                            {
                                *h = None;
                            }
                        }
                        let mut out = Vec::with_capacity(n);
                        let mut i = 0;
                        while i < n {
                            if buf[i..n].starts_with(&from_host) {
                                out.extend_from_slice(&to_host);
                                i += from_host.len();
                            } else {
                                out.push(buf[i]);
                                i += 1;
                            }
                        }
                        if server.write_all(&out).is_err() {
                            break;
                        }
                        let old = carry.len();
                        carry.push_str(&String::from_utf8_lossy(&buf[..n]));
                        let mut from = 0;
                        while let Some(i) = carry[from..].find(MARK) {
                            let end = from + i + MARK.len();
                            if end > old {
                                let start = carry[..from + i].rfind("\r\n").map_or(0, |p| p + 2);
                                // The previous request's body (no CRLF of
                                // its own) can run straight into this line.
                                let line = &carry[start..from + i];
                                let at =
                                    ["GET /", "POST /", "PUT /", "PATCH /", "DELETE /", "HEAD /"]
                                        .iter()
                                        .filter_map(|m| line.rfind(m))
                                        .max();
                                if let Some(at) = at {
                                    log.lock().unwrap().push(line[at..].to_string());
                                }
                            }
                            from = end;
                        }
                        if carry.len() > 8192 {
                            let mut cut = carry.len() - 4096;
                            while !carry.is_char_boundary(cut) {
                                cut += 1;
                            }
                            carry.drain(..cut);
                        }
                    }
                    let _ = server.shutdown(std::net::Shutdown::Both);
                });
            }
        });
        Proxy { url, log }
    }

    /// The requests logged since the last call, query strings and all.
    fn take_full(&self) -> Vec<String> {
        std::mem::take(&mut *self.log.lock().unwrap())
    }

    /// The requests logged since the last call, without query strings.
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.log.lock().unwrap())
            .into_iter()
            .map(|r| r.split('?').next().unwrap_or_default().to_string())
            .collect()
    }
}

/// The studio under test serves `GET /api/changes`, the change counters:
/// studio 0.32 to 0.66 (so every studio from MIN_STUDIO, 0.49.12, to 0.66).
/// Studio 0.67 removed it (contract 6.0.0); sync then goes by conditional
/// reads (`If-None-Match`, 304). The sync tests below assert what each
/// studio does, with counters or without, rather than skip.
fn has_changes() -> bool {
    let e = e2e();
    let (st, v) = owner("GET", &e.url, "/api/changes", None);
    assert!(
        st == 200 || st == 404,
        "GET /api/changes is served (200) or gone (404, studio 0.67+): {st} {v}"
    );
    if st == 404 {
        eprintln!("no GET /api/changes here (studio 0.67+): asserting conditional reads");
    }
    st == 200
}

/// Requests in `seen` that start with `pre`.
fn count_of(seen: &[String], pre: &str) -> usize {
    seen.iter().filter(|r| r.starts_with(pre)).count()
}

/// With counters, an unchanged pull reads only `GET /api/changes`, and an
/// edit elsewhere re-reads only what it moved. Without them (studio 0.67+),
/// see [`without_changes_an_unchanged_pull_is_all_304s`].
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn an_unchanged_pull_reads_only_the_change_counters() {
    if !has_changes() {
        return without_changes_an_unchanged_pull_is_all_304s();
    }
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let proxy = Proxy::start(&e.url);
    let b = backend_at(dir.path(), &proxy.url, e.cred.clone(), false);
    let t = tag("changes");
    let id = b.create_draft(Kind::Fragment, &t).unwrap();
    b.sync_now().unwrap();
    let first = proxy.take();
    assert!(first.contains(&"GET /api/changes".to_string()), "{first:?}");
    assert!(first.contains(&"GET /api/items".to_string()), "{first:?}");

    // Nothing changed since: one small read, no collection.
    b.pull_now().unwrap();
    assert_eq!(proxy.take(), vec!["GET /api/changes"], "an unchanged pull");
    b.sync_now().unwrap();
    // Below studio 0.47 a manual sync checks the version again first.
    let synced: Vec<String> = proxy
        .take()
        .into_iter()
        .filter(|r| !(b.server_outdated() && r == "GET /blyg.json"))
        .collect();
    assert_eq!(synced, vec!["GET /api/changes"], "an unchanged sync");

    // An edit made elsewhere (the web studio, another Mac) moves `items`
    // only: the items are read again, the reading list isn't.
    let sid = sid_of(&b, &id);
    let theirs = format!("{t} edited in the studio");
    let (s, v) = owner(
        "PATCH",
        &e.url,
        &format!("/api/items/{sid}"),
        Some(json!({ "contentMd": theirs, "expectedRevision": server_rev(&sid) })),
    );
    assert_eq!(s, 200, "{v}");
    b.pull_now().unwrap();
    let seen = proxy.take();
    assert_eq!(seen.first().map(String::as_str), Some("GET /api/changes"));
    assert!(seen.contains(&"GET /api/items".to_string()), "{seen:?}");
    assert!(
        !seen
            .iter()
            .any(|r| r.contains("/api/reading") || r.contains("/api/subscriptions")),
        "{seen:?}"
    );
    assert_eq!(b.item(&id).unwrap().content_md, theirs, "picked up");

    // A settings change re-reads the items with the settings (they resolve
    // against them).
    let _back = flip_show_responses(&e.url);
    b.pull_now().unwrap();
    let seen = proxy.take();
    assert!(seen.contains(&"GET /api/settings".to_string()), "{seen:?}");
    b.pull_now().unwrap();
    assert_eq!(proxy.take(), vec!["GET /api/changes"], "settled again");
}

/// Patches the blyg's settings to `.1` when dropped, so a test that fails
/// part-way leaves the e2e blyg as it found it.
struct SettingsBack(String, Value);

impl Drop for SettingsBack {
    fn drop(&mut self) {
        let _ = owner("PATCH", &self.0, "/api/settings", Some(self.1.clone()));
    }
}

/// Flip `showResponsesDefault` from what the blyg holds, as another client
/// would; it goes back when the guard drops.
fn flip_show_responses(url: &str) -> SettingsBack {
    let (st, v) = owner("GET", url, "/api/settings", None);
    assert_eq!(st, 200, "{v}");
    let was = v["showResponsesDefault"]
        .as_bool()
        .unwrap_or_else(|| panic!("no showResponsesDefault: {v}"));
    let back = SettingsBack(url.to_string(), json!({ "showResponsesDefault": was }));
    let (st, v) = owner(
        "PATCH",
        url,
        "/api/settings",
        Some(json!({ "showResponsesDefault": !was })),
    );
    assert_eq!(st, 200, "{v}");
    back
}

/// Studio 0.67+ (no `/changes`, contract 6): the first sync asks for the
/// counters once and is told 404; no later pull asks again (for
/// `CHANGES_RECHECK`). Every list is asked conditionally instead, so an
/// unchanged pull is (nearly) all bodyless 304s. An edit elsewhere comes
/// back as a 200 with it in, and a settings change is read too.
fn without_changes_an_unchanged_pull_is_all_304s() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    // App → shim (counts 304s) → proxy (logs requests) → Worker.
    let proxy = Proxy::start(&e.url);
    let shim = conditional::Shim::start(&proxy.url, false);
    let b = backend_at(dir.path(), &shim.url, e.cred.clone(), false);
    let t = tag("no-changes-pull");
    let id = b.create_draft(Kind::Fragment, &t).unwrap();
    b.sync_now().unwrap();
    let first = proxy.take();
    assert!(
        count_of(&first, "GET /api/changes") <= 1,
        "asked once, and told it's gone: {first:?}"
    );
    assert!(first.contains(&"GET /api/items".to_string()), "{first:?}");
    // Every list's ETag is kept now; one more pull to settle.
    b.pull_now().unwrap();
    proxy.take();
    shim.take();

    // Nothing changed since: every list asked, each a 304; no counters.
    b.pull_now().unwrap();
    let idle = proxy.take();
    let wire = shim.take();
    assert_eq!(
        count_of(&idle, "GET /api/changes"),
        0,
        "not asked again: {idle:?}"
    );
    assert!(idle.contains(&"GET /api/items".to_string()), "{idle:?}");
    assert!(
        idle.iter()
            .any(|r| r.starts_with("GET /api/reading/imported")),
        "the reading list's head: {idle:?}"
    );
    assert!(
        wire.not_modified * 10 >= wire.requests * 8,
        "an unchanged pull is mostly 304s: {wire:?} {idle:?}"
    );

    // An edit made elsewhere: the items read is a 200 with it in.
    let sid = sid_of(&b, &id);
    let theirs = format!("{t} edited in the studio");
    let (s, v) = owner(
        "PATCH",
        &e.url,
        &format!("/api/items/{sid}"),
        Some(json!({ "contentMd": theirs, "expectedRevision": server_rev(&sid) })),
    );
    assert_eq!(s, 200, "{v}");
    b.pull_now().unwrap();
    let seen = proxy.take();
    let moved = shim.take();
    assert_eq!(count_of(&seen, "GET /api/changes"), 0, "{seen:?}");
    assert!(seen.contains(&"GET /api/items".to_string()), "{seen:?}");
    assert!(moved.not_modified < moved.requests, "{moved:?}");
    assert_eq!(b.item(&id).unwrap().content_md, theirs, "picked up");

    // A settings change is read (the items resolve against it), then the
    // pulls settle to 304s again. Settings are asked on every pull, so what
    // shows the change was read is that this pull, with nothing else
    // changed, wasn't all 304s.
    shim.take();
    let _back = flip_show_responses(&e.url);
    b.pull_now().unwrap();
    let seen = proxy.take();
    let read = shim.take();
    assert!(seen.contains(&"GET /api/settings".to_string()), "{seen:?}");
    assert!(
        read.not_modified < read.requests,
        "the changed settings came back whole: {read:?} {seen:?}"
    );
    b.pull_now().unwrap();
    let again = shim.take();
    assert!(
        again.not_modified * 10 >= again.requests * 8,
        "settled again: {again:?}"
    );
}

/// A subscription made or removed elsewhere reaches this Mac's list: with
/// counters, because `subscriptions` moved (and the items aren't read);
/// without (studio 0.67+), because the list is asked each pull and isn't a
/// 304 any more.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_subscription_change_is_picked_up_by_revision() {
    let counters = has_changes();
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let proxy = Proxy::start(&e.url);
    let b = backend_at(dir.path(), &proxy.url, e.cred.clone(), false);
    b.sync_now().unwrap();
    b.pull_now().unwrap();
    proxy.take();
    // Subscribed elsewhere: `subscriptions` moves, so the list (and the
    // reading list, which depends on it) is read again; the items aren't.
    // Without counters every list is asked; none asks `/changes` again.
    let api = Api::new(&e.url, e.cred.clone());
    let sub = api.subscribe(&url_b(), Some("Revision test")).unwrap();
    let _unsub = ApiUnsub(&api, sub.clone());
    b.pull_now().unwrap();
    let seen = proxy.take();
    assert!(
        seen.contains(&"GET /api/subscriptions".to_string()),
        "{seen:?}"
    );
    if counters {
        assert!(!seen.contains(&"GET /api/items".to_string()), "{seen:?}");
    } else {
        assert_eq!(count_of(&seen, "GET /api/changes"), 0, "{seen:?}");
    }
    assert!(b.subscriptions().iter().any(|s| s.id == sub));
    api.delete_subscription(&sub).unwrap();
    b.pull_now().unwrap();
    assert!(!b.subscriptions().iter().any(|s| s.id == sub));
}

/// Issue #71: what a reading refresh costs, in `GET /api/reading/imported`
/// pages, over a scripted sequence: a signal set elsewhere, a hopper
/// membership made elsewhere, then idle pulls across several safety-net
/// (full pull) intervals. Signals and hoppers have their own reads, so
/// neither walks the reading list, and an idle blyg's safety net backs
/// off (1 s, 2 s, 4 s, capped at 4 s here). Without counters (studio
/// 0.67+) each pull asks the reading list's first page, conditionally, and
/// goes no deeper when it's as it was; the safety net backs off the same.
/// A local feed of [`WALK_SEED`] posts makes a whole walk several pages,
/// so a walk shows (as pages with a cursor) and can be counted.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn reading_is_walked_only_when_reading_moves() {
    const WALK_SEED: usize = 250;
    let counters = has_changes();
    let e = e2e();
    let src_url = url_b();
    let (d1, d2, d3) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let t = tag("walks");
    let me = manual(d1.path());
    let api = Api::new(&e.url, e.cred.clone());
    let feeds: LiveFeeds = std::sync::Arc::new(std::sync::Mutex::new(vec![(
        "/seed.xml",
        many_rss("Walk seed", "https://seed.blyg.example.com/", WALK_SEED, 0),
    )]));
    let host = serve_live_feeds(feeds);
    let seed = me
        .subscribe(&format!("{host}/seed.xml?run={t}"), Some("Walk seed"))
        .expect("subscribe to a local feed");
    let _seed = Unsub(&me, seed.id.clone());
    wait_every(
        "the seed feed's import",
        Duration::from_secs(120),
        Duration::from_millis(500),
        || {
            served_reading(&api)
                .iter()
                .filter(|(s, _)| *s == seed.id)
                .count()
                >= WALK_SEED
        },
    );
    let (_, rid) = published(&source, Kind::Fragment, &format!("{t} a wren"), None);
    let sub = me.subscribe(&src_url, Some("Walk count")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&rid]);
    // Pages a whole walk reads, the first included (100 rows a page).
    let per_walk = served_reading(&api).len().div_ceil(100).max(1);
    assert!(per_walk >= 3, "a walk is several pages: {per_walk}");

    let proxy = Proxy::start(&e.url);
    let other = LiveBackend::open_with(d3.path(), &proxy.url, e.cred.clone(), walk_opts())
        .expect("open LiveBackend");
    other.sync_now().unwrap();
    assert!(reading_item(&other, &rid).is_some());
    proxy.take();
    let count = |seen: &[String], pre: &str| seen.iter().filter(|r| r.starts_with(pre)).count();
    let pages = |seen: &[String]| count(seen, "GET /api/reading/imported");
    // A walk starts at a page without a cursor.
    let walks = |seen: &[String]| {
        seen.iter()
            .filter(|r| r.starts_with("GET /api/reading/imported") && !r.contains("cursor="))
            .count()
    };

    // A thumb set on another device.
    me.signal(&sub.id, &RemoteId::from(&rid), Some(1)).unwrap();
    other.pull_now().unwrap();
    let signal = proxy.take_full();
    assert_eq!(
        reading_item(&other, &rid).unwrap().thumb,
        Some(1),
        "{signal:?}"
    );

    // A hopper membership made on another device.
    let h = me.create_hopper(&format!("{t} box")).unwrap();
    let _gone = DropHopper(&me, h.id.clone());
    me.set_in_hopper(&h.id, &sub.id, &RemoteId::from(&rid), true)
        .unwrap();
    me.sync_now().unwrap();
    other.pull_now().unwrap();
    let hopper = proxy.take_full();
    assert!(
        reading_item(&other, &rid).unwrap().hoppers.contains(&h.id),
        "{hopper:?}"
    );

    // Idle: a pull every 250 ms for 10 s, nothing changing.
    let start = Instant::now();
    let mut pulls = 0;
    while start.elapsed() < Duration::from_secs(10) {
        other.pull_now().unwrap();
        pulls += 1;
        wait::wall_clock(Duration::from_millis(250));
    }
    let idle = proxy.take_full();
    eprintln!(
        "issue #71 reading pages (walks): signal {} ({}) of {} requests, hopper {} ({}) \
         of {}, idle {} ({}) over {pulls} pulls ({} change checks, {} requests)",
        pages(&signal),
        walks(&signal),
        signal.len(),
        pages(&hopper),
        walks(&hopper),
        hopper.len(),
        pages(&idle),
        walks(&idle),
        count(&idle, "GET /api/changes"),
        idle.len()
    );
    assert_eq!(count(&signal, "GET /api/signals"), 1, "{signal:?}");
    if counters {
        assert_eq!(pages(&signal), 0, "a thumb walks nothing: {signal:?}");
        assert_eq!(pages(&hopper), 0, "a hopper walks nothing: {hopper:?}");
        // 1 s, then 2 s, then 4 s (the cap): at most 4 safety-net passes in
        // 10 s where a fixed 1 s net made about 10.
        assert!(walks(&idle) <= 4, "{idle:?}");
    } else {
        assert_eq!(count(&idle, "GET /api/changes"), 0, "{idle:?}");
        // A thumb or a hopper costs the head's first page, or, when that
        // pull is a walk the safety net or a late row made due, one whole
        // walk: never more. Rows on `/reading/imported` carry `thumb` and
        // `hoppers`, so the row a thumb or membership changed comes back
        // rewritten when a read reaches it, no newer than the head mark:
        // `walk::late` then asks for one deep walk, paced by
        // `full_pull_every` (`deep_due`), and a whole walk clears it.
        assert!(
            pages(&signal) <= per_walk,
            "a thumb walks at most once: {signal:?}"
        );
        assert!(
            pages(&hopper) <= per_walk,
            "a hopper walks at most once: {hopper:?}"
        );
        // Idle: one first page a pull. Past them, the safety net's whole
        // walks (1 s, 2 s, 4 s, the cap: at most 4 in 10 s) and at most
        // one deep walk the hopper's late row left due; and the net does
        // walk (it isn't backed off for good).
        let deeper = pages(&idle) - walks(&idle);
        assert!(walks(&idle) <= pulls, "{idle:?}");
        assert!(
            deeper <= 5 * (per_walk - 1),
            "at most 5 walks of {per_walk} pages: {deeper} deeper pages, {idle:?}"
        );
        assert!(
            deeper >= per_walk - 1,
            "the safety net walked: {deeper} deeper pages, {idle:?}"
        );
    }
    me.signal(&sub.id, &RemoteId::from(&rid), None).unwrap();
}

// ------------------------------------- a reading list past the page budget

/// A plain RSS feed of `n` invented posts, plus `fresh` newer ones on top.
fn many_rss(title: &str, link: &str, n: usize, fresh: usize) -> String {
    let mut items = String::new();
    let mut item = |guid: String, text: &str| {
        items.push_str(&format!(
            "<item><title>{text}</title><link>{guid}</link><guid>{guid}</guid>\
             <pubDate>Mon, 02 Nov 2026 10:00:00 GMT</pubDate>\
             <description>An invented post, {text}.</description></item>"
        ));
    };
    for i in (0..fresh).rev() {
        item(format!("{link}fresh-{i}"), &format!("Fresh {i}"));
    }
    for i in 0..n {
        item(format!("{link}p-{i}"), &format!("Post {i}"));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><rss version="2.0"><channel><title>{title}</title><link>{link}</link><description>Invented sample feed</description>{items}</channel></rss>"#
    )
}

/// The whole imported reading list as served now: walked again from the
/// first page while it changes under the walk. A feed's import goes on
/// after its subscribe answers, and every write it makes moves the list
/// (409 `cursor-expired`, even to a first page that reads it twice across a
/// write), so the walk is retried for as long as an import may take, not a
/// fixed number of times: under load studio 0.86 took longer than twenty
/// walks over a 2,150-row import.
fn served_reading(api: &Api) -> Vec<(SubId, RemoteId)> {
    let give_up = Instant::now() + Duration::from_secs(120);
    'walk: while Instant::now() < give_up {
        let mut out = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let page = match api.reading(100, cursor.as_deref()) {
                Ok(p) => p.expect("the server has /api/reading/imported"),
                Err(CoreError::CursorExpired) => {
                    wait::wall_clock(Duration::from_millis(200));
                    continue 'walk;
                }
                Err(e) => panic!("GET /api/reading/imported: {e}"),
            };
            out.extend(
                page.items
                    .iter()
                    .map(|i| (i.subscription_id.clone(), i.remote_id.clone())),
            );
            match page.next {
                Some(n) => cursor = Some(n),
                None => return out,
            }
        }
    }
    panic!("the reading list never held still");
}

/// A value from a data folder's store, read beside the app (read-only).
fn stored(dir: &Path, sql: &str, arg: &str) -> Option<String> {
    let c = rusqlite::Connection::open_with_flags(
        dir.join("blygger.db"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    c.query_row(sql, [arg], |r| r.get::<_, rusqlite::types::Value>(0))
        .ok()
        .map(|v| match v {
            rusqlite::types::Value::Integer(n) => n.to_string(),
            rusqlite::types::Value::Text(s) => s,
            other => format!("{other:?}"),
        })
}

/// Reading rows held for one subscription.
fn held_rows(dir: &Path, sub: &str) -> usize {
    stored(
        dir,
        "SELECT COUNT(*) FROM reading WHERE subscription_id = ?1",
        sub,
    )
    .and_then(|n| n.parse().ok())
    .unwrap_or(0)
}

/// The `reading` revision the reading list was last accepted under.
fn accepted_reading(dir: &Path) -> Option<u64> {
    let seen = stored(
        dir,
        "SELECT value FROM meta WHERE key = ?1",
        "changes_seen:reading",
    )?;
    serde_json::from_str::<Value>(&seen).ok()?["reading"].as_u64()
}

/// What the held reading list was last accepted at. With counters: the
/// `reading` revision. Without them (studio 0.67+): the head mark, the
/// newest `observedAt` (ms) the last accepted read saw (`walk::HEAD_MARK`).
fn accepted_at(dir: &Path, counters: bool) -> Option<u64> {
    if counters {
        return accepted_reading(dir);
    }
    stored(
        dir,
        "SELECT value FROM meta WHERE key = ?1",
        "reading_head_mark",
    )?
    .parse()
    .ok()
}

fn counter(api: &Api, domain: &str) -> u64 {
    api.changes().unwrap().expect("GET /api/changes").domains[domain]
}

/// "Resync all feeds" (the studio polls every subscription, in the
/// background), then wait until the polls are done: the `subscriptions`
/// counter has moved and then held still for two seconds.
fn poll_all_feeds(api: &Api) {
    let before = counter(api, "subscriptions");
    let (st, v) = owner("POST", &e2e().url, "/api/subscriptions/poll", None);
    assert_eq!(st, 200, "{v}");
    let mut last = before;
    let mut still = Instant::now();
    wait_every(
        "the polls to settle",
        Duration::from_secs(120),
        Duration::from_millis(250),
        || {
            let now = counter(api, "subscriptions");
            if now != last {
                (last, still) = (now, Instant::now());
                false
            } else {
                last != before && still.elapsed() >= Duration::from_secs(2)
            }
        },
    );
}

/// A reading list longer than one pull's page budget (20 pages of 100):
/// the first sync walks it whole across two pulls, merging each page as it
/// comes and accepting the revision at the end; after that a new post costs
/// a head read of a page or two, an idle blyg none, feed-poll noise on the
/// `subscriptions` counter none, and a removed subscription a whole walk
/// that prunes only once it reaches the end. (Burrow 0.25.1 walked the same
/// 20 pages on every pull, never accepted the revision and never pruned.)
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_reading_list_past_the_page_budget_is_read_by_its_head() {
    // Without counters (studio 0.67+) the same walks happen; an idle or
    // unchanged pull asks only the head's first page (a 304), and what's
    // accepted is the head mark instead of the `reading` revision.
    let counters = has_changes();
    const BIG: usize = 2_150;
    let e = e2e();
    let t = tag("longlist");
    let api = Api::new(&e.url, e.cred.clone());
    let (small_link, big_link) = (
        "https://small.blyg.example.com/",
        "https://big.blyg.example.com/",
    );
    let feeds: LiveFeeds = std::sync::Arc::new(std::sync::Mutex::new(vec![
        ("/small.xml", many_rss("Walk small", small_link, 3, 0)),
        ("/big.xml", many_rss("Walk big", big_link, BIG, 0)),
    ]));
    let host = serve_live_feeds(feeds.clone());
    let d1 = tempfile::tempdir().unwrap();
    let me = manual(d1.path());
    let count = |sub: &str| {
        served_reading(&api)
            .iter()
            .filter(|(s, _)| s == sub)
            .count()
    };
    // The small feed first: its rows sort below the big one's, past the
    // first pull's 20 pages.
    let small = me
        .subscribe(&format!("{host}/small.xml?run={t}"), Some("Walk small"))
        .expect("subscribe to a local feed");
    let _small = Unsub(&me, small.id.clone());
    wait_every(
        "the small feed's import",
        Duration::from_secs(60),
        Duration::from_millis(500),
        || count(&small.id) >= 3,
    );
    // The studio stamps a poll's rows to the second: the big feed's later.
    wait::wall_clock(Duration::from_millis(1_100));
    let seeding = Instant::now();
    let big = me
        .subscribe(&format!("{host}/big.xml?run={t}"), Some("Walk big"))
        .expect("subscribe to a local feed");
    let _big = Unsub(&me, big.id.clone());
    wait_every(
        "the big feed's import",
        Duration::from_secs(600),
        Duration::from_secs(1),
        || count(&big.id) >= BIG,
    );
    let total = served_reading(&api).len();
    eprintln!(
        "long list: {BIG} posts imported in {:.1} s; {total} rows on the blyg",
        seeding.elapsed().as_secs_f64()
    );
    assert!(total > 2_000, "more than one pull's 20 pages: {total}");
    let page_bytes = {
        let (st, v) = owner("GET", &e.url, "/api/reading/imported?limit=100", None);
        assert_eq!(st, 200);
        v.to_string().len()
    };

    let proxy = Proxy::start(&e.url);
    let d3 = tempfile::tempdir().unwrap();
    let other = LiveBackend::open_with(
        d3.path(),
        &proxy.url,
        e.cred.clone(),
        SyncOptions {
            reading_pages: 20,
            ..opts(false)
        },
    )
    .expect("open LiveBackend");
    let pages = |seen: &[String]| {
        seen.iter()
            .filter(|r| r.starts_with("GET /api/reading/imported"))
            .count()
    };
    let firsts = |seen: &[String]| {
        seen.iter()
            .filter(|r| r.starts_with("GET /api/reading/imported") && !r.contains("cursor="))
            .count()
    };

    // The first sync: a whole walk, 20 pages in the first pull, each
    // merged as it came; nothing accepted until the end.
    let started = Instant::now();
    other.sync_now().unwrap();
    let first = proxy.take_full();
    let first_pull = started.elapsed();
    assert_eq!(pages(&first), 20, "{first:?}");
    assert!(
        held_rows(d3.path(), &big.id) >= 1_900,
        "the pages read so far are held: {}",
        held_rows(d3.path(), &big.id)
    );
    assert_eq!(held_rows(d3.path(), &small.id), 0, "past the first pull");
    assert_eq!(
        accepted_at(d3.path(), counters),
        None,
        "accepted only at the end"
    );
    // The second pull carries on from its cursor (no new first page) to
    // the end, and accepts the revision.
    other.pull_now().unwrap();
    let rest = proxy.take_full();
    assert_eq!(firsts(&rest), 0, "carried on, not restarted: {rest:?}");
    assert_eq!(pages(&rest), total.div_ceil(100) - 20, "{rest:?}");
    assert_eq!(held_rows(d3.path(), &big.id), BIG);
    assert_eq!(held_rows(d3.path(), &small.id), 3);
    if counters {
        assert_eq!(
            accepted_reading(d3.path()),
            Some(counter(&api, "reading")),
            "the reading revision is accepted"
        );
    } else {
        assert!(
            accepted_at(d3.path(), counters).is_some(),
            "the head mark is set"
        );
    }
    eprintln!(
        "long list: first sync {} pages over 2 pulls ({:.1} s for the first 20)",
        pages(&first) + pages(&rest),
        first_pull.as_secs_f64()
    );

    // Idle: nothing moved, nothing read (0.25.1 walked 20 pages a pull);
    // without counters, the head's first page each pull and no deeper.
    for _ in 0..3 {
        other.pull_now().unwrap();
    }
    let idle = proxy.take_full();
    if counters {
        assert_eq!(pages(&idle), 0, "{idle:?}");
    } else {
        assert_eq!(pages(&idle), 3, "{idle:?}");
        assert_eq!(firsts(&idle), 3, "no deeper: {idle:?}");
        assert!(
            !idle.iter().any(|r| r.starts_with("GET /api/changes")),
            "{idle:?}"
        );
    }

    // One new post: a head read of a page or two shows it.
    feeds.lock().unwrap()[1].1 = many_rss("Walk big", big_link, BIG, 1);
    if counters {
        poll_all_feeds(&api);
    } else {
        let (st, v) = owner("POST", &e.url, "/api/subscriptions/poll", None);
        assert_eq!(st, 200, "{v}");
        wait_every(
            "the new post's import",
            Duration::from_secs(120),
            Duration::from_millis(500),
            || count(&big.id) > BIG,
        );
    }
    assert_eq!(count(&big.id), BIG + 1, "the new post was imported");
    let before = accepted_at(d3.path(), counters).unwrap();
    let started = Instant::now();
    other.pull_now().unwrap();
    let head = proxy.take_full();
    let head_pull = started.elapsed();
    assert_eq!(held_rows(d3.path(), &big.id), BIG + 1, "the new post shows");
    assert_eq!(firsts(&head), 1, "{head:?}");
    assert!(pages(&head) <= 2, "a head read: {head:?}");
    if counters {
        let now = counter(&api, "reading");
        assert!(now > before);
        assert_eq!(accepted_reading(d3.path()), Some(now), "and accepted");
    } else {
        let now = accepted_at(d3.path(), counters).unwrap();
        assert!(now > before, "the head mark moved on: {before} to {now}");
    }
    assert_eq!(
        held_rows(d3.path(), &small.id),
        3,
        "a head read prunes nothing"
    );
    eprintln!(
        "long list: steady-state pull with one new post: {} reading page(s), ~{} KB, \
         {:.2} s, {} requests (0.25.1: 20 pages, ~{} KB, every pull)",
        pages(&head),
        pages(&head) * page_bytes / 1024,
        head_pull.as_secs_f64(),
        head.len(),
        20 * page_bytes / 1024
    );
    other.pull_now().unwrap();
    let after = proxy.take_full();
    if counters {
        assert_eq!(pages(&after), 0, "nothing new: nothing read: {after:?}");
    } else {
        assert_eq!(pages(&after), 1, "nothing new: the head only: {after:?}");
    }

    // Feed polls move `subscriptions` (when each feed was polled), not
    // `reading`: no reading walk, one read of the subscription list.
    // Without counters there's no such noise to tell apart (the idle
    // pulls above are that case).
    let mut noise_seen = !counters;
    for _ in 0..(if counters { 3 } else { 0 }) {
        let reading0 = counter(&api, "reading");
        poll_all_feeds(&api);
        if counter(&api, "reading") != reading0 {
            // Another test's subscription brought something: read it, and
            // try again.
            other.pull_now().unwrap();
            proxy.take_full();
            continue;
        }
        other.pull_now().unwrap();
        let noise = proxy.take_full();
        assert_eq!(
            pages(&noise),
            0,
            "subscription noise walks nothing: {noise:?}"
        );
        assert!(
            noise
                .iter()
                .any(|r| r.starts_with("GET /api/subscriptions")),
            "{noise:?}"
        );
        noise_seen = true;
        break;
    }
    if !noise_seen {
        eprintln!("long list: no poll moved only `subscriptions` here; noise case skipped");
    }

    // A subscription removed elsewhere: a whole walk, which removes its
    // rows only once it has read the whole list.
    me.unsubscribe(&small.id).unwrap();
    other.pull_now().unwrap();
    let part = proxy.take_full();
    assert_eq!(pages(&part), 20, "a whole walk: {part:?}");
    // On a studio with the unsubscribe trash (0.78) the source is in its
    // trash, which a pull reads whole: its rows move there at once, kept
    // for a restore, not pruned (`Store::hold_trash`). Without one, the
    // walk removes them only once it has read the whole list.
    let trashed = other.subscription_trash().is_some();
    let in_trash = |dir: &Path| {
        stored(
            dir,
            "SELECT COUNT(*) FROM trash_reading WHERE subscription_id = ?1",
            &small.id,
        )
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(0)
    };
    if trashed {
        assert_eq!(held_rows(d3.path(), &small.id), 0, "moved to the trash");
        assert_eq!(in_trash(d3.path()), 3, "all three, kept in the trash");
    } else {
        assert_eq!(
            held_rows(d3.path(), &small.id),
            3,
            "nothing removed before the walk's end"
        );
    }
    other.pull_now().unwrap();
    let end = proxy.take_full();
    assert_eq!(firsts(&end), 0, "{end:?}");
    assert_eq!(held_rows(d3.path(), &small.id), 0, "pruned at the end");
    if trashed {
        assert_eq!(in_trash(d3.path()), 3, "the walk's end leaves the trash be");
    }
    assert_eq!(held_rows(d3.path(), &big.id), BIG + 1, "and nothing else");
}

// ------------------------------------ settings writes keep what they don't name

/// Studio 0.68's new settings fields (contract 6.1.0): the Feed's order and
/// the four Background rules phase 2 added.
const NEW_RULES: [&str; 4] = [
    "quotes-refreshed",
    "quotes-material",
    "near-same",
    "superseded",
];

/// Those fields of a settings answer.
fn new_settings(v: &Value) -> Value {
    let rules: serde_json::Map<String, Value> = NEW_RULES
        .iter()
        .map(|k| (k.to_string(), v["backgroundRules"][*k].clone()))
        .collect();
    json!({ "readerOrder": v["readerOrder"], "backgroundRules": rules })
}

/// Every settings write Burrow makes is a partial `PATCH /api/settings`
/// (skills/capability-gating, "Writes are partial"), so the fields a write doesn't name
/// survive it. Studio 0.68's `readerOrder` and the four new
/// `backgroundRules` keys (contract 6.1.0), set elsewhere, are as they were
/// after each of Burrow's seven settings writers; a rule Burrow writes
/// keeps `readerOrder` and the other rules, and `put_reader_order` keeps
/// every rule. The blyg gets back what it held, even when an assertion
/// fails.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn settings_writes_keep_the_fields_they_dont_name() {
    let e = e2e();
    let (st, v) = owner("GET", &e.url, "/api/settings", None);
    assert_eq!(st, 200, "{v}");
    if v.get("readerOrder").is_none() {
        eprintln!("skipped: no readerOrder here (older than studio 0.68)");
        return;
    }
    // The older Background rule Burrow writes below (one of RULES the
    // blyg has that isn't among the new ones).
    let rule = *blyg_core::background::RULES
        .iter()
        .find(|r| !NEW_RULES.contains(*r) && v["backgroundRules"][**r].is_boolean())
        .expect("a rule Burrow lists that the blyg has");
    let mut back = new_settings(&v);
    back["backgroundRules"][rule] = v["backgroundRules"][rule].clone();
    let _back = SettingsBack(e.url.clone(), back);

    // Studio (another client) moves them all away from what they are:
    // readerOrder to the other order ("newest" or "pace-layered").
    let order = if v["readerOrder"] == "newest" {
        "pace-layered"
    } else {
        "newest"
    };
    let flipped: serde_json::Map<String, Value> = NEW_RULES
        .iter()
        .map(|k| {
            let on = v["backgroundRules"][*k]
                .as_bool()
                .unwrap_or_else(|| panic!("no backgroundRules.{k}: {v}"));
            (k.to_string(), json!(!on))
        })
        .collect();
    let mut theirs = json!({ "readerOrder": order, "backgroundRules": flipped });
    let (st, set) = owner("PATCH", &e.url, "/api/settings", Some(theirs.clone()));
    assert_eq!(st, 200, "{set}");
    assert_eq!(new_settings(&set), theirs);
    let still = |want: &Value, what: &str| {
        let (st, now) = owner("GET", &e.url, "/api/settings", None);
        assert_eq!(st, 200, "{now}");
        assert_eq!(&new_settings(&now), want, "after {what}");
    };

    let api = Api::new(&e.url, e.cred.clone());
    // The site settings sheet: every field it knows, as read.
    let s = api.settings().unwrap().expect("settings");
    api.put_settings(&s).unwrap();
    still(&theirs, "put_settings");
    let cfg = api.site_config().unwrap().expect("site config");
    api.put_site_config(cfg.patch(&Default::default())).unwrap();
    still(&theirs, "put_site_config");
    // An older Background rule Burrow lists, flipped (put back by `_back`).
    let was = api.background_rules().unwrap().expect("rules");
    api.put_background_rule(rule, !was.on(rule)).unwrap();
    still(&theirs, "put_background_rule (an older rule)");
    if let Some(c) = api.changelog_settings().unwrap() {
        api.put_changelog_settings(&c).unwrap();
        still(&theirs, "put_changelog_settings");
    }
    if let Some(ai) = api.server_ai_settings().unwrap() {
        api.put_server_ai_settings(&ai).unwrap();
        still(&theirs, "put_server_ai_settings");
    }
    if let Some(at) = api.discover_seen_at().unwrap() {
        api.put_discover_seen_at(&at).unwrap();
        still(&theirs, "put_discover_seen_at");
    }
    // A new rule Burrow writes now ("near-same", Small edits): it changes;
    // readerOrder and the other three don't.
    let near = theirs["backgroundRules"]["near-same"].as_bool().unwrap();
    api.put_background_rule("near-same", !near).unwrap();
    theirs["backgroundRules"]["near-same"] = json!(!near);
    still(&theirs, "put_background_rule (near-same)");
    // Burrow's own readerOrder, back to what the blyg had: it changes;
    // every rule doesn't.
    let ours = blyg_core::order::ReaderOrder::parse(v["readerOrder"].as_str().unwrap())
        .expect("a readerOrder Burrow knows");
    assert_eq!(api.put_reader_order(ours).unwrap(), ours);
    theirs["readerOrder"] = v["readerOrder"].clone();
    still(&theirs, "put_reader_order");
}

// ------------------------------------------------------ TK generate (0.27)

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn generate_returns_the_spliced_body() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let t = tag("generate");
    let id = b
        .create_draft(Kind::Fragment, &format!("{t}\n\n[TK]say hello[/TK]"))
        .unwrap();
    b.sync_now().unwrap();
    let sid = sid_of(&b, &id);
    let api = Api::new(&e.url, e.cred.clone());
    match api.generate(&sid, 0, None, false) {
        Ok(blyg_core::generate::GenerateOutcome::Checkpoint(c)) => {
            panic!("a scope with no links stopped at a checkpoint: {c:?}")
        }
        Ok(blyg_core::generate::GenerateOutcome::Generated(g)) => {
            let body = g.content_md.expect("the studio returns the spliced body");
            assert!(body.contains(&g.text), "{body}");
            assert_eq!(server_item(&sid)["contentMd"], body);
            assert_eq!(server_rev(&sid), g.revision);
        }
        // The local Worker has no Workers AI binding (nothing billed).
        Err(err) => eprintln!("skipped: no AI on this local Worker ({err})"),
    }
}

// ------------------------------------------------- work budgets (0.28)

/// An instance the test starts with its own dev vars; stopped on drop.
struct Instance {
    name: &'static str,
    url: String,
}

impl Drop for Instance {
    fn drop(&mut self) {
        let _ = Command::new(std::env::var("BLYG_E2E_CTL").unwrap())
            .args(["stop", self.name])
            .status();
    }
}

fn ctl_out(args: &[&str]) -> String {
    let ctl = std::env::var("BLYG_E2E_CTL").expect("BLYG_E2E_CTL not set");
    let out = Command::new(ctl).args(args).output().expect("run e2e ctl");
    assert!(out.status.success(), "ctl {args:?} failed");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_429_keeps_the_change_and_lands_after_retry_after() {
    e2e();
    let port = ctl_out(&["free-port"]);
    // Three writes a minute for this token; reads stay unlimited.
    ctl(&[
        "start",
        "budget",
        &port,
        "API_WRITE_LIMIT=3",
        "API_DELEGATED_WRITE_LIMIT=3",
    ]);
    let inst = Instance {
        name: "budget",
        url: format!("http://127.0.0.1:{port}"),
    };
    let token = ctl_out(&["mint-token", &port]);
    if token.is_empty() {
        eprintln!("skipped: no work budgets before studio 0.28");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let b = backend_at(
        dir.path(),
        &inst.url,
        Credential::Token(token.clone()),
        true,
    );
    let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    {
        let ev = events.clone();
        b.set_event_sink(Box::new(move |e| ev.lock().unwrap().push(e)));
    }
    let t = tag("budget");
    let id = b.create_draft(Kind::Fragment, &t).unwrap();
    // Type until the blyg says slow down (the budget window is a clock
    // minute, so how many writes that takes varies).
    let mut text = t.clone();
    let mut limited = None;
    for i in 0..12 {
        text = format!("{t} edit {i}");
        b.save(&id, &text).unwrap();
        match b.sync_now() {
            Ok(()) => {}
            Err(CoreError::RateLimited { retry_after }) => {
                limited = Some(retry_after);
                break;
            }
            Err(err) => panic!("unexpected: {err}"),
        }
    }
    let retry_after = limited.expect("the budget ran out");
    assert!((1..=60).contains(&retry_after), "{retry_after}");
    // Not dropped: still queued, still here.
    let item = b.item(&id).unwrap();
    assert!(item.pending_sync, "the change stays queued");
    assert_eq!(item.content_md, text);
    assert!(
        events
            .lock()
            .unwrap()
            .iter()
            .any(|e| matches!(e, CoreEvent::Error(m) if m.contains("slow down"))),
        "the status says why"
    );
    // The worker waits out Retry-After, then the change lands.
    let get = |sid: &str| -> Value {
        agent()
            .get(&format!("{}/api/items/{sid}", inst.url))
            .set("authorization", &format!("Bearer {token}"))
            .call()
            .unwrap()
            .into_json()
            .unwrap()
    };
    let sid = sid_of(&b, &id);
    assert_ne!(get(&sid)["contentMd"], text.as_str(), "not yet");
    let t0 = Instant::now();
    wait_until(
        "the change to land after Retry-After",
        Duration::from_secs(retry_after + 30),
        || !b.item(&id).unwrap().pending_sync,
    );
    eprintln!("landed {:?} after the 429", t0.elapsed());
    assert_eq!(get(&sid)["contentMd"], text.as_str());
}

// ------------------------------------------- browser sign-in (studio 0.28+)

/// The scratch studio's owner password (always exported by
/// scripts/e2e-local.sh, whatever the suite signs in with).
fn owner_password() -> Option<String> {
    std::env::var("BLYG_E2E_OWNER_PASSWORD").ok()
}

/// A cookie jar of `name=value` pairs, as a browser keeps them.
#[derive(Default)]
struct Jar(Vec<(String, String)>);

impl Jar {
    fn take(&mut self, r: &ureq::Response) {
        for c in r.all("set-cookie") {
            let Some((n, v)) = c.split(';').next().and_then(|p| p.split_once('=')) else {
                continue;
            };
            self.0.retain(|(k, _)| k != n.trim());
            self.0.push((n.trim().to_string(), v.trim().to_string()));
        }
    }
    fn header(&self) -> String {
        self.0
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ")
    }
}

fn no_redirects() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .redirects(0)
        .build()
}

/// The suite's one studio sign-in (`auth::login`), waiting out the studio's
/// sign-in budget: other tests sign in with the password too and can spend it.
fn studio_login(base: &str, password: &str) -> String {
    retry_429("studio sign-in", || auth::login(base, password))
}

/// Runs `call` until the studio stops answering 429 (its sign-in budget,
/// shared by every password sign-in in the run), for up to 90 s, and
/// expects the answer then. The suite's one 429 wait-out.
fn retry_429<T>(what: &str, mut call: impl FnMut() -> Result<T>) -> T {
    let t0 = Instant::now();
    loop {
        match call() {
            Err(CoreError::Rejected { status: 429, .. })
                if t0.elapsed() < Duration::from_secs(90) =>
            {
                wait::wall_clock(Duration::from_secs(5))
            }
            r => break r.expect(what),
        }
    }
}

/// What the owner does in the browser: sign in to the studio, open the
/// authorize page, and allow every permission it offers. Returns where the
/// studio sends the browser next (the loopback callback).
fn owner_allows(base: &str, authorize_url: &str, password: &str) -> String {
    let session = studio_login(base, password);
    let mut jar = Jar(vec![(auth::SESSION_COOKIE.to_string(), session)]);
    let page = no_redirects()
        .get(authorize_url)
        .set("cookie", &jar.header())
        .call()
        .expect("the consent page");
    jar.take(&page);
    let html = page.into_string().unwrap();
    assert!(html.contains("Allow Burrow?"), "{html}");
    let field = |name: &str| -> Vec<String> {
        html.split(&format!("name=\"{name}\" value=\""))
            .skip(1)
            .filter_map(|s| s.split_once('"').map(|(v, _)| v.to_string()))
            .collect()
    };
    let handle = field("handle").pop().expect("a consent handle");
    let scopes = field("scope");
    assert_eq!(
        scopes,
        blyg_core::api::oauth::OWNER_SCOPES,
        "every owner scope offered (reading:state: studio 0.39+)"
    );
    let mut form: Vec<(&str, &str)> = vec![("handle", &handle), ("decision", "allow")];
    form.extend(scopes.iter().map(|s| ("scope", s.as_str())));
    let action = html
        .split("<form method=\"post\" action=\"")
        .nth(1)
        .and_then(|s| s.split_once('"'))
        .map(|(a, _)| a.to_string())
        .expect("the consent form");
    let r = match no_redirects()
        .post(&action)
        .set("cookie", &jar.header())
        .set("origin", base)
        .send_form(&form)
    {
        Ok(r) => r,
        Err(ureq::Error::Status(c, r)) => panic!("consent → {c}: {}", r.into_string().unwrap()),
        Err(e) => panic!("consent: {e}"),
    };
    assert_eq!(r.status(), 302);
    r.header("location").expect("a redirect").to_string()
}

/// The browser following the studio's redirect to the loopback listener.
fn browser_follows(location: String) -> std::thread::JoinHandle<(u16, String)> {
    std::thread::spawn(move || match no_redirects().get(&location).call() {
        Ok(r) => (r.status(), r.into_string().unwrap_or_default()),
        Err(ureq::Error::Status(c, r)) => (c, r.into_string().unwrap_or_default()),
        Err(e) => panic!("callback: {e}"),
    })
}

fn url_query(url: &str, key: &str) -> String {
    url::Url::parse(url)
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default()
}

/// A browser sign-in on a studio 0.28+, or `None` (skipped) on an older one.
fn signed_in_with_browser(
    store: &dyn config::TokenStore,
) -> Option<blyg_core::api::oauth::OAuthGrant> {
    use blyg_core::api::oauth::BrowserSignIn;
    let e = e2e();
    let Some(password) = owner_password() else {
        eprintln!("skipped: BLYG_E2E_OWNER_PASSWORD not set (run scripts/e2e-local.sh)");
        return None;
    };
    let Some(sign_in) = BrowserSignIn::start(&e.url, store).expect("discovery") else {
        eprintln!("skipped: this studio has no browser sign-in (older than 0.28)");
        return None;
    };
    let location = owner_allows(&e.url, &sign_in.authorize_url, &password);
    let redirect = url_query(&sign_in.authorize_url, "redirect_uri");
    assert!(location.starts_with(&redirect), "{location}");
    let browser = browser_follows(location);
    let grant = sign_in
        .finish(
            &std::sync::atomic::AtomicBool::new(false),
            Duration::from_secs(30),
        )
        .expect("the code exchange");
    let (status, page) = browser.join().unwrap();
    assert_eq!(status, 200, "{page}");
    assert!(page.contains("signed in"), "{page}");
    Some(grant)
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn browser_sign_in_renews_and_revokes() {
    use blyg_core::api::oauth::{self, OAuthSession, client_key, grant_key};
    use std::sync::Arc;
    let e = e2e();
    let mem = Arc::new(config::MemoryTokenStore::default());
    let store: Arc<dyn config::TokenStore> = mem.clone();
    let Some(grant) = signed_in_with_browser(store.as_ref()) else {
        return;
    };
    let now = oauth::now_secs();
    for s in oauth::OWNER_SCOPES {
        assert!(grant.scope.split(' ').any(|x| x == s), "{}", grant.scope);
    }
    assert!(
        grant.refresh.is_some(),
        "offline_access gives a refresh token"
    );
    assert!(grant.expires > now + 3000 && grant.expires <= now + 3600 + 5);
    // Studio 0.84 (studio#245): a grant with offline_access has no fixed
    // end; it is listed until 90 days after its last refresh.
    assert!(
        grant.deadline > now + 89 * 86400 && grant.deadline <= now + 90 * 86400 + 5,
        "the grant ends after 90 days without a refresh"
    );
    assert!(grant.resource.ends_with("/api"), "{}", grant.resource);
    let debug = format!("{grant:?}");
    assert!(!debug.contains(&grant.access), "Debug redacts the token");

    // The registered client is kept, and a second sign-in reuses it.
    let client: oauth::Client =
        serde_json::from_str(&store.get(&client_key(&e.url)).unwrap().unwrap()).unwrap();
    assert_eq!(client.client_id, grant.client_id);
    let again = oauth::BrowserSignIn::start(&e.url, store.as_ref())
        .unwrap()
        .unwrap();
    assert_eq!(
        url_query(&again.authorize_url, "client_id"),
        grant.client_id
    );
    drop(again);

    // Saved, it wins over a token and connects.
    store.set(&e.url, "an-older-token").unwrap();
    config::save_credential(
        store.as_ref(),
        &e.url,
        &Credential::OAuth(OAuthSession::new(grant.clone())),
    )
    .unwrap();
    assert!(
        store.get(&e.url).unwrap().is_none(),
        "one credential at a time"
    );
    let cred = config::load_credential(&store, &e.url).unwrap().unwrap();
    assert!(matches!(cred, Credential::OAuth(_)));
    verify_connection(&e.url, cred).expect("the API takes the access token");
    let kept =
        |s: &Arc<dyn config::TokenStore>| config::load_grant(s.as_ref(), &e.url).unwrap().unwrap();
    assert_eq!(kept(&store), grant, "nothing renewed yet");
    let put = |g: &oauth::OAuthGrant| {
        store
            .set(&grant_key(&e.url), &serde_json::to_string(g).unwrap())
            .unwrap()
    };

    // Shortly before it expires, it's renewed first (and the rotation saved).
    let mut due = grant.clone();
    due.expires = oauth::now_secs() + 10;
    put(&due);
    let cred = config::load_credential(&store, &e.url).unwrap().unwrap();
    verify_connection(&e.url, cred).expect("renewed before the call");
    let renewed = kept(&store);
    assert_ne!(renewed.access, grant.access);
    assert_ne!(renewed.refresh, grant.refresh, "the refresh token rotates");
    assert!(renewed.expires > oauth::now_secs() + 3000);
    assert!(
        renewed.deadline >= grant.deadline && renewed.deadline > oauth::now_secs() + 89 * 86400,
        "each refresh moves the grant's end to 90 days later"
    );
    // The renewal kept offline_access (Burrow sends no scope; one that
    // dropped it would be refused with invalid_scope): it can renew again.
    assert!(
        renewed.scope.split(' ').any(|s| s == "offline_access"),
        "{}",
        renewed.scope
    );
    assert!(renewed.refresh.is_some());

    // A 401 (the server no longer takes the access token) renews and retries.
    let mut rejected = renewed.clone();
    rejected.access = "not-an-access-token".into();
    put(&rejected);
    let cred = config::load_credential(&store, &e.url).unwrap().unwrap();
    verify_connection(&e.url, cred).expect("renewed after the 401");
    let after_401 = kept(&store);
    assert_ne!(after_401.access, rejected.access);
    assert_ne!(after_401.refresh, renewed.refresh);
    assert!(!after_401.invalid);

    // Two Apis on one kept grant renew once between them: the second picks
    // up the first's rotation instead of replaying the old refresh token
    // (which would make the studio revoke the whole grant).
    let mut due = after_401.clone();
    due.expires = oauth::now_secs() + 10;
    put(&due);
    let a = config::load_credential(&store, &e.url).unwrap().unwrap();
    let b = config::load_credential(&store, &e.url).unwrap().unwrap();
    verify_connection(&e.url, a).expect("first");
    verify_connection(&e.url, b).expect("second, on the first's renewal");
    let shared = kept(&store);
    assert!(!shared.invalid);
    assert_ne!(shared.refresh, after_401.refresh);
    let mut due = shared.clone();
    due.expires = oauth::now_secs() + 10;
    put(&due);
    verify_connection(
        &e.url,
        config::load_credential(&store, &e.url).unwrap().unwrap(),
    )
    .expect("the grant survived: it renews again");
    let shared = kept(&store);

    // Signing out revokes it: it can't be renewed any more, and the next
    // renewal marks it ended instead of retrying.
    oauth::revoke(&shared).expect("revoke");
    assert!(matches!(
        oauth::refresh(&shared),
        Err(CoreError::Unauthorized)
    ));
    let mut due = shared.clone();
    due.expires = oauth::now_secs() + 10;
    put(&due);
    let cred = config::load_credential(&store, &e.url).unwrap().unwrap();
    assert!(verify_connection(&e.url, cred.clone()).is_err());
    let ended = kept(&store);
    assert!(ended.invalid && ended.ended(), "sign in again");
    let Credential::OAuth(s) = cred else {
        unreachable!()
    };
    assert!(
        matches!(s.access_token(), Err(CoreError::Unauthorized)),
        "no retry loop"
    );

    // A grant past the end its token names is still asked about (studio
    // 0.84: a grant lasts while it is renewed, and an older studio's grant
    // renews past its 30-day end); only the server's refusal ends it, as
    // it does this revoked one.
    let mut old = shared.clone();
    old.deadline = oauth::now_secs() - 1;
    old.expires = oauth::now_secs() + 10;
    let old = OAuthSession::new(old);
    assert!(!old.ended(), "a passed end alone doesn't end it");
    assert!(matches!(old.access_token(), Err(CoreError::Unauthorized)));
    assert!(old.ended(), "refused: sign in again");

    config::delete_credential(store.as_ref(), &e.url).unwrap();
    assert!(store.get(&grant_key(&e.url)).unwrap().is_none());
    assert!(
        store.get(&client_key(&e.url)).unwrap().is_some(),
        "the client id stays, to be reused"
    );
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_token_without_a_scope_says_which() {
    let e = e2e();
    let Some(password) = owner_password() else {
        eprintln!("skipped: BLYG_E2E_OWNER_PASSWORD not set (run scripts/e2e-local.sh)");
        return;
    };
    // A read-only manual token, minted as Studio → More → Client access does.
    let session = studio_login(&e.url, &password);
    let minted = match agent()
        .post(&format!("{}/api/authorizations", e.url))
        .set("cookie", &format!("{}={session}", auth::SESSION_COOKIE))
        .send_json(json!({"name": "burrow-e2e-read", "scope": ["owner:read"], "resource": "api"}))
    {
        Ok(r) => r.into_json::<Value>().unwrap(),
        Err(ureq::Error::Status(404, _)) => {
            eprintln!("skipped: this studio has no manual tokens (older than 0.28)");
            return;
        }
        Err(e) => panic!("minting a token: {e}"),
    };
    let token = minted["accessToken"].as_str().expect("a token").to_string();
    let api = Api::new(&e.url, Credential::Token(token.clone()));
    assert!(api.count_items().is_ok(), "reading is allowed");
    // The blyg's challenge names the scope by its wire id…
    let challenge = match agent()
        .post(&format!("{}/api/items", e.url))
        .set("authorization", &format!("Bearer {token}"))
        .send_json(json!({"mode": "blank", "contentMd": "a draft", "kind": "fragment"}))
    {
        Err(ureq::Error::Status(403, r)) => r.header("www-authenticate").unwrap_or("").to_string(),
        Ok(r) => panic!("a read-only token created an item: {}", r.status()),
        Err(e) => panic!("expected a 403, got {}", e.kind()),
    };
    assert!(
        challenge.contains("insufficient_scope") && challenge.contains("owner:draft"),
        "{challenge}"
    );
    // …and Burrow tells the owner the permission as Client access prints
    // it (`api::oauth::permission_name`): the wire id stays on the wire.
    match api.create_item("a draft", Kind::Fragment, None, None) {
        Err(CoreError::Rejected {
            status: 403,
            message,
            ..
        }) => {
            assert!(message.contains("lacks the draft permission"), "{message}");
            assert!(!message.contains("owner:draft"), "{message}");
            assert!(message.contains("Client access"), "{message}");
            assert!(!message.contains(&token), "never the token");
        }
        other => panic!("expected a 403 naming the scope, got {other:?}"),
    }
    // The app's outbox keeps a change the token can't send, and sends it
    // once a credential with the scope arrives.
    let dir = tempfile::tempdir().unwrap();
    let text = tag("waits-for-scope");
    let id = {
        let b = backend_at(dir.path(), &e.url, Credential::Token(token.clone()), false);
        let id = b.create_draft(Kind::Fragment, &text).unwrap();
        assert!(
            matches!(b.sync_now(), Err(CoreError::Rejected { status: 403, .. })),
            "the push is refused for the token's scope"
        );
        let item = b.item(&id).unwrap();
        assert!(
            item.server_id.is_none() && item.pending_sync,
            "the draft still waits"
        );
        id
    };
    let b = backend_at(dir.path(), &e.url, e.cred.clone(), false);
    b.sync_now().unwrap();
    let sid = sid_of(&b, &id);
    assert_eq!(server_item(&sid)["contentMd"], text);
}

/// A manual token with `scope`, minted as Studio → More → Client access
/// does; `None` (skipped) on a studio without manual tokens.
fn minted_token(scope: &[&str]) -> Option<String> {
    let e = e2e();
    let password = owner_password()?;
    let session = studio_login(&e.url, &password);
    let minted = match agent()
        .post(&format!("{}/api/authorizations", e.url))
        .set("cookie", &format!("{}={session}", auth::SESSION_COOKIE))
        .send_json(json!({"name": "burrow-e2e-scoped", "scope": scope, "resource": "api"}))
    {
        Ok(r) => r.into_json::<Value>().unwrap(),
        Err(ureq::Error::Status(404, _)) => return None,
        Err(e) => panic!("minting a token: {e}"),
    };
    Some(minted["accessToken"].as_str().expect("a token").to_string())
}

/// The read/unread ops waiting in a closed backend's outbox.
fn queued_reads(dir: &Path) -> usize {
    let store = blyg_core::store::Store::open(&dir.join(blyg_core::live::DB_FILE)).unwrap();
    store
        .ops()
        .unwrap()
        .iter()
        .filter(|o| {
            matches!(
                o.kind,
                blyg_core::store::OpKind::Read | blyg_core::store::OpKind::Unread
            )
        })
        .count()
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn read_state_needs_its_own_scope() {
    // Studio 0.39 moved the read-state writes from owner:manage to
    // reading:state (provisional name). A sign-in from before then holds
    // the four owner scopes only: its reads are refused, stay queued, and
    // go once a credential with the scope arrives; the rest still syncs.
    use blyg_core::api::oauth::READ_STATE_SCOPE;
    let e = e2e();
    let api = Api::new(&e.url, e.cred.clone());
    let Some(page) = api.reading_flags().unwrap() else {
        eprintln!("SKIP: no GET /api/reading");
        return;
    };
    if !e.stock || !page.read_sync() {
        eprintln!("SKIP: needs a stock studio that keeps read state (0.39+)");
        return;
    }
    let old_four = ["owner:read", "owner:draft", "owner:publish", "owner:manage"];
    let Some(old) = minted_token(&old_four) else {
        eprintln!("SKIP: no manual tokens here");
        return;
    };
    let src_url = url_b();
    let (d1, d2, d3) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let source = backend_at(d3.path(), &src_url, cred_b(), false);
    let t = tag("scope");
    let (_, a) = published(&source, Kind::Fragment, &format!("{t} A"), None);
    let owner_mac = manual(d2.path());
    let sub = owner_mac.subscribe(&src_url, Some("Scope")).unwrap();
    let _unsub = Unsub(&owner_mac, sub.id.clone());
    sync_until_held(&owner_mac, &[&a]);

    // The API names the missing scope, never the token.
    let scoped = Api::new(&e.url, Credential::Token(old.clone()));
    match scoped.put_read(&sub.id, &RemoteId::from(&a), 1, None) {
        Err(CoreError::Rejected {
            status: 403,
            message,
            ..
        }) => {
            assert!(message.contains(READ_STATE_SCOPE), "{message}");
            assert!(!message.contains(&old), "never the token");
        }
        other => panic!("expected a 403 naming {READ_STATE_SCOPE}, got {other:?}"),
    }
    assert_eq!(server_read_version(&a), Some(Value::Null));

    // The app on that token: the read is held, the draft still goes.
    let b = backend_at(d1.path(), &e.url, Credential::Token(old), false);
    let (tx, rx) = std::sync::mpsc::channel();
    b.set_event_sink(Box::new(move |ev| {
        if let CoreEvent::Error(m) = ev {
            let _ = tx.send(m);
        }
    }));
    sync_until_held(&b, &[&a]);
    assert_eq!(
        b.set_read(&[(sub.id.clone(), RemoteId::from(a.clone()))], true)
            .unwrap(),
        1
    );
    let text = tag("goes-anyway");
    let id = b.create_draft(Kind::Fragment, &text).unwrap();
    b.sync_now().expect("other sync keeps working");
    assert_eq!(server_item(&sid_of(&b, &id))["contentMd"], text);
    assert_eq!(server_read_version(&a), Some(Value::Null), "refused");
    assert!(!reading_item(&b, &a).unwrap().is_unread(), "read here");
    b.sync_now().unwrap();
    b.sync_now().unwrap();
    let notices: Vec<String> = rx.try_iter().collect();
    let about_reads: Vec<&String> = notices
        .iter()
        .filter(|m| m.contains("Read state"))
        .collect();
    assert_eq!(about_reads.len(), 1, "said once: {notices:?}");
    assert!(
        about_reads[0].contains(READ_STATE_SCOPE),
        "{}",
        about_reads[0]
    );
    assert!(
        about_reads[0].contains("Client access"),
        "a manual token: make a new one: {}",
        about_reads[0]
    );
    drop(b);
    assert_eq!(queued_reads(d1.path()), 1, "the read is still queued");

    // A credential with reading:state (a new sign-in) sends it.
    let b = manual(d1.path());
    b.sync_now().unwrap();
    assert_eq!(server_read_version(&a), Some(json!(1)));
    drop(b);
    assert_eq!(queued_reads(d1.path()), 0);
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn signing_in_again_with_a_kept_client_adds_reading_state() {
    // An existing user's fix for held read state: sign in again. Burrow 0.10
    // registered (and kept) its client asking for the four owner scopes;
    // the studio doesn't hold a client to its registered scope, so the kept
    // client is reused and the new grant has reading:state.
    use blyg_core::api::oauth::{self, READ_STATE_SCOPE, client_key};
    let e = e2e();
    let Some(d) = oauth::discover(&e.url).unwrap() else {
        eprintln!("skipped: this studio has no browser sign-in (older than 0.28)");
        return;
    };
    if !d.scope.split(' ').any(|s| s == READ_STATE_SCOPE) {
        eprintln!("skipped: this studio has no {READ_STATE_SCOPE} (older than 0.39)");
        return;
    }
    let r: Value = agent()
        .post(&d.registration_endpoint)
        .send_json(json!({
            "client_name": oauth::CLIENT_NAME,
            "application_type": "native",
            "redirect_uris": oauth::registered_redirect_uris(),
            "token_endpoint_auth_method": "none",
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "scope": "owner:read owner:draft owner:publish owner:manage offline_access",
        }))
        .expect("register a 0.10-style client")
        .into_json()
        .unwrap();
    let old_id = r["client_id"].as_str().unwrap().to_string();
    let mem = config::MemoryTokenStore::default();
    let store: &dyn config::TokenStore = &mem;
    store
        .set(
            &client_key(&e.url),
            &json!({"issuer": d.issuer, "client_id": old_id,
                    "redirect_uris": oauth::registered_redirect_uris()})
            .to_string(),
        )
        .unwrap();
    let Some(grant) = signed_in_with_browser(store) else {
        return;
    };
    assert_eq!(grant.client_id, old_id, "the kept client is reused");
    assert!(
        grant.scope.split(' ').any(|s| s == READ_STATE_SCOPE),
        "{}",
        grant.scope
    );
    // And it may write read state (refused for a reading row it doesn't
    // know only as `stored: false`, never 403).
    let api = Api::new(
        &e.url,
        Credential::OAuth(oauth::OAuthSession::new(grant.clone())),
    );
    match api.put_read(
        &SubId::from("no-such-sub"),
        &RemoteId::from("no-such-item"),
        1,
        None,
    ) {
        Ok(_) => {}
        Err(e) => panic!("a reading:state grant may write read state: {e:?}"),
    }
}

// ------------------------------------------------- studio 0.30–0.33 reading

/// The source blyg's own name for itself, as a subscribe preview gives it.
fn source_name(me: &LiveBackend, src_url: &str) -> String {
    me.preview_subscription(src_url).unwrap().title
}

/// Unsubscribes when dropped, so a failing test doesn't leave the next
/// one "already subscribed".
struct Unsub<'a>(&'a LiveBackend, SubId);

impl Drop for Unsub<'_> {
    fn drop(&mut self) {
        let _ = self.0.unsubscribe(&self.1);
        // --- trash --- and out of the trash (studio 0.78), so the next
        // subscribe to the same source starts fresh, not restored. Before
        // 0.78 there's no trash: this fails, and nothing is left.
        let _ = self.0.purge_subscription(&self.1);
    }
}

/// [`Unsub`] for a subscription made straight through the owner API.
struct ApiUnsub<'a>(&'a Api, SubId);

impl Drop for ApiUnsub<'_> {
    fn drop(&mut self) {
        let _ = self.0.delete_subscription(&self.1);
        let _ = self.0.purge_subscription_trash(&self.1); // --- trash ---
    }
}

/// The baked quotes in a published page (`blockquote.blyg-transclusion`).
fn baked_quotes(page: &str) -> Vec<String> {
    page.split("<blockquote class=\"blyg-transclusion")
        .skip(1)
        .map(|q| q.split("</blockquote>").next().unwrap_or("").to_string())
        .collect()
}

fn sub_of(b: &LiveBackend, id: &str) -> Subscription {
    b.subscriptions()
        .into_iter()
        .find(|s| s.id == id)
        .expect("the subscription is held")
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn subscription_rename_and_revert_to_source() {
    // Studio 0.30: a name of your own stops the source renaming it;
    // `title: null` hands the name back, refreshed while polling.
    e2e();
    let src_url = url_b();
    let d = tempfile::tempdir().unwrap();
    let me = manual(d.path());
    let own = source_name(&me, &src_url);
    let sub = me.subscribe(&src_url, None).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    me.sync_now().unwrap();
    let s = sub_of(&me, &sub.id);
    assert!(
        s.title_follows_source,
        "subscribed under its own name: {s:?}"
    );
    assert_eq!(s.title, own);

    me.rename_subscription(&sub.id, Some("  My neighbour "))
        .unwrap();
    let s = sub_of(&me, &sub.id);
    assert_eq!(s.title, "My neighbour");
    assert!(!s.title_follows_source);
    // The server holds it: a fresh pull says the same.
    me.sync_now().unwrap();
    let s = sub_of(&me, &sub.id);
    assert_eq!(
        (s.title.as_str(), s.title_follows_source),
        ("My neighbour", false)
    );
    let (st, v) = owner("GET", &e2e().url, "/api/subscriptions?limit=100", None);
    assert_eq!(st, 200);
    let row = v["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == sub.id.as_str())
        .unwrap()
        .clone();
    assert_eq!(row["title"], "My neighbour");
    assert_eq!(row["titleFollowsSource"], false);
    assert!(matches!(
        me.rename_subscription(&sub.id, Some("   ")),
        Err(CoreError::Rejected { status: 400, .. })
    ));

    // Back to the source's name: it follows the source again, and a poll
    // brings the name back.
    me.rename_subscription(&sub.id, None).unwrap();
    assert!(sub_of(&me, &sub.id).title_follows_source);
    // The next poll re-reads the source's manifest (Check all feeds now).
    // `title: null` asks for that by clearing `last_index_sync_at`, but a
    // poll already in flight from an earlier test (wrangler's waitUntil) can
    // record an index sync over it, and the manifest then waits a day. So
    // hand the name back again, and poll, every few seconds until it shows.
    me.poll_subscriptions().unwrap();
    let mut asked = Instant::now();
    let mut s = sub_of(&me, &sub.id);
    let named = wait::poll_until(Duration::from_secs(30), Duration::from_millis(50), || {
        me.sync_now().unwrap();
        s = sub_of(&me, &sub.id);
        if s.title == own {
            return true;
        }
        if asked.elapsed() >= Duration::from_secs(4) {
            me.rename_subscription(&sub.id, None).unwrap();
            me.poll_subscriptions().unwrap();
            asked = Instant::now();
        }
        false
    });
    assert!(
        named,
        "timed out waiting for the source's name {own:?}; still {s:?}"
    );
    me.unsubscribe(&sub.id).unwrap();
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn check_all_feeds_and_check_one_now() {
    // Studio 0.30: POST /subscriptions/poll polls every feed in the
    // background ("Check all feeds now"); /resync reconciles one blyg at once.
    e2e();
    let src_url = url_b();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let t = tag("poll");
    let (sid, rid) = published(&source, Kind::Fragment, &format!("{t} v1"), None);
    let sub = me.subscribe(&src_url, Some("Polled")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&rid]);
    assert_eq!(reading_item(&me, &rid).unwrap().version, 1);

    // Check all feeds now: the server polls every feed in the background
    // and says how many. (What a poll finds is the source's business: a
    // source answering 304 brings nothing new until its index is synced.)
    let polled_at = || -> Value {
        let (st, v) = owner("GET", &e2e().url, "/api/subscriptions?limit=100", None);
        assert_eq!(st, 200);
        v["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == sub.id.as_str())
            .map(|r| r["lastPollAt"].clone())
            .unwrap_or(Value::Null)
    };
    let before = polled_at();
    // `lastPollAt` keeps whole seconds.
    wait::wall_clock(Duration::from_millis(1100));
    let n = me.poll_subscriptions().unwrap();
    assert!(n >= 1, "polling {n} subscriptions");
    wait_until("the background poll", Duration::from_secs(20), || {
        polled_at() != before
    });

    // Check now: the blyg's index is reconciled at once, so a new post and
    // an edit both arrive with the pull that follows.
    let (_, rid2) = published(&source, Kind::Fragment, &format!("{t} another"), None);
    source.save(&sid, &format!("{t} v2")).unwrap();
    source.publish(&sid, None).unwrap();
    // Resync answers the studio's count (`changed`, the index entries the
    // reconcile changed): a new post and an edit are some, and an
    // immediate second resync finds none.
    let changed = me.check_subscription(&sub.id).unwrap();
    assert!(
        changed.is_some_and(|n| n >= 1),
        "a new post and an edit: {changed:?}"
    );
    me.sync_now().unwrap();
    assert_eq!(
        me.check_subscription(&sub.id).unwrap(),
        Some(0),
        "nothing changed since the last resync"
    );
    me.sync_now().unwrap();
    let r = reading_item(&me, &rid).unwrap();
    assert_eq!(r.version, 2);
    assert_eq!(r.content_md, format!("{t} v2"));
    assert!(reading_item(&me, &rid2).is_some(), "the new post too");

    // A paused subscription isn't polled.
    me.pause_subscription(&sub.id, true).unwrap();
    let (st, v) = owner("POST", &e2e().url, "/api/subscriptions/poll", None);
    assert_eq!(st, 200);
    assert!(v["polling"].as_u64().unwrap() < u64::from(n), "{v}");
    me.unsubscribe(&sub.id).unwrap();
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_stub_made_in_the_app_publishes_with_the_right_quote() {
    // Studio 0.31: Reply opens a stub quoting the whole post; a passage
    // chosen in the stub editor goes under the directive as > lines, and
    // publish bakes exactly that passage.
    use blyg_render::stub_quote::{
        StubQuoteForm, add_stub_quote, stub_body, stub_quote_form, with_stub_quote,
    };
    e2e();
    let src_url = url_b();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let t = tag("stub");
    let first = format!("{t} opening words here.");
    let second = "The passage worth answering, in the middle.";
    let third = "A closing paragraph nobody quotes.";
    let (_, rid) = published(
        &source,
        Kind::Thread,
        &format!("{first}\n\n{second}\n\n{third}"),
        None,
    );
    let sub = me.subscribe(&src_url, Some("Stubbed")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&rid]);
    let it = reading_item(&me, &rid).expect("the post is held");
    let of = RemoteRef {
        origin: it.origin.clone(),
        id: rid.clone(),
        version: it.version,
        cited: None,
    };

    // Whole post, as Reply opens it (the server's own prefill since 0.31).
    let body = stub_body(&rid);
    assert_eq!(body, format!("![[{rid}]]\n\n"));
    let whole = me
        .create_stub(&of, &format!("{body}A reply below the quote."))
        .unwrap();
    me.sync_now().unwrap();
    let out = me
        .publish(&whole, None)
        .expect("publish the whole-post stub");
    let (st, page) = public_get(&out.permalink);
    assert_eq!(st, 200);
    let q = baked_quotes(&page);
    assert_eq!(q.len(), 1, "{page}");
    assert!(
        q[0].contains("opening words here.") && q[0].contains(third),
        "the whole post quoted: {}",
        q[0]
    );
    let wire = server_item(&sid_of(&me, &whole));
    assert_eq!(wire["stubOf"]["id"], rid.as_str(), "{wire}");

    // A passage, chosen the way the stub editor does it (a selection of
    // the post's text), then a second passage after the reply.
    let text = with_stub_quote(
        &format!("{body}My answer."),
        &rid,
        Some(&format!("  {second}\n")),
    );
    assert_eq!(stub_quote_form(&text, &rid), Some(StubQuoteForm::Passage));
    assert_eq!(text, format!("![[{rid}]]\n> {second}\n\nMy answer."));
    let text = add_stub_quote(&text, &rid, third, text.len());
    let partial = me.create_stub(&of, &text).unwrap();
    me.sync_now().unwrap();
    let out = me
        .publish(&partial, None)
        .expect("publish the passage stub");
    let (st, page) = public_get(&out.permalink);
    assert_eq!(st, 200);
    let q = baked_quotes(&page);
    assert_eq!(q.len(), 2, "two passages: {page}");
    assert!(
        q[0].contains("blyg-partial") && q[0].contains(second),
        "{}",
        q[0]
    );
    assert!(q[1].contains(third) && !q[1].contains(second), "{}", q[1]);
    assert!(
        q.iter().all(|x| !x.contains("opening words here.")),
        "only the passages"
    );
    let wire = server_item(&sid_of(&me, &partial));
    assert_eq!(wire["stubOf"]["id"], rid.as_str());
    me.unsubscribe(&sub.id).unwrap();
}

/// Upstream's reading page, raw: the server's read state of one row.
fn server_read_version(rid: &str) -> Option<Value> {
    let (st, v) = owner("GET", &e2e().url, "/api/reading?limit=50", None);
    assert_eq!(st, 200, "{v}");
    v["items"].as_array().unwrap().iter().find_map(|e| {
        (e["imported"]["remoteId"] == rid).then(|| e["imported"]["readVersion"].clone())
    })
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn read_and_unread_sync_through_upstreams_read_state() {
    // Upstream's read state (studio PR 1: read; PR 2: unread, with a
    // tombstone against stale reads). Without it, unread stays on this Mac.
    let e = e2e();
    let api = Api::new(&e.url, e.cred.clone());
    let Some(page) = api.reading_flags().unwrap() else {
        eprintln!("SKIP: no GET /api/reading");
        return;
    };
    if !e.stock {
        eprintln!("SKIP: the fork's reading rows are tested by read_state_syncs_between_two_macs");
        return;
    }
    let src_url = url_b();
    let (d1, d2, d3) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let mac1 = manual(d1.path());
    let mac2 = manual(d2.path());
    let source = backend_at(d3.path(), &src_url, cred_b(), false);
    let t = tag("unread");
    let (_, a) = published(&source, Kind::Fragment, &format!("{t} A"), None);
    let (_, b) = published(&source, Kind::Fragment, &format!("{t} B"), None);
    let sub = mac1.subscribe(&src_url, Some("Unread sync")).unwrap();
    let _unsub = Unsub(&mac1, sub.id.clone());
    sync_until_held(&mac1, &[&a, &b]);
    sync_until_held(&mac2, &[&a, &b]);
    let both = vec![
        (sub.id.clone(), RemoteId::from(&a)),
        (sub.id.clone(), RemoteId::from(&b)),
    ];

    if !page.read_sync() {
        // No read state on the server (studio 0.32.1): all of it is local,
        // and a pull never brings a read back.
        eprintln!("this server keeps no read state: checking the local-only path");
        assert_eq!(mac1.set_read(&both, true).unwrap(), 2);
        assert_eq!(mac1.set_read(&both[..1], false).unwrap(), 1);
        mac1.sync_now().unwrap();
        mac1.sync_now().unwrap();
        assert!(reading_item(&mac1, &a).unwrap().is_unread());
        assert!(!reading_item(&mac1, &b).unwrap().is_unread());
        assert!(
            reading_item(&mac2, &b).unwrap().is_unread(),
            "nothing synced"
        );
        mac1.unsubscribe(&sub.id).unwrap();
        return;
    }
    assert!(mac1.read_state_sync(), "read_state advertised");
    // A selection marked read on one Mac: one batch, read on the other.
    assert_eq!(mac1.set_read(&both, true).unwrap(), 2);
    mac1.sync_now().unwrap();
    assert_eq!(server_read_version(&a), Some(json!(1)));
    assert_eq!(server_read_version(&b), Some(json!(1)));
    mac2.sync_now().unwrap();
    assert!(!reading_item(&mac2, &a).unwrap().is_unread());
    assert!(!reading_item(&mac2, &b).unwrap().is_unread());

    if !page.read_clear() {
        // PR 1 only: unread is this Mac's; the server's read doesn't come back.
        eprintln!("read_state_clear not advertised: unread stays local");
        mac2.set_read(&both[..1], false).unwrap();
        mac2.sync_now().unwrap();
        mac2.sync_now().unwrap();
        assert!(reading_item(&mac2, &a).unwrap().is_unread());
        assert_eq!(server_read_version(&a), Some(json!(1)));
        mac1.sync_now().unwrap();
        assert!(!reading_item(&mac1, &a).unwrap().is_unread());
        mac1.unsubscribe(&sub.id).unwrap();
        return;
    }
    // PR 2: unread on the second Mac clears it on the server, and the
    // first Mac takes the clear (no read pushed back over it).
    mac2.set_read(&both[..1], false).unwrap();
    mac2.sync_now().unwrap();
    assert_eq!(server_read_version(&a), Some(Value::Null));
    mac1.sync_now().unwrap();
    assert!(
        reading_item(&mac1, &a).unwrap().is_unread(),
        "cleared on the other Mac"
    );
    mac1.sync_now().unwrap();
    assert_eq!(
        server_read_version(&a),
        Some(Value::Null),
        "and it stays cleared"
    );
    assert!(!reading_item(&mac1, &b).unwrap().is_unread());

    // A read made before a later unread elsewhere loses (read_at), even
    // though it reaches the server after it.
    mac1.set_read(&both[1..], false).unwrap();
    mac1.sync_now().unwrap();
    assert_eq!(server_read_version(&b), Some(Value::Null));
    mac1.set_read(&both[1..], true).unwrap(); // queued, not sent yet
    wait::wall_clock(Duration::from_millis(30));
    // Another device clears it after that read happened.
    let (st, v) = owner(
        "DELETE",
        &e.url,
        &format!("/api/reading/{}/{b}/read", sub.id),
        None,
    );
    assert_eq!((st, v["readVersion"].clone()), (200, Value::Null), "{v}");
    mac1.sync_now().unwrap(); // flushes the older read: refused
    assert_eq!(
        server_read_version(&b),
        Some(Value::Null),
        "the stale read was ignored"
    );
    assert!(
        reading_item(&mac1, &b).unwrap().is_unread(),
        "and taken back here"
    );

    // Read again after the clear: it counts, on both Macs.
    mac1.set_read(&both, true).unwrap();
    mac1.sync_now().unwrap();
    assert_eq!(server_read_version(&a), Some(json!(1)));
    assert_eq!(server_read_version(&b), Some(json!(1)));
    mac2.sync_now().unwrap();
    assert!(!reading_item(&mac2, &a).unwrap().is_unread());
    assert!(!reading_item(&mac2, &b).unwrap().is_unread());
    mac1.unsubscribe(&sub.id).unwrap();
}

// --- lineage counts --- blygger-studio's `lineage-glyph` extension (PR #53,
// dc632c5). Run against a studio built with it compiled in:
// `BLYG_EXTENSIONS=lineage-glyph npm run build` in the Worker dir.

/// Turn the extension on or off on `a` (`owner:manage`). False when the
/// build doesn't carry it (the setting refuses unknown names).
fn set_lineage_glyph(on: bool) -> bool {
    let e = e2e();
    let names = if on {
        json!(["lineage-glyph"])
    } else {
        json!([])
    };
    let (st, v) = owner(
        "PATCH",
        &e.url,
        "/api/settings",
        Some(json!({ "extensions": names })),
    );
    if st != 200 {
        eprintln!("lineage-glyph can't be turned on here ({st}): {v}");
    }
    st == 200
}

/// `GET path` as the owner must answer 200 with a body that matches the
/// vendored lineage-glyph contract.
fn lineage_conforms(path: &str) -> Value {
    let e = e2e();
    let (st, v) = owner("GET", &e.url, path, None);
    let (p, _) = path.split_once('?').unwrap_or((path, ""));
    let segs: Vec<&str> = p.trim_start_matches('/').split('/').collect();
    if let Err(err) = contract::lineage_glyph().check_response("GET", &segs, st, &v) {
        panic!("GET {path} broke the lineage-glyph contract: {err}\n{v}");
    }
    assert_eq!(st, 200, "GET {path}: {v}");
    v
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn lineage_counts_come_from_the_node_when_it_serves_them() {
    use blyg_core::lineage::{Centre, Local, imported_key};
    let e = e2e();
    // A stock build takes `extensions: []` but refuses to turn on one it
    // wasn't built with: find out before subscribing to anything, so a skip
    // leaves nothing behind for the tests after it.
    if !set_lineage_glyph(true) || !set_lineage_glyph(false) {
        eprintln!("skipped: this studio build doesn't carry lineage-glyph");
        return;
    }
    let src_url = url_b();
    let (d1, d2, d3) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let t = tag("lineage");
    // On b: a fragment, and a thread that quotes it.
    let (_, frag) = published(&source, Kind::Fragment, &format!("{t} the bench"), None);
    let (_, thread) = published(
        &source,
        Kind::Thread,
        &format!("![[{frag}]]\n\n{t} on the bench"),
        None,
    );

    // a subscribes to b and holds both.
    let off = manual(d1.path());
    let sub = off.subscribe(&src_url, Some("Lineage source")).unwrap();
    let _unsub = Unsub(&off, sub.id.clone());
    sync_until_held(&off, &[&frag, &thread]);
    let keys = vec![
        imported_key(&sub.id, &RemoteId::from(&frag)),
        imported_key(&sub.id, &RemoteId::from(&thread)),
    ];

    // Off: the route is a 404, taken silently as "count here", and remembered.
    let (st, _) = owner(
        "GET",
        &e.url,
        "/api/ext/lineage-glyph/summaries?keys=%5B%5D",
        None,
    );
    assert_eq!(st, 404);
    assert_eq!(off.lineage_summaries(&keys, 0), None);
    assert_eq!(off.cached_lineage_summaries(&keys), None);
    let rows = off.reading();
    let base = off.base_url().expect("a base url");
    let local = Local::build(&rows, &off.items(), Some(&base), &[]);
    let origin_b = reading_item(&off, &frag).unwrap().origin;
    let here_frag = local.summary(&origin_b, &frag);
    let here_thread = local.summary(&origin_b, &thread);
    assert_eq!(here_frag.down.transclusion, 1, "{here_frag:?}");
    assert_eq!(here_thread.up.transclusion, 1, "{here_thread:?}");

    // On: a fresh Mac asks the node, and the node agrees with the local port.
    assert!(set_lineage_glyph(true));
    let on = manual(d3.path());
    on.sync_now().unwrap();
    let v = lineage_conforms(&format!(
        "/api/ext/lineage-glyph/summaries?keys={}",
        url::form_urlencoded::byte_serialize(serde_json::to_string(&keys).unwrap().as_bytes())
            .collect::<String>()
    ));
    assert_eq!(v["summaries"].as_object().unwrap().len(), 2, "{v}");
    let served = on.lineage_summaries(&keys, 0).expect("served now");
    assert_eq!(served[&keys[0]], here_frag, "the node and this Mac agree");
    assert_eq!(served[&keys[1]], here_thread);
    assert_eq!(
        on.cached_lineage_summaries(&keys).expect("cached")[&keys[0]],
        here_frag
    );

    // The ⌘J graph: the thread is below the fragment, by reference.
    lineage_conforms(&format!(
        "/api/ext/lineage-glyph/lineage?{}",
        Centre::Imported {
            sub: sub.id.clone(),
            id: RemoteId::from(&frag)
        }
        .query()
    ));
    let graph = on
        .lineage_graph(
            &Centre::Imported {
                sub: sub.id.clone(),
                id: RemoteId::from(&frag),
            },
            0,
        )
        .expect("a graph");
    assert_eq!(graph.summary(), here_frag);
    assert!(
        graph
            .descendants
            .iter()
            .any(|d| d.post.id.as_deref() == Some(thread.as_str())),
        "{graph:?}"
    );

    // Off again: the next ask finds out, drops what it served, and counts here.
    assert!(set_lineage_glyph(false));
    assert_eq!(on.lineage_summaries(&keys, 0), None);
    assert_eq!(on.cached_lineage_summaries(&keys), None);
    off.unsubscribe(&sub.id).unwrap();
}

// ---------------------------------------------------------------- OPML

/// A tiny static feed server on 127.0.0.1 (never the internet): `path →
/// body`, 404 for anything else. Lives as long as the test process.
fn serve_feeds(files: Vec<(&'static str, String)>) -> String {
    serve_live_feeds(std::sync::Arc::new(std::sync::Mutex::new(files)))
}

/// [`serve_feeds`] with bodies the test may change while it runs.
type LiveFeeds = std::sync::Arc<std::sync::Mutex<Vec<(&'static str, String)>>>;

fn serve_live_feeds(files: LiveFeeds) -> String {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let files = files.clone();
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    return;
                }
                // Drain the headers.
                let mut h = String::new();
                while reader.read_line(&mut h).is_ok_and(|n| n > 2) {
                    h.clear();
                }
                // The path without the query.
                let target = line.split_whitespace().nth(1).unwrap_or("/");
                let path = target.split('?').next().unwrap_or("/");
                let found = files
                    .lock()
                    .unwrap()
                    .iter()
                    .find(|(p, _)| *p == path)
                    .cloned();
                let (status, ctype, body) = match found {
                    Some((p, b)) => (
                        "200 OK",
                        if p.ends_with(".atom") {
                            "application/atom+xml"
                        } else {
                            "application/rss+xml"
                        },
                        b.clone(),
                    ),
                    None => ("404 Not Found", "text/plain", "not here".to_string()),
                };
                let mut s = stream;
                let _ = write!(
                    s,
                    "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            });
        }
    });
    format!("http://{addr}")
}

fn rss(title: &str, link: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><rss version="2.0"><channel><title>{title}</title><link>{link}</link><description>Invented sample feed</description><item><title>Hello from {title}</title><link>{link}hello</link><guid>{link}hello</guid><pubDate>Fri, 02 Oct 2026 10:00:00 GMT</pubDate><description>An invented post.</description></item></channel></rss>"#
    )
}

fn atom(title: &str, link: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><feed xmlns="http://www.w3.org/2005/Atom"><title>{title}</title><link href="{link}"/><id>{link}</id><updated>2026-10-02T10:00:00Z</updated><entry><title>Hello from {title}</title><link href="{link}hello"/><id>{link}hello</id><updated>2026-10-02T10:00:00Z</updated><summary>An invented post.</summary></entry></feed>"#
    )
}

/// OPML import against the real studio: a mixed file (two new feeds, one
/// already followed, one dead URL) maps 201 / 409 / 422, files what's added
/// in the local "Imported feeds" folder (and leaves the followed one where
/// it was), keeps them out of the public blogroll, and export round-trips.
/// With `BLYG_E2E_BLYGGER` (a built `blygger`), the CLI does it too.
#[test]
#[ignore]
fn opml_import_and_export() {
    use blyg_core::opml::{self, FailKind, IMPORT_FOLDER, Outcome, Pace};
    let e = e2e();
    let t = tag("opml");
    let host = serve_feeds(vec![
        ("/ada.xml", rss("Ada Example", "https://ada.example.com/")),
        ("/kit.atom", atom("Kit Example", "https://kit.example.org/")),
        ("/rue.xml", rss("Rue Example", "https://rue.example.net/")),
        (
            "/moss.xml",
            rss("Moss Example", "https://moss.example.org/"),
        ),
    ]);
    // A query makes each run's feeds new to the studio.
    let (ada, kit, rue, dead) = (
        format!("{host}/ada.xml?run={t}"),
        format!("{host}/kit.atom?run={t}"),
        format!("{host}/rue.xml?run={t}"),
        format!("{host}/gone.xml"),
    );
    let d = tempfile::tempdir().unwrap();
    let me = manual(d.path());

    // Rue is already followed, and filed by the user.
    let followed = me.subscribe(&rue, None).expect("subscribe to a local feed");
    let _unsub = Unsub(&me, followed.id.clone());
    let mine = me.create_folder(&format!("Mine {t}")).unwrap();
    me.set_subscription_folder(&followed.id, Some(&mine.id))
        .unwrap();

    let file = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<opml version="2.0"><head><title>Another reader</title></head><body>
  <outline text="Tech" title="Tech">
    <outline type="rss" text="Ada &amp; co" xmlUrl="{ada}" htmlUrl="https://ada.example.com/"/>
    <outline type="atom" text="Kit" xmlUrl="{kit}"/>
  </outline>
  <outline text="Rue" xmlUrl="{}"/>
  <outline text="Gone" xmlUrl="{dead}"/>
</body></opml>"#,
        followed.feed_url
    );
    let parsed = opml::parse(&file).unwrap();
    assert_eq!(parsed.feeds.len(), 4);
    // The preview marks Rue as followed.
    let subs = me.subscriptions();
    let marks: Vec<bool> = parsed
        .feeds
        .iter()
        .map(|f| opml::followed(f, &subs).is_some())
        .collect();
    assert_eq!(marks, [false, false, true, false], "{subs:?}");

    // Run all four (Rue too) to see each answer.
    let pace = Pace {
        concurrency: 2,
        interval: Duration::from_millis(300),
        max_waits: 3,
    };
    let results = opml::run_import(
        &me,
        &parsed.feeds,
        &pace,
        &std::sync::atomic::AtomicBool::new(false),
        &|_| {},
    );
    let ids: Vec<SubId> = results[..2]
        .iter()
        .map(|r| match r {
            Some(Outcome::Added { id, .. }) => id.clone(),
            other => panic!("201 for a new feed: {other:?}"),
        })
        .collect();
    assert_eq!(results[2], Some(Outcome::AlreadyFollowing), "409");
    match &results[3] {
        Some(Outcome::Failed {
            kind: FailKind::NotAFeed,
            reason,
        }) => assert!(
            reason.contains("could not resolve"),
            "the server's reason: {reason}"
        ),
        other => panic!("422 for a dead URL: {other:?}"),
    }
    assert_eq!(
        opml::Summary::of(&results).line(),
        "2 added, 1 already followed, 1 failed"
    );

    // Filed locally; the followed one stays where the user put it.
    let folder = me
        .folders()
        .into_iter()
        .find(|f| f.name == IMPORT_FOLDER)
        .expect("the Imported feeds folder");
    let filed = me.subscription_folders();
    for id in &ids {
        assert_eq!(filed.get(id), Some(&folder.id));
    }
    assert_eq!(filed.get(&followed.id), Some(&mine.id));

    // Not in the public blogroll: new subscriptions are in_blogroll = 0.
    let api = Api::new(&e.url, e.cred.clone());
    let server = api.list_subscriptions().unwrap();
    for id in &ids {
        let s = server.iter().find(|s| &s.id == id).expect("on the server");
        assert!(!s.in_blogroll, "{s:?}");
    }
    let (_, roll) = public_get(&format!("{}/blogroll.opml", e.url));
    assert!(!roll.contains(&host), "{roll}");

    // Export round-trips: every subscription, read back as followed.
    let all = me.subscriptions();
    let xml = opml::export(&all);
    let back = opml::parse(&xml).unwrap();
    let keys = |v: Vec<String>| {
        let mut k: Vec<String> = v.iter().map(|u| opml::feed_key(u)).collect();
        k.sort();
        k
    };
    assert_eq!(
        keys(back.feeds.iter().map(|f| f.xml_url.clone()).collect()),
        keys(all.iter().map(|s| s.feed_url.clone()).collect())
    );
    for s in all.iter().filter(|s| s.feed_url.starts_with(&host)) {
        assert!(back.feeds.iter().all(|f| opml::followed(f, &all).is_some()));
        assert!(xml.contains(&s.feed_url.replace('&', "&amp;")));
    }
    assert_eq!(
        all.iter().filter(|s| s.feed_url.starts_with(&host)).count(),
        3
    );

    // The CLI, when a built `blygger` is given.
    if let (Ok(bin), Credential::Token(token)) = (std::env::var("BLYG_E2E_BLYGGER"), &e.cred) {
        let moss = format!("{host}/moss.xml?run={t}");
        let dir = tempfile::tempdir().unwrap();
        let cfg = dir.path().join("config");
        std::fs::write(&cfg, format!("blyg-url = {}\n", e.url)).unwrap();
        let opml_file = dir.path().join("feeds.opml");
        std::fs::write(
            &opml_file,
            format!(
                "<opml version=\"2.0\"><body><outline text=\"Moss\" xmlUrl=\"{moss}\"/><outline text=\"Ada\" xmlUrl=\"{}\"/></body></opml>",
                all.iter()
                    .find(|s| s.id == ids[0])
                    .map(|s| s.feed_url.clone())
                    .unwrap()
            ),
        )
        .unwrap();
        let run = |args: &[&str]| {
            let out = Command::new(&bin)
                .args(args)
                .env("BLYGGER_CONFIG", &cfg)
                .env("BLYGGER_DATA_DIR", dir.path().join("data"))
                .env("BLYGGER_TEST_TOKEN", token)
                .output()
                .unwrap();
            let s = String::from_utf8_lossy(&out.stdout).into_owned();
            let err = String::from_utf8_lossy(&out.stderr).into_owned();
            assert!(!s.contains(token.as_str()) && !err.contains(token.as_str()));
            (out.status.code(), s, err)
        };
        let f = opml_file.to_str().unwrap();
        let (code, out, err) = run(&["+import-opml", f, "--dry-run"]);
        assert_eq!(code, Some(0), "{out}{err}");
        assert!(out.contains("would add") && out.contains("Moss"), "{out}");
        assert!(out.contains("already followed"), "{out}");
        let (code, out, err) = run(&["+import-opml", f]);
        assert_eq!(code, Some(0), "{out}{err}");
        assert!(
            out.contains(
                "1 added, 1 already followed, 0 failed. Added to the Imported feeds folder in the Reader."
            ),
            "{out}{err}"
        );
        let exported = dir.path().join("burrow-subscriptions.opml");
        let (code, out, err) = run(&["+export-opml", exported.to_str().unwrap()]);
        assert_eq!(code, Some(0), "{out}{err}");
        let back = opml::read_file(&exported).unwrap();
        assert!(back.feeds.iter().any(|f| f.xml_url.contains("/moss.xml")));
        eprintln!("the CLI imported and exported");
    } else {
        eprintln!("BLYG_E2E_BLYGGER not set (or a password sign-in): the CLI part skipped");
    }

    // Leave the studio as it was.
    for s in api.list_subscriptions().unwrap() {
        if s.feed_url.starts_with(&host) {
            api.delete_subscription(&s.id).unwrap();
        }
    }
}

// ------------------------------- a stock studio's imported feed (0.40+)

/// Every row of `GET /api/reading/imported`, walked `limit` at a time with
/// the server's own cursor: (sub, remote id) in the order served.
fn walk_feed(api: &Api, limit: u32) -> Vec<(SubId, RemoteId)> {
    let mut out = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let page = api
            .reading(limit, cursor.as_deref())
            .unwrap()
            .expect("the server has /api/reading/imported");
        out.extend(
            page.items
                .iter()
                .map(|i| (i.subscription_id.clone(), i.remote_id.clone())),
        );
        match page.next {
            Some(n) => cursor = Some(n),
            None => return out,
        }
    }
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn the_imported_feed_pages_by_cursor_without_repeats() {
    let e = e2e();
    let src_url = url_b();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let t = tag("paging");
    let rids: Vec<String> = (0..5)
        .map(|i| published(&source, Kind::Fragment, &format!("{t} {i}"), None).1)
        .collect();
    let sub = me.subscribe(&src_url, Some("Paged")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    let want: Vec<&str> = rids.iter().map(String::as_str).collect();
    sync_until_held(&me, &want);

    let api = Api::new(&e.url, e.cred.clone());
    let whole = walk_feed(&api, 100);
    // One poll stamps one observedAt on the whole backfill: the cursor
    // must resume inside that tie.
    let small = walk_feed(&api, 2);
    let unique: std::collections::HashSet<_> = small.iter().collect();
    assert_eq!(unique.len(), small.len(), "no repeats across pages");
    assert_eq!(small, whole, "the same rows, in the same order");
    for rid in &rids {
        assert!(small.iter().any(|(s, r)| *s == sub.id && r == rid), "{rid}");
    }
    // The bounds: 1..=100, else 400 (never silently clamped), and no
    // offset paging.
    let (st, _) = owner("GET", &e.url, "/api/reading/imported?limit=101", None);
    assert_eq!(st, 400);
    let (st, _) = owner("GET", &e.url, "/api/reading/imported?offset=2", None);
    assert_eq!(st, 400, "offset paging is gone in contract 5");
    // The app holds every row, read the same way.
    for rid in &rids {
        let r = reading_item(&me, rid).unwrap();
        assert_eq!(r.subscription_id, sub.id);
        assert_eq!(r.state, "current");
        assert!(r.content_html.contains(&t), "{}", r.content_html);
    }
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_stubs_lineage_comes_with_its_feed_row() {
    // `b` replies (a stub) to a post on `a`; `a` subscribes to `b` and holds
    // the reply with its stub_of from the feed row itself.
    let e = e2e();
    let src_url = url_b();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let other = backend_at(d2.path(), &src_url, cred_b(), false);
    let t = tag("lineage");
    let (_, mine) = published(&me, Kind::Fragment, &format!("{t} the original"), None);
    let back = other.subscribe(&e.url, Some("Back")).unwrap();
    let _unsub_back = Unsub(&other, back.id.clone());
    sync_until_held(&other, &[&mine]);
    let held = reading_item(&other, &mine).unwrap();
    let of = RemoteRef {
        origin: held.origin.clone(),
        id: mine.clone(),
        version: held.version,
        cited: None,
    };
    let stub = other
        .create_stub(&of, &format!("![[{mine}]]\n\n{t} a reply."))
        .unwrap();
    other.sync_now().unwrap();
    other.publish(&stub, None).expect("publish the stub");
    let reply = sid_of(&other, &stub);

    let sub = me.subscribe(&src_url, Some("Replies")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&reply]);
    let r = reading_item(&me, &reply).unwrap();
    let s = r.stub_of.as_ref().expect("the reply's stub_of");
    assert_eq!(s.id.as_deref(), Some(mine.as_str()));
    assert_eq!(
        s.origin.as_deref().map(|o| o.trim_end_matches('/')),
        Some(e.url.as_str())
    );
    assert!(r.lineage_known, "lineage came with the row");
    assert_eq!(r.kind, Kind::Thread);
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_refused_token_stops_sync_and_keeps_the_change() {
    // An owner token the blyg no longer takes (e.g. the old Worker's
    // BLYG_OWNER_TOKEN once the blyg runs stock) is a 401 on everything:
    // Burrow says so once (SignedOut), stops sending (no retry loop), and
    // keeps the change queued for the next sign-in.
    let e = e2e();
    let proxy = Proxy::start(&e.url);
    let dir = tempfile::tempdir().unwrap();
    let bad = "blyg_not-a-token-this-blyg-issued";
    let b = backend_at(
        dir.path(),
        &proxy.url,
        Credential::Token(bad.to_string()),
        true,
    );
    let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    {
        let ev = events.clone();
        b.set_event_sink(Box::new(move |e| ev.lock().unwrap().push(e)));
    }
    let t = tag("refused");
    let id = b.create_draft(Kind::Fragment, &t).unwrap();
    let signed_out = || {
        events
            .lock()
            .unwrap()
            .iter()
            .filter(|e| matches!(e, CoreEvent::SignedOut))
            .count()
    };
    wait_until("the sign-out notice", Duration::from_secs(20), || {
        signed_out() > 0
    });
    let _ = proxy.take();
    // The worker's backoff here is 200–800 ms: a retry loop would show.
    wait::wall_clock(Duration::from_secs(3));
    assert_eq!(
        proxy.take(),
        Vec::<String>::new(),
        "nothing sent after the 401"
    );
    assert_eq!(signed_out(), 1, "said once");
    let item = b.item(&id).unwrap();
    assert!(item.pending_sync, "the change stays queued");
    assert!(
        !events
            .lock()
            .unwrap()
            .iter()
            .any(|e| format!("{e:?}").contains(bad)),
        "the token is never echoed"
    );
    drop(b);

    // Signed in again (a new session over the same data): the change lands.
    let again = backend_at(dir.path(), &e.url, e.cred.clone(), false);
    again.sync_now().unwrap();
    let item = again.item(&id).unwrap();
    assert!(!item.pending_sync, "sent after the new sign-in");
    assert_eq!(server_item(&sid_of(&again, &id))["contentMd"], t.as_str());
    again.delete_draft(&id).ok();
    again.sync_now().ok();
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn saving_settings_leaves_the_keys_burrow_doesnt_own() {
    // A studio 0.46 has many settings Burrow doesn't know (links_*, font,
    // feed_order, …). Burrow's PATCH sends only its own, so the rest stay.
    let e = e2e();
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let before = b.settings().unwrap();
    let _restore = RestoreSettings(&b, before.clone());
    let (st, raw0) = owner("GET", &e.url, "/api/settings", None);
    assert_eq!(st, 200, "{raw0}");
    // Set a few of them the way the web studio would, where the server has them.
    let mut theirs = serde_json::Map::new();
    if raw0.get("linksPosition").is_some() {
        let flip = if raw0["linksPosition"] == "right" {
            "bottom"
        } else {
            "right"
        };
        theirs.insert("linksPosition".into(), json!(flip));
    }
    if let Some(on) = raw0.get("linksBlyggerOrg").and_then(Value::as_bool) {
        theirs.insert("linksBlyggerOrg".into(), json!(!on));
    }
    if let Some(on) = raw0.get("autoChangeNotes").and_then(Value::as_bool) {
        theirs.insert("autoChangeNotes".into(), json!(!on));
    }
    if theirs.is_empty() {
        eprintln!("skipped: this server has no settings beyond Burrow's");
        return;
    }
    let (st, v) = owner(
        "PATCH",
        &e.url,
        "/api/settings",
        Some(Value::Object(theirs.clone())),
    );
    assert_eq!(st, 200, "{v}");
    let (_, raw1) = owner("GET", &e.url, "/api/settings", None);

    // Parsing tolerates every extra key, and a save changes only its own.
    let mine = b.settings().unwrap();
    b.save_settings(&Settings {
        highlight_generated_default: Some(!mine.highlight_generated_default.unwrap_or(false)),
        ..mine.clone()
    })
    .unwrap();
    let (_, raw2) = owner("GET", &e.url, "/api/settings", None);
    for (k, v) in raw1.as_object().unwrap() {
        if k == "highlightGeneratedDefault" {
            continue;
        }
        assert_eq!(&raw2[k], v, "{k} was clobbered");
    }
    assert_ne!(
        raw2["highlightGeneratedDefault"],
        raw1["highlightGeneratedDefault"]
    );
    // Put the server's own keys back.
    let undo: serde_json::Map<String, Value> = theirs
        .keys()
        .map(|k| (k.clone(), raw0[k].clone()))
        .collect();
    let (st, v) = owner("PATCH", &e.url, "/api/settings", Some(Value::Object(undo)));
    assert_eq!(st, 200, "{v}");
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_feed_rows_author_comes_through() {
    // The author the source blyg names reaches the reading row.
    let src_url = url_b();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let was = source.settings().unwrap();
    let _restore = RestoreSettings(&source, was.clone());
    let t = tag("author");
    source
        .save_settings(&Settings {
            author_name: Some(format!("Writer {t}")),
            ..was.clone()
        })
        .unwrap();
    let (_, rid) = published(&source, Kind::Fragment, &format!("{t} by me"), None);
    let sub = me.subscribe(&src_url, Some("Authored")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&rid]);
    let r = reading_item(&me, &rid).unwrap();
    let a = r.author.expect("the row's author");
    assert_eq!(a.name.as_deref(), Some(format!("Writer {t}").as_str()));
}

// ----------------------------------------------- the studio floor (0.47)

/// Every studio Burrow syncs with understands `[[id | label]]`: a post
/// with labelled links syncs and publishes as written.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn labelled_links_publish_as_written() {
    let e = e2e();
    verify_connection(&e.url, e.cred.clone()).expect("connects");
    let t = tag("labels");
    let (st, made) = owner(
        "POST",
        &e.url,
        "/api/items",
        Some(json!({
            "mode": "blank",
            "kind": "fragment",
            "contentMd": format!("# {t} from the studio"),
        })),
    );
    assert!(st == 200 || st == 201, "{st} {made}");
    let made_id = made["id"].as_str().expect("an id").to_string();
    // A link must name a published item.
    let (st, v) = owner(
        "POST",
        &e.url,
        &format!("/api/items/{made_id}/publish"),
        Some(json!({ "expectedRevision": server_rev(&made_id) })),
    );
    assert_eq!(st, 200, "{v}");

    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let labelled = b
        .create_draft(
            Kind::Fragment,
            &format!("{t} labelled, see [[{made_id} | the studio's]]"),
        )
        .unwrap();
    b.sync_now().expect("sync");
    assert!(!b.server_outdated());
    let sid = sid_of(&b, &labelled);
    assert_eq!(b.publish(&labelled, None).expect("publish").version, 1);
    assert!(
        server_item(&sid)["contentMd"]
            .as_str()
            .is_some_and(|c| c.contains("| the studio's]]"))
    );
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_self_stub_and_a_self_fork_cite_your_own_origin() {
    // The reading actions on your own post (Burrow's "Your blyg" and the
    // Posts view's Reply / Fork). Protocol 0.4: `stub_of` and `forked_from`
    // name the origin even when it's the publisher's own (§5.6 rule 1,
    // §10.6), a fork descends from a pin only (§5.6 rule 2), and the quote's
    // `transclusions[]` entry leaves `origin` out (§10.3).
    let e = e2e();
    let dir = tempfile::tempdir().unwrap();
    let me = manual(dir.path());
    let t = tag("self");
    let v1 = format!("{t} first thoughts on harbours.");
    let (id, sid) = published(&me, Kind::Thread, &v1, None);
    me.pin(&id, 1).unwrap();
    me.save(&id, &format!("{t} second thoughts on harbours."))
        .unwrap();
    assert_eq!(me.publish(&id, None).unwrap().version, 2);
    // As the app's own row spells it: the base origin with a slash.
    let origin = format!("{}/", me.base_url().unwrap().trim_end_matches('/'));
    assert_eq!(origin.trim_end_matches('/'), e.url);

    // Reply · new stub: the whole post quoted, stub_of naming your origin.
    let of = RemoteRef {
        origin: origin.clone(),
        id: sid.clone(),
        version: 2,
        cited: None,
    };
    let body = blyg_render::stub_quote::stub_body(&sid);
    let stub = me
        .create_stub(&of, &format!("{body}A note to myself."))
        .unwrap();
    me.sync_now().unwrap();
    let out = me.publish(&stub, None).expect("publish the self-stub");
    let stub_sid = sid_of(&me, &stub);
    let wire = server_item(&stub_sid);
    assert_eq!(wire["stubOf"]["origin"], origin.as_str(), "{wire}");
    assert_eq!(wire["stubOf"]["id"], sid.as_str());
    assert_eq!(wire["stubOf"]["version"], 2, "agrees with the quote baked");
    let doc = public_json(&format!("{}/items/{stub_sid}.json", e.url));
    assert_eq!(doc["stub_of"]["origin"], origin.as_str(), "{doc}");
    let tr = &doc["transclusions"][0];
    assert_eq!(tr["id"], sid.as_str(), "{doc}");
    assert!(tr.get("origin").is_none(), "own quote, no origin: {doc}");
    let (st, page) = public_get(&out.permalink);
    assert_eq!(st, 200);
    assert!(
        baked_quotes(&page)
            .iter()
            .any(|q| q.contains("second thoughts on harbours.")),
        "{page}"
    );

    // Fork this pin: from your 📌 v1, forked_from naming your origin.
    let fork = me
        .fork(&RemoteRef {
            origin: origin.clone(),
            id: sid.clone(),
            version: 1,
            cited: None,
        })
        .expect("fork your own pin");
    let it = me.item(&fork).unwrap();
    assert_eq!(it.content_md.trim(), v1);
    let f = it.forked_from.as_ref().expect("forked_from");
    assert_eq!((f.id.as_str(), f.version), (sid.as_str(), 1));
    let wire = server_item(&sid_of(&me, &fork));
    assert_eq!(wire["forkedFrom"]["origin"], origin.as_str(), "{wire}");
    assert_eq!(wire["forkedFrom"]["version"], 1);
    // An unpinned version of your own can't be forked.
    let unpinned = RemoteRef {
        origin,
        id: sid,
        version: 2,
        cited: None,
    };
    assert!(me.fork(&unpinned).is_err(), "forks descend from pins only");
}

// ------------------------------------------------------------------ browse

/// The studio's version from its manifest's `generator`; `None` for
/// another generator.
fn studio_version(base: &str) -> Option<(u32, u32, u32)> {
    let manifest = public_json(&format!("{base}/blyg.json"));
    let v = manifest["generator"]
        .as_str()?
        .strip_prefix("blygger-studio/")?
        .to_string();
    let mut it = v.split(['.', '-']).map(|p| p.parse::<u32>().ok());
    Some((it.next()??, it.next()??, it.next()??))
}

/// Studio 0.49+ serves the browse routes; older ones 404 them.
fn serves_browse(base: &str) -> bool {
    studio_version(base).is_some_and(|v| v >= (0, 49, 0))
}

/// Which links name a blyg item: on 0.49+ the studio says (`POST
/// /api/peek/links`), elsewhere Burrow probes the pages itself. Both must
/// find an item of ours and one of a blyg we don't hold, and nothing in a
/// page that isn't one.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn links_that_name_blyg_items_classify() {
    let e = e2e();
    let src_url = url_b();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let t = tag("peek");
    let (_, mine) = published(&me, Kind::Fragment, &format!("{t} mine"), None);
    let (_, theirs) = published(&source, Kind::Fragment, &format!("{t} theirs"), None);
    let own = format!("{}/", e.url);
    let other = format!("{src_url}/");
    let urls: Vec<String> = vec![
        format!("{}/f/{mine}/", e.url),
        format!("{src_url}/f/{theirs}/#passage"),
        format!("{src_url}/"),
        format!("{}/no-such-page-{t}", e.url),
        "mailto:someone@blyg.example.com".to_string(),
    ];
    let check = |got: &[LinkTarget], how: &str| {
        assert_eq!(got.len(), urls.len(), "{how}: {got:?}");
        for (g, u) in got.iter().zip(&urls) {
            assert_eq!(&g.url, u, "{how}: order follows the input");
        }
        let t0 = got[0].target.as_ref().expect("our own permalink");
        assert_eq!(
            (t0.origin.as_str(), t0.id.as_str()),
            (own.as_str(), mine.as_str()),
            "{how}"
        );
        let t1 = got[1]
            .target
            .as_ref()
            .expect("an item of a blyg we don't hold");
        assert_eq!(
            (t1.origin.as_str(), t1.id.as_str()),
            (other.as_str(), theirs.as_str()),
            "{how}"
        );
        assert_eq!(
            got[2].target, None,
            "{how}: a page without an item document isn't one"
        );
        assert_eq!(got[3].target, None, "{how}: a 404 isn't an item");
        assert_eq!(got[4].target, None, "{how}: not a web page");
    };

    // The server's answer, where it has the route.
    let api = Api::new(&e.url, e.cred.clone());
    let served = match api.peek_links(&urls) {
        Ok(s) => s,
        // A studio before 0.49 refuses a bearer's POST to a route it
        // doesn't know as a missing scope; the backend reads it as a 404.
        Err(CoreError::Rejected { status: 403, .. }) if !serves_browse(&e.url) => None,
        Err(err) => panic!("POST /api/peek/links: {err:?}"),
    };
    assert_eq!(served.is_some(), serves_browse(&e.url), "{served:?}");
    if let Some(links) = &served {
        let (st, v) = owner(
            "POST",
            &e.url,
            "/api/peek/links",
            Some(json!({ "urls": urls })),
        );
        if let Err(err) =
            contract::current().check_response("POST", &["api", "peek", "links"], st, &v)
        {
            panic!("POST /api/peek/links broke the contract: {err}\n{v}");
        }
        // Only the http(s) links are answered.
        assert_eq!(links.len(), 4, "{links:?}");
        assert!(
            links
                .iter()
                .any(|l| l.url == urls[1] && l.target.as_ref().is_some_and(|t| t.id == theirs))
        );
    }

    // Through the backend: the server on 0.49+, else probed here.
    check(&me.classify_links(&urls).unwrap(), "backend");
    // And asked again (the server, or the local cache).
    check(&me.classify_links(&urls).unwrap(), "backend, again");

    // The local prober on its own, whatever the server, with a fresh cache.
    let store = blyg_core::store::Store::open_in_memory().unwrap();
    let got = blyg_core::browse::probe::classify(
        &store,
        &blyg_core::browse::probe::client(),
        std::slice::from_ref(&own),
        &urls,
        1_000_000,
    );
    check(&got, "local probe");
    // Hits and misses are both remembered for a week.
    let key = format!("{src_url}/f/{theirs}/");
    assert!(
        store
            .cached_link_probe(&key, 0)
            .is_some_and(|t| t.is_some())
    );
    assert_eq!(
        store.cached_link_probe(&format!("{src_url}/"), 0),
        Some(None)
    );
}

/// The browsing log: two steps of one walk, the second reached from the
/// first, read back by trail and cleared. On 0.49+ it is the studio's own
/// log (so the web Studio's history pane sees it); on 0.48 the local one.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn browsing_log_round_trips() {
    let e = e2e();
    let dir = tempfile::tempdir().unwrap();
    let me = manual(dir.path());
    let trail = blyg_core::browse::new_trail();
    let other = blyg_core::browse::new_trail();
    let step = |parent: Option<i64>, id: &str, via: BrowseVia, trail: &str| NewBrowseStep {
        trail: trail.to_string(),
        parent_id: parent,
        origin: "https://blyg.example.com/".into(),
        remote_id: id.into(),
        version: Some(3),
        via,
        title: Some(format!("Title {id}")),
    };
    let a = me
        .log_browse(&step(None, "start-1", BrowseVia::Start, &trail))
        .expect("log the first step");
    let b = me
        .log_browse(&step(Some(a), "linked-2", BrowseVia::Link, &trail))
        .expect("log the second step");
    let c = me
        .log_browse(&step(None, "elsewhere", BrowseVia::Start, &other))
        .unwrap();
    assert!(a < b && b < c);

    let walk = me.browse_history(Some(&trail), 0, 50).unwrap();
    assert_eq!(
        walk.iter().map(|s| s.id).collect::<Vec<_>>(),
        [b, a],
        "newest first"
    );
    assert_eq!(walk[0].parent_id, Some(a));
    assert_eq!(walk[0].via, BrowseVia::Link);
    assert_eq!(walk[0].remote_id, "linked-2");
    assert_eq!(walk[0].version, Some(3));
    assert_eq!(walk[0].title.as_deref(), Some("Title linked-2"));
    assert_eq!(walk[1].parent_id, None);
    assert!(walk.iter().all(|s| s.trail == trail));
    let all = me.browse_history(None, 0, 50).unwrap();
    assert!(all.iter().any(|s| s.id == c));
    assert_eq!(me.browse_history(None, 1, 1).unwrap().len(), 1);

    // Where it lives: the studio's log on 0.49+.
    let api = Api::new(&e.url, e.cred.clone());
    let server = api.list_browse(Some(&trail), None, 50).unwrap();
    assert_eq!(server.is_some(), serves_browse(&e.url));
    if let Some(page) = server {
        assert_eq!(page.next, None);
        assert_eq!(page.items, walk);
        let page = conforms("GET", &e.url, &format!("/api/browse?trail={trail}"));
        assert_eq!(page["items"].as_array().map(Vec::len), Some(2));
    }

    me.clear_browse(Some(&trail)).unwrap();
    assert!(me.browse_history(Some(&trail), 0, 50).unwrap().is_empty());
    assert!(
        me.browse_history(None, 0, 50)
            .unwrap()
            .iter()
            .any(|s| s.id == c)
    );
    me.clear_browse(Some(&other)).unwrap();
    assert!(me.browse_history(Some(&other), 0, 50).unwrap().is_empty());
}

/// A credential without `reading:state` can read the studio's log but not
/// write it: the log then stays on this Mac for the session, and a step is
/// never lost to the 403.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn browsing_log_without_reading_state_stays_local() {
    let e = e2e();
    if !serves_browse(&e.url) {
        eprintln!("skipped: the studio keeps no browsing log before 0.49");
        return;
    }
    let Some(token) = minted_token(&["owner:read"]) else {
        eprintln!("skipped: no manual tokens on this studio");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let me = backend_at(dir.path(), &e.url, Credential::Token(token), false);
    let trail = blyg_core::browse::new_trail();
    let first = NewBrowseStep {
        trail: trail.clone(),
        parent_id: None,
        origin: "https://blyg.example.com/".into(),
        remote_id: "scoped-1".into(),
        version: None,
        via: BrowseVia::Start,
        title: None,
    };
    let a = me.log_browse(&first).expect("kept here");
    let b = me
        .log_browse(&NewBrowseStep {
            parent_id: Some(a),
            remote_id: "scoped-2".into(),
            via: BrowseVia::Quote,
            ..first.clone()
        })
        .unwrap();
    let walk = me.browse_history(Some(&trail), 0, 50).unwrap();
    assert_eq!(walk.iter().map(|s| s.id).collect::<Vec<_>>(), [b, a]);
    assert_eq!(walk[0].parent_id, Some(a));
    // Nothing reached the studio.
    let api = Api::new(&e.url, e.cred.clone());
    let page = api.list_browse(Some(&trail), None, 50).unwrap().unwrap();
    assert!(page.items.is_empty());
    me.clear_browse(Some(&trail)).unwrap();
    assert!(me.browse_history(Some(&trail), 0, 50).unwrap().is_empty());
}

/// Studio 0.49 leaves withdrawn posts out of `GET /api/reading` unless
/// `background=true`. Burrow's reading list (`/reading/imported`) still
/// holds the tombstone, and the Background lens lists it even unsignalled,
/// while the reading list hides it.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn withdrawn_posts_are_background() {
    let e = e2e();
    let src_url = url_b();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let t = tag("background");
    let (local, rid) = published(&source, Kind::Fragment, &format!("{t} soon gone"), None);
    let sub = me.subscribe(&src_url, None).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&rid]);
    assert!(me.background_reading().iter().all(|r| r.remote_id != rid));

    source.withdraw(&local, Some("retracted")).unwrap();
    // The reading list hides the tombstone, so `poll` can't see it.
    trigger_scheduled(&e.url);
    // The cron handler's own work (wrangler's waitUntil) has no signal.
    wait::wall_clock(Duration::from_millis(300));
    me.sync_now().unwrap();
    let gone = |me: &LiveBackend| {
        me.reading_row(&sub.id, &RemoteId::from(&rid))
            .is_some_and(|r| r.state == "tombstone")
    };
    if !gone(&me) {
        Api::new(&e.url, e.cred.clone())
            .resync_subscription(&sub.id)
            .unwrap();
        me.sync_now().unwrap();
    }
    let row = me
        .reading_row(&sub.id, &RemoteId::from(&rid))
        .expect("the tombstone is held");
    assert_eq!(row.state, "tombstone");
    assert!(
        reading_item(&me, &rid).is_none(),
        "unsignalled: out of the list"
    );
    let bg = me.background_reading();
    assert!(bg.iter().any(|r| r.remote_id == rid), "{bg:?}");
    assert!(bg.iter().all(|r| r.state == "tombstone"));

    // The studio's own list: withdrawn entries only under `background`.
    let listed = |background: bool| -> Option<bool> {
        let mut cursor: Option<String> = None;
        loop {
            let mut path = String::from("/api/reading?limit=50");
            if background {
                path.push_str("&background=true");
            }
            if let Some(c) = &cursor {
                path.push_str(&format!("&cursor={}", query_escape(c)));
            }
            let page = conforms("GET", &e.url, &path);
            if let Some(imp) = page["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| &x["imported"])
                .find(|i| i["remoteId"] == rid.as_str() && i["subscriptionId"] == sub.id.as_str())
            {
                return imp["withdrawn"].as_bool();
            }
            cursor = Some(page["page"]["nextCursor"].as_str()?.to_string());
        }
    };
    assert_eq!(listed(false), None, "left out of the plain list");
    assert_eq!(listed(true), Some(true), "…and listed under background");
    me.unsubscribe(&sub.id).unwrap();
}

/// --- background --- The studio's Background set, as its own lens lists it
/// (`GET /api/reading?background=true`, every page): `(sub, id)` keys,
/// your own posts as `("~own", id)`.
fn studio_background(base: &str) -> HashSet<(SubId, RemoteId)> {
    let mut out = HashSet::new();
    let mut cursor: Option<String> = None;
    loop {
        let mut path = String::from("/api/reading?background=true&limit=50");
        if let Some(c) = &cursor {
            path.push_str(&format!("&cursor={}", query_escape(c)));
        }
        let page = conforms("GET", base, &path);
        for e in page["items"].as_array().unwrap() {
            let (key, b) = blyg_core::background::parse_entry(e).expect("an entry with background");
            assert!(b.on);
            out.insert(key);
        }
        match page["page"]["nextCursor"].as_str() {
            Some(c) => cursor = Some(c.to_string()),
            None => return out,
        }
    }
}

/// Puts a Background rule back to the value it had (`.2`) when dropped.
struct RuleBack<'a>(&'a LiveBackend, &'static str, bool);

impl Drop for RuleBack<'_> {
    fn drop(&mut self) {
        let _ = self.0.save_background_rule(self.1, self.2);
    }
}

/// Turn studio 0.68's `superseded` rule off until the guard drops (an item
/// followed by a newer one from its blyg within 15 minutes, as every post a
/// test publishes is), so a test sees only the rules it's about; the guard
/// puts back the value it had. `None` on a studio without the rule.
///
/// It changes a setting of the whole blyg `a`, which every e2e test shares:
/// safe only because the suite runs one test at a time
/// (`--test-threads=1`, as `scripts/e2e-local.sh` runs it).
fn superseded_off(me: &LiveBackend) -> Option<RuleBack<'_>> {
    use blyg_core::background::SUPERSEDED;
    // A pull notes whether the studio has Background at all.
    me.sync_now().unwrap();
    let rules = me.background_rules().unwrap()?;
    rules.offers(SUPERSEDED).then(|| {
        let was = rules.on(SUPERSEDED);
        me.save_background_rule(SUPERSEDED, false).unwrap();
        RuleBack(me, SUPERSEDED, was)
    })
}

/// --- background --- What Burrow lists under Background: every row it
/// holds (the reading list, the withdrawn posts, your own posts and your
/// withdrawn ones, as the app builds them), placed by what it read of the
/// studio, filtered by `ReadingItem::is_background`, the one rule every
/// list uses.
fn burrow_background(me: &LiveBackend) -> HashSet<(SubId, RemoteId)> {
    let mut rows = me.reading();
    rows.extend(me.background_reading());
    let origin = me.base_url().expect("connected");
    let items = me.items();
    rows.extend(blyg_core::own::rows(&items, &origin));
    rows.extend(
        items
            .iter()
            .filter_map(|i| blyg_core::own::withdrawn_row(i, &origin)),
    );
    let set = me.background_set().expect("the lens was read");
    set.annotate(&mut rows);
    rows.into_iter()
        .filter(|r| r.is_background())
        .map(|r| (r.subscription_id, r.remote_id))
        .collect()
}

/// --- background --- Burrow's Background equals the studio's own for the
/// same data (studio 0.61): a post you moved there, a whole blyg moved
/// there with one post brought back, a withdrawn post, your own minor
/// change, and the minor rule turned off. Each step is made through
/// Burrow, synced, and compared with the studio's lens, for these posts
/// and for everything held.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn burrows_background_is_the_studios() {
    use blyg_core::background::Placement;
    let e = e2e();
    let api = Api::new(&e.url, e.cred.clone());
    if !api.serves_background().unwrap() {
        eprintln!("skipped: this studio doesn't advertise setReadingPlacement");
        return;
    }
    let src_url = url_b();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let _superseded = superseded_off(&me);
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let t = tag("bgset");
    let (_, moved) = published(&source, Kind::Fragment, &format!("{t} moved by hand"), None);
    let (_, plain) = published(&source, Kind::Fragment, &format!("{t} plain"), None);
    let (gone_local, gone) = published(&source, Kind::Fragment, &format!("{t} soon gone"), None);
    let sub = me.subscribe(&src_url, None).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&moved, &plain, &gone]);
    me.sync_now().unwrap();
    assert!(me.background_served(), "the capability was noted");

    // Withdrawn on `b`: always Background.
    source.withdraw(&gone_local, Some("retracted")).unwrap();
    trigger_scheduled(&e.url);
    // The cron handler's own work (wrangler's waitUntil) has no signal.
    wait::wall_clock(Duration::from_millis(300));
    Api::new(&e.url, e.cred.clone())
        .resync_subscription(&sub.id)
        .unwrap();
    me.sync_now().unwrap();
    assert_eq!(
        me.reading_row(&sub.id, &RemoteId::from(&gone))
            .unwrap()
            .state,
        "tombstone"
    );

    // Your own minor change: v2 published with the category the author
    // confirmed (`changeCategory: typo`), as the studio's publish dialog
    // sends it.
    let (_, mine) = published(&me, Kind::Fragment, &format!("{t} mine, with a tpyo"), None);
    let (st, v) = owner(
        "PATCH",
        &e.url,
        &format!("/api/items/{mine}"),
        Some(json!({
            "contentMd": format!("{t} mine, with a typo"),
            "expectedRevision": server_rev(&mine),
        })),
    );
    assert_eq!(st, 200, "{v}");
    let (st, v) = owner(
        "POST",
        &e.url,
        &format!("/api/items/{mine}/publish"),
        Some(json!({ "changeCategory": "typo", "expectedRevision": server_rev(&mine) })),
    );
    assert_eq!(st, 200, "{v}");

    // A post moved to Background by hand.
    let theirs = |id: &str| (sub.id.clone(), RemoteId::from(id));
    let own = |id: &str| (SubId::from(OWN_SUBSCRIPTION), RemoteId::from(id));
    me.set_reading_placement(&theirs(&moved), false, Some(Placement::Background))
        .unwrap();
    me.sync_now().unwrap();

    let ours = [theirs(&moved), theirs(&plain), theirs(&gone), own(&mine)];
    let check = |what: &str, want: &[(SubId, RemoteId)]| {
        let studio = studio_background(&e.url);
        let burrow = burrow_background(&me);
        for k in &ours {
            assert_eq!(
                studio.contains(k),
                want.contains(k),
                "{what}: the studio on {k:?}"
            );
            assert_eq!(
                burrow.contains(k),
                studio.contains(k),
                "{what}: Burrow on {k:?}"
            );
        }
        // Everything held here that the studio lists, and nothing more.
        let held: HashSet<(SubId, RemoteId)> = me
            .reading()
            .into_iter()
            .chain(me.background_reading())
            .map(|r| (r.subscription_id, r.remote_id))
            .chain(
                me.items()
                    .iter()
                    .filter_map(|i| i.server_id.as_ref().map(|s| own(&s.0))),
            )
            .collect();
        let studio_held: HashSet<_> = studio.intersection(&held).cloned().collect();
        let burrow_held: HashSet<_> = burrow.intersection(&held).cloned().collect();
        assert_eq!(burrow_held, studio_held, "{what}: everything held");
    };
    check(
        "placed, withdrawn, minor",
        &[theirs(&moved), theirs(&gone), own(&mine)],
    );

    // The whole blyg to Background, then one post brought back.
    me.set_blyg_background(&sub.id, true).unwrap();
    me.sync_now().unwrap();
    check(
        "whole blyg",
        &[theirs(&moved), theirs(&plain), theirs(&gone), own(&mine)],
    );
    me.set_reading_placement(&theirs(&plain), false, Some(Placement::Foreground))
        .unwrap();
    me.sync_now().unwrap();
    check(
        "one brought back",
        &[theirs(&moved), theirs(&gone), own(&mine)],
    );

    // The minor rule off: your typo fix comes back; only that key is written.
    let before = conforms("GET", &e.url, "/api/settings");
    let rules = me.save_background_rule("minor", false).unwrap();
    assert!(!rules.on("minor"));
    let after = conforms("GET", &e.url, "/api/settings");
    assert_eq!(before["siteTitle"], after["siteTitle"], "a partial write");
    me.sync_now().unwrap();
    check("minor off", &[theirs(&moved), theirs(&gone)]);
    me.save_background_rule("minor", true).unwrap();

    // Choices cleared and the blyg back: only the rules decide.
    me.set_reading_placement(&theirs(&moved), false, None)
        .unwrap();
    me.set_reading_placement(&theirs(&plain), false, None)
        .unwrap();
    me.set_blyg_background(&sub.id, false).unwrap();
    me.sync_now().unwrap();
    check("rules only", &[theirs(&gone), own(&mine)]);

    me.unsubscribe(&sub.id).unwrap();
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn the_studio_speaks_a_contract_burrow_knows() {
    // `GET {mount}/api/capabilities`: Burrow speaks contracts 5.x and 6.x.
    let e = e2e();
    let api = Api::new(&e.url, e.cred.clone());
    let got = api.contract_version().unwrap();
    assert_eq!(
        blyg_core::api::contract(got.as_deref()),
        blyg_core::api::Contract::Supported,
        "a contract Burrow doesn't speak: {got:?}"
    );
}

/// A query-string value, percent-escaped.
fn query_escape(v: &str) -> String {
    v.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_refused_credential_never_passes_the_contract_check() {
    // The capabilities route is authenticated: a token the blyg refuses
    // must stop the check, never read as "a studio from before
    // capabilities" (which would let a new contract through to sync).
    let e = e2e();
    let api = Api::new(&e.url, Credential::Token("not-a-real-token".into()));
    let got = api.contract_version();
    assert!(
        matches!(
            got,
            Err(CoreError::Unauthorized
                | CoreError::Rejected {
                    status: 401 | 403,
                    ..
                })
        ),
        "a refused token must not pass: {got:?}"
    );
}

// ------------------------------------------------------------------ hoppers

/// The server's memberships of hopper `id` (`GET /api/hoppers/{id}/
/// memberships`, walked to its end), as sorted (sub, remote id) pairs.
fn server_members(id: &str) -> Vec<(SubId, RemoteId)> {
    let mut out: Vec<(SubId, RemoteId)> = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let path = match &cursor {
            Some(c) => format!("/api/hoppers/{id}/memberships?cursor={}", query_escape(c)),
            None => format!("/api/hoppers/{id}/memberships"),
        };
        let v = conforms("GET", &e2e().url, &path);
        out.extend(v["items"].as_array().expect("memberships").iter().map(|m| {
            (
                m["subscriptionId"].as_str().unwrap().into(),
                m["remoteId"].as_str().unwrap().into(),
            )
        }));
        match v["page"]["nextCursor"].as_str() {
            Some(n) => cursor = Some(n.to_string()),
            None => break,
        }
    }
    out.sort();
    out
}

/// Deletes the hopper when the test ends, passed or not.
struct DropHopper<'a>(&'a LiveBackend, String);

impl Drop for DropHopper<'_> {
    fn drop(&mut self) {
        let _ = self.0.delete_hopper(&self.1);
    }
}

/// Puts a blyg's `hopperFeeds` setting back as it was.
struct HopperFeeds(Credential, String, Value);

impl Drop for HopperFeeds {
    fn drop(&mut self) {
        let body = json!({ "hopperFeeds": self.2 });
        let _ = owner_as(&self.0, "PATCH", &self.1, "/api/settings", Some(body));
    }
}

/// Turn `hopperFeeds` on at `base`, putting it back on drop.
fn hopper_feeds_on(cred: Credential, base: &str) -> HopperFeeds {
    let (st, v) = owner_as(&cred, "GET", base, "/api/settings", None);
    assert_eq!(st, 200, "settings: {v}");
    let was = v.get("hopperFeeds").cloned().unwrap_or(json!(false));
    let body = json!({ "hopperFeeds": true });
    let (st, v) = owner_as(&cred, "PATCH", base, "/api/settings", Some(body));
    assert_eq!(st, 200, "hopperFeeds on: {v}");
    HopperFeeds(cred, base.to_string(), was)
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_public_hoppers_address_follows_the_whole_blyg() {
    let e = e2e();
    let (_, caps) = owner("GET", &e.url, "/api/capabilities", None);
    let version = caps["contractVersion"].as_str().unwrap_or("").to_string();
    if !api::takes_whole_blyg(&version) {
        eprintln!("skipped: contract {version} has no hopper subscriptions (before studio 0.50)");
        return;
    }
    let src_url = url_b();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    // `b` lists its public hoppers; `a` resolves them (studio 0.50 and 0.51
    // only with the setting on; always from ROADMAP row 100).
    let _b_feeds = hopper_feeds_on(cred_b(), &src_url);
    let _a_feeds = hopper_feeds_on(e.cred.clone(), &e.url);
    let t = tag("whole-blyg");
    let h = source.create_hopper(&format!("{t} picks")).unwrap();
    let _gone = DropHopper(&source, h.id.clone());
    let edit = HopperEdit {
        public: Some(true),
        ..Default::default()
    };
    let h = source.update_hopper(&h.id, &edit).unwrap();
    let page = format!("{src_url}/h/{}/", h.slug.as_deref().expect("a public slug"));

    // Without the key, the studio proposes a hopper subscription.
    let (st, raw) = owner(
        "POST",
        &e.url,
        "/api/subscriptions",
        Some(json!({ "url": page })),
    );
    assert_eq!(st, 200, "{raw}");
    assert_eq!(
        raw["kind"], "hopper",
        "the hopper's page resolves as a hopper: {raw}"
    );

    // Burrow previews and follows the whole blyg.
    let p = me.preview_subscription(&page).unwrap();
    assert_eq!(p.kind, SubscriptionKind::Blyg);
    assert!(
        !p.title.contains(&t),
        "the blyg's title, not the hopper's: {}",
        p.title
    );
    let sub = me.subscribe(&page, None).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    assert_eq!(sub.kind, SubscriptionKind::Blyg);
    let (st, v) = owner(
        "GET",
        &e.url,
        &format!("/api/subscriptions/{}", sub.id),
        None,
    );
    assert_eq!(st, 200, "{v}");
    assert!(
        v["hopperFeedUrl"].is_null(),
        "a whole-blyg subscription: {v}"
    );
}

fn held_hopper(b: &LiveBackend, id: &str) -> Option<Hopper> {
    b.hoppers().into_iter().find(|h| h.id == id)
}

fn edit(f: impl FnOnce(&mut HopperEdit)) -> HopperEdit {
    let mut e = HopperEdit::default();
    f(&mut e);
    e
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn hoppers_are_made_renamed_published_and_deleted() {
    let e = e2e();
    let d = tempfile::tempdir().unwrap();
    let me = manual(d.path());
    let t = tag("hopper");

    // New: private and empty, held here and listed on the blyg.
    let h = me.create_hopper(&format!("  {t} reads ")).unwrap();
    let _gone = DropHopper(&me, h.id.clone());
    assert_eq!(h.name, format!("{t} reads"));
    assert!(!h.public && !h.slug_frozen && h.count == 0, "{h:?}");
    assert!(held_hopper(&me, &h.id).is_some());
    let list = conforms("GET", &e.url, "/api/hoppers?limit=100");
    assert!(
        list["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["id"] == h.id.as_str()),
        "{list}"
    );
    assert!(me.create_hopper("   ").is_err(), "a name is needed");

    // Rename and describe.
    let r = me
        .update_hopper(&h.id, &edit(|e| e.name = Some(format!("{t} long reads"))))
        .unwrap();
    assert_eq!(r.name, format!("{t} long reads"));
    let slug = r.slug.clone().expect("a slug");
    me.update_hopper(
        &h.id,
        &edit(|e| e.description = Some("Writing that takes its time.".into())),
    )
    .unwrap();
    assert_eq!(
        held_hopper(&me, &h.id).unwrap().description.as_deref(),
        Some("Writing that takes its time.")
    );
    assert!(
        me.update_hopper(&h.id, &edit(|e| e.description = Some("x".repeat(281))))
            .is_err(),
        "280 characters at most"
    );
    let page = format!("{}/h/{slug}/", e.url);
    assert_eq!(public_get(&page).0, 404, "private: no page");

    // Public: a page, and its address stays put through a rename.
    let p = me
        .update_hopper(&h.id, &edit(|e| e.public = Some(true)))
        .unwrap();
    assert!(p.public && p.slug_frozen, "{p:?}");
    let (st, body) = public_get(&page);
    assert_eq!(st, 200, "{page}");
    assert!(body.contains(&format!("{t} long reads")));
    let r2 = me
        .update_hopper(&h.id, &edit(|e| e.name = Some(format!("{t} renamed"))))
        .unwrap();
    assert_eq!(
        r2.slug.as_deref(),
        Some(slug.as_str()),
        "frozen once public"
    );
    assert_eq!(public_get(&page).0, 200);
    me.update_hopper(&h.id, &edit(|e| e.public = Some(false)))
        .unwrap();
    assert_eq!(public_get(&page).0, 404, "private again: the page goes");

    // A fresh Mac reads it all back.
    let d2 = tempfile::tempdir().unwrap();
    let other = manual(d2.path());
    other.sync_now().unwrap();
    let back = held_hopper(&other, &h.id).expect("listed on the other Mac");
    assert_eq!(back.name, format!("{t} renamed"));
    assert_eq!(
        back.description.as_deref(),
        Some("Writing that takes its time.")
    );
    assert!(!back.public && back.slug_frozen);

    // Delete: gone there and here.
    me.delete_hopper(&h.id).unwrap();
    assert!(held_hopper(&me, &h.id).is_none());
    let (st, _) = owner("GET", &e.url, &format!("/api/hoppers/{}", h.id), None);
    assert_eq!(st, 404);
    me.delete_hopper(&h.id).unwrap(); // already gone is fine
    other.sync_now().unwrap();
    assert!(held_hopper(&other, &h.id).is_none());
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn posts_go_in_and_out_of_hoppers_theirs_and_yours() {
    e2e();
    let src_url = url_b();
    let (d1, d2, d3) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let me = manual(d1.path());
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let t = tag("hopper-items");
    let (_, rid) = published(&source, Kind::Fragment, &format!("{t} theirs"), None);
    let sub = me.subscribe(&src_url, Some("Hopper source")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&rid]);
    let (_, own) = published(&me, Kind::Fragment, &format!("{t} mine"), None);
    let h = me.create_hopper(&format!("{t} box")).unwrap();
    let _gone = DropHopper(&me, h.id.clone());
    let own_key = (SubId::from(OWN_SUBSCRIPTION), RemoteId::from(&own));

    // In: here at once (the row, the members and the count), then sent.
    me.set_in_hopper(&h.id, &sub.id, &RemoteId::from(&rid), true)
        .unwrap();
    me.set_in_hopper(
        &h.id,
        &SubId::from(OWN_SUBSCRIPTION),
        &RemoteId::from(&own),
        true,
    )
    .unwrap();
    assert!(reading_item(&me, &rid).unwrap().hoppers.contains(&h.id));
    assert_eq!(me.hopper_members().get(&own_key), Some(&vec![h.id.clone()]));
    assert_eq!(held_hopper(&me, &h.id).unwrap().count, 2);
    me.sync_now().unwrap();
    let mut want = vec![own_key.clone(), (sub.id.clone(), RemoteId::from(&rid))];
    want.sort();
    assert_eq!(server_members(&h.id), want);
    // A pull agrees with what's here.
    me.sync_now().unwrap();
    assert_eq!(held_hopper(&me, &h.id).unwrap().count, 2);
    assert!(reading_item(&me, &rid).unwrap().hoppers.contains(&h.id));

    // Another Mac sees the hopper, both posts in it, and the row marked.
    let other = manual(d3.path());
    sync_until_held(&other, &[&rid]);
    assert_eq!(held_hopper(&other, &h.id).unwrap().count, 2);
    assert!(reading_item(&other, &rid).unwrap().hoppers.contains(&h.id));
    assert!(
        other
            .hopper_members()
            .get(&own_key)
            .is_some_and(|v| v.contains(&h.id))
    );

    // Out: both, and the server forgets them; the posts stay.
    me.set_in_hopper(&h.id, &sub.id, &RemoteId::from(&rid), false)
        .unwrap();
    me.set_in_hopper(
        &h.id,
        &SubId::from(OWN_SUBSCRIPTION),
        &RemoteId::from(&own),
        false,
    )
    .unwrap();
    assert!(!reading_item(&me, &rid).unwrap().hoppers.contains(&h.id));
    me.sync_now().unwrap();
    assert!(server_members(&h.id).is_empty());
    other.sync_now().unwrap();
    assert_eq!(held_hopper(&other, &h.id).unwrap().count, 0);
    let row = reading_item(&other, &rid).expect("the post stays");
    assert!(!row.hoppers.contains(&h.id));
    assert!(!other.hopper_members().contains_key(&own_key));

    // Deleting a hopper with a post in it leaves the post alone.
    me.set_in_hopper(&h.id, &sub.id, &RemoteId::from(&rid), true)
        .unwrap();
    me.sync_now().unwrap();
    me.delete_hopper(&h.id).unwrap();
    assert!(reading_item(&me, &rid).unwrap().hoppers.is_empty());
    me.sync_now().unwrap();
    let row = reading_item(&me, &rid).expect("the post stays");
    assert!(row.hoppers.is_empty());
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_hopper_add_made_offline_is_sent_later() {
    let e = e2e();
    let dir = tempfile::tempdir().unwrap();
    let b = backend_at(dir.path(), &e.url, e.cred.clone(), true);
    let t = tag("hopper-offline");
    let (_, own) = published(&b, Kind::Fragment, &format!("{t} mine"), None);
    let h = b.create_hopper(&format!("{t} later")).unwrap();
    let _gone = DropHopper(&b, h.id.clone());
    let own_key = (SubId::from(OWN_SUBSCRIPTION), RemoteId::from(&own));

    ctl(&["stop", "a"]);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // Offline: the add is here at once and waits; a new hopper can't be made.
        b.set_in_hopper(
            &h.id,
            &SubId::from(OWN_SUBSCRIPTION),
            &RemoteId::from(&own),
            true,
        )
        .unwrap();
        assert!(
            b.hopper_members()
                .get(&own_key)
                .is_some_and(|v| v.contains(&h.id))
        );
        assert!(b.create_hopper(&format!("{t} never")).is_err());
        wait_until(
            "offline status",
            Duration::from_secs(10),
            || matches!(b.sync_status(), SyncStatus::Offline { pending } if pending >= 1),
        );
    }));
    ctl(&["start", "a", e.url.rsplit(':').next().unwrap()]);
    result.unwrap_or_else(|p| std::panic::resume_unwind(p));

    wait_until("the add to reach the blyg", Duration::from_secs(20), || {
        server_members(&h.id) == vec![own_key.clone()]
    });
    wait_until("synced status", Duration::from_secs(10), || {
        b.sync_status() == SyncStatus::Synced
    });
    assert!(b.hoppers().iter().all(|x| !x.name.ends_with("never")));
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_hopper_keeps_its_own_order_and_is_read_only_when_it_changed() {
    let e = e2e();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let t = tag("hopper-order");
    // Published oldest first, put in newest first: the hopper's order is
    // the order they went in, not the posts' dates.
    let (_, first) = published(&me, Kind::Fragment, &format!("{t} one"), None);
    let (_, second) = published(&me, Kind::Fragment, &format!("{t} two"), None);
    let h = me.create_hopper(&format!("{t} box")).unwrap();
    let _gone = DropHopper(&me, h.id.clone());
    let own = |rid: &str| (SubId::from(OWN_SUBSCRIPTION), RemoteId::from(rid));
    me.set_in_hopper(
        &h.id,
        &SubId::from(OWN_SUBSCRIPTION),
        &RemoteId::from(&second),
        true,
    )
    .unwrap();
    me.sync_now().unwrap();
    // The studio keeps whole seconds; within one, ties go by id.
    wait::wall_clock(Duration::from_millis(1100));
    me.set_in_hopper(
        &h.id,
        &SubId::from(OWN_SUBSCRIPTION),
        &RemoteId::from(&first),
        true,
    )
    .unwrap();
    me.sync_now().unwrap();
    let want = vec![own(&first), own(&second)];
    assert_eq!(
        me.hopper_order().get(&h.id),
        Some(&want),
        "newest added first"
    );

    // Another Mac reads the blyg's order (`addedAt`).
    // App → shim (counts 304s) → proxy (logs requests) → Worker.
    let counters = has_changes();
    let proxy = Proxy::start(&e.url);
    let shim = conditional::Shim::start(&proxy.url, false);
    let other = backend_at(d2.path(), &shim.url, e.cred.clone(), false);
    other.sync_now().unwrap();
    assert_eq!(other.hopper_order().get(&h.id), Some(&want));
    let seen = proxy.take();
    assert!(
        seen.iter().any(|r| r.ends_with("/memberships")),
        "the first pull reads the memberships: {seen:?}"
    );
    // Nothing changed: with counters no hopper is read again; without them
    // (studio 0.67+) every list is asked, the hoppers too, and each answer
    // is a 304.
    shim.take();
    other.pull_now().unwrap();
    let seen = proxy.take();
    let wire = shim.take();
    if counters {
        assert!(
            !seen.iter().any(|r| r.contains("/api/hoppers")),
            "an unchanged pull reads no hopper: {seen:?}"
        );
    } else {
        assert!(
            seen.iter().any(|r| r.ends_with("/memberships")),
            "the memberships are asked: {seen:?}"
        );
        assert_eq!(
            wire.not_modified, wire.requests,
            "an unchanged pull is all 304s: {wire:?} {seen:?}"
        );
    }
    // A membership changed elsewhere: read again, in order.
    me.set_in_hopper(
        &h.id,
        &SubId::from(OWN_SUBSCRIPTION),
        &RemoteId::from(&second),
        false,
    )
    .unwrap();
    me.sync_now().unwrap();
    other.pull_now().unwrap();
    assert!(
        proxy.take().iter().any(|r| r.ends_with("/memberships")),
        "a changed hopper is read again"
    );
    assert_eq!(other.hopper_order().get(&h.id), Some(&vec![own(&first)]));
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn renames_racing_on_one_hopper_are_retried_not_shown_as_a_plain_409() {
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let a = manual(d1.path());
    let b = manual(d2.path());
    let t = tag("hopper-race");
    let h = a.create_hopper(&format!("{t} start")).unwrap();
    let _gone = DropHopper(&a, h.id.clone());
    b.sync_now().unwrap();
    // Two Macs renaming at once: the studio refuses a rename that crossed
    // another (409). Burrow reads the hopper again and sends it once more,
    // so each either lands or says, in words, that it kept changing.
    for round in 0..4 {
        let (ra, rb) = std::thread::scope(|s| {
            let ja = s.spawn(|| {
                a.update_hopper(&h.id, &edit(|e| e.name = Some(format!("{t} a{round}"))))
            });
            let jb = s.spawn(|| {
                b.update_hopper(&h.id, &edit(|e| e.name = Some(format!("{t} b{round}"))))
            });
            (ja.join().unwrap(), jb.join().unwrap())
        });
        for r in [ra, rb] {
            if let Err(err) = r {
                let msg = err.to_string();
                assert!(
                    msg.contains("kept changing"),
                    "a refusal is explained, not the raw 409: {msg}"
                );
            }
        }
    }
    // Both Macs settle on what the blyg has.
    let server = conforms("GET", &e2e().url, &format!("/api/hoppers/{}", h.id));
    let name = server["hopper"]["name"].as_str().unwrap().to_string();
    a.sync_now().unwrap();
    b.sync_now().unwrap();
    assert_eq!(held_hopper(&a, &h.id).unwrap().name, name);
    assert_eq!(held_hopper(&b, &h.id).unwrap().name, name);
}

// ------------------------------------------- contract 5.0.0: cursors, revisions

/// Every item the owner API lists, walked to `nextCursor: null`: (id,
/// contentMd).
fn server_items() -> Vec<(String, String)> {
    let e = e2e();
    let mut out = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let path = match &cursor {
            Some(c) => format!("/api/items?limit=100&cursor={}", query_escape(c)),
            None => "/api/items?limit=100".to_string(),
        };
        let page = conforms("GET", &e.url, &path);
        for it in page["items"].as_array().unwrap() {
            out.push((
                it["id"].as_str().unwrap().to_string(),
                it["contentMd"].as_str().unwrap_or("").to_string(),
            ));
        }
        match page["page"]["nextCursor"].as_str() {
            Some(n) => cursor = Some(n.to_string()),
            None => return out,
        }
    }
}

/// Drafts made "in the web studio" until the blyg holds more than one
/// page of items (100), so a list is read in at least two pages.
fn more_than_a_page(t: &str) -> Vec<String> {
    let e = e2e();
    let have = server_items().len();
    (have..101)
        .map(|i| {
            let (st, v) = owner(
                "POST",
                &e.url,
                "/api/items",
                Some(json!({ "mode": "blank", "kind": "fragment",
                    "contentMd": format!("{t} filler {i}") })),
            );
            assert!(st == 200 || st == 201, "{st} {v}");
            v["id"].as_str().unwrap().to_string()
        })
        .collect()
}

/// The ids of the items this Mac holds that are on the blyg.
fn held_sids(b: &LiveBackend) -> std::collections::BTreeSet<String> {
    b.items()
        .into_iter()
        .filter_map(|i| i.server_id.map(|s| s.0))
        .collect()
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn items_are_pruned_only_after_the_walk_reaches_its_end() {
    let e = e2e();
    let t = tag("prune");
    more_than_a_page(&t);
    let (st, v) = owner(
        "POST",
        &e.url,
        "/api/items",
        Some(json!({ "mode": "blank", "kind": "fragment", "contentMd": format!("{t} doomed") })),
    );
    assert!(st == 200 || st == 201, "{st} {v}");
    let doomed = v["id"].as_str().unwrap().to_string();

    let dir = tempfile::tempdir().unwrap();
    let proxy = Proxy::start(&e.url);
    let b = backend_at(dir.path(), &proxy.url, e.cred.clone(), false);
    b.sync_now().unwrap();
    let pages = proxy
        .take_full()
        .into_iter()
        .filter(|r| r.starts_with("GET /api/items?"))
        .count();
    assert!(pages >= 2, "more than a page, read by cursor: {pages}");
    let server: std::collections::BTreeSet<String> =
        server_items().into_iter().map(|(id, _)| id).collect();
    assert_eq!(held_sids(&b), server, "every page, nothing more");
    assert!(held_sids(&b).contains(&doomed));

    // Deleted elsewhere: gone here once a whole walk no longer lists it.
    let (st, v) = owner(
        "DELETE",
        &e.url,
        &format!("/api/items/{doomed}"),
        Some(json!({ "expectedRevision": server_rev(&doomed) })),
    );
    assert!(st == 200 || st == 204, "{st} {v}");
    b.sync_now().unwrap();
    let held = held_sids(&b);
    assert!(!held.contains(&doomed), "pruned after the walk's end");
    let server: std::collections::BTreeSet<String> =
        server_items().into_iter().map(|(id, _)| id).collect();
    assert_eq!(held, server, "and nothing else");
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_list_that_changes_mid_walk_is_read_again_from_its_first_page() {
    let e = e2e();
    let t = tag("expired");
    let made = more_than_a_page(&t);
    // Whatever the walk sees, one of these moves between its pages.
    let (st, v) = owner(
        "POST",
        &e.url,
        "/api/items",
        Some(json!({ "mode": "blank", "kind": "fragment", "contentMd": format!("{t} target") })),
    );
    assert!(st == 200 || st == 201, "{st} {v}");
    let target = v["id"].as_str().unwrap().to_string();
    let _ = made;

    // The server's side: a page, a change, then the old cursor is refused.
    let first = conforms("GET", &e.url, "/api/items?limit=2");
    let cursor = first["page"]["nextCursor"].as_str().expect("a second page");
    let (st, v) = owner(
        "PATCH",
        &e.url,
        &format!("/api/items/{target}"),
        Some(json!({ "contentMd": format!("{t} moved once"),
            "expectedRevision": server_rev(&target) })),
    );
    assert_eq!(st, 200, "{v}");
    let (st, v) = owner(
        "GET",
        &e.url,
        &format!("/api/items?limit=2&cursor={}", query_escape(cursor)),
        None,
    );
    assert_eq!(
        (st, v["code"].as_str()),
        (409, Some("cursor-expired")),
        "{v}"
    );

    // Burrow's side: the same change lands between its first and second
    // page; it drops the pages read and starts over, and holds the list as
    // it is now.
    let base = e.url.clone();
    let moved = format!("{t} moved mid-walk");
    let (tgt, text) = (target.clone(), moved.clone());
    let hook: Hook = Box::new(move |req: &str| {
        if !(req.starts_with("GET /api/items?") && req.contains("cursor=")) {
            return false;
        }
        let rev = server_rev(&tgt);
        let (st, v) = owner(
            "PATCH",
            &base,
            &format!("/api/items/{tgt}"),
            Some(json!({ "contentMd": text, "expectedRevision": rev })),
        );
        assert_eq!(st, 200, "{v}");
        true
    });
    let proxy = Proxy::start_with(&e.url, Some(hook));
    let dir = tempfile::tempdir().unwrap();
    let b = backend_at(dir.path(), &proxy.url, e.cred.clone(), false);
    b.sync_now().unwrap();
    let walk: Vec<String> = proxy
        .take_full()
        .into_iter()
        .filter(|r| r.starts_with("GET /api/items?"))
        .collect();
    let firsts = walk.iter().filter(|r| !r.contains("cursor=")).count();
    assert_eq!(firsts, 2, "restarted from the first page once: {walk:?}");
    assert!(
        b.items().iter().any(|i| i.content_md == moved),
        "holds the list as it is after the change"
    );
    let server: std::collections::BTreeSet<String> =
        server_items().into_iter().map(|(id, _)| id).collect();
    assert_eq!(held_sids(&b), server, "no page appended to the old prefix");
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_stale_revision_never_overwrites_and_is_surfaced() {
    let e = e2e();
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let t = tag("revision");
    let id = b
        .create_draft(Kind::Fragment, &format!("{t} mine"))
        .unwrap();
    b.sync_now().unwrap();
    let sid = sid_of(&b, &id);
    let seen = server_rev(&sid);

    // The web studio edits it; a second write at the old revision is refused.
    let theirs = format!("{t} theirs");
    let (st, v) = owner(
        "PATCH",
        &e.url,
        &format!("/api/items/{sid}"),
        Some(json!({ "contentMd": theirs, "expectedRevision": seen })),
    );
    assert_eq!(st, 200, "{v}");
    let (st, v) = owner(
        "PATCH",
        &e.url,
        &format!("/api/items/{sid}"),
        Some(json!({ "contentMd": "stale", "expectedRevision": seen })),
    );
    assert_eq!(
        (st, v["code"].as_str()),
        (409, Some("revision-conflict")),
        "{v}"
    );

    // Burrow still holds `seen`: its publish is refused, re-read, and not
    // repeated over text this Mac hadn't shown.
    assert!(matches!(
        b.publish(&id, None),
        Err(CoreError::RevisionConflict)
    ));
    assert_eq!(server_item(&sid)["status"], "draft", "nothing published");
    assert_eq!(server_item(&sid)["contentMd"], theirs.as_str());
    assert_eq!(b.item(&id).unwrap().content_md, theirs, "shown here now");
    // Now it has been seen, it goes.
    assert_eq!(b.publish(&id, None).unwrap().version, 1);

    // A revision moved by something other than the text (an attachment
    // made elsewhere) is retried with the fresh one.
    let api = Api::new(&e.url, e.cred.clone());
    api.upload_media(PNG, "image/png", Some((&sid, server_rev(&sid))), None)
        .unwrap();
    b.withdraw(&id, None)
        .expect("retried at the fresh revision");
    assert_eq!(server_item(&sid)["status"], "withdrawn");

    // A local edit over a studio edit: conflict, the studio's text kept.
    let id2 = b.create_draft(Kind::Fragment, &format!("{t} two")).unwrap();
    b.sync_now().unwrap();
    let sid2 = sid_of(&b, &id2);
    b.save(&id2, &format!("{t} two, mine")).unwrap();
    let (st, v) = owner(
        "PATCH",
        &e.url,
        &format!("/api/items/{sid2}"),
        Some(json!({ "contentMd": format!("{t} two, theirs"),
            "expectedRevision": server_rev(&sid2) })),
    );
    assert_eq!(st, 200, "{v}");
    let _ = b.sync_now();
    assert!(b.item(&id2).unwrap().conflict, "surfaced");
    assert_eq!(
        server_item(&sid2)["contentMd"],
        format!("{t} two, theirs"),
        "not overwritten"
    );
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn the_reading_list_advertises_read_state_in_camel_case() {
    let e = e2e();
    let raw = conforms("GET", &e.url, "/api/reading?limit=1");
    assert_eq!(raw["readState"], true, "{raw}");
    assert_eq!(raw["readStateClear"], true, "{raw}");
    assert!(raw.get("read_state").is_none(), "{raw}");
    let api = Api::new(&e.url, e.cred.clone());
    let flags = api.reading_flags().unwrap().expect("GET /api/reading");
    assert!(flags.read_sync() && flags.read_clear());

    // A Mac picks them up on its first pull, and a read made there reaches
    // the server's row as `readVersion`.
    let src_url = url_b();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let (_, rid) = published(&source, Kind::Fragment, &tag("flags"), None);
    let sub = me.subscribe(&src_url, Some("Flags")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&rid]);
    assert!(me.read_state_sync());
    me.mark_read(&sub.id, &RemoteId::from(&rid)).unwrap();
    me.sync_now().unwrap();
    let rows = walk_feed(&api, 100);
    assert!(rows.iter().any(|(s, r)| *s == sub.id && *r == rid));
    let page = api.reading(100, None).unwrap().unwrap();
    let mut cursor = page.next.clone();
    let mut found = page.items.into_iter().find(|i| i.remote_id == rid);
    while found.is_none() {
        let Some(c) = cursor else { break };
        let p = api.reading(100, Some(&c)).unwrap().unwrap();
        cursor = p.next.clone();
        found = p.items.into_iter().find(|i| i.remote_id == rid);
    }
    assert_eq!(found.expect("the row").read_version, Some(1));
}

/// Studio 0.56 (contract 5.7.0): the owner's address book reaches Burrow,
/// a handle that names a contact is rewritten to a link on publish, and one
/// that names nobody comes back as the publish warning.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn contacts_and_handles_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos();
    let handle = format!("lin{n}");
    let (st, c) = owner(
        "POST",
        &e.url,
        "/api/contacts",
        Some(serde_json::json!({
            "handle": handle,
            "name": "Lin",
            "url": "https://lin.example.org",
        })),
    );
    assert_eq!(st, 201, "{c}");
    b.refresh_contacts().expect("contacts");
    let got = b.contacts();
    let lin = got
        .iter()
        .find(|x| x.handle == handle)
        .unwrap_or_else(|| panic!("the contact reached Burrow: {got:?}"));
    assert!(lin.origin.contains("lin.example.org"), "{lin:?}");
    assert!(b.rewrites_handles(), "studio 0.56 rewrites handles");

    let ghost = format!("nobody{n}");
    let id = b
        .create_draft(
            Kind::Fragment,
            &format!("{} Hello @{handle} and @{ghost}.", tag("handles")),
        )
        .unwrap();
    b.sync_now().unwrap();
    let out = b.publish(&id, None).expect("publish");
    let warning = out.warning.unwrap_or_default();
    assert!(
        warning.contains(&ghost),
        "unresolved handle warned: {warning:?}"
    );
    assert!(!warning.contains(&handle), "{warning:?}");
    let page = public_get(&out.permalink).1;
    assert!(page.contains("lin.example.org"), "the handle became a link");

    if let Some(cid) = c["id"].as_str() {
        owner("DELETE", &e.url, &format!("/api/contacts/{cid}"), None);
    }
}

// --- access-ai --- client access and AI on the blyg (studio 0.56)

/// Client access answers the studio's own sign-in only: with a bearer it
/// needs the password; then a token can be made (scoped as asked, shown
/// once), listed and revoked. Revoke-all isn't run here: it would sign out
/// the token every other test uses.
#[test]
#[ignore]
fn client_access_lists_makes_and_revokes_a_token() {
    use blyg_core::access_ai::{AccessGate, NewAuthorization, TokenResource};
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let password = std::env::var("BLYG_E2E_OWNER_PASSWORD").expect("BLYG_E2E_OWNER_PASSWORD");
    if matches!(e.cred, Credential::Password(_)) {
        assert_eq!(b.access_gate(), AccessGate::Ready);
    } else {
        assert_eq!(b.access_gate(), AccessGate::NeedsPassword);
        assert!(matches!(b.authorizations(), Err(CoreError::Unauthorized)));
        // The studio refuses a bearer here, whatever its scopes.
        let (st, _) = owner("GET", &e.url, "/api/authorizations", None);
        assert_eq!(st, 401);
        assert!(matches!(
            b.access_sign_in("not the password"),
            Err(CoreError::Unauthorized)
        ));
        b.access_sign_in(&password).expect("studio sign-in");
        assert_eq!(b.access_gate(), AccessGate::Ready);
    }
    // With the password, several sign-ins in a second can spend the
    // studio's sign-in budget.
    let before = retry_429("list", || b.authorizations());
    assert!(
        before.iter().any(|a| a.manual),
        "the suite's own minted token is listed: {before:?}"
    );

    let name = tag("e2e-tool");
    let made = b
        .create_authorization(&NewAuthorization {
            name: name.clone(),
            scope: vec!["owner:read".into()],
            resource: TokenResource::Api,
        })
        .expect("make a token");
    assert!(!format!("{made:?}").contains(&made.access_token));
    assert_eq!(made.authorization.name, name);
    assert!(made.authorization.manual);
    assert_eq!(made.authorization.scope, ["owner:read"]);
    assert!(made.expires_in > 0);
    let token = Credential::Token(made.access_token.clone());
    // It reads, and may not draft.
    let (st, _) = owner_as(&token, "GET", &e.url, "/api/capabilities", None);
    assert_eq!(st, 200);
    let (st, _) = owner_as(
        &token,
        "POST",
        &e.url,
        "/api/items",
        Some(json!({ "kind": "fragment", "contentMd": "nope" })),
    );
    assert_eq!(st, 403, "read-only");
    let listed = b.authorizations().unwrap();
    assert!(listed.iter().any(|a| a.id == made.authorization.id));

    b.revoke_authorization(&made.authorization.id)
        .expect("revoke");
    let after = b.authorizations().unwrap();
    assert!(after.iter().all(|a| a.id != made.authorization.id));
    assert_eq!(after.len(), before.len());
    let (st, _) = owner_as(&token, "GET", &e.url, "/api/capabilities", None);
    assert_eq!(st, 401, "a revoked token is refused");
    // The suite's own credential still works.
    assert!(b.sync_now().is_ok());
}

/// The blyg's AI settings and helpers: the model list, a partial save that
/// leaves other settings alone, the classifier (off: 409; on, with no
/// provider reachable locally: a null category with a reason, never an
/// error), a change-notes model with no key (refused, not a crash), and a
/// publish that carries `noteGenerated` and the confirmed category.
#[test]
#[ignore]
fn ai_on_the_blyg_settings_classifier_and_publish_extras() {
    use blyg_core::access_ai::{AiFunction, ChangeCategory, PublishExtras, ServerAiSettings};
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let models = b.ai_models().expect("GET /api/ai/models");
    assert!(!models.providers.is_empty(), "{models:?}");
    assert!(!models.for_function(AiFunction::Classify).is_empty());
    assert!(!models.for_function(AiFunction::Tk).is_empty());
    let original = b.server_ai_settings().expect("settings");
    assert!(original.model_tk.is_some() && original.auto_change_notes.is_some());
    let title_before = owner("GET", &e.url, "/api/settings", None).1["siteTitle"].clone();

    // A partial save: only what's set is sent.
    let decision = models.for_function(AiFunction::Classify)[0].id.clone();
    let text_model = models.for_function(AiFunction::Tk)[0].id.clone();
    b.save_server_ai_settings(&ServerAiSettings {
        model_tk: Some(text_model.clone()),
        style_prompt: Some(" e2e house style ".into()),
        model_classify: Some(String::new()),
        model_changelog: Some(String::new()),
        ..Default::default()
    })
    .expect("save");
    let now = b.server_ai_settings().unwrap();
    assert_eq!(now.model(AiFunction::Tk), Some(text_model.as_str()));
    assert_eq!(now.style_prompt.as_deref(), Some("e2e house style"));
    assert_eq!(now.auto_change_notes, original.auto_change_notes);
    assert_eq!(
        owner("GET", &e.url, "/api/settings", None).1["siteTitle"],
        title_before,
        "other settings untouched"
    );
    assert!(!now.helpers().classify && !now.helpers().draft);

    // A v2 to classify.
    let t = tag("ai-extras");
    let (id, sid) = published(&b, Kind::Fragment, &format!("{t} first words"), None);
    b.save(&id, &format!("{t} first words, and a few more"))
        .unwrap();
    b.sync_now().unwrap();
    match b.classify_change(&id) {
        Err(CoreError::Rejected {
            status: 409,
            message,
            ..
        }) => {
            assert!(message.contains("classifier is off"), "{message}")
        }
        other => panic!("classifier off: {other:?}"),
    }
    b.save_server_ai_settings(&ServerAiSettings {
        model_classify: Some(decision.clone()),
        model_changelog: Some(text_model.clone()),
        ..Default::default()
    })
    .unwrap();
    let c = b
        .classify_change(&id)
        .expect("a classification, even a null one");
    if c.category.is_none() {
        assert!(c.reason.is_some(), "a null category says why: {c:?}");
    }
    // No provider key on a local studio: the draft is refused, plainly.
    match b.draft_note(&id) {
        Ok(d) => assert!(!d.note.is_empty()),
        Err(CoreError::Rejected { status, .. }) => assert!(status >= 400, "{status}"),
        Err(CoreError::RateLimited { .. }) => {}
        Err(other) => panic!("note-draft: {other:?}"),
    }

    let out = b
        .publish_with(
            &id,
            Some("minor: a few more words"),
            &PublishExtras {
                note_generated: true,
                change_category: Some(Some(ChangeCategory::Minor)),
                ..Default::default()
            },
        )
        .expect("publish with extras");
    assert_eq!(out.version, 2);
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    assert_eq!(doc["changelog"][1]["note"], "minor: a few more words");
    assert_eq!(doc["changelog"][1]["generated"], true, "{doc}");
    let (st, vs) = owner("GET", &e.url, &format!("/api/items/{sid}/versions"), None);
    assert_eq!(st, 200);
    let v2 = vs["items"]
        .as_array()
        .and_then(|a| a.iter().find(|v| v["version"] == 2))
        .cloned()
        .unwrap_or(Value::Null);
    assert_eq!(v2["changeClass"]["category"], "minor", "{vs}");
    assert_eq!(
        v2["changeClass"]["overridden"],
        c.category != Some(ChangeCategory::Minor)
    );
    // A category never reaches the public document as a field.
    assert!(!doc.to_string().contains("changeClass"));

    // Put the settings back.
    b.save_server_ai_settings(&original).unwrap();
}
// --- end access-ai ---
// --- changelog display --- studio 0.58 (contract 5.8.0): the reader's and
// the item pages' changelog display round-trip as Studio sends them, a
// summary is asked of the blyg (refused plainly with no provider key, never
// a crash; 409 when there's nothing to summarize), and a change note can be
// drafted over the whole history.

#[test]
#[ignore]
fn changelog_display_settings_and_summaries() {
    use blyg_core::access_ai::{AiFunction, ServerAiSettings};
    use blyg_core::changelog::{ChangelogDisplay, ChangelogSettings, SummaryOf};
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let Some(original) = b.changelog_settings().expect("settings") else {
        eprintln!("skipped: this studio is older than 0.58 (contract 5.8)");
        return;
    };
    assert!(original.served());
    let title_before = owner("GET", &e.url, "/api/settings", None).1["siteTitle"].clone();

    // A partial save: only the key that's set is sent.
    let saved = b
        .save_changelog_settings(&ChangelogSettings {
            reader: Some(ChangelogDisplay::Summary),
            ..Default::default()
        })
        .expect("save the reader's display");
    assert_eq!(saved.reader, Some(ChangelogDisplay::Summary));
    assert_eq!(saved.page, original.page, "the page's display untouched");
    let raw = owner("GET", &e.url, "/api/settings", None).1;
    assert_eq!(raw["readerChangelogDisplay"], "summary");
    assert_eq!(raw["siteTitle"], title_before, "other settings untouched");
    b.save_changelog_settings(&ChangelogSettings {
        page: Some(ChangelogDisplay::History),
        ..Default::default()
    })
    .unwrap();
    let now = b.changelog_settings().unwrap().unwrap();
    assert_eq!(
        (now.page, now.reader),
        (
            Some(ChangelogDisplay::History),
            Some(ChangelogDisplay::Summary)
        )
    );
    // Studio refuses a value it doesn't know.
    let (st, _) = owner(
        "PATCH",
        &e.url,
        "/api/settings",
        Some(json!({ "readerChangelogDisplay": "everything" })),
    );
    assert_eq!(st, 400);

    // A first version without a note: nothing to summarize (409).
    let t = tag("changelog");
    let (id1, _) = published(&b, Kind::Fragment, &format!("{t} one version"), None);
    match b.summarize_own_changelog(&id1) {
        Err(CoreError::Rejected { status: 409, .. }) => {}
        other => panic!("nothing to summarize: {other:?}"),
    }

    // Two versions with notes: a summary, or a plain refusal with no key.
    let ai = b.server_ai_settings().unwrap();
    let text_model = b.ai_models().unwrap().for_function(AiFunction::Changelog)[0]
        .id
        .clone();
    b.save_server_ai_settings(&ServerAiSettings {
        model_changelog: Some(text_model),
        ..Default::default()
    })
    .unwrap();
    let (id, sid) = published(
        &b,
        Kind::Fragment,
        &format!("{t} first words"),
        Some("first"),
    );
    b.save(&id, &format!("{t} first words, and more")).unwrap();
    b.sync_now().unwrap();
    // The history note is drafted from every version so far.
    match b.draft_note_history(&id) {
        Ok(d) => assert!(!d.note.is_empty()),
        Err(CoreError::Rejected { status, .. }) => assert!(status >= 400, "{status}"),
        Err(CoreError::RateLimited { .. }) => {}
        Err(other) => panic!("note-draft with history: {other:?}"),
    }
    b.publish(&id, Some("added more")).unwrap();
    match b.summarize_own_changelog(&id) {
        Ok(s) => {
            assert!(!s.summary.is_empty());
            assert_eq!(s.version, 2);
            assert!(s.label().contains("not the author's words"));
        }
        Err(CoreError::Rejected { status, .. }) => assert!(status >= 400, "{status}"),
        Err(CoreError::RateLimited { .. }) => {}
        Err(other) => panic!("summary: {other:?}"),
    }
    // The summary is never on the wire.
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    assert!(!doc.to_string().contains("summary"), "{doc}");
    // An imported item of a subscription that isn't there: not found.
    match b.summarize_reading_changelog(
        &SubId::from("no-such-subscription"),
        &RemoteId::from("01aaaaaaaaaaaaaaaaaaaaaaaa"),
    ) {
        Err(CoreError::NotFound) | Err(CoreError::Rejected { status: 404, .. }) => {}
        other => panic!("no subscription: {other:?}"),
    }
    let _ = SummaryOf::Own(sid);

    // Put the settings back.
    b.save_server_ai_settings(&ai).unwrap();
    b.save_changelog_settings(&original).unwrap();
}
// --- end changelog display ---
// ---------------------------------------------------------------- site
// --- site --- Blyg › Site…: the public site's settings round-trip through
// the studio as Studio sends them, a refusal comes back in its words, and
// the update state and extensions are what the studio says.

/// The site settings, put back when the test ends (tests share a Worker).
struct RestoreSite<'a>(&'a LiveBackend, blyg_core::site::SiteConfig);

impl Drop for RestoreSite<'_> {
    fn drop(&mut self) {
        if let Ok(now) = self.0.site_config() {
            let _ = self.0.save_site_config(&now, &self.1);
        }
    }
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn site_settings_round_trip() {
    use blyg_core::site::{CUSTOM_THEME_ID, custom_from_preset};
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let e = e2e();
    let before = b.site_config().unwrap();
    let _restore = RestoreSite(&b, before.clone());
    // A fresh studio 0.56 reports every key.
    assert_eq!(before.theme.as_deref(), Some("auto"));
    assert_eq!(before.custom_theme, Some(None));
    assert_eq!(before.posts_path.as_deref(), Some("posts"));
    assert_eq!(before.hopper_feeds, Some(false));
    assert!(before.feed_orders.as_ref().is_some_and(|o| o.len() >= 2));
    // Its capabilities list the extensions compiled into the build.
    let compiled: Vec<&str> = before
        .server_extensions
        .iter()
        .filter(|x| x.compiled)
        .map(|x| x.name.as_str())
        .collect();
    assert!(compiled.contains(&"inspect"), "{compiled:?}");

    // A published thread for the front page and the main menu.
    let (_, thread) = published(&b, Kind::Thread, &format!("# Front {}", tag("site")), None);

    // An avatar: uploaded with no post, set by its id.
    let m = b
        .upload_media(other_png(), "image/png", None, None)
        .unwrap();
    let avatar = blyg_core::api::media::media_id(&m.url).unwrap();

    let mut light = custom_from_preset("cream");
    light.ink = "#331122".into();
    let mut next = before.clone();
    next.theme = Some(CUSTOM_THEME_ID.into());
    next.custom_theme = Some(Some(light));
    next.custom_theme_dark = Some(Some(custom_from_preset("nord")));
    next.custom_theme_name = Some("Pink Quill".into());
    next.font = Some("slab".into());
    next.feed_order = Some("reverse-chronological".into());
    next.front_page = Some(thread.clone());
    next.posts_path = Some("writing".into());
    next.links_position = Some("bottom".into());
    next.links_threads = Some(vec![thread.clone()]);
    next.links_external = Some(vec![AuthorLink {
        label: "Résumé".into(),
        url: "https://blyg.example.com/resume".into(),
    }]);
    next.links_blygger_com = Some(!before.links_blygger_com.unwrap());
    next.hopper_feeds = Some(true);
    next.author_url = Some("https://blyg.example.com/about".into());
    next.avatar_media_id = Some(avatar.clone());
    next.extensions = Some(vec!["inspect".into()]);
    let saved = b.save_site_config(&before, &next).unwrap();
    assert_eq!(saved.theme.as_deref(), Some("custom"));
    assert!(
        saved
            .server_extensions
            .iter()
            .any(|x| x.name == "inspect" && x.enabled)
    );

    let (_, raw) = owner("GET", &e.url, "/api/settings", None);
    assert_eq!(raw["theme"], "custom");
    assert_eq!(raw["customTheme"]["ink"], "#331122");
    assert_eq!(raw["customThemeDark"]["dark"], true);
    assert_eq!(raw["customThemeName"], "Pink Quill");
    assert_eq!(raw["font"], "slab");
    assert_eq!(raw["feedOrder"], "reverse-chronological");
    assert_eq!(raw["frontPage"], thread.as_str());
    assert_eq!(raw["postsPath"], "writing");
    assert_eq!(raw["linksPosition"], "bottom");
    assert_eq!(raw["linksThreads"], json!([thread]));
    assert_eq!(raw["linksExternal"][0]["label"], "Résumé");
    assert_eq!(raw["hopperFeeds"], true);
    assert_eq!(raw["authorUrl"], "https://blyg.example.com/about");
    assert_eq!(raw["avatarMediaId"], avatar.as_str());
    assert_eq!(raw["extensions"], json!(["inspect"]));
    // Untouched: what Site Settings owns.
    assert_eq!(
        raw["siteTitle"],
        json!(b.settings().unwrap().site_title.unwrap_or_default())
    );

    // The public pages follow: the latest items moved, the front page is
    // the thread.
    let (status, _) = public_get(&format!("{}/writing/", e.url));
    assert_eq!(status, 200, "the posts page moved to /writing/");
    let (_, home) = public_get(&format!("{}/", e.url));
    assert!(home.contains("Front site-"), "the thread is the front page");

    // Read back, nothing differs; a second save sends nothing.
    let again = b.site_config().unwrap();
    assert!(saved.patch(&again).is_empty(), "{:?}", saved.patch(&again));

    // The studio refuses a posts path it already uses, in its words.
    let mut bad = again.clone();
    bad.posts_path = Some("feed".into());
    match b.save_site_config(&again, &bad) {
        Err(CoreError::Rejected {
            status: 400,
            message,
            ..
        }) => {
            assert!(message.to_lowercase().contains("feed"), "{message}")
        }
        other => panic!("expected a 400, got {:?}", other.map(|c| c.posts_path)),
    }
    // A custom palette with a bad colour, sent anyway, is refused too.
    let mut bad = again.clone();
    if let Some(Some(t)) = bad.custom_theme.as_mut() {
        t.paper = "white".into();
    }
    assert!(matches!(
        b.save_site_config(&again, &bad),
        Err(CoreError::Rejected { status: 400, .. })
    ));
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn studio_update_state_is_read_and_follows_the_setting() {
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let before = b.site_config().unwrap();
    let _restore = RestoreSite(&b, before.clone());
    let mut on = before.clone();
    on.update_check = Some(true);
    let base = b.save_site_config(&before, &on).unwrap();
    let u = b.refresh_studio_update(true).unwrap().expect("served");
    // The version the studio runs, from blyg.json's generator.
    let v = u.current.clone().expect("blyg.json names its generator");
    assert!(blyg_core::site::parse_version(&v).is_some(), "{v}");
    assert_eq!(b.studio_update(), Some(u.clone()), "cached");
    // The local studio can't reach a release feed: never "behind".
    if u.latest.is_empty() {
        assert!(!u.behind());
    }
    let mut off = base.clone();
    off.update_check = Some(false);
    b.save_site_config(&base, &off).unwrap();
    assert_eq!(b.refresh_studio_update(true).unwrap(), None);
    assert_eq!(b.studio_update(), None);
}
// --- end site ---
// --- contacts --- Burrow managing the book, the h-card a handle publishes
// as, Mentions › Sent, and each subscription's poll status (studio 0.56).

fn nonce() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos()
}

/// The add, edit, check and remove the Contacts sheet makes, with the
/// studio's own checks coming back as its words.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn contacts_are_added_edited_checked_and_removed() {
    use blyg_core::contacts::ContactInput;
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let handle = format!("rue{}", nonce());
    let input = ContactInput {
        handle: format!("@{handle}"),
        name: "Rue Marlow".into(),
        url: "https://rue.example.org".into(),
    };
    let made = b.create_contact(&input).expect("create");
    assert_eq!(made.handle, handle);
    assert!(!made.id.is_empty(), "the studio's id: {made:?}");
    assert_eq!(made.name.as_deref(), Some("Rue Marlow"));
    // The local copy follows at once, so the @ popup offers it.
    assert!(b.contacts().iter().any(|c| c.id == made.id));

    match b.create_contact(&input) {
        Err(CoreError::Rejected { status: 409, .. }) => {}
        r => panic!("a second @{handle} is refused: {r:?}"),
    }
    let http = ContactInput {
        handle: format!("{handle}x"),
        url: "http://rue.example.org".into(),
        ..input.clone()
    };
    assert!(
        matches!(
            b.create_contact(&http),
            Err(CoreError::Rejected { status: 400, .. })
        ),
        "an http address is refused"
    );

    let edited = b
        .update_contact(
            &made.id,
            &ContactInput {
                name: "Rue M.".into(),
                ..input.clone()
            },
        )
        .expect("update");
    assert_eq!(edited.name.as_deref(), Some("Rue M."));
    let held = b.contacts();
    let held = held.iter().find(|c| c.id == made.id).expect("still held");
    assert_eq!(held.name.as_deref(), Some("Rue M."));

    // Checking a page that can't be read: the studio says so and the
    // contact stays as it was.
    let unreadable = b
        .create_contact(&ContactInput {
            handle: format!("{handle}u"),
            name: "Nobody".into(),
            url: "https://127.0.0.1:9/".into(),
        })
        .expect("create");
    match b.resolve_contact(&unreadable.id) {
        Err(CoreError::Rejected { message, .. }) => {
            assert!(message.contains("could not read"), "{message}")
        }
        Ok(c) => assert!(c.checked_ids().is_empty(), "{c:?}"),
        Err(e) => panic!("resolve: {e}"),
    }

    for id in [&made.id, &unreadable.id] {
        b.delete_contact(id).expect("delete");
    }
    assert!(!b.contacts().iter().any(|c| c.handle.starts_with(&handle)));
    // Removing one already gone is fine (another device got there first).
    b.delete_contact(&made.id).expect("delete twice");
}

/// The preview's h-card (blyg-render `handles.rs`) is the markup the
/// studio publishes, byte for byte, and `contentMd` carries the link.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_handle_publishes_as_the_h_card_the_preview_shows() {
    use blyg_core::contacts::ContactInput;
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let handle = format!("kit{}", nonce());
    let c = b
        .create_contact(&ContactInput {
            handle: handle.clone(),
            name: "Kit".into(),
            url: "https://kit.example.org".into(),
        })
        .expect("create");
    let (_, sid) = published(
        &b,
        Kind::Fragment,
        &format!("{} Tea with @{handle} today.", tag("hcard")),
        None,
    );
    let card = "<span class=\"h-card\"><a class=\"u-url\" \
                href=\"https://kit.example.org\">@<span class=\"p-name\">Kit</span></a></span>";
    let doc = public_json(&format!("{}/items/{sid}.json", e2e().url));
    let html = doc["content_html"].as_str().unwrap_or_default();
    assert!(html.contains(card), "{doc}");

    // The preview makes the same card for the same text.
    struct Book(blyg_render::HandleCard, String);
    impl blyg_render::Resolver for Book {
        fn resolve(&self, _id: &str) -> blyg_render::Resolution {
            blyg_render::Resolution::NotFound
        }
        fn contact(&self, h: &str) -> Option<blyg_render::HandleCard> {
            (h == self.1).then(|| self.0.clone())
        }
    }
    let book = Book(
        blyg_render::HandleCard {
            name: "Kit".into(),
            url: "https://kit.example.org".into(),
            ids: vec![],
        },
        handle.clone(),
    );
    let preview = blyg_render::render_preview(
        &format!("Tea with @{handle} today."),
        blyg_render::Kind::Fragment,
        &book,
        &blyg_render::RenderOpts::default(),
    );
    assert!(preview.html.contains(card), "{}", preview.html);

    // Studio 0.66 (#158): natural grammar, published and previewed alike.
    let natural = format!("@{handle}-driven, and @{handle}'s.");
    let (_, sid) = published(
        &b,
        Kind::Fragment,
        &format!("{} {natural}", tag("hcard-natural")),
        None,
    );
    let doc = public_json(&format!("{}/items/{sid}.json", e2e().url));
    let html = doc["content_html"].as_str().unwrap_or_default();
    let want = format!("{card}-driven, and {card}'s.");
    assert!(html.contains(&want), "{doc}");
    let preview = blyg_render::render_preview(
        &natural,
        blyg_render::Kind::Fragment,
        &book,
        &blyg_render::RenderOpts::default(),
    );
    assert!(preview.html.contains(&want), "{}", preview.html);
    b.delete_contact(&c.id).expect("delete");
}

/// Publishing a stub queues a Webmention to the quoted post: Burrow reads
/// it back as a Sent row with its status. The summary and the groups are
/// served (5.2+), and a response's source answers for each mention.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn sent_mentions_summary_groups_and_sources_are_read() {
    e2e();
    let src_url = url_b();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let (_, rid) = published(&source, Kind::Fragment, &tag("sent"), None);
    let sub = me.subscribe(&src_url, Some("Sent to")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&rid]);
    let it = reading_item(&me, &rid).expect("held");
    let of = RemoteRef {
        origin: it.origin.clone(),
        id: rid.clone(),
        version: it.version,
        cited: None,
    };
    let stub = me
        .create_stub(&of, &format!("![[{rid}]]\n\nA reply."))
        .unwrap();
    me.sync_now().unwrap();
    me.publish(&stub, None).expect("publish the stub");
    let mine = sid_of(&me, &stub);

    let mut sent = Vec::new();
    wait_until("the outbound row", Duration::from_secs(15), || {
        sent = me
            .outbound_mentions()
            .expect("outbound")
            .expect("served")
            .into_iter()
            .filter(|o| o.item_id == mine)
            .collect();
        !sent.is_empty()
    });
    let o = &sent[0];
    assert_eq!(o.version, 1, "{o:?}");
    assert!(o.target.contains(&rid), "{o:?}");
    assert!(
        ["pending", "sent", "failed", "no_endpoint"].contains(&o.status.as_str()),
        "{o:?}"
    );
    let summary = me.mention_summary().expect("summary").expect("served");
    assert!(summary.outbound >= 1, "{summary:?}");

    let groups = source.mention_groups().expect("groups").expect("served");
    for g in &groups {
        assert!(!g.target_item_id.is_empty(), "{g:?}");
    }
    for m in source.mentions().expect("mentions").iter().take(3) {
        assert!(
            source.mention_source(&m.id).expect("source").is_some(),
            "served for {}",
            m.id
        );
    }
    assert_eq!(
        source
            .mention_source("no-such-mention")
            .expect("a 404 is None"),
        None
    );
}

/// A subscription carries the studio's poll status (`lastPollAt`,
/// `failCount`, `flags`), and reading the list again picks it up.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn subscriptions_carry_their_poll_status() {
    let e = e2e();
    let src_url = url_b();
    let d = tempfile::tempdir().unwrap();
    let me = manual(d.path());
    let sub = me.subscribe(&src_url, Some("Polled")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[]);
    me.refresh_subscriptions().expect("refresh");
    let s = me
        .subscriptions()
        .into_iter()
        .find(|s| s.id == sub.id)
        .expect("held");
    let (st, v) = owner("GET", &e.url, "/api/subscriptions?limit=100", None);
    assert_eq!(st, 200, "{v}");
    let rows = v["items"]
        .as_array()
        .or_else(|| v["subscriptions"].as_array())
        .cloned()
        .unwrap_or_default();
    let row = rows
        .iter()
        .find(|r| r["id"] == sub.id.as_str())
        .unwrap_or_else(|| panic!("{v}"));
    assert_eq!(
        s.poll.last_poll_at.as_deref(),
        row["lastPollAt"].as_str(),
        "{row}"
    );
    assert_eq!(
        s.poll.fail_count as f64,
        row["failCount"].as_f64().unwrap_or(0.0)
    );
    assert_eq!(
        s.poll.flags.len(),
        row["flags"].as_array().map_or(0, |f| f.len())
    );
    // The offer's seed: the manifest's author, else the blyg itself.
    if let Some(seed) = me.contact_seed(&s.origin, &s.title) {
        assert!(
            !seed.name.is_empty() && seed.url.starts_with("http"),
            "{seed:?}"
        );
    }
}
// --- end contacts ---
// --- upkeep --- stale quotes and their refresh, a version's words, signals.

/// A thread quoting your own fragment goes stale when the fragment is
/// republished: `/freshness` lists it (and it's kept for the list's marker
/// and `is:stale-quote`), the thread's own report says what changed, and a
/// refresh republishes the same words with the new quote.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn stale_quotes_are_listed_and_refreshed() {
    use blyg_core::upkeep::QuoteStatus;
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let t = tag("stale");
    let (frag, frag_sid) = published(&b, Kind::Fragment, &format!("{t} the bench"), None);
    let thread_text = format!("{t} on benches\n\n![[{frag_sid}]]\n\nMore soon.");
    let (thread, thread_sid) = published(&b, Kind::Thread, &thread_text, None);
    let names = |l: &[blyg_core::upkeep::ThreadFreshness]| {
        l.iter().any(|x| x.id.eq_ignore_ascii_case(&thread_sid))
    };
    assert!(!names(&b.stale_quotes().unwrap()), "current at first");

    // The fragment moves on: the thread's quote is a version behind.
    b.save(&frag, &format!("{t} the bench, repainted")).unwrap();
    assert_eq!(b.publish(&frag, None).unwrap().version, 2);
    let list = b.stale_quotes().unwrap();
    let mine = list
        .iter()
        .find(|x| x.id.eq_ignore_ascii_case(&thread_sid))
        .unwrap_or_else(|| panic!("the thread is stale: {list:?}"));
    assert_eq!((mine.stale, mine.blocking, mine.behind), (1, 0, 1));
    assert!(mine.refreshable());
    // Kept: the loose end finds it without asking again.
    assert!(names(&b.cached_stale_quotes()));
    let hits: Vec<LocalId> = b
        .search("is:stale-quote")
        .into_iter()
        .map(|i| i.local_id)
        .collect();
    assert!(hits.contains(&thread), "{hits:?}");

    let report = b.quote_freshness(&thread).unwrap();
    let q = report
        .quotes
        .iter()
        .find(|q| q.id.eq_ignore_ascii_case(&frag_sid))
        .expect("the quote is reported");
    assert_eq!(q.status, QuoteStatus::Refreshable);
    assert_eq!((q.baked, q.held), (1, Some(2)));
    assert_eq!(q.words(), "v1 → v2 available");

    // Refresh: v2 of the thread, the same words, the quote at v2.
    let r = b
        .refresh_quotes(&thread, Some("refreshed quoted snapshots"))
        .unwrap();
    assert_eq!(r.version, 2);
    assert!(
        r.refreshed
            .iter()
            .any(|x| x.eq_ignore_ascii_case(&frag_sid)),
        "{r:?}"
    );
    let it = b.item(&thread).unwrap();
    assert_eq!(it.version, 2);
    assert!(!it.dirty);
    assert_eq!(it.content_md, thread_text, "the words don't change");
    assert!(
        !names(&b.cached_stale_quotes()),
        "it leaves the list at once"
    );
    assert!(!names(&b.stale_quotes().unwrap()), "and the blyg agrees");
    let v = b.versions(&thread).unwrap();
    assert_eq!(
        v.last().and_then(|v| v.note.clone()).as_deref(),
        Some("refreshed quoted snapshots")
    );
    // A second refresh has nothing to do: refused.
    assert!(b.refresh_quotes(&thread, None).is_err());

    // Each version's words, for ⌘Y's diff.
    assert_eq!(b.version_text(&frag, 1).unwrap(), format!("{t} the bench"));
    assert_eq!(
        b.version_text(&frag, 2).unwrap(),
        format!("{t} the bench, repainted")
    );
    assert!(b.version_text(&frag, 9).is_err());
}

/// Studio 0.77 (contract 7.4.0): `GET /api/freshness` answers a `summary`
/// beside the list, from the same scan: every quote of a public thread's
/// live version by status (database only, so none is `behind`), and
/// `affected`, the list's length. It's kept with the list.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn the_freshness_summary_counts_every_quote() {
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let t = tag("summary");
    let (frag, frag_sid) = published(&b, Kind::Fragment, &format!("{t} the gate"), None);
    let thread_text = format!("{t} on gates\n\n![[{frag_sid}]]\n\nMore soon.");
    let (_thread, thread_sid) = published(&b, Kind::Thread, &thread_text, None);
    b.save(&frag, &format!("{t} the gate, rehung")).unwrap();
    assert_eq!(b.publish(&frag, None).unwrap().version, 2);

    let list = b.stale_quotes().unwrap();
    assert!(
        list.iter().any(|x| x.id.eq_ignore_ascii_case(&thread_sid)),
        "the thread is stale: {list:?}"
    );
    let s = b
        .cached_stale_summary()
        .expect("a 0.77 studio answers a summary, kept with the list");
    // The studio's invariant: every quote has exactly one status.
    assert_eq!(
        s.current + s.refreshable + s.retained + s.passage_missing + s.unresolvable,
        s.quotes,
        "{s:?}"
    );
    assert!(
        s.refreshable >= 1,
        "the thread's quote is refreshable: {s:?}"
    );
    assert!(s.threads >= 1 && s.quotes >= 1, "{s:?}");
    assert_eq!(
        s.affected as usize,
        list.len(),
        "affected is the list's length"
    );
    assert!(s.line().contains(" refreshable"), "{}", s.line());
}

/// A refresh waits for unpublished edits: the blyg refuses it while the
/// working copy holds anything but the published words.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn a_refresh_waits_for_unpublished_edits() {
    let dir = tempfile::tempdir().unwrap();
    let b = manual(dir.path());
    let t = tag("stale-dirty");
    let (frag, frag_sid) = published(&b, Kind::Fragment, &format!("{t} a gate"), None);
    let (thread, _) = published(
        &b,
        Kind::Thread,
        &format!("{t} gates\n\n![[{frag_sid}]]"),
        None,
    );
    b.save(&frag, &format!("{t} a gate, oiled")).unwrap();
    b.publish(&frag, None).unwrap();
    b.save(&thread, &format!("{t} gates, edited\n\n![[{frag_sid}]]"))
        .unwrap();
    b.sync_now().unwrap();
    let report = b.quote_freshness(&thread).unwrap();
    assert!(report.dirty, "the blyg sees the edit");
    assert!(!report.refreshable());
    let err = b.refresh_quotes(&thread, None).unwrap_err();
    assert!(
        matches!(err, CoreError::Rejected { status: 409, .. }),
        "{err:?}"
    );
    assert_eq!(b.item(&thread).unwrap().version, 1);
}

/// Your signals: a thumb down on a post you hold shows in the disliked
/// list and in the activity log.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn signals_list_thumbs_and_activity() {
    use blyg_core::upkeep::InteractionKind;
    let src_url = url_b();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let t = tag("signals");
    let (_, rid) = published(&source, Kind::Fragment, &format!("{t} a heron"), None);
    let b = manual(d1.path());
    let sub = b.subscribe(&src_url, Some("Signals source")).unwrap();
    let _unsub = Unsub(&b, sub.id.clone());
    sync_until_held(&b, &[&rid]);
    b.signal(&sub.id, &RemoteId::from(&rid), Some(-1)).unwrap();

    let mut down = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let p = b.thumbs_page(-1, cursor.as_deref()).unwrap();
        down.extend(p.items);
        match p.next {
            Some(c) => cursor = Some(c),
            None => break,
        }
    }
    let row = down
        .iter()
        .find(|x| x.remote_id.eq_ignore_ascii_case(&rid))
        .unwrap_or_else(|| panic!("disliked: {down:?}"));
    assert_eq!(row.thumb, -1);
    assert_eq!(row.subscription_id.as_deref(), Some(sub.id.as_str()));
    let liked = b.thumbs_page(1, None).unwrap();
    assert!(
        !liked
            .items
            .iter()
            .any(|x| x.remote_id.eq_ignore_ascii_case(&rid))
    );
    let log = b.interactions_page(None).unwrap();
    assert!(
        log.items
            .iter()
            .any(|i| i.kind == InteractionKind::ThumbDown && i.remote_id.eq_ignore_ascii_case(&rid)),
        "{:?}",
        log.items
    );
    b.signal(&sub.id, &RemoteId::from(&rid), None).unwrap();
}

/// Decision #103: what Burrow publishes is text (no C0 controls but tab,
/// LF and CR; no U+FFFE/U+FFFF) in NFC, the hash is over exactly those
/// bytes, and the studio's copy coming back on the next pull is the one
/// Burrow kept, so nothing reads as a conflict or an edit.
#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn published_text_is_clean_nfc_and_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let e = e2e();
    let b = manual(dir.path());
    let t = tag("unicode");
    let typed = format!("{t} cafe\u{301}\u{0} by the sea\u{1b}\u{FFFF}\tend");
    let kept = format!("{t} caf\u{e9} by the sea\tend");
    let (id, sid) = published(&b, Kind::Fragment, &typed, Some("note\u{7} e\u{301}"));

    assert_eq!(b.item(&id).unwrap().content_md, kept);
    assert_eq!(server_item(&sid)["contentMd"], kept.as_str());
    let doc = public_json(&format!("{}/items/{sid}.json", e.url));
    assert_eq!(doc["content_md"], kept.as_str());
    assert_eq!(doc["content_hash"], content_hash(&kept));
    assert_eq!(doc["changelog"][0]["note"], "note \u{e9}");
    let (s, feed) = public_get(&format!("{}/feed.xml", e.url));
    assert_eq!(s, 200);
    assert!(!feed.contains('\u{0}') && !feed.contains('\u{1b}'));

    // A pull brings the studio's copy back: unchanged, clean, no conflict.
    b.sync_now().unwrap();
    let it = b.item(&id).unwrap();
    assert_eq!(it.content_md, kept);
    assert!(!it.conflict && !it.dirty && !it.pending_sync, "{it:?}");

    // An edit typed in NFD saves as NFC, and pushes as NFC.
    b.save(&id, &format!("{t} cafe\u{301} again")).unwrap();
    b.sync_now().unwrap();
    assert_eq!(
        server_item(&sid)["contentMd"],
        format!("{t} caf\u{e9} again").as_str()
    );
    assert!(!b.item(&id).unwrap().conflict);
}

// ---------------------------------------------------------------- syndication
// --- syndication --- decision #98's gate: one client lists a copy of its
// post without spending a version, and a second client shows it from the
// imported item, with no fetch of the copy. Released in studio 0.67.0
// (contract 6.0.0: `getSyndication`, `putSyndication`); 0.67.1 carries the
// member on every imported reading row. Against a studio whose
// capabilities don't list `putSyndication` it says so and passes.

#[test]
#[ignore = "needs a local Worker (scripts/e2e-local.sh) with studio syndication (putSyndication); skips on an older studio"]
fn syndication_is_written_in_place_and_read_by_a_second_client() {
    e2e();
    let src_url = url_b();
    let src_api = Api::new(&src_url, cred_b());
    if !src_api.serves_syndication().unwrap() {
        eprintln!("skipped: this studio doesn't serve putSyndication yet");
        return;
    }
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let t = tag("synd");
    let (id, sid) = published(&source, Kind::Fragment, &format!("{t} v1"), None);
    let versions_before = src_api.item_versions(&sid).unwrap().len();
    let route = format!("/api/items/{sid}/syndication");

    // The first client: a copy listed, local first, then sent.
    let copy = syndication::SyndicationEntry::new("https://social.example.net/@burrow/111", 1);
    let kept = source
        .set_syndication(
            &id,
            &[
                copy.clone(),
                syndication::SyndicationEntry::new("http://plain.example.net/1", 1),
            ],
        )
        .unwrap();
    assert_eq!(kept, std::slice::from_ref(&copy), "https only");
    source.sync_now().unwrap();
    assert!(source.syndication_served());
    let (st, list) = owner_as(&cred_b(), "GET", &src_url, &route, None);
    assert_eq!(st, 200, "{list}");
    let ans = syndication::parse_answer(&list).unwrap();
    assert_eq!(ans.entries, std::slice::from_ref(&copy));
    // The PUT bumped the item's revision, and nothing else.
    let (_, item) = owner_as(
        &cred_b(),
        "GET",
        &src_url,
        &format!("/api/items/{sid}"),
        None,
    );
    assert_eq!(item["revision"].as_u64(), Some(ans.revision));
    assert_eq!(item["version"].as_u64(), Some(1), "no version spent");
    assert_eq!(src_api.item_versions(&sid).unwrap().len(), versions_before);
    assert_eq!(source.item(&id).unwrap().version, 1);
    assert!(!source.item(&id).unwrap().pending_sync);
    // The public item document carries it.
    let doc = public_json(&format!("{src_url}/items/{sid}.json"));
    assert_eq!(
        syndication::parse_member(doc.get("syndication")).unwrap(),
        std::slice::from_ref(&copy)
    );

    // The route refuses a non-https address (400) and an unpublished
    // version (409).
    let put = |entries: Value| {
        owner_as(
            &cred_b(),
            "PUT",
            &src_url,
            &route,
            Some(json!({"entries": entries, "expectedRevision": ans.revision})),
        )
        .0
    };
    assert_eq!(
        put(json!([{"url": "http://plain.example.net/1", "version": 1}])),
        400
    );
    assert_eq!(
        put(json!([{"url": "https://social.example.net/@b/2", "version": 9}])),
        409
    );

    // Burrow kept the revision the PUT answered: a later command on the
    // post goes through, and a fresh read agrees.
    source.pin(&id, 1).unwrap();
    assert_eq!(
        source.refresh_syndication(&id).unwrap(),
        std::slice::from_ref(&copy)
    );

    // The second client: subscribed, it holds the entry with the post.
    let sub = me.subscribe(&src_url, Some("Synd source")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&sid]);
    wait_until(
        "the entry on the imported row",
        Duration::from_secs(20),
        || {
            me.sync_now().unwrap();
            me.reading_syndication(&sub.id, &RemoteId::from(&sid)) == std::slice::from_ref(&copy)
        },
    );
    assert_eq!(reading_item(&me, &sid).unwrap().version, 1);
    // As served: the row's `syndication` on `GET /api/reading/imported`
    // (`ImportedReadingEntry`, studio 0.67.1) and on the `GET /api/reading`
    // entry's `imported` (`ReadingEntry`).
    let served = |v: &Value| syndication::parse_member(v.get("syndication"));
    let (st, page) = owner("GET", &e2e().url, "/api/reading/imported?limit=100", None);
    assert_eq!(st, 200, "{page}");
    let row = page["items"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["remoteId"] == sid.as_str()))
        .unwrap_or_else(|| panic!("the row on the first page: {page}"));
    assert_eq!(served(row).as_deref(), Some(std::slice::from_ref(&copy)));
    let (st, lens) = owner(
        "GET",
        &e2e().url,
        &format!("/api/reading?sub={}&limit=50", sub.id),
        None,
    );
    assert_eq!(st, 200, "{lens}");
    let entry = lens["items"]
        .as_array()
        .and_then(|es| {
            es.iter()
                .find(|x| x["imported"]["remoteId"] == sid.as_str())
        })
        .unwrap_or_else(|| panic!("the entry in the lens: {lens}"));
    assert_eq!(
        served(&entry["imported"]).as_deref(),
        Some(std::slice::from_ref(&copy))
    );

    // Removing it is in place too.
    source.set_syndication(&id, &[]).unwrap();
    source.sync_now().unwrap();
    let (_, list) = owner_as(&cred_b(), "GET", &src_url, &route, None);
    assert_eq!(syndication::parse_answer(&list).unwrap().entries, []);
    let (_, item) = owner_as(
        &cred_b(),
        "GET",
        &src_url,
        &format!("/api/items/{sid}"),
        None,
    );
    assert_eq!(item["version"].as_u64(), Some(1));
}

// ------------------------------------------------------------ shelf sync

/// The blyg's shelf as the owner API answers it (and what the contract
/// says it is).
fn server_shelf(base: &str) -> shelf::Remote {
    let (st, v) = owner("GET", base, "/api/shelf", None);
    assert_eq!(st, 200, "GET /api/shelf: {v}");
    shelf::parse(&v).unwrap_or_else(|| panic!("not a Shelf: {v}"))
}

/// Replace the blyg's shelf from "another client" (as Studio would).
fn put_server_shelf(base: &str, entries: &[shelf::Entry]) -> shelf::Remote {
    let rev = server_shelf(base).revision;
    let (st, v) = owner(
        "PUT",
        base,
        "/api/shelf",
        Some(shelf::put_body(entries, rev)),
    );
    assert_eq!(st, 200, "PUT /api/shelf: {v}");
    shelf::parse(&v).unwrap()
}

/// What tells a client the shelf moved: its `/changes` counter, or, on
/// studio 0.67+ (no `/changes`), the shelf's own revision (its `ETag`
/// moves with it, so the next conditional read is a 200).
fn shelf_counter(base: &str) -> u64 {
    let (st, v) = owner("GET", base, "/api/changes", None);
    if st == 404 {
        return server_shelf(base).revision;
    }
    assert_eq!(st, 200, "GET /api/changes: {v}");
    v["domains"]["shelf"]
        .as_u64()
        .unwrap_or_else(|| panic!("no shelf counter: {v}"))
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn the_shelf_round_trips_and_merges_with_the_blyg() {
    let e = e2e();
    // What the capabilities say, not the contract number.
    let (_, caps) = owner("GET", &e.url, "/api/capabilities", None);
    assert!(
        shelf::serves(&caps),
        "studio 0.61+ offers the shelf: {caps}"
    );
    put_server_shelf(&e.url, &[]);

    // A shelf made on this computer before it ever synced: the first sync
    // uploads it.
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let a = manual(d1.path());
    let t = tag("shelf");
    let (x, sx) = published(&a, Kind::Thread, &format!("{t} now page"), None);
    a.set_on_shelf(&x, true).unwrap();
    a.sync_now().unwrap();
    assert_eq!(server_shelf(&e.url).entries, [shelf::Entry::own(&sx)]);
    assert_eq!(a.shelf_state(), shelf::SyncState::Synced);

    // A draft too: the studio shelves drafts by their id.
    let d = a
        .create_draft(Kind::Fragment, &format!("{t} reading log"))
        .unwrap();
    a.set_on_shelf(&d, true).unwrap();
    assert_eq!(a.shelf_state(), shelf::SyncState::Waiting);
    a.sync_now().unwrap();
    let sd = sid_of(&a, &d);
    let after_put = server_shelf(&e.url);
    assert_eq!(
        after_put.entries,
        [shelf::Entry::own(&sx), shelf::Entry::own(&sd)]
    );

    // Another computer on the same blyg holds the same shelf, mapped to its
    // own copies of the posts.
    let b = manual(d2.path());
    b.sync_now().unwrap();
    let bx = b
        .items()
        .into_iter()
        .find(|i| i.server_id.as_ref().is_some_and(|s| s.0 == sx))
        .expect("b holds x")
        .local_id;
    let bd = b
        .items()
        .into_iter()
        .find(|i| i.server_id.as_ref().is_some_and(|s| s.0 == sd))
        .expect("b holds the draft")
        .local_id;
    assert_eq!(b.shelf(), [bx.clone(), bd.clone()]);
    assert_eq!(b.shelf_entries(), after_put.entries);

    // A stale revision is a 409 with the current list in it.
    let (st, v) = owner(
        "PUT",
        &e.url,
        "/api/shelf",
        Some(shelf::put_body(&[], after_put.revision - 1)),
    );
    assert_eq!(st, 409, "{v}");
    assert_eq!(v["code"], "revision-conflict");
    assert_eq!(shelf::conflict_current(&v).as_ref(), Some(&after_put));
    let api = Api::new(&e.url, e.cred.clone());
    assert_eq!(
        api.put_shelf(&[], after_put.revision - 1).unwrap(),
        blyg_core::api::shelf_api::PutShelf::Conflict
    );
    assert_eq!(server_shelf(&e.url), after_put, "nothing was stored");

    // Both sides change it at once: b moves the draft first; Studio (as
    // another client) adds a third post at the end. Neither is lost.
    let (_, sz) = published(&a, Kind::Fragment, &format!("{t} elsewhere"), None);
    let before = shelf_counter(&e.url);
    put_server_shelf(
        &e.url,
        &[
            shelf::Entry::own(&sx),
            shelf::Entry::own(&sd),
            shelf::Entry::own(&sz),
        ],
    );
    // The counter (or, without `/changes`, the revision) moved: that's
    // what makes a client read the shelf again.
    assert!(shelf_counter(&e.url) > before);
    b.move_on_shelf(&bd, 0).unwrap();
    b.sync_now().unwrap();
    assert_eq!(
        server_shelf(&e.url).entries,
        [
            shelf::Entry::own(&sd),
            shelf::Entry::own(&sx),
            shelf::Entry::own(&sz)
        ]
    );
    // a takes it up on its next pull: only because the counter moved.
    a.sync_now().unwrap();
    assert_eq!(a.shelf_entries(), server_shelf(&e.url).entries);
    assert_eq!(a.shelf()[0], d);

    // Taken off here: off there.
    a.set_on_shelf(&x, false).unwrap();
    a.sync_now().unwrap();
    assert_eq!(
        server_shelf(&e.url).entries,
        [shelf::Entry::own(&sd), shelf::Entry::own(&sz)]
    );
    b.sync_now().unwrap();
    assert_eq!(b.shelf().len(), 2, "the draft and the third post");
    assert_eq!(b.shelf()[0], bd);
    assert_eq!(b.shelf_entries(), server_shelf(&e.url).entries);

    // A computer that shelved a post before it ever synced: the first sync
    // takes the union, the blyg's order first.
    let d3 = tempfile::tempdir().unwrap();
    let c = manual(d3.path());
    let n = c
        .create_draft(Kind::Thread, &format!("{t} shelved offline"))
        .unwrap();
    c.set_on_shelf(&n, true).unwrap();
    c.sync_now().unwrap();
    let sn = sid_of(&c, &n);
    assert_eq!(
        server_shelf(&e.url).entries,
        [
            shelf::Entry::own(&sd),
            shelf::Entry::own(&sz),
            shelf::Entry::own(&sn)
        ]
    );
    assert_eq!(c.shelf().len(), 3);
    put_server_shelf(&e.url, &[]);
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn the_shelf_holds_others_posts_by_their_subscription() {
    let e = e2e();
    put_server_shelf(&e.url, &[]);
    let src_url = url_b();
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let me = manual(d1.path());
    let source = backend_at(d2.path(), &src_url, cred_b(), false);
    let t = tag("shelf-theirs");
    let (_, rid) = published(&source, Kind::Fragment, &format!("{t} worth keeping"), None);
    let sub = me.subscribe(&src_url, Some("Shelf source")).unwrap();
    let _unsub = Unsub(&me, sub.id.clone());
    sync_until_held(&me, &[&rid]);
    me.sync_now().unwrap();

    let theirs = shelf::Entry::new(&sub.id, &rid);
    me.set_entry_on_shelf(&theirs, true).unwrap();
    me.sync_now().unwrap();
    assert_eq!(server_shelf(&e.url).entries, std::slice::from_ref(&theirs));
    assert_eq!(me.shelf_entries(), std::slice::from_ref(&theirs));
    // Something the blyg can't resolve is dropped quietly by the blyg, and
    // here too once it answers.
    let ghost = shelf::Entry::new(&sub.id, "no-such-post");
    me.set_entry_on_shelf(&ghost, true).unwrap();
    me.sync_now().unwrap();
    assert_eq!(server_shelf(&e.url).entries, std::slice::from_ref(&theirs));
    assert_eq!(me.shelf_entries(), [theirs]);
    put_server_shelf(&e.url, &[]);
}

#[test]
#[ignore = "needs a local Worker: scripts/e2e-local.sh"]
fn an_older_studio_keeps_the_shelf_on_this_computer() {
    // A studio before 0.61 (started by scripts/e2e-local.sh when
    // BLYG_OLD_WORKER_DIR names one): no getShelf, so nothing is sent.
    let (Ok(url), Ok(token)) = (
        std::env::var("BLYG_E2E_URL_OLD"),
        std::env::var("BLYG_E2E_TOKEN_OLD"),
    ) else {
        eprintln!("skipped: set BLYG_OLD_WORKER_DIR for scripts/e2e-local.sh");
        return;
    };
    assert!(url.starts_with("http://127.0.0.1"));
    let cred = Credential::Token(token);
    let (_, caps) = owner_as(&cred, "GET", &url, "/api/capabilities", None);
    assert!(!shelf::serves(&caps), "an older studio: {caps}");
    let dir = tempfile::tempdir().unwrap();
    let old = backend_at(dir.path(), &url, cred.clone(), false);
    let t = tag("shelf-old");
    let (x, _) = published(&old, Kind::Thread, &format!("{t} kept here"), None);
    old.set_on_shelf(&x, true).unwrap();
    old.sync_now().unwrap();
    assert_eq!(old.shelf(), [x]);
    assert_eq!(old.shelf_state(), shelf::SyncState::Local);
    assert_eq!(
        old.sync_status(),
        SyncStatus::Synced,
        "nothing waits to be sent"
    );
    let (st, _) = owner_as(&cred, "GET", &url, "/api/shelf", None);
    assert_eq!(st, 404, "the route isn't there");
}
