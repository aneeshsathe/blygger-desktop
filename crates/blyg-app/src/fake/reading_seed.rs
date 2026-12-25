//! Sample reading data for `FakeBackend`: subscriptions, a reading list with
//! edited, unread and withdrawn posts, public changelogs with pins, mentions
//! and the blyg's site settings. All invented; every origin is under
//! `blyg.example.com` / `example.com`.

use std::collections::HashMap;

use blyg_core::*;
use chrono::{DateTime, Duration, Utc};

pub const RUE: &str = "https://rue.blyg.example.com/";
pub const ADA: &str = "https://ada.blyg.example.com/";
pub const LIN: &str = "https://lin.blyg.example.com/";
pub const OMAR: &str = "https://omar.example.com/";

/// Remote ids of the sample posts (26-char, base32-looking, invented).
/// --- own posts --- your published "Notes on The Field Guide to Small
/// Gardens" (the Posts seed's `01J9K7T`), as a reading row's remote id.
#[cfg(test)]
pub const OWN_GARDENS: &str = "01J9K7TABCDEFGHJKMNPQRS";
/// Your "On friction": v2 pinned, v3 current.
#[cfg(test)]
pub const OWN_FRICTION: &str = "01J9M2AABCDEFGHJKMNPQRS";
pub const RUE_TRUST: &str = "01k2rve0trvst0000000000001";
pub const ADA_FINISHED: &str = "01k2ada0f1n1shed0000000001";
pub const LIN_GARDENS: &str = "01k211n0gardens00000000001";
pub const OMAR_YEAR: &str = "01k20mar0year0000000000001";
pub const ADA_GONE: &str = "01k2ada0g0ne00000000000001";
pub const RUE_KEPT: &str = "01k2rve0kept00000000000001";
pub const ADA_TIDES: &str = "01k2ada0t1des0000000000001";
// --- stream --- posts that stub, fork and quote each other (issue #1).
/// Ada's reply to Lin's bench note: a stub thread that quotes it.
pub const ADA_REPLY: &str = "01k2ada0rep1y0000000000001";
/// Lin's thread forked from Ada's pinned first draft of the tides post.
pub const LIN_FORK: &str = "01k211n0f0rk00000000000001";
/// The sentence of Lin's fork that Lin's blyg marks as generated.
pub const LIN_FORK_GENERATED: &str =
    "And yet we plan the day around them, as if the moon owed us something.";
/// A fragment of Lin's with emphasis, code and a bare link.
/// --- studio 0.71 --- the web page Lin's generated sentence read.
pub const TIDE_PAGE: &str = "https://tides.example.org/harbour";
pub const LIN_BENCH: &str = "01k211n0bench0000000000001";
pub const LIN_REREAD: &str = "01k211n0reread000000000001";
/// A blyg nobody here follows, and the post of Kit's that Lin's fork quotes:
/// opening it fetches it "publicly" (`Backend::public_item`).
pub const KIT: &str = "https://kit.blyg.example.net/";
pub const KIT_TIDES: &str = "01k2k1t0t1des0000000000001";
// --- catch up --- a four-deep quote chain, A <- B <- C <- D (D quotes C
// quotes B quotes A), and Lin's side reply to B.
pub const TALK_A: &str = "01k2rve0c0nv0a000000000001";
pub const TALK_B: &str = "01k2ada0c0nv0b000000000001";
pub const TALK_C: &str = "01k211n0c0nv0c000000000001";
pub const TALK_D: &str = "01k2rve0c0nv0d000000000001";
pub const TALK_SIDE: &str = "01k211n0c0nv0s000000000001";
// --- reader folders ---
pub const FOLDER_FRIENDS: &str = "fld-friends";
pub const FOLDER_GARDENS: &str = "fld-gardens";
// --- hoppers ---
pub const HOPPER_SLOW: &str = "hop-slow-media";
pub const HOPPER_GARDENS: &str = "hop-garden-reading";
/// Your "Notes on The Field Guide to Small Gardens" as the blyg names it.
pub const OWN_GARDENS_SERVER: &str = "01J9K7TABCDEFGHJKMNPQRS";

