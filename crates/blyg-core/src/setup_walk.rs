//! --- parity WP11 --- The studio's setup walk-through and its what's-new
//! walk, as data (blygger-studio v0.83.0, other repo: blygger-studio:
//! `src/ui/setup.tsx:40-125`, `src/ui/whats-new.ts`). The walk teaches the
//! blyg's own settings; it is not Burrow's tour, which teaches Burrow.
//!
//! - **Steps:** the studio's seven, in its words ([`STEPS`]), then Review.
//!   Each names every setting the studio's step has; Burrow's walk sets the
//!   ones its [`Settings`] carries ([`settable`]) and names the rest as the
//!   studio's.
//! - **When:** [`offer`]. The blyg's `setup` is `pending` (a new blyg) or
//!   `notice` (one that published before the walk existed): the whole walk.
//!   It is `done` and the studio has settings newer than the owner's
//!   `setupSeenVersion`: the what's-new walk, only the steps with those
//!   settings ([`whats_new`]).
//! - **Finishing or skipping** writes `setup: done` and moves
//!   `setupSeenVersion` on ([`finished`]), as the studio's `finish` does
//!   (`setup.tsx:139-163`), through the same `PATCH /api/settings` Site
//!   Settings uses (`owner:manage`). A finish writes the settings the owner
//!   changed with them, and a skip nothing else.
//! - **Versions** are read here only as the studio's own what's-new table
//!   reads them: which of its settings came after the owner last looked.
//!   Nothing Burrow can call is decided by one (skill `capability-gating`).

use std::cmp::Ordering;

use crate::model::{PickerTyping, Settings, SetupState, Visibility};

/// The studio release this table is read from. Burrow never marks the
/// owner as having seen a walk past it: a newer studio's own what's-new
/// still shows them what came after.
pub const HORIZON: &str = "0.83.0";

/// One step of the walk (`setup.tsx:84-92`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub id: &'static str,
    pub title: &'static str,
    pub intro: &'static str,
    /// The studio's settings in this step, in its order.
    pub keys: &'static [&'static str],
}

/// The studio's seven steps (`setup.tsx:84-92`), in its words.
pub const STEPS: [Step; 7] = [
    Step {
        id: "identity",
        title: "You",
        intro: "Who this blyg belongs to and where it lives. All of it appears on your public \
                pages and in your feeds.",
        keys: &[
            "siteTitle",
            "authorName",
            "authorUrl",
            "authorBio",
            "siteUrl",
            "timezone",
        ],
    },
    Step {
        id: "mode",
        title: "Mode",
        intro: "What adding a version does to a post that has never been public. Each post can \
                still go either way when you publish it, and a post that has gone public stays \
                public.",
        keys: &["defaultVisibility"],
    },
    Step {
        id: "look",
        title: "Look",
        intro: "How your public pages read, and the studio's own palette.",
        keys: &[
            "theme",
            "studioTheme",
            "font",
            "highlightGeneratedDefault",
            "changelogDisplay",
        ],
    },
    Step {
        id: "home",
        title: "Home page",
        intro: "Blygger keeps time two ways: what is new, and what keeps mattering. Your home \
                page shows one of them; feeds and the archive are always newest first.",
        keys: &["feedOrder"],
    },
    Step {
        id: "reading",
        title: "Reading",
        intro: "How your reader orders and keeps track of what you follow.",
        keys: &[
            "readerOrder",
            "readerMarkRead",
            "readerChangelogDisplay",
            "agenticTitle",
        ],
    },
    Step {
        id: "writing",
        title: "Writing and AI",
        intro: "How the editor behaves, and which models do the AI work. With no model chosen, \
                nothing calls one.",
        keys: &[
            "pickerTyping",
            "autoChangeNotes",
            "aiModelTk",
            "aiModelChangelog",
            "aiModelFeed",
            "aiModelHelpers",
            "aiModelClassify",
            "changeCategoryInNote",
            "aiStylePrompt",
        ],
    },
    Step {
        id: "network",
        title: "Others",
        intro: "How your blyg meets other blygs, keeps its quotes fresh, and checks for updates.",
        keys: &[
            "acceptMentions",
            "showResponsesDefault",
            "updateCheck",
            "hopperFeeds",
            "quoteRefresh",
        ],
    },
];

/// The step after Review in the studio, which opens Discover (`read` in
/// [`SINCE`]).
pub const READ: &str = "read";

