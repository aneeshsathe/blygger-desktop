//! HIG plan 04, oracle O3 (notifications). The laws, for any history of
//! responses arriving, items read, the app coming to the front or going
//! behind, and the user opting in or out (HIG `notifications` › Best
//! practices, `managing-notifications`; the HIG plan's Decisions,
//! 2026-12-13: opt-in, timely items only, i.e. responses to your own
//! published posts, never while Burrow is in front):
//!
//! - **timely only:** a notification is posted only in the step a
//!   response to that item's *published* post arrives. The item and where
//!   its text comes from are the event's, read from the history, not what
//!   the policy says about itself; so a draft's or a private item's text
//!   can't go out;
//! - **never in front, never opted out;**
//! - **at most one live notification per item** (a tag posted again
//!   replaces, as GPUI's does; a new tag per response stacks);
//! - **liveness:** behind, opted in, a response to a published post of
//!   yours gives exactly one post. A policy that never posts fails;
//! - **badge** = the items notified and not yet read.
//!
//! Why it needs an oracle and not care: GPUI posts whatever it is handed,
//! even in front. Its macOS delegate answers
//! `userNotificationCenter:willPresentNotification:` with Banner | List
//! ("Posting is the application's decision; whether the app is focused is
//! its criterion to apply", gpui-pre-macos 0.3.6,
//! `system_notifications.rs`). So a call to `cx.show_system_notification`
//! per response, the shape the API invites, breaks the laws: [`Naive`] is
//! that call, and `the_ungated_gpui_call_breaks_the_laws` catches it.
//!
//! **What is enforced.** [`laws`] holds two policies:
//!
//! - [`Reference`], a model in this file: it proves the laws can all hold
//!   at once and that the harness bites (`the_reference_policy_keeps_every_law`);
//! - [`Real`], Burrow's own `blyg_core::notify::decide` (04:T5), through
//!   the same proptest (`the_real_policy_keeps_every_law`) and the
//!   liveness test (`the_real_policy_notifies_behind_and_only_then`).
//! - The scan, active today: product code reaches the OS's notifications
//!   (`show_system_notification`, `dismiss_system_notification`,
//!   `on_system_notification_response`, a Dock badge's `setBadgeLabel`)
//!   only from a reviewed sink file (`sink` lines of
//!   `tests/fixtures/hig-notifications-baseline.txt`) that calls
//!   `notify::decide(`; and once `blyg-core/src/notify.rs` exists, this
//!   file must call `blyg_core::notify::decide(` in code (it does, in
//!   [`Real`]). blyg-app's one sink, `notify_sink.rs`, is listed.
//!
//! Not covered: the wording, the permission prompt's timing (at the
//! Settings toggle, per the Decisions), what a click opens (O2's routes),
//! and the Windows sink (toasts and the taskbar overlay obey the same
//! `Policy`; their wiring is 04:T5w).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use proptest::prelude::*;

const BASELINE: &str = include_str!("../fixtures/hig-notifications-baseline.txt");
const BASELINE_PATH: &str = "crates/blyg-core/tests/fixtures/hig-notifications-baseline.txt";

type Item = u8;