/// Lin's thread as Lin's blyg published it: the quote of Ada's post baked in
/// as a transclusion snapshot, and an image with a relative (origin-relative)
/// URL. Its `content_md` keeps the directive, as the protocol does.
pub const LIN_GARDENS_HTML: &str = "<p>Gardens, not streams</p>
<p>A note on how I write in public: slowly, in beds that get turned over each season.</p>
<blockquote class=\"blyg-transclusion\" data-blyg-id=\"01k2ada0t1des0000000000001\" data-blyg-version=\"2\" data-blyg-origin=\"https://ada.blyg.example.com/\">
<p>Tide tables are a kind of promise the sea never signed.</p>
</blockquote>
<p><img src=\"media/raised-beds.jpg\" alt=\"Raised beds in October\"></p>
<h2>Pruning</h2>
<p>Cutting back is how a garden keeps its shape.</p>
";

pub struct Seed {
    pub reading: Vec<ReadingItem>,
    pub subs: Vec<Subscription>,
    /// (sub id, remote id) → public changelog, oldest first.
    pub changelogs: HashMap<(SubId, RemoteId), Vec<RemoteVersion>>,
    /// (sub id, remote id, version) → pinned version document.
    pub pins: HashMap<(SubId, RemoteId, u32), PinnedVersion>,
    pub mentions: Vec<Mention>,
    pub settings: Settings,
    /// Own posts: local id → per-version text (the fake's private history).
    pub own_texts: HashMap<(LocalId, u32), String>,
    /// Own posts: local id → versions with notes and pins.
    pub own_versions: HashMap<LocalId, Vec<Version>>,
    // --- quote targets --- public posts of blygs nobody here follows.
    pub public: Vec<PublicItem>,
    pub public_pins: Vec<PinnedVersion>,
    // --- reader folders --- local folders of subscriptions.
    pub folders: Vec<Folder>,
    /// Subscription id → folder id.
    pub filed: HashMap<SubId, String>,
    // --- hoppers --- the blyg's hoppers, and who's in them
    // (hopper id, subscription id or `~own`, remote id).
    pub hoppers: Vec<Hopper>,
    pub hopper_items: Vec<(String, SubId, RemoteId)>,
}

fn sub(
    id: &str,
    kind: SubscriptionKind,
    origin: &str,
    title: &str,
    blogroll: bool,
) -> Subscription {
    Subscription {
        id: id.into(),
        kind,
        origin: origin.into(),
        feed_url: match kind {
            SubscriptionKind::Blyg => format!("{origin}feed.json"),
            SubscriptionKind::Rss => format!("{origin}feed.xml"),
        },
        title: title.into(),
        status: "active".into(),
        in_blogroll: blogroll,
        title_follows_source: true,
        poll: Default::default(),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "one argument per field it fills; a struct would only rename them"
)]
fn post(
    sub: &Subscription,
    remote_id: &str,
    kind: Kind,
    version: u32,
    read: Option<u32>,
    observed: DateTime<Utc>,
    author: &str,
    content: &str,
) -> ReadingItem {
    ReadingItem {
        subscription_id: sub.id.clone(),
        remote_id: remote_id.into(),
        subscription_title: sub.title.clone(),
        origin: sub.origin.clone(),
        kind,
        state: "current".into(),
        version,
        created: Some(observed.to_rfc3339()),
        updated: Some(observed.to_rfc3339()),
        observed_at: observed.to_rfc3339(),
        content_md: content.into(),
        // What the author's blyg would have published (tests and the demo
        // override it where it matters).
        content_html: blyg_render::render_markdown(content),
        author: Some(Author {
            name: Some(author.into()),
            extra: Default::default(),
            url: Some(sub.origin.clone()),
        }),
        page: Some(format!(
            "{}/{remote_id}",
            if kind == Kind::Thread { "t" } else { "f" }
        )),
        thumb: None,
        hoppers: vec![],
        pinned_version_retained: None,
        read_version: read,
        stub_of: None,
        forked_from: None,
        transclusions: vec![],
        lineage_known: false,
        source_url: None,
        generated: None,
        background: None,
    }
}

/// The post `id` as its blyg serves it: its quotes baked into the HTML from
/// the posts they name (a blyg never serves `![[id]]` as text; the Reader
/// shows the HTML as served).
fn bake_quotes(reading: &mut [ReadingItem], id: &str) {
    let Some(at) = reading.iter().position(|r| r.remote_id == id) else {
        return;
    };
    let held = Held(reading.to_vec(), reading[at].transclusions.clone());
    let r = &mut reading[at];
    let mount = r.origin.trim_end_matches('/').to_string();
    let opts = blyg_render::RenderOpts {
        data_line: false,
        provenance: true,
        mount,
        self_id: Some(id.to_string()),
    };
    let kind = match r.kind {
        Kind::Fragment => blyg_render::Kind::Fragment,
        Kind::Thread => blyg_render::Kind::Thread,
    };
    r.content_html = blyg_render::render_preview(&r.content_md, kind, &held, &opts).html;
}