/// A setting's name as the studio's walk says it (`LABELS`, `setup.tsx:40-72`).
pub fn label(key: &str) -> &'static str {
    match key {
        "siteTitle" => "Title of your blyg",
        "authorName" => "Your name",
        "authorUrl" => "Your page (blank: this blyg)",
        "authorBio" => "A line about you",
        "siteUrl" => "Canonical address (blank: from each request)",
        "timezone" => "Timezone for dates",
        "defaultVisibility" => "Default for new posts",
        "theme" => "Theme",
        "studioTheme" => "Studio theme",
        "font" => "Typeface",
        "highlightGeneratedDefault" => "Highlight generated text",
        "changelogDisplay" => "On your post pages, show",
        "feedOrder" => "Home page order",
        "readerOrder" => "Order what you read",
        "readerMarkRead" => "Count an entry as read",
        "readerChangelogDisplay" => "In your reader, for blyg posts, show",
        "agenticTitle" => "Name of the Agentic feed tab",
        "pickerTyping" => "Search in the [[ picker by typing in",
        "autoChangeNotes" => "Draft a change note when you leave it empty",
        "aiModelTk" => "Model for TK generation",
        "aiModelChangelog" => "Model for change notes",
        "aiModelFeed" => "Model for feed scoring",
        "aiModelHelpers" => "Model for text helpers",
        "aiModelClassify" => "Model for the change classifier",
        "changeCategoryInNote" => "Start the change note with the label",
        "aiStylePrompt" => "House style for generated text",
        "acceptMentions" => "Accept mentions from other blygs",
        "showResponsesDefault" => "Show responses under posts",
        "updateCheck" => "Tell me when a new release is out",
        "hopperFeeds" => "Give each public collection its own RSS feed",
        "quoteRefresh" => "Re-bake stale quotes",
        "authorLinks" => "Links about you",
        _ => "",
    }
}

/// The release each setting joined the studio's walk in (`SINCE`,
/// `whats-new.ts:13-28`). Untagged ones predate it (0.71.0 and earlier).
pub const SINCE: &[(&str, &str)] = &[
    ("defaultVisibility", "0.72.0"),
    ("studioTheme", "0.72.0"),
    ("changelogDisplay", "0.72.0"),
    ("readerOrder", "0.72.0"),
    ("readerMarkRead", "0.72.0"),
    ("readerChangelogDisplay", "0.72.0"),
    ("agenticTitle", "0.72.0"),
    ("aiModelHelpers", "0.72.0"),
    ("aiModelClassify", "0.72.0"),
    ("changeCategoryInNote", "0.72.0"),
    ("hopperFeeds", "0.72.0"),
    ("quoteRefresh", "0.78.0"),
    (READ, "0.72.0"),
];

fn parts(v: &str) -> [u64; 3] {
    let mut out = [0; 3];
    for (slot, part) in out.iter_mut().zip(v.trim().split('.')) {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        *slot = digits.parse().unwrap_or(0);
    }
    out
}

/// The studio's `compareVersions` (`whats-new.ts:139-145`): a blank one is
/// older than every release.
pub fn compare(a: &str, b: &str) -> Ordering {
    match (a.trim().is_empty(), b.trim().is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => parts(a).cmp(&parts(b)),
    }
}

fn newest<'a>(a: &'a str, b: &'a str) -> &'a str {
    if compare(a, b) == Ordering::Less {
        b
    } else {
        a
    }
}

/// What's new since the owner last looked (`whatsNew`, `whats-new.ts:148-157`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhatsNew {
    /// The settings (and [`READ`]) added after `seen`, in [`SINCE`]'s order.
    pub keys: Vec<&'static str>,
    /// What `setupSeenVersion` becomes once the walk is finished or
    /// skipped: never backwards, never past [`HORIZON`], nor past the
    /// studio's own version when it is known and older.
    pub latest: String,
}

/// The studio's `whatsNew(seen, running)`. A blank `seen` means setup never
/// finished: that's the whole walk, not a what's-new, so no keys.
pub fn whats_new(seen: &str, running: Option<&str>) -> WhatsNew {
    let tagged = SINCE.iter().fold("", |a, (_, v)| newest(a, v));
    let known = match running {
        Some(r) if !r.trim().is_empty() && compare(r, HORIZON) == Ordering::Less => r,
        _ => HORIZON,
    };
    let latest = newest(newest(seen, tagged), known).to_string();
    let keys = if seen.trim().is_empty() {
        Vec::new()
    } else {
        SINCE
            .iter()
            .filter(|(_, v)| compare(v, seen) == Ordering::Greater)
            .map(|(k, _)| *k)
            .collect()
    };
    WhatsNew { keys, latest }
}

/// Which walk the blyg is due, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// Setup was never done: `fresh` is a new blyg (`pending`), else one
    /// that published before the walk existed (`notice`).
    Setup { fresh: bool },
    /// Settings newer than `setupSeenVersion`.
    WhatsNew(WhatsNew),
}

impl Offer {
    /// What the studio's banner says (`setup.tsx:455-480`).
    pub fn line(&self) -> &'static str {
        match self {
            Offer::Setup { fresh: true } => {
                "Welcome. A short walk through every setting gets your blyg ready."
            }
            Offer::Setup { fresh: false } => {
                "New: a setup walk-through covers every setting of your blyg."
            }
            Offer::WhatsNew(_) => "Your blyg's studio has new settings to review.",
        }
    }
}