/// What a response is to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Of {
    /// A published post of yours: the one thing that notifies.
    Published,
    Draft,
    Private,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Event {
    /// A response to `item` arrived (from a sync).
    Response { item: Item, of: Of },
    /// The user read `item`'s responses in Burrow.
    Read(Item),
    /// Burrow became the active app (`true`) or went behind.
    Active(bool),
    /// The Settings toggle: notifications on or off.
    OptIn(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Effect {
    /// Post (or replace, under the same tag) a notification about `item`.
    /// Its text is the event's: [`laws`] checks it is a published post's.
    Post {
        tag: String,
        item: Item,
    },
    Dismiss {
        tag: String,
    },
    /// Set the Dock badge (0 clears it).
    Badge(u32),
}

/// What decides: one step per event, effects out.
trait Policy {
    fn decide(&mut self, e: &Event) -> Vec<Effect>;
}

/// Replay `history` through `p`, checking every law after each step. Burrow
/// starts in front, opted out (the Decisions: opt-in), badge clear.
fn laws(p: &mut dyn Policy, history: &[Event]) -> Result<(), String> {
    let mut active = true;
    let mut opted_in = false;
    let mut live: BTreeMap<String, Item> = BTreeMap::new();
    let mut unseen: BTreeSet<Item> = BTreeSet::new();
    let mut badge = 0u32;
    for (n, e) in history.iter().enumerate() {
        match e {
            Event::Active(a) => active = *a,
            Event::OptIn(o) => opted_in = *o,
            Event::Read(item) => {
                unseen.remove(item);
            }
            Event::Response { .. } => {}
        }
        let at = |what: String| format!("step {n} ({e:?}): {what}\nhistory: {history:?}");
        // The one item this step may notify about: a published post's
        // response, read from the history.
        let timely = match e {
            Event::Response {
                item,
                of: Of::Published,
            } => Some(*item),
            _ => None,
        };
        let mut posts = 0;
        for fx in p.decide(e) {
            match fx {
                Effect::Post { tag, item } => {
                    posts += 1;
                    if timely != Some(item) {
                        return Err(at(format!(
                            "posted `{tag}` about item {item} in a step that isn't a response \
                             to its published post: its text would come from somewhere else"
                        )));
                    }
                    if active {
                        return Err(at(format!("posted `{tag}` while Burrow is the active app")));
                    }
                    if !opted_in {
                        return Err(at(format!("posted `{tag}` while opted out")));
                    }
                    live.insert(tag, item);
                    unseen.insert(item);
                }
                Effect::Dismiss { tag } => {
                    live.remove(&tag);
                }
                Effect::Badge(b) => badge = b,
            }
        }
        if timely.is_some() && !active && opted_in && posts != 1 {
            return Err(at(format!(
                "behind and opted in, a response to a published post gave {posts} posts, not 1"
            )));
        }
        let mut per_item: BTreeMap<Item, Vec<&str>> = BTreeMap::new();
        for (tag, item) in &live {
            per_item.entry(*item).or_default().push(tag);
        }
        if let Some((item, tags)) = per_item.iter().find(|(_, t)| t.len() > 1) {
            return Err(at(format!(
                "{} live notifications for item {item}: {tags:?}",
                tags.len()
            )));
        }
        if badge as usize != unseen.len() {
            return Err(at(format!(
                "the badge reads {badge}, and {} item(s) were notified and not read",
                unseen.len()
            )));
        }
    }
    Ok(())
}

/// `cx.show_system_notification` per response, as the GPUI API invites:
/// a tag per response, no gate, the badge counting responses.
#[derive(Default)]
struct Naive {
    n: u32,
}

impl Policy for Naive {
    fn decide(&mut self, e: &Event) -> Vec<Effect> {
        match e {
            Event::Response { item, .. } => {
                self.n += 1;
                vec![
                    Effect::Post {
                        tag: format!("response-{}", self.n),
                        item: *item,
                    },
                    Effect::Badge(self.n),
                ]
            }
            _ => vec![],
        }
    }
}

/// A model of what `notify::decide` should do: one tag per item, posting
/// only when behind, opted in and published; a read dismisses and clears.
#[derive(Default)]
struct Reference {
    active: bool,
    opted_in: bool,
    unseen: BTreeSet<Item>,
}

impl Reference {
    fn new() -> Self {
        Reference {
            active: true,
            ..Default::default()
        }
    }
}

fn tag_of(item: Item) -> String {
    format!("item-{item}")
}

impl Policy for Reference {
    fn decide(&mut self, e: &Event) -> Vec<Effect> {
        match e {
            Event::Active(a) => {
                self.active = *a;
                vec![]
            }
            Event::OptIn(o) => {
                self.opted_in = *o;
                vec![]
            }
            Event::Response { item, of } => {
                if self.active || !self.opted_in || *of != Of::Published {
                    return vec![];
                }
                self.unseen.insert(*item);
                vec![
                    Effect::Post {
                        tag: tag_of(*item),
                        item: *item,
                    },
                    Effect::Badge(self.unseen.len() as u32),
                ]
            }
            Event::Read(item) => {
                if !self.unseen.remove(item) {
                    return vec![];
                }
                vec![
                    Effect::Dismiss { tag: tag_of(*item) },
                    Effect::Badge(self.unseen.len() as u32),
                ]
            }
        }
    }
}

/// 04:T5's policy, `blyg_core::notify::decide`, held to the same laws: the
/// oracle's events become the policy's, and its effects the oracle's. An
/// edition's post (no item) comes back as item 255, which no step here is
/// a response to, so the laws would catch one posted in a response's step.
struct Real(blyg_core::notify::State);

impl Real {
    fn new() -> Self {
        Real(blyg_core::notify::State::new())
    }
}

impl Policy for Real {
    fn decide(&mut self, e: &Event) -> Vec<Effect> {
        use blyg_core::notify as n;
        let e = match e {
            Event::Response { item, of } => n::Event::Response {
                item: item.to_string(),
                of: match of {
                    Of::Published => n::Of::Published,
                    Of::Draft => n::Of::Draft,
                    Of::Private => n::Of::Private,
                },
                title: format!("post {item}"),
                who: "someone".into(),
            },
            Event::Read(item) => n::Event::Read(item.to_string()),
            Event::Active(a) => n::Event::Active(*a),
            Event::OptIn(o) => n::Event::OptIn(*o),
        };
        blyg_core::notify::decide(&mut self.0, &e)
            .into_iter()
            .map(|fx| match fx {
                n::Effect::Post { tag, target, .. } => Effect::Post {
                    tag,
                    item: match target {
                        n::Target::Item(i) => i.parse().unwrap_or(Item::MAX),
                        n::Target::Reading => Item::MAX,
                    },
                },
                n::Effect::Dismiss { tag } => Effect::Dismiss { tag },
                n::Effect::Badge(b) => Effect::Badge(b),
            })
            .collect()
    }
}

fn event() -> impl Strategy<Value = Event> {
    let of = prop_oneof![Just(Of::Published), Just(Of::Draft), Just(Of::Private)];
    prop_oneof![
        4 => (0u8..4, of).prop_map(|(item, of)| Event::Response { item, of }),
        2 => (0u8..4).prop_map(Event::Read),
        1 => any::<bool>().prop_map(Event::Active),
        1 => any::<bool>().prop_map(Event::OptIn),
    ]
}

proptest! {
    #[test]
    fn the_reference_policy_keeps_every_law(history in prop::collection::vec(event(), 0..40)) {
        let r = laws(&mut Reference::new(), &history);
        prop_assert!(r.is_ok(), "{}", r.unwrap_err());
    }
}

proptest! {
    /// 04:T5: Burrow's own policy keeps every law, over any history.
    #[test]
    fn the_real_policy_keeps_every_law(history in prop::collection::vec(event(), 0..40)) {
        let r = laws(&mut Real::new(), &history);
        prop_assert!(r.is_ok(), "{}", r.unwrap_err());
    }
}

/// Liveness for the real policy: behind and opted in, a response to a
/// published post notifies, once; in front, opted out or a draft, nothing.
#[test]
fn the_real_policy_notifies_behind_and_only_then() {
    let behind = behind_then(&[response(1, Of::Published), response(1, Of::Published)]);
    assert_eq!(laws(&mut Real::new(), &behind), Ok(()));
    let mut real = Real::new();
    for e in &BEHIND {
        real.decide(e);
    }
    let fx = real.decide(&response(1, Of::Published));
    assert!(
        matches!(&fx[..], [Effect::Post { item: 1, .. }, Effect::Badge(1)]),
        "{fx:?}"
    );
    for h in [
        vec![response(4, Of::Published)],
        vec![Event::Active(false), response(4, Of::Published)],
        behind_then(&[response(4, Of::Draft)]),
    ] {
        let mut real = Real::new();
        let posts: usize = h.iter().map(|e| real.decide(e).len()).sum();
        assert_eq!(posts, 0, "{h:?}");
    }
}

const BEHIND: [Event; 2] = [Event::OptIn(true), Event::Active(false)];

fn response(item: Item, of: Of) -> Event {
    Event::Response { item, of }
}

fn behind_then(events: &[Event]) -> Vec<Event> {
    BEHIND
        .iter()
        .cloned()
        .chain(events.iter().cloned())
        .collect()
}

/// The real instance: GPUI presents whatever is posted, in front or not,
/// and each new tag stacks. Posting per response breaks the laws.
#[test]
fn the_ungated_gpui_call_breaks_the_laws() {
    // In front: the first response notifies anyway.
    let err = laws(&mut Naive::default(), &[response(1, Of::Published)]).unwrap_err();
    assert!(err.contains("while Burrow is the active app"), "{err}");

    // Behind and opted in: two responses to one post stack.
    let twice = behind_then(&[response(1, Of::Published), response(1, Of::Published)]);
    let err = laws(&mut Naive::default(), &twice).unwrap_err();
    assert!(err.contains("2 live notifications for item 1"), "{err}");

    // A response to a private post carries its text out.
    let private = behind_then(&[response(2, Of::Private)]);
    let err = laws(&mut Naive::default(), &private).unwrap_err();
    assert!(
        err.contains("isn't a response to its published post"),
        "{err}"
    );

    // And the reference model keeps all three.
    for h in [&twice[..], &private[..]] {
        assert_eq!(laws(&mut Reference::new(), h), Ok(()));
    }
}

/// A policy that does nothing keeps every safety law, and fails liveness.
#[test]
fn a_policy_that_never_posts_is_caught() {
    struct Silent;
    impl Policy for Silent {
        fn decide(&mut self, _: &Event) -> Vec<Effect> {
            vec![]
        }
    }
    let err = laws(&mut Silent, &behind_then(&[response(4, Of::Published)])).unwrap_err();
    assert!(err.contains("gave 0 posts, not 1"), "{err}");
    // In front, opted out, or a draft: silence is right.
    for h in [
        vec![response(4, Of::Published)],
        vec![Event::Active(false), response(4, Of::Published)],
        behind_then(&[response(4, Of::Draft)]),
    ] {
        assert_eq!(laws(&mut Silent, &h), Ok(()));
    }
}

/// A post that names an item other than the one a response arrived for,
/// or that comes on a read, is not timely.
#[test]
fn a_post_off_its_response_is_caught() {
    struct Elsewhere;
    impl Policy for Elsewhere {
        fn decide(&mut self, e: &Event) -> Vec<Effect> {
            match e {
                Event::Response { item, .. } => vec![
                    Effect::Post {
                        tag: tag_of(item + 1),
                        item: item + 1,
                    },
                    Effect::Badge(1),
                ],
                _ => vec![],
            }
        }
    }
    let err = laws(&mut Elsewhere, &behind_then(&[response(1, Of::Published)])).unwrap_err();
    assert!(err.contains("about item 2"), "{err}");

    struct OnRead;
    impl Policy for OnRead {
        fn decide(&mut self, e: &Event) -> Vec<Effect> {
            match e {
                Event::Read(item) => vec![Effect::Post {
                    tag: tag_of(*item),
                    item: *item,
                }],
                _ => vec![],
            }
        }
    }
    let err = laws(&mut OnRead, &behind_then(&[Event::Read(3)])).unwrap_err();
    assert!(
        err.contains("isn't a response to its published post"),
        "{err}"
    );
}

#[test]
fn a_badge_left_behind_is_caught() {
    // Dismisses on read but forgets the badge.
    struct NoBadge(Reference);
    impl Policy for NoBadge {
        fn decide(&mut self, e: &Event) -> Vec<Effect> {
            self.0
                .decide(e)
                .into_iter()
                .filter(|f| !matches!(f, Effect::Badge(_)))
                .collect()
        }
    }
    let err = laws(
        &mut NoBadge(Reference::new()),
        &behind_then(&[response(3, Of::Published)]),
    )
    .unwrap_err();
    assert!(err.contains("the badge reads 0"), "{err}");
}

// ==== SCAN ====

/// The calls that reach the OS's notifications.
const SINK_CALLS: &[&str] = &[
    "show_system_notification(",
    "dismiss_system_notification(",
    "on_system_notification_response(",
    "setBadgeLabel",
];

/// Where `notify::decide` is to live (a pure step in blyg-core).
const POLICY_FILES: &[&str] = &["blyg-core/src/notify.rs", "blyg-core/src/notify/mod.rs"];

/// This file, read for the wiring 04:T5 adds.
const THIS_FILE: &str = include_str!("hig_notifications.rs");

/// The call that wires the real policy in. Split here so that this file
/// holds it only once 04:T5 writes it.
const DRIVES_POLICY: &str = concat!("blyg_core::notify::", "decide(");

#[derive(Debug, Clone, PartialEq, Eq)]
struct Finding {
    id: String,
    why: String,
}

/// `text` with `//` comments cut.
fn code(text: &str) -> String {
    text.lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `files`: product sources by path under `crates/`; `harness`: this
/// file's text.
fn scan(files: &BTreeMap<String, String>, harness: &str) -> Vec<Finding> {
    let mut out = Vec::new();
    let policy = POLICY_FILES.iter().find(|p| files.contains_key(**p));
    if let Some(p) = policy
        && !code(harness).contains(DRIVES_POLICY)
    {
        out.push(Finding {
            id: "undriven notify::decide".into(),
            why: format!(
                "crates/{p} exists, and tests/it/hig_notifications.rs doesn't call \
                 `{DRIVES_POLICY}`: the laws still hold only the model in this file. \
                 Wrap the real policy in a `Policy` and drive it through \
                 `the_reference_policy_keeps_every_law`'s proptest and the liveness test."
            ),
        });
    }
    for (path, text) in files {
        let text = code(text);
        let calls: Vec<&str> = SINK_CALLS
            .iter()
            .copied()
            .filter(|c| text.contains(c))
            .collect();
        if calls.is_empty() {
            continue;
        }
        out.push(Finding {
            id: format!("sink {path}"),
            why: format!(
                "crates/{path} reaches the OS's notifications ({}). GPUI shows what it is \
                 handed even while Burrow is in front, so every post must come from \
                 `notify::decide`'s effects: keep these calls in the one sink file, and \
                 list it as `sink {path} | <why>` in {BASELINE_PATH} after review.",
                calls.join(" ")
            ),
        });
        if policy.is_none() || !text.contains("notify::decide(") {
            out.push(Finding {
                id: format!("ungated {path}"),
                why: format!(
                    "crates/{path} posts notifications without calling `notify::decide(`: the \
                     shape GPUI invites, and the one that notifies in front and stacks."
                ),
            });
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

fn crates_dir() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

fn is_test_file(rel: &str) -> bool {
    rel.ends_with("_tests.rs") || rel.ends_with("/tests.rs") || rel.contains("/tests/")
}

fn product_files(dir: &Path, out: &mut BTreeMap<String, String>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            product_files(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs") {
            let rel = p.strip_prefix(crates_dir()).unwrap();
            let rel = rel.to_string_lossy().replace('\\', "/");
            if !is_test_file(&rel) {
                out.insert(rel, std::fs::read_to_string(&p).unwrap());
            }
        }
    }
}

/// `<finding id> | <reason>` lines.
fn parse_baseline(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (id, reason) = line
            .split_once(" | ")
            .unwrap_or_else(|| panic!("{BASELINE_PATH} line {}: no ` | <reason>`", n + 1));
        assert!(!reason.trim().is_empty(), "line {}: empty reason", n + 1);
        out.insert(id.trim().to_string(), reason.trim().to_string());
    }
    out
}

/// Only `sink` lines may be listed: an ungated post or an undriven policy
/// can't be excused.
fn against_baseline(found: &[Finding], baseline: &BTreeMap<String, String>) -> Vec<String> {
    let ids: BTreeSet<&str> = found.iter().map(|f| f.id.as_str()).collect();
    let mut bad: Vec<String> = found
        .iter()
        .filter(|f| !f.id.starts_with("sink ") || !baseline.contains_key(&f.id))
        .map(|f| format!("[{}] {}", f.id, f.why))
        .collect();
    for id in baseline.keys() {
        if !id.starts_with("sink ") {
            bad.push(format!(
                "{BASELINE_PATH} lists `{id}`: only `sink <path>` lines can be listed."
            ));
        } else if !ids.contains(id.as_str()) {
            bad.push(format!(
                "{BASELINE_PATH} lists `{id}`, and that file no longer reaches the OS's \
                 notifications. Delete the line."
            ));
        }
    }
    bad
}

#[test]
fn notifications_reach_the_os_only_through_the_policy() {
    let mut files = BTreeMap::new();
    for member in ["blyg-app", "blyg-core"] {
        product_files(&crates_dir().join(member).join("src"), &mut files);
    }
    let bad = against_baseline(&scan(&files, THIS_FILE), &parse_baseline(BASELINE));
    assert!(
        bad.is_empty(),
        "tests/it/hig_notifications.rs (HIG 04 O3) found {} problem(s):\n\n{}\n",
        bad.len(),
        bad.join("\n\n")
    );
}

#[test]
fn an_ungated_post_is_caught_and_a_listed_sink_passes() {
    let sink = "use crate::notify;\nfn post(cx: &App) {\n    for fx in notify::decide(s, e) {}\n    cx.show_system_notification(n);\n}\n";
    let ungated =
        "use blyg_core::notify;\nfn on_sync(cx: &App) {\n    cx.show_system_notification(n);\n}\n";
    let policy = "pub fn decide(state: &mut State, e: Event) -> Vec<Effect> { vec![] }\n";
    let driven = &format!("let mut p = Wrap(|e| {DRIVES_POLICY}&mut s, e));\n");
    let undriven = &format!("// {DRIVES_POLICY} comes in 04:T5\n");

    // The call GPUI invites, with no policy (a `use` line doesn't gate it).
    let files = BTreeMap::from([("blyg-app/src/app/sync.rs".to_string(), ungated.to_string())]);
    let ids: Vec<String> = scan(&files, undriven).into_iter().map(|f| f.id).collect();
    assert_eq!(
        ids,
        [
            "sink blyg-app/src/app/sync.rs",
            "ungated blyg-app/src/app/sync.rs"
        ]
    );
    // Listing an ungated sink doesn't excuse it.
    let baseline = parse_baseline(
        "sink blyg-app/src/app/sync.rs | reviewed\nungated blyg-app/src/app/sync.rs | no\n",
    );
    assert_eq!(
        against_baseline(&scan(&files, undriven), &baseline).len(),
        2
    );

    // The policy lands: the harness must drive it (a comment doesn't).
    let files = BTreeMap::from([
        ("blyg-core/src/notify.rs".to_string(), policy.to_string()),
        ("blyg-app/src/notify_sink.rs".to_string(), sink.to_string()),
    ]);
    let ids: Vec<String> = scan(&files, undriven).into_iter().map(|f| f.id).collect();
    assert_eq!(
        ids,
        [
            "sink blyg-app/src/notify_sink.rs",
            "undriven notify::decide"
        ]
    );
    // Driven, with its one sink listed: passes.
    let baseline =
        parse_baseline("sink blyg-app/src/notify_sink.rs | applies notify::decide's effects\n");
    assert_eq!(
        against_baseline(&scan(&files, driven), &baseline),
        Vec::<String>::new()
    );
    // Unlisted, the sink is reported; and a comment is not a call.
    assert_eq!(
        against_baseline(&scan(&files, driven), &BTreeMap::new()).len(),
        1
    );
    let comment = BTreeMap::from([(
        "blyg-app/src/x.rs".to_string(),
        "// cx.show_system_notification(n) comes in 04:T5\n".to_string(),
    )]);
    assert_eq!(scan(&comment, undriven), vec![]);
}