/// The sample reading as a quote resolver (`bake_quotes`): sample HTML is
/// ours, so it goes in as written. A post not held here resolves to the
/// citation the quoting post froze (its `transclusions`), as the quoting
/// blyg baked it.
struct Held(Vec<ReadingItem>, Vec<TransclusionRef>);

impl blyg_render::Resolver for Held {
    fn resolve(&self, id: &str) -> blyg_render::Resolution {
        let Some(r) = self.0.iter().find(|r| r.remote_id == id) else {
            let cited = self.1.iter().find(|t| t.id == id).and_then(|t| {
                let c = t.cited.as_ref()?;
                Some(blyg_render::Found {
                    origin: t.origin.clone(),
                    id: id.to_string(),
                    version: t.version.unwrap_or(1),
                    kind: blyg_render::ItemKind::Fragment,
                    content_html: blyg_render::render_markdown(c.excerpt.as_deref()?),
                    author: c.source.clone(),
                    page: None,
                })
            });
            return cited.map_or(
                blyg_render::Resolution::NotFound,
                blyg_render::Resolution::Found,
            );
        };
        blyg_render::Resolution::Found(blyg_render::Found {
            origin: Some(r.origin.clone()),
            id: id.to_string(),
            version: r.version,
            kind: match r.kind {
                Kind::Fragment => blyg_render::ItemKind::Fragment,
                Kind::Thread => blyg_render::ItemKind::Thread,
            },
            content_html: r.content_html.clone(),
            author: r.author.as_ref().and_then(|a| a.name.clone()),
            page: r.page.clone(),
        })
    }
}

fn rv(
    version: u32,
    at: DateTime<Utc>,
    note: Option<&str>,
    pinned: bool,
    current: bool,
) -> RemoteVersion {
    RemoteVersion {
        version,
        at: at.to_rfc3339(),
        note: note.map(str::to_string),
        pinned,
        current,
        media: vec![],
        lineage: Default::default(),
    }
}

fn pin(origin: &str, id: &str, version: u32, at: DateTime<Utc>, text: &str) -> PinnedVersion {
    PinnedVersion {
        version,
        at: at.to_rfc3339(),
        note: None,
        content_md: text.into(),
        content_html: blyg_render::render_markdown(text),
        content_hash: content_hash(text),
        origin: origin.into(),
        id: id.into(),
        author: None,
        hash_mismatch: false,
    }
}