/// The walk the blyg is due (`SetupBanner`, `setup.tsx:430-480`): `None` on
/// a studio that doesn't report `setup`, and once it's done with nothing new.
pub fn offer(s: &Settings, running: Option<&str>) -> Option<Offer> {
    match s.setup? {
        SetupState::Pending => Some(Offer::Setup { fresh: true }),
        SetupState::Notice => Some(Offer::Setup { fresh: false }),
        SetupState::Done => {
            let news = whats_new(s.setup_seen_version.as_deref().unwrap_or(""), running);
            (!news.keys.is_empty()).then_some(Offer::WhatsNew(news))
        }
    }
}

/// The steps a walk shows: every one, or for what's new only those with a
/// new setting; with none left, every one (`setup.tsx:103-106`).
pub fn steps_for(news: Option<&WhatsNew>) -> Vec<&'static Step> {
    let only: Vec<&'static Step> = match news {
        Some(n) => STEPS
            .iter()
            .filter(|s| s.keys.iter().any(|k| n.keys.contains(k)))
            .collect(),
        None => Vec::new(),
    };
    if only.is_empty() {
        STEPS.iter().collect()
    } else {
        only
    }
}

/// Whether Burrow's walk sets `key` on this blyg: it is a setting Burrow's
/// [`Settings`] carries, and the blyg reported it (an optional one that a
/// studio doesn't report is never written).
pub fn settable(key: &str, s: &Settings) -> bool {
    match key {
        "siteTitle" | "authorName" | "authorBio" | "siteUrl" => true,
        "timezone" => s.timezone.is_some(),
        "defaultVisibility" => s.default_visibility.is_some(),
        "highlightGeneratedDefault" => s.highlight_generated_default.is_some(),
        "pickerTyping" => s.picker_typing.is_some(),
        "acceptMentions" => s.accept_mentions.is_some(),
        "showResponsesDefault" => s.show_responses_default.is_some(),
        _ => false,
    }
}

/// A setting's value as a person reads it (`shown`, `setup.tsx:96-108`),
/// for the settings Burrow sets.
pub fn shown(key: &str, s: &Settings) -> String {
    let text = |t: &Option<String>| match t.as_deref().map(str::trim) {
        Some(t) if !t.is_empty() => t.to_string(),
        _ => "blank".to_string(),
    };
    let on = |b: Option<bool>| match b {
        Some(true) => "on".to_string(),
        Some(false) => "off".to_string(),
        None => "blank".to_string(),
    };
    match key {
        "siteTitle" => text(&s.site_title),
        "authorName" => text(&s.author_name),
        "authorBio" => text(&s.author_bio),
        "siteUrl" => text(&s.site_url),
        "timezone" => text(&s.timezone),
        "defaultVisibility" => match s.default_visibility {
            Some(Visibility::Private) => "Notebook mode".into(),
            Some(_) => "Publish mode".into(),
            None => "blank".into(),
        },
        "pickerTyping" => match s.picker_typing {
            Some(PickerTyping::Auto) => "Automatic".into(),
            Some(PickerTyping::Editor) => "The editor".into(),
            Some(PickerTyping::Panel) => "The picker".into(),
            None => "blank".into(),
        },
        "highlightGeneratedDefault" => on(s.highlight_generated_default),
        "acceptMentions" => on(s.accept_mentions),
        "showResponsesDefault" => on(s.show_responses_default),
        "authorLinks" => {
            let links = s.author_links.as_deref().unwrap_or_default();
            if links.is_empty() {
                "blank".into()
            } else {
                links
                    .iter()
                    .map(|l| l.label.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        }
        _ => String::new(),
    }
}

/// The settings `draft` changed from `initial`, in the walk's order, with
/// the links last (Review, `setup.tsx:394-404`).
pub fn changed(initial: &Settings, draft: &Settings) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = STEPS
        .iter()
        .flat_map(|s| s.keys.iter().copied())
        .filter(|k| settable(k, initial) && shown(k, initial) != shown(k, draft))
        .collect();
    if initial.author_links != draft.author_links {
        out.push("authorLinks");
    }
    out
}

/// The one write that ends a walk (`finish`, `setup.tsx:139-163`):
/// `setup: done` and `setupSeenVersion: latest` either way, and with a
/// `draft` (Save and finish) the settings it changed from `initial`. It
/// names nothing else ([`Settings::changes_from`]): `initial` was read when
/// the walk opened, and what changed on the blyg since stays.
pub fn finished(initial: &Settings, draft: Option<&Settings>, latest: &str) -> Settings {
    let mut out = draft.map_or_else(Settings::default, |d| d.changes_from(initial));
    out.setup = Some(SetupState::Done);
    let seen = initial.setup_seen_version.as_deref().unwrap_or("");
    out.setup_seen_version = Some(newest(seen, latest).to_string());
    out
}