pub fn seed(now: DateTime<Utc>) -> Seed {
    let h = Duration::hours;
    let d = Duration::days;
    let rue = sub("sub-rue", SubscriptionKind::Blyg, RUE, "Rue", true);
    let ada = sub("sub-ada", SubscriptionKind::Blyg, ADA, "Ada", true);
    let lin = sub("sub-lin", SubscriptionKind::Blyg, LIN, "Lin", false);
    let omar = sub(
        "sub-omar",
        SubscriptionKind::Rss,
        OMAR,
        "Omar's notes",
        false,
    );

    let trust_now = "A hyperlink is a small unit of trust, lent from one writer to another. Spend it carefully.";
    let mut reading = vec![
        post(
            &ada,
            ADA_FINISHED,
            Kind::Fragment,
            1,
            None,
            now - h(1),
            "Ada",
            "Lately I have been thinking about media that is finished: a record, a printed book, a letter. Nothing arrives to amend it.",
        ),
        post(
            &omar,
            OMAR_YEAR,
            Kind::Thread,
            1,
            Some(1),
            now - h(3),
            "Omar",
            "The consulting year in review\n\nFewer clients, longer projects, and a garden that finally got the attention it wanted.",
        ),
        // Read at v3 (pinned), now v5: a real diff is allowed.
        post(
            &rue,
            RUE_TRUST,
            Kind::Fragment,
            5,
            Some(3),
            now - h(5),
            "Rue",
            trust_now,
        ),
        // Read at v2 (not pinned), now v4: notes only, never a diff.
        post(
            &lin,
            LIN_GARDENS,
            Kind::Thread,
            4,
            Some(2),
            now - d(1),
            "Lin",
            "Gardens, not streams\n\nA note on how I write in public: slowly, in beds that get turned over each season.\n\n![[01k2ada0t1des0000000000001]]\n\n![Raised beds in October](media/raised-beds.jpg)\n\n## Pruning\n\nCutting back is how a garden keeps its shape.",
        ),
        post(
            &ada,
            ADA_TIDES,
            Kind::Fragment,
            2,
            Some(2),
            now - d(3),
            "Ada",
            "Tide tables are a kind of promise the sea never signed.",
        ),
    ];
    for r in reading.iter_mut() {
        // Issue #6: the whole list was imported ten minutes ago (a fresh
        // subscription), but each post keeps its own dates; the edited ones
        // were published well before their last edit.
        let published = match r.remote_id.as_str() {
            RUE_TRUST => Some(now - d(6)),
            LIN_GARDENS => Some(now - d(9)),
            ADA_TIDES => Some(now - d(4)),
            _ => None,
        };
        if let Some(p) = published {
            r.created = Some(p.to_rfc3339());
        }
        r.observed_at = (now - Duration::minutes(10)).to_rfc3339();
        // Edited since you read them, and edited last: the studio saw the
        // new versions minutes ago, so they lead the list by their dates
        // (no list floats a post; the order is the studio's).
        let edited = match r.remote_id.as_str() {
            RUE_TRUST => Some(now - Duration::minutes(2)),
            LIN_GARDENS => Some(now - Duration::minutes(3)),
            _ => None,
        };
        if let Some(e) = edited {
            r.updated = Some(e.to_rfc3339());
            r.observed_at = e.to_rfc3339();
        }
        match r.remote_id.as_str() {
            LIN_GARDENS => r.content_html = LIN_GARDENS_HTML.into(),
            // An RSS item that carries only text: the Markdown is rendered
            // by the app (blyg-render), not shown as published HTML.
            OMAR_YEAR => r.content_html.clear(),
            _ => {}
        }
    }
    // --- stream --- threads and fragments that point at each other.
    let mut reply = post(
        &ada,
        ADA_REPLY,
        Kind::Thread,
        1,
        None,
        now - h(2),
        "Ada",
        "On turning beds over\n\nLin's bench note made me think about how often I tear a post down to the studs.\n\n![[01k211n0bench0000000000001]]\n\nMy rule of thumb: *keep the first line*, rewrite the rest, and say what changed in the version note. A few things I have learned:\n\n- Short notes age better than long ones.\n- A pin is a promise; an edit is a conversation.\n- Links rot, quotes don't.\n\nMore on this [in the protocol notes](https://blyg.example.org/notes).",
    );
    reply.stub_of = Some(StubOf {
        origin: Some(LIN.into()),
        id: Some(LIN_BENCH.into()),
        version: Some(1),
        url: None,
        cited: None,
    });
    reply.transclusions = vec![TransclusionRef {
        id: LIN_BENCH.into(),
        version: Some(1),
        origin: Some(LIN.into()),
        cited: None,
        selector: None,
    }];
    reading.push(reply);
    // A quote of a post not held here (the stream shows the citation Lin's
    // blyg froze) and an `[[id]]` link to one that is.
    let mut reread = post(
        &lin,
        LIN_REREAD,
        Kind::Thread,
        1,
        Some(1),
        now - h(4),
        "Lin",
        "Worth rereading\n\n![[01k2rve0w0rn00000000000001]]\n\nIt sits well next to my [[01k211n0bench0000000000001]] note.",
    );
    reread.transclusions = vec![TransclusionRef {
        id: "01k2rve0w0rn00000000000001".into(),
        version: Some(2),
        origin: Some(RUE.into()),
        cited: Some(blyg_core::Cited {
            source: Some("Rue's Notebook".into()),
            author: Some("Rue".into()),
            excerpt: Some("An edit you can't read is a rewrite you have to trust.".into()),
            url: None,
            retrieved: None,
        }),
        selector: None,
    }];
    reading.push(reread);
    bake_quotes(&mut reading, LIN_REREAD);
    let mut fork = post(
        &lin,
        LIN_FORK,
        Kind::Thread,
        2,
        None,
        now - d(2),
        "Lin",
        "Tides, revised\n\nForked from Ada's pinned first draft. Kit put it best:\n\n![[01k2k1t0t1des0000000000001]]\n\n> A promise the sea never signed.\n\nAnd yet we plan the day around them, as if the moon owed us something.\n\n```\nhigh  06:12  4.1m\nlow   12:30  0.6m\n```",
    );
    // An origin serves its HTML baked: the directive's line is gone and the
    // attached excerpt is the quote.
    fork.content_html = blyg_render::render_markdown(
        &fork
            .content_md
            .replace(&format!("![[{KIT_TIDES}]]\n\n"), ""),
    );
    fork.created = Some((now - d(2)).to_rfc3339());
    fork.updated = Some((now - h(30)).to_rfc3339());
    fork.forked_from = Some(RemoteRef {
        origin: ADA.into(),
        id: ADA_TIDES.into(),
        version: 1,
        cited: None,
    });
    fork.transclusions = vec![TransclusionRef {
        id: KIT_TIDES.into(),
        version: Some(1),
        origin: Some(KIT.into()),
        cited: None,
        selector: None,
    }];
    // Lin's blyg marks one sentence as generated (spec §5.7): the Reader
    // tints it and notes that the mark is Lin's own, unverified disclosure.
    fork.content_html = fork.content_html.replacen(
        LIN_FORK_GENERATED,
        &format!("<span class=\"blyg-tk-gen\">{LIN_FORK_GENERATED}</span>"),
        1,
    );
    // --- studio 0.71 --- and says what that text read: Kit's post (Kit
    // was told) and a web page (no one was).
    fork.generated = Some(vec![serde_json::json!({
        "model": "sample-model",
        "sources": [
            {"id": KIT_TIDES, "version": 1, "origin": KIT},
            {"url": TIDE_PAGE, "cited": {
                "source": "Harbour tide tables",
                "url": TIDE_PAGE,
                "retrieved": (now - h(31)).to_rfc3339(),
            }},
        ],
    })]);
    reading.push(fork);
    reading.push(post(
        &lin,
        LIN_BENCH,
        Kind::Fragment,
        1,
        None,
        now - h(26),
        "Lin",
        "Three things on the bench this week: **seed trays**, a borrowed _dibber_, and `twine` that refuses to stay wound. Notes at https://lin.blyg.example.com/notes",
    ));
    // Withdrawn, never signalled: hidden.
    let mut gone = post(
        &ada,
        ADA_GONE,
        Kind::Fragment,
        3,
        Some(2),
        now - d(2),
        "Ada",
        "",
    );
    gone.state = "tombstone".into();
    reading.push(gone);
    // Withdrawn but thumbed up, with its pinned v2 retained: shown.
    let mut kept = post(
        &rue,
        RUE_KEPT,
        Kind::Fragment,
        4,
        Some(2),
        now - d(2) - h(2),
        "Rue",
        "Every archive is an argument about what mattered.",
    );
    kept.state = "tombstone".into();
    kept.thumb = Some(1);
    kept.pinned_version_retained = Some(2);
    reading.push(kept);
    // --- catch up --- a conversation four posts deep, read long ago.
    let quoting = |mut r: ReadingItem, origin: &str, id: &str| {
        r.transclusions.push(TransclusionRef {
            id: id.into(),
            version: Some(1),
            origin: Some(origin.into()),
            cited: None,
            selector: None,
        });
        r
    };
    reading.push(post(
        &rue,
        TALK_A,
        Kind::Thread,
        1,
        Some(1),
        now - d(8),
        "Rue",
        "Do quotes outlive links?\n\nA link points at a page that may change or vanish. A quote carries the words with it. I think a blyg should quote more and link less.",
    ));
    reading.push(quoting(
        post(
            &ada,
            TALK_B,
            Kind::Thread,
            1,
            Some(1),
            now - d(7),
            "Ada",
            &format!("Quotes are heavier\n\n![[{TALK_A}]]\n\nI half agree with Rue. A quote keeps the words, but it also *freezes* them: the author can't take a sentence back once someone has quoted it."),
        ),
        RUE,
        TALK_A,
    ));
    let mut side = quoting(
        post(
            &lin,
            TALK_SIDE,
            Kind::Thread,
            1,
            Some(1),
            now - d(7) + h(5),
            "Lin",
            &format!(
                "![[{TALK_B}]]\n\nA small aside on Ada's point: every quote names its version, so taking a sentence back still leaves a trail."
            ),
        ),
        ADA,
        TALK_B,
    );
    side.stub_of = Some(StubOf {
        origin: Some(ADA.into()),
        id: Some(TALK_B.into()),
        version: Some(1),
        url: None,
        cited: None,
    });
    reading.push(side);
    reading.push(quoting(
        post(
            &lin,
            TALK_C,
            Kind::Thread,
            1,
            Some(1),
            now - d(6),
            "Lin",
            &format!("Freezing is the point\n\n![[{TALK_B}]]\n\nAda worries that quotes freeze words. That is what pins are for: the author chooses what may be frozen. Quote the pin, not the draft."),
        ),
        ADA,
        TALK_B,
    ));
    reading.push(quoting(
        post(
            &rue,
            TALK_D,
            Kind::Thread,
            1,
            Some(1),
            now - d(5),
            "Rue",
            &format!("Back to links, then\n\n![[{TALK_C}]]\n\nIf only pins may be frozen, most posts will be linked, not quoted. Maybe that's fine: my first note, [[{TALK_A}]], was about rot, and pins don't rot."),
        ),
        LIN,
        TALK_C,
    ));

    let key = |s: &Subscription, id: &str| (s.id.clone(), RemoteId::from(id));
    let mut changelogs = HashMap::new();
    changelogs.insert(
        key(&rue, RUE_TRUST),
        vec![
            rv(1, now - d(6), Some("first"), true, false),
            rv(2, now - d(5), Some("typo"), false, false),
            rv(3, now - d(4), Some("sharper wording"), true, false),
            rv(4, now - d(1), Some("added the second clause"), false, false),
            rv(5, now - h(5), Some("spend it carefully"), false, true),
        ],
    );
    changelogs.insert(
        key(&lin, LIN_GARDENS),
        vec![
            rv(1, now - d(9), None, false, false),
            rv(2, now - d(8), Some("tidied"), false, false),
            rv(3, now - d(2), Some("new section on pruning"), false, false),
            RemoteVersion {
                // Attached on Lin's blyg: shown after the text.
                media: vec![RemoteMedia {
                    url: format!("{LIN}media/seed-packets.jpg"),
                    alt: Some("Seed packets on a windowsill".into()),
                }],
                // --- profiles --- Lin's thread stubs Ada's tide tables and
                // descends from Rue's pinned v3: the reading header's lineage
                // line. Only the item document says so (the owner reading
                // API doesn't send lineage), so it rides on the current row.
                lineage: Lineage {
                    stub_of: Some(StubOf {
                        origin: Some(ADA.into()),
                        id: Some(ADA_TIDES.into()),
                        version: Some(2),
                        url: None,
                        cited: None,
                    }),
                    forked_from: Some(RemoteRef {
                        origin: RUE.into(),
                        id: RUE_TRUST.into(),
                        version: 3,
                        cited: None,
                    }),
                    transclusions: vec![TransclusionRef {
                        id: ADA_TIDES.into(),
                        version: Some(2),
                        origin: Some(ADA.into()),
                        cited: None,
                        selector: None,
                    }],
                },
                ..rv(4, now - d(1), Some("linked the reply"), false, true)
            },
        ],
    );
    changelogs.insert(
        key(&ada, ADA_TIDES),
        vec![
            rv(1, now - d(4), None, true, false),
            rv(2, now - d(3), Some("one word"), false, true),
        ],
    );
    let mut pins = HashMap::new();
    let pk = |s: &Subscription, id: &str, v: u32| (s.id.clone(), RemoteId::from(id), v);
    pins.insert(
        pk(&rue, RUE_TRUST, 1),
        pin(
            RUE,
            RUE_TRUST,
            1,
            now - d(6),
            "A hyperlink is a litle bit of trust.",
        ),
    );
    pins.insert(
        pk(&rue, RUE_TRUST, 3),
        pin(
            RUE,
            RUE_TRUST,
            3,
            now - d(4),
            "A hyperlink is a small unit of trust.",
        ),
    );
    pins.insert(
        pk(&ada, ADA_TIDES, 1),
        pin(
            ADA,
            ADA_TIDES,
            1,
            now - d(4),
            "Tide tables are a promise the sea never signed.",
        ),
    );
    pins.insert(
        pk(&rue, RUE_KEPT, 2),
        pin(
            RUE,
            RUE_KEPT,
            2,
            now - d(3),
            "Every archive is an argument about what mattered.",
        ),
    );

    let mention = |id: &str,
                   target: &str,
                   relation: &str,
                   origin: &str,
                   name: &str,
                   ago: Duration,
                   hidden: bool| Mention {
        id: id.into(),
        target_item_id: format!("{target}ABCDEFGHJKMNPQRS"),
        status: "verified".into(),
        relation: Some(relation.into()),
        source: format!("{origin}t/01K2M{id}"),
        source_origin: Some(origin.into()),
        source_id: Some(format!("01K2M{id}")),
        source_kind: Some("thread".into()),
        source_version: Some(1),
        source_author: Some(Author {
            name: Some(name.into()),
            extra: Default::default(),
            url: Some(origin.into()),
        }),
        first_seen: (now - ago).to_rfc3339(),
        verified_at: Some((now - ago).to_rfc3339()),
        hidden,
    };
    let mentions = vec![
        mention("m1", "01J9M2A", "stub", RUE, "Rue", h(2), false),
        mention("m2", "01J9M2A", "transclusion", ADA, "Ada", d(3), false),
        mention("m3", "01J9K7T", "fork", LIN, "Lin", d(5), false),
        mention("m4", "01J9K7T", "transclusion", OMAR, "Omar", d(8), true),
        // Studio 0.64: Lin's post links to "On friction" with `[[id]]`, a
        // notice listed under "Linked from", never a response.
        mention("m5", "01J9M2A", "link", LIN, "Lin", d(1), false),
    ];

    let settings = Settings {
        site_title: Some("Harbour notes".into()),
        author_name: Some("A. Writer".into()),
        author_bio: Some("Small notes from a harbour town.".into()),
        site_url: Some(super::ORIGIN.into()),
        theme: None,
        avatar_media_id: None,
        author_links: Some(vec![AuthorLink {
            label: "Feed".into(),
            url: format!("{}/feed.json", super::ORIGIN),
        }]),
        accept_mentions: Some(true),
        timezone: Some("Europe/Lisbon".into()),
        show_responses_default: Some(false),
        highlight_generated_default: Some(false),
        picker_typing: Some(PickerTyping::Auto),
        // --- private items --- the sample blyg publishes publicly unless
        // the author chooses otherwise, and has finished studio 0.75's own
        // walk-through (carried, never acted on: Burrow has its own tour).
        default_visibility: Some(blyg_core::Visibility::Public),
        setup_seen_version: Some("0.75.0".into()),
        // --- parity WP11 --- not reported, so no setup walk is offered over
        // the sample data (a test sets it to offer one).
        setup: None,
    };

    // "On friction": v1 first, v2 pinned, v3 current.
    let friction = LocalId("01J9M2A".into());
    let texts = [
        "Friction kills posts.",
        "On friction: each step between noticing and writing is a place ideas die.",
        "On friction: every extra step between noticing something and writing it down is a chance to lose it.",
    ];
    let mut own_texts = HashMap::new();
    for (i, t) in texts.iter().enumerate() {
        own_texts.insert((friction.clone(), i as u32 + 1), t.to_string());
    }
    let mut own_versions = HashMap::new();
    own_versions.insert(
        friction,
        vec![
            Version {
                version: 1,
                published_at: (now - d(6)).to_rfc3339(),
                note: Some("first".into()),
                pinned: false,
                endcap: false,
            },
            Version {
                version: 2,
                published_at: (now - d(5)).to_rfc3339(),
                note: None,
                pinned: true,
                endcap: false,
            },
            Version {
                version: 3,
                published_at: (now - d(4)).to_rfc3339(),
                note: Some("tightened".into()),
                pinned: false,
                endcap: false,
            },
        ],
    );

    // Kit's post, as its public item document would give it.
    let kit_text = "The tide keeps its own calendar, and we keep borrowing it.";
    let kit_item = ReadingItem {
        subscription_id: SubId::default(),
        remote_id: KIT_TIDES.into(),
        subscription_title: "Kit".into(),
        origin: KIT.into(),
        kind: Kind::Fragment,
        state: "current".into(),
        version: 3,
        created: Some((now - d(12)).to_rfc3339()),
        updated: Some((now - d(10)).to_rfc3339()),
        observed_at: now.to_rfc3339(),
        content_md: kit_text.into(),
        content_html: blyg_render::render_markdown(kit_text),
        author: Some(Author {
            name: Some("Kit".into()),
            extra: Default::default(),
            url: Some(KIT.into()),
        }),
        page: Some(format!("f/{KIT_TIDES}")),
        thumb: None,
        hoppers: vec![],
        pinned_version_retained: None,
        read_version: None,
        stub_of: None,
        forked_from: None,
        transclusions: vec![],
        lineage_known: false,
        source_url: None,
        generated: None,
        background: None,
    };
    let public = vec![PublicItem {
        item: kit_item,
        versions: vec![
            rv(1, now - d(12), Some("first"), true, false),
            rv(2, now - d(11), None, false, false),
            rv(3, now - d(10), Some("borrowing"), false, true),
        ],
    }];
    let public_pins = vec![pin(
        KIT,
        KIT_TIDES,
        1,
        now - d(12),
        "The tide keeps its own calendar.",
    )];

    // --- reader folders --- two folders; Omar's feed and the sample
    // "Shoreline Notes" stay unfiled.
    let folders = vec![
        Folder {
            id: FOLDER_FRIENDS.into(),
            name: "Friends".into(),
            position: 0,
        },
        Folder {
            id: FOLDER_GARDENS.into(),
            name: "Gardens".into(),
            position: 1,
        },
    ];
    let filed = HashMap::from([
        (rue.id.clone(), FOLDER_FRIENDS.to_string()),
        (ada.id.clone(), FOLDER_FRIENDS.to_string()),
        (lin.id.clone(), FOLDER_GARDENS.to_string()),
    ]);
    // --- hoppers --- a public one with a post of yours in it, and a
    // private one.
    let hoppers = vec![
        Hopper {
            id: HOPPER_SLOW.into(),
            name: "Slow media".into(),
            slug: Some("slow-media".into()),
            public: true,
            count: 3,
            description: Some("Writing that takes its time.".into()),
            slug_frozen: true,
        },
        Hopper {
            id: HOPPER_GARDENS.into(),
            name: "Garden reading".into(),
            slug: Some("garden-reading".into()),
            public: false,
            count: 1,
            description: None,
            slug_frozen: false,
        },
    ];
    let hopper_items = vec![
        (HOPPER_SLOW.into(), ada.id.clone(), ADA_FINISHED.into()),
        (HOPPER_SLOW.into(), rue.id.clone(), RUE_TRUST.into()),
        (HOPPER_SLOW.into(), "~own".into(), OWN_GARDENS_SERVER.into()),
        (HOPPER_GARDENS.into(), lin.id.clone(), LIN_GARDENS.into()),
    ];
    bake_quotes(&mut reading, ADA_REPLY);
    // The sample conversation, each post after the one it quotes.
    for id in [TALK_B, TALK_SIDE, TALK_C, TALK_D] {
        bake_quotes(&mut reading, id);
    }
    Seed {
        hoppers,
        hopper_items,
        folders,
        filed,
        public,
        public_pins,
        reading,
        subs: vec![rue, ada, lin, omar],
        changelogs,
        pins,
        mentions,
        settings,
        own_texts,
        own_versions,
    }
}

// --- contacts --- the Mentions feed's sample (the `rd-mentions-feed` demo and
// tests add it; the seed itself mentions you nowhere).
pub const MENTION_QUOTE: &str = "01k2ada0qv0te0y0u000000001";
pub const MENTION_REPLY: &str = "01k211n0rep1y0y0u000000001";
pub const MENTION_LINK: &str = "01k2rve01ink0y0u0000000001";

/// Three held posts that point at your blyg (Ada quotes your gardens post,
/// Lin replies to "On friction", Rue links to you), and the blyg's lens:
/// Rue's trust note (an @-mention only the studio sees) and Ada's quote.
pub fn mentions_sample(now: DateTime<Utc>) -> (Vec<ReadingItem>, Vec<(SubId, RemoteId)>) {
    let h = Duration::hours;
    let own = super::ORIGIN;
    let rue = sub("sub-rue", SubscriptionKind::Blyg, RUE, "Rue", true);
    let ada = sub("sub-ada", SubscriptionKind::Blyg, ADA, "Ada", true);
    let lin = sub("sub-lin", SubscriptionKind::Blyg, LIN, "Lin", false);
    let mut quote = post(
        &ada,
        MENTION_QUOTE,
        Kind::Fragment,
        1,
        None,
        now - h(2),
        "Ada",
        &format!("Small gardens, kept slowly.\n\n![[{OWN_GARDENS_SERVER}]]"),
    );
    quote.transclusions = vec![TransclusionRef {
        id: OWN_GARDENS_SERVER.into(),
        version: Some(2),
        origin: Some(own.into()),
        cited: None,
        selector: None,
    }];
    let mut reply = post(
        &lin,
        MENTION_REPLY,
        Kind::Thread,
        1,
        None,
        now - h(6),
        "Lin",
        "On friction, again\n\nThe slow part is the point.",
    );
    reply.stub_of = Some(StubOf {
        origin: Some(own.into()),
        id: Some("01J9M2AABCDEFGHJKMNPQRS".into()),
        version: Some(1),
        url: None,
        cited: None,
    });
    let link = post(
        &rue,
        MENTION_LINK,
        Kind::Fragment,
        1,
        None,
        now - h(8),
        "Rue",
        &format!("A garden blyg worth following: {own}/"),
    );
    let lens = vec![
        (rue.id.clone(), RemoteId::from(RUE_TRUST)),
        (ada.id.clone(), RemoteId::from(MENTION_QUOTE)),
    ];
    (vec![quote, reply, link], lens)
}
