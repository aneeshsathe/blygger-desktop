//! Pure view models for the reading and management screens. The GPUI code in
//! the sibling modules renders only what these return, so the rules (only
//! current + pinned versions, no counts, threads-only quoting, …) are tested
//! here and in `tests.rs` without pixels.

use blyg_core::{
    Item, Kind, Mention, ReadingItem, RemoteId, RemoteVersion, SubId, Subscription,
    SubscriptionKind, Version,
};

/// (subscription id, remote id): one reading row.
pub type Key = (SubId, RemoteId);

pub fn key(r: &ReadingItem) -> Key {
    (r.subscription_id.clone(), r.remote_id.clone())
}

// ---------------------------------------------------------------- status bar

/// What the status bar shows besides the sync state, per screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenStatus {
    /// The current post's kind, counter, studio counts and version.
    pub post: bool,
    /// "12 to read": the reader-local unread count (private state, never
    /// social, so a number is fine).
    pub to_read: Option<String>,
}

/// Posts: the post's own status (and the unread count, as before).
/// Reading: the unread count. Mentions: nothing but the sync state (a list,
/// never a count). Subscriptions: the sync state.
pub fn screen_status(view: super::View, unread: usize) -> ScreenStatus {
    let to_read = (unread > 0).then(|| format!("{unread} to read"));
    match view {
        super::View::Posts => ScreenStatus {
            post: true,
            to_read,
        },
        super::View::Reading => ScreenStatus {
            post: false,
            to_read,
        },
        super::View::Mentions | super::View::Subscriptions => ScreenStatus {
            post: false,
            to_read: None,
        },
    }
}

// ---------------------------------------------------------------- reading list

/// A withdrawn post stays only when the user signalled or hoppered it.
pub fn visible(r: &ReadingItem) -> bool {
    // --- background --- a withdrawn post the studio places (Background,
    // or Foreground by your choice) is listed where it's placed.
    r.state != "tombstone" || r.thumb.is_some() || !r.hoppers.is_empty() || r.background.is_some()
}

/// The list as shown: tombstones hidden unless kept, one row per post (the
/// first of any duplicate key wins), in the backend's order (newest first).
/// Nothing floats: a post edited since you read it keeps its place, as in
/// every studio list; its dot and "edited" badge say it changed.
pub fn order(items: Vec<ReadingItem>) -> Vec<ReadingItem> {
    ordered(items)
}

/// [`order`] over owned rows or borrowed ones: Burrow in a browser orders
/// thousands of rows on every change, so it passes references
/// (`rows.iter()`).
pub fn ordered<T: std::borrow::Borrow<ReadingItem>>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut seen = std::collections::HashSet::new();
    items
        .into_iter()
        .filter(|r| visible(r.borrow()))
        .filter(|r| seen.insert(key(r.borrow())))
        .collect()
}

// ---------------------------------------------------------------- search

/// Does `r` match the reading search `query`? Case-insensitive substring
/// over the title, the author and origin names, and the post's text, all of
/// it held locally (nothing is fetched to search). An empty query matches.
pub fn matches_query(r: &ReadingItem, query: &str) -> bool {
    let q = normalize_query(query);
    if q.is_empty() {
        return true;
    }
    let has = |s: &str| lower_contains(s, &q);
    let author = r.author.as_ref();
    has(&r.subscription_title)
        || has(&host(&r.origin))
        || author.and_then(|a| a.name.as_deref()).is_some_and(has)
        || has(&r.content_md)
        // Held without Markdown (some feeds): search its published text.
        || (r.content_md.trim().is_empty() && has(&html_text(&r.content_html)))
}

/// The reading search as [`matches_query`] reads it: trimmed, lowercase.
/// Every match of a query also matches any query it contains.
pub fn normalize_query(query: &str) -> String {
    query.trim().to_lowercase()
}

/// `hay.to_lowercase().contains(q)` for a lowercased `q`, without
/// lowercasing a copy of every post on every keystroke: an ASCII `q` is
/// matched ASCII-case-insensitively in place. Only two characters
/// lowercase to ASCII letters (the Kelvin sign to `k`, a dotted capital I
/// to `i` + a combining dot); text holding either takes the slow path, so
/// the answer is the same.
pub fn lower_contains(hay: &str, q: &str) -> bool {
    if !q.is_ascii() {
        return hay.to_lowercase().contains(q);
    }
    let (h, n) = (hay.as_bytes(), q.as_bytes());
    let Some((&first, rest)) = n.split_first() else {
        return true;
    };
    let found = h.len() >= n.len()
        && memchr::memchr2_iter(first, first.to_ascii_uppercase(), &h[..=h.len() - n.len()]).any(
            |i| {
                h[i + 1..i + n.len()]
                    .iter()
                    .zip(rest)
                    .all(|(a, b)| a.to_ascii_lowercase() == *b)
            },
        );
    found
        || ((memchr::memmem::find(h, "\u{212A}".as_bytes()).is_some()
            || memchr::memmem::find(h, "\u{130}".as_bytes()).is_some())
            && hay.to_lowercase().contains(q))
}

/// Indices into `rows` of the rows the reading search shows, in order.
pub fn filter(rows: &[ReadingItem], query: &str) -> Vec<usize> {
    rows.iter()
        .enumerate()
        .filter(|(_, r)| matches_query(r, query))
        .map(|(i, _)| i)
        .collect()
}

/// The list's empty state when the search matches nothing.
pub fn no_match(query: &str) -> String {
    format!("No posts match “{}”", query.trim())
}

/// Visible text of an HTML fragment (tags dropped), for searching only.
fn html_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                out.push(' ');
            }
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// The first line with readable text, as plain text; `…` when there's none.
pub fn title(md: &str) -> String {
    blyg_core::plain_title(md).unwrap_or_else(|| "…".into())
}

/// --- ux 0.29 --- A reading row's title as shown: [`post_title`] with each
/// formula as the text it says (`e^(iπ)`), as the Stream's cards show it.
/// [`post_title`] stays the post's own words (a quote's label, a drag).
pub fn row_title(r: &ReadingItem) -> String {
    match blyg_core::model::plain_title_read(&r.content_md) {
        Some(t) => t,
        None => post_title(r),
    }
}

/// A post's title in the reading list and stream: its own first line (never
/// quoted text, see [`blyg_core::plain_title`]). A stub that only quotes
/// names what it answers rather than borrowing the quoted sentence (studio
/// 0.8.2).
pub fn post_title(r: &ReadingItem) -> String {
    if let Some(t) = blyg_core::plain_title(&r.content_md) {
        return t;
    }
    match r.stub_of.as_ref().and_then(|s| s.target()) {
        Some(target) => format!("In response to {}", host(target)),
        // Only quotes: named by what it quotes, as the blyg baked it (user
        // testing, R6), rather than "…".
        None => quoted_words(&r.content_html)
            .map(|q| format!("Quotes: {q}"))
            .unwrap_or_else(|| "…".into()),
    }
}

/// The first eight words of the first quote baked into `html` (its
/// provenance line left out), "…" when cut.
fn quoted_words(html: &str) -> Option<String> {
    let start = html.find("<blockquote class=\"blyg-transclusion\"")?;
    let rest = &html[start..];
    let inner = &rest[rest.find('>')? + 1..];
    let end = ["<p class=\"provenance\"", "</blockquote>"]
        .iter()
        .filter_map(|m| inner.find(m))
        .min()
        .unwrap_or(inner.len());
    let text = html_text(&inner[..end]);
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    let mut out = words[..words.len().min(8)].join(" ");
    if words.len() > 8 {
        out.push('…');
    }
    Some(out)
}

/// `rue.blyg.example.com` from an origin, for display: an internationalized
/// host shows as Unicode with its `xn--` form beside it (spec §14,
/// `blyg_core::origin::display_host`).
pub fn host(origin: &str) -> String {
    blyg_core::origin::display_host(origin)
        .or_else(|| crate::vm::url_host(origin))
        .unwrap_or_else(|| origin.trim_end_matches('/').to_string())
}

/// The small badge after the source: `edited · v5`, `new`, `withdrawn`.
pub fn badge(r: &ReadingItem) -> Option<String> {
    if r.state == "tombstone" {
        Some("withdrawn".into())
    } else if r.edited_since_read() {
        Some(format!("edited · v{}", r.version))
    } else if r.is_unread() {
        Some("new".into())
    } else {
        None
    }
}

/// The date a row shows (issue #6): the post's own date, never the day you
/// subscribed. "edited 3d ago" when the author edited it after publishing,
/// else when it was published ("3h", "Sep 3"). Only a post with no usable
/// date shows when it was imported.
pub fn when_label(r: &ReadingItem, now: chrono::DateTime<chrono::Utc>) -> String {
    let t = r.post_time();
    let rel = crate::vm::relative_time(&t.at, now);
    if !t.edited || rel.is_empty() {
        return rel;
    }
    if rel == "now" {
        "edited just now".into()
    } else if rel.ends_with(['m', 'h']) && rel.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("edited {rel} ago")
    } else {
        format!("edited {rel}")
    }
}

/// Byline for a row: `Rue · blyg`, `Omar's notes · RSS`.
pub fn source_line(r: &ReadingItem, subs: &[Subscription]) -> String {
    let kind = subs
        .iter()
        .find(|s| s.id == r.subscription_id)
        .map(|s| match s.kind {
            SubscriptionKind::Blyg => "blyg",
            SubscriptionKind::Rss => "RSS",
        });
    match kind {
        Some(k) => format!("{} · {k}", r.subscription_title),
        None => r.subscription_title.clone(),
    }
}

/// "Edited since you read it": the author's notes for the versions after the
/// one you read, up to now. Metadata only (spec §5.2): never text.
pub fn notes_between(changelog: &[RemoteVersion], read: u32, now: u32) -> Vec<String> {
    changelog
        .iter()
        .filter(|v| v.version > read && v.version <= now)
        .map(|v| match &v.note {
            Some(n) if !n.trim().is_empty() => format!("v{} “{}”", v.version, n.trim()),
            _ => format!("v{} (no note)", v.version),
        })
        .collect()
}

/// The header of the "edited since you read it" block.
pub fn edited_heading(read: u32, now: u32, diff_from_pin: bool) -> String {
    if diff_from_pin {
        format!("Edited since you read 📌 v{read} · diff v{read} → v{now}")
    } else {
        format!("Edited since you read v{read} · the author's notes")
    }
}

/// `https://…/f/<id>` for "Open on web": the declared page (origin-relative),
/// else the public item document.
pub fn web_url(r: &ReadingItem) -> Option<String> {
    r.page
        .as_deref()
        .and_then(|p| {
            if p.starts_with("http://") || p.starts_with("https://") {
                Some(p.to_string())
            } else {
                blyg_core::origin_url(&r.origin, p.trim_start_matches('/'))
            }
        })
        .or_else(|| blyg_core::item_doc_url(&r.origin, &r.remote_id))
}

/// --- reader view --- The post's own page, for "Open posts on the
/// author's site": its declared `page`, made absolute against its origin;
/// http(s) with a host only, and no fallback (`None`: it has none).
pub fn page_url(r: &ReadingItem) -> Option<String> {
    let p = r.page.as_deref()?.trim();
    if p.is_empty() {
        return None;
    }
    let lower = p.to_ascii_lowercase();
    let url = if lower.starts_with("http://") || lower.starts_with("https://") {
        p.to_string()
    } else {
        blyg_core::origin_url(&r.origin, p.trim_start_matches('/'))?
    };
    let rest = url
        .split_once("://")
        .filter(|(scheme, _)| matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https"))
        .map(|(_, rest)| rest)?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    (!host.is_empty() && !host.contains(char::is_whitespace)).then_some(url)
}

// ---------------------------------------------------------------- version pill

/// The `‹ vN ▾ ›` control for someone else's post. Built only from the
/// shown versions (current + pinned); nothing else can reach it.
#[derive(Debug, Clone, PartialEq)]
pub struct Pill {
    pub label: String,
    /// The label in words ("Version 3, pinned, 2d ago"), for a screen reader.
    pub said: String,
    pub pinned: bool,
    pub can_older: bool,
    pub can_newer: bool,
    /// Dropdown rows, newest first: (label, date, index into `shown`,
    /// the row in words).
    pub entries: Vec<(String, String, usize, String)>,
    pub actions: Vec<&'static str>,
}

/// Action ids under the current version. `Fork` is always shown there but
/// disabled: it says where forking lives (a pin), rather than hiding it.
pub const CURRENT_ACTIONS: [&str; 9] = [
    "Quote",
    "Reply",
    "AI reply",
    "Fork",
    "Link post",
    "Open on web",
    "Notes",  // --- notes ---
    "Hopper", // --- hoppers ---
    "Shelf",  // --- shelf sync ---
];
pub const PINNED_ACTIONS: [&str; 4] = [
    "Quote this version",
    "Fork this pin",
    "Diff vs now",
    "Back to current",
];

/// --- private items --- The chip that raises a private post to public, and
/// its one-sentence tooltip. Here rather than in `reading::private`, because
/// this module is compiled into blyg-web and that one is not
/// (`reading::private` re-exports them as `RAISE` and `RAISE_TIP`).
pub const RAISE_PUBLIC: &str = "Make public";
pub const RAISE_PUBLIC_TIP: &str = "Publishes this post publicly as v1. A private version is never raised by changing its      status: this is a fresh publish, and it cannot be made private again.";

/// What an action row needs to know to label itself.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActionCtx {
    /// The post comes from a blyg (transcludable), not an RSS feed.
    pub blyg: bool,
    /// The version on screen (a pin's number on a pinned view).
    pub version: u32,
    /// The current version's number.
    pub current: u32,
    /// Pinned versions the pill can step to, oldest first.
    pub pins: Vec<u32>,
    /// The current version is itself pinned: the pill shows it once, as
    /// the current version, so Fork forks it from there.
    pub current_pinned: bool,
    /// --- shelf sync --- the post is on your shelf.
    pub shelved: bool,
}

/// One chip in the action row: what it says, what it makes (one plain
/// sentence, for the tooltip), and whether it can be clicked.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionChip {
    pub id: &'static str,
    pub label: String,
    pub tip: String,
    pub enabled: bool,
}

/// Label each action with the protocol primitive it creates (issue #3):
/// Reply makes a stub (`stub_of`), Quote puts `![[id]]` in a thread of
/// yours, and Fork (`forked_from`) descends from pins only.
pub fn action_chip(id: &'static str, cx: &ActionCtx) -> ActionChip {
    let on = |label: &str, tip: String| ActionChip {
        id,
        label: label.into(),
        tip,
        enabled: true,
    };
    match id {
        "Quote" if cx.blyg => on(
            "Quote into a thread",
            "Adds ![[…]] to a thread of yours (the draft open, or a new one): \
             a quote, snapshotted when you publish."
                .into(),
        ),
        "Quote" => on(
            "Quote into a thread",
            "Adds a quoted excerpt with a link to a thread of yours \
             (feed posts can't be transcluded)."
                .into(),
        ),
        "Reply" => on(
            "Reply",
            "Starts a new thread of yours that replies to this post, \
             with the post quoted at the top."
                .into(),
        ),
        "AI reply" => on(
            "AI reply",
            "A reply with an AI-drafted answer for you to review; nothing is published.".into(),
        ),
        // A pinned current version is a pin: the pill has no separate
        // 📌 entry to step to, so Fork works here.
        "Fork" if cx.current_pinned => on(
            "Fork this pin",
            format!(
                "Makes a new thread draft of yours from 📌 v{}'s text (the current version \
                 is pinned), recorded as forked from it (forked_from).",
                cx.current
            ),
        ),
        "Fork" => ActionChip {
            id,
            label: "Fork".into(),
            tip: fork_needs_pin(cx),
            enabled: false,
        },
        // Named for what it makes, not for a relation: Reply is the one
        // "I am responding" action. Blyg posts only (feed posts have no id).
        "Link post" => on(
            "Link post · new fragment",
            "Starts a new fragment of yours containing [[…]], a plain link to this post: \
             not a reply."
                .into(),
        ),
        // The studio's 'public permalink ↗' (authoring.tsx:2598).
        "Open on web" => on(
            "Open Public Permalink",
            "Opens this post's page in your browser.".into(),
        ),
        // --- notes ---
        "Notes" if cx.blyg => on(
            "→ Notes",
            crate::keymap::hint(
                "Adds this post to your notes drawer (![[…]]), or quotes the passage \
                 you selected in it. ⇧⌘N opens the notes.",
            )
            .into(),
        ),
        "Notes" => on(
            "→ Notes",
            crate::keymap::hint(
                "Adds a link to this post to your notes drawer, or quotes the passage \
                 you selected in it. ⇧⌘N opens the notes.",
            )
            .into(),
        ),
        // --- hoppers ---
        "Hopper" => on(
            "Add to Hopper…",
            "Puts this post in one of your hoppers, or takes it out (h). A public hopper \
             shows it on its page."
                .into(),
        ),
        // --- shelf sync --- the studio's words since 0.68 ("+ save", "✓ saved").
        "Shelf" if cx.shelved => on(
            "✓ Saved",
            "Removes this post from Saved (Reading › Saved). Saved syncs with your \
             blyg when it keeps it."
                .into(),
        ),
        "Shelf" => on(
            "+ Save",
            "Keeps this post to hand in Saved (Reading › Saved), in your order. Saved \
             syncs with your blyg when it keeps it."
                .into(),
        ),
        // --- catch up --- shown only when the post draws on something.
        "Catch up" => on(
            "Catch up",
            crate::keymap::hint(
                "Lays out the conversation that leads to this post, oldest first, \
                 each post in its own words (⇧C). Nothing is fetched or sent.",
            )
            .into(),
        ),
        // --- quote targets --- a post shown without a subscription.
        "Subscribe" => on(
            "Subscribe",
            "Follows this blyg, so its posts come to your reading list (private to you).".into(),
        ),
        "Quote this version" => on(
            "Quote this version",
            format!(
                "Adds 📌 v{}'s text as a > quote linking to the pin, in a thread of yours \
                 (![[…]] would always show the current version).",
                cx.version
            ),
        ),
        "Fork this pin" => on(
            "Fork this pin",
            format!(
                "Makes a new thread draft of yours from 📌 v{}'s text, recorded as forked \
                 from it (forked_from).",
                cx.version
            ),
        ),
        "Diff vs now" => on(
            "Diff vs now",
            format!(
                "Shows what changed between 📌 v{} and the current v{}.",
                cx.version, cx.current
            ),
        ),
        "Back to current" => on(
            "Back to current",
            format!("Shows the current version, v{}, again.", cx.current),
        ),
        // --- private items --- raise this private post to public.
        RAISE_PUBLIC => on(RAISE_PUBLIC, RAISE_PUBLIC_TIP.into()),
        other => on(other, String::new()),
    }
}

/// Whether a chip stays in the row under an open post. The rest (AI reply,
/// Fork, Link post, Open on web, → Notes, Hopper ›, + Add to shelf, the
/// other Background choices) sit behind one "⋯ More" chip, so the row fits on one line. Their
/// keys (h, t, b, q, …) work as before. A pinned view's chips all stay.
pub fn primary_chip(id: &str) -> bool {
    matches!(
        id,
        "Quote"
            | "Reply"
            | "Catch up"
            | "Subscribe"
            // --- private items --- the notebook's one action stays in the row.
            | RAISE_PUBLIC
            // The Background chip itself (`background::PLACE`).
            | "Background"
            | "Quote this version"
            | "Fork this pin"
            | "Diff vs now"
            | "Back to current"
    )
}

/// The chips in the row, and those behind "⋯ More", in their order.
pub fn split_chips(chips: Vec<ActionChip>) -> (Vec<ActionChip>, Vec<ActionChip>) {
    chips.into_iter().partition(|c| primary_chip(c.id))
}

/// Why Fork is greyed out on the current version, and where to go instead.
pub fn fork_needs_pin(cx: &ActionCtx) -> String {
    match cx.pins.last() {
        Some(pin) => format!(
            "Fork needs a pinned version: pick 📌 v{pin} in ‹ v{} ▾ › (or press [), \
             then Fork this pin.",
            cx.current
        ),
        None => "Fork needs a pinned version, and this post has none: \
                 forks descend from pins only."
            .into(),
    }
}

/// Keep only what may be shown: the current version and pinned versions,
/// oldest first (the backend already filters; this is belt and braces).
pub fn shown(versions: &[RemoteVersion]) -> Vec<RemoteVersion> {
    let mut v: Vec<RemoteVersion> = versions.iter().filter(|v| v.openable()).cloned().collect();
    v.sort_by_key(|v| v.version);
    v
}

/// Index of the current version in `shown` (the newest when none is marked).
pub fn current_ix(shown: &[RemoteVersion]) -> Option<usize> {
    shown
        .iter()
        .position(|v| v.current)
        .or_else(|| shown.len().checked_sub(1))
}

/// A version in words: "Version 3, pinned, Dec 10".
fn version_said(v: &RemoteVersion, date: Option<String>) -> String {
    let mut said = format!("Version {}", v.version);
    let marks = [(v.pinned || !v.current, "pinned"), (v.current, "current")];
    for (_, word) in marks.into_iter().filter(|(on, _)| *on) {
        said.push_str(&format!(", {word}"));
    }
    if let Some(d) = date {
        said.push_str(&format!(", {d}"));
    }
    said
}

pub fn pill(
    shown: &[RemoteVersion],
    ix: usize,
    now: chrono::DateTime<chrono::Utc>,
) -> Option<Pill> {
    let v = shown.get(ix)?;
    let date = |v: &RemoteVersion| crate::vm::relative_time(&v.at, now);
    let pinned_view = !v.current;
    let label = if v.current && v.pinned {
        format!("📌 v{} · current ▾", v.version)
    } else if v.current {
        format!("v{} · current ▾", v.version)
    } else {
        format!("📌 v{} · {} ▾", v.version, date(v))
    };
    let entries = shown
        .iter()
        .enumerate()
        .rev()
        .map(|(i, v)| {
            let l = if v.current && v.pinned {
                format!("📌 v{} · current", v.version)
            } else if v.current {
                format!("v{} · current", v.version)
            } else {
                format!("📌 v{}", v.version)
            };
            (l, date(v), i, version_said(v, Some(date(v))))
        })
        .collect();
    Some(Pill {
        label,
        said: version_said(v, pinned_view.then(|| date(v))),
        pinned: pinned_view,
        can_older: ix > 0,
        can_newer: ix + 1 < shown.len(),
        entries,
        actions: if pinned_view {
            PINNED_ACTIONS.to_vec()
        } else {
            CURRENT_ACTIONS.to_vec()
        },
    })
}

/// Every string the pill and its dropdown can display.
#[cfg(test)]
pub fn pill_strings(p: &Pill) -> Vec<String> {
    let mut out = vec![p.label.clone()];
    for (l, d, ..) in &p.entries {
        out.push(l.clone());
        out.push(d.clone());
    }
    out.extend(p.actions.iter().map(|s| s.to_string()));
    out
}

/// "Quote" on a feed item, which can't be transcluded: its title, then the
/// item's page as the source link, `> — [host](link)`. The link is the
/// feed's, written as anything from outside is ([`crate::app::notes::link`]);
/// without one, the host alone, escaped the same way.
pub fn feed_quote(title: &str, host: &str, link: Option<&str>) -> String {
    match link {
        Some(u) => format!("> {title}\n>\n> — {}", crate::app::notes::link(host, u)),
        None => format!(
            "> {title}\n>\n> — {}",
            crate::vm::escape_outside_title(host)
        ),
    }
}

/// "Quote this version" of a pin: the pin is public forever, so quote its
/// text with a link to the pin document (`![[id]]` always means current).
pub fn quote_pinned(text: &str, host: &str, version: u32, pin_url: Option<&str>) -> String {
    let mut out: String = text
        .trim_end()
        .lines()
        .map(|l| {
            if l.is_empty() {
                ">".to_string()
            } else {
                format!("> {l}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    out.push_str("\n>\n> — ");
    match pin_url {
        Some(u) => out.push_str(&crate::app::notes::link(
            &format!("{host} · 📌 v{version}"),
            u,
        )),
        None => out.push_str(&format!("{host} · 📌 v{version}")),
    }
    out
}

// ---------------------------------------------------------------- own versions

/// A row of your own history (newest first in the browser).
#[derive(Debug, Clone, PartialEq)]
pub struct OwnRow {
    pub version: u32,
    pub note: String,
    pub when: String,
    /// `now`, `📌`, `withdrawn`, or empty.
    pub badge: &'static str,
}

pub fn own_rows(
    versions: &[Version],
    current: u32,
    now: chrono::DateTime<chrono::Utc>,
) -> Vec<OwnRow> {
    let mut v: Vec<OwnRow> = versions
        .iter()
        .map(|v| OwnRow {
            version: v.version,
            note: v
                .note
                .as_deref()
                .filter(|n| !n.trim().is_empty())
                .map(|n| format!("“{}”", n.trim()))
                .unwrap_or_else(|| "no note".into()),
            when: crate::vm::relative_time(&v.published_at, now),
            badge: if v.endcap {
                "withdrawn"
            } else if v.version == current {
                "now"
            } else if v.pinned {
                "📌"
            } else {
                ""
            },
        })
        .collect();
    v.sort_by_key(|r| std::cmp::Reverse(r.version));
    v
}

/// What you can do to your own version `v`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnActions {
    pub can_pin: bool,
    pub already_pinned: bool,
    pub can_restore: bool,
    /// The current version, while the post has unpublished edits: restoring
    /// it is Discard changes.
    pub can_discard: bool,
    /// --- own fork --- "Fork this pin" is live (a pin of yours), or shown
    /// greyed ("Pin one in ⌘Y to fork it"); `None`: not offered at all
    /// (`own::FORK_OWN` off, or a withdrawal marker).
    pub fork: Option<bool>,
}

/// One control on your own version. Forking your own post is offered here
/// only, as "Fork this pin" on a pinned version (blygger-studio's version
/// history offers the same): protocol 0.4 §5.6 lets a fork descend from a
/// pin of yours, `forked_from` naming your own origin ("REQUIRED, even when
/// it is the publisher's own"). The reading pane and the Posts view offer
/// no Fork on your own posts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnAction {
    /// "Pinned ✓" (a label, not a button).
    Pinned,
    Pin,
    /// --- own fork --- a new draft from this pin (`forked_from`).
    Fork,
    /// --- own fork --- greyed on an unpinned version.
    ForkNeedsPin,
    Restore,
    /// Restore the current version: "Discard changes…".
    Discard,
}

/// The tooltip on a greyed "Fork this pin" of your own.
pub const OWN_FORK_NEEDS_PIN: crate::platform_text::Text =
    crate::platform_text::ui_text("Pin one in ⌘Y to fork it");

impl OwnAction {
    pub fn label(self, v: u32) -> String {
        match self {
            OwnAction::Pinned => "Pinned ✓".into(),
            OwnAction::Pin => format!("📌 Pin v{v}…"),
            OwnAction::Fork | OwnAction::ForkNeedsPin => "Fork this pin".into(),
            OwnAction::Restore => format!("Restore v{v}…"),
            OwnAction::Discard => "Discard changes…".into(),
        }
    }

    /// The control's one-sentence tooltip (empty: none).
    pub fn tip(self, v: u32) -> String {
        match self {
            OwnAction::Fork => format!(
                "Makes a new draft of yours from 📌 v{v}'s text, recorded as forked from it \
                 (forked_from, naming your own blyg)."
            ),
            OwnAction::ForkNeedsPin => OWN_FORK_NEEDS_PIN.get().into(),
            _ => String::new(),
        }
    }
}

impl OwnActions {
    /// The controls shown, in order.
    pub fn list(self) -> Vec<OwnAction> {
        let mut out = Vec::new();
        if self.already_pinned {
            out.push(OwnAction::Pinned);
        }
        if self.can_pin {
            out.push(OwnAction::Pin);
        }
        match self.fork {
            Some(true) => out.push(OwnAction::Fork),
            Some(false) => out.push(OwnAction::ForkNeedsPin),
            None => {}
        }
        if self.can_restore {
            out.push(OwnAction::Restore);
        }
        if self.can_discard {
            out.push(OwnAction::Discard);
        }
        out
    }
}

/// `dirty`: the post has unpublished edits (`vm::has_unpublished_edits`).
pub fn own_actions(v: &Version, current: u32, dirty: bool) -> OwnActions {
    OwnActions {
        can_pin: !v.pinned && !v.endcap,
        already_pinned: v.pinned,
        can_restore: !v.endcap && v.version != current,
        can_discard: !v.endcap && v.version == current && dirty,
        fork: (super::own::FORK_OWN && !v.endcap).then_some(v.pinned),
    }
}

/// The typed word that confirms a pin.
pub const PIN_WORD: &str = "pin";

pub fn pin_confirmed(typed: &str) -> bool {
    typed.trim().eq_ignore_ascii_case(PIN_WORD)
}

// ---------------------------------------------------------------- mentions

/// One mention as listed: who, origin, relation, when. No counts anywhere.
#[derive(Debug, Clone, PartialEq)]
pub struct MentionRow {
    pub id: String,
    pub who: String,
    pub origin: String,
    pub relation: String,
    pub when: String,
    pub new: bool,
    pub hidden: bool,
    pub source: String,
    /// A link notice (studio 0.64): listed apart, under "Linked from",
    /// after the post's responses.
    pub notice: bool,
    /// The post that mentioned yours, as a blyg item (origin, id, version)
    /// when the mention says which one: it opens in the reader.
    pub post: Option<(String, String, Option<u32>)>,
}

pub fn relation_label(r: Option<&str>) -> &'static str {
    match r {
        Some("stub") => "replied",
        Some("transclusion") => "quoted",
        Some("fork") => "forked",
        // Studio 0.41+: the post drew on yours for generated text.
        Some("source") => "drew on it",
        // Studio 0.64: a link notice, said as Studio's "linked".
        Some("link") => "linked to this",
        _ => "mentioned",
    }
}

pub fn mention_row(
    m: &Mention,
    seen: &std::collections::HashSet<String>,
    now: chrono::DateTime<chrono::Utc>,
) -> MentionRow {
    let origin = m.source_origin.clone().unwrap_or_else(|| m.source.clone());
    let who = m
        .source_author
        .as_ref()
        .and_then(|a| a.name.clone())
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| host(&origin));
    MentionRow {
        id: m.id.clone(),
        who,
        origin: host(&origin),
        relation: relation_label(m.relation.as_deref()).into(),
        when: crate::vm::relative_time(&m.first_seen, now),
        new: is_new_mention(m, seen, now),
        hidden: m.hidden,
        source: m.source.clone(),
        notice: blyg_core::outbound::is_link_notice(m.relation.as_deref()),
        post: m
            .source_origin
            .clone()
            .zip(m.source_id.clone())
            .filter(|(o, i)| !o.trim().is_empty() && !i.trim().is_empty())
            .map(|(o, i)| (o, i, m.source_version)),
    }
}

/// New = not yet seen on the Mentions screen this session, and first seen
/// in the last week. Shown as a dot, never a number.
pub fn is_new_mention(
    m: &Mention,
    seen: &std::collections::HashSet<String>,
    now: chrono::DateTime<chrono::Utc>,
) -> bool {
    if seen.contains(&m.id) || m.hidden {
        return false;
    }
    chrono::DateTime::parse_from_rfc3339(&m.first_seen)
        .map(|t| (now - t.with_timezone(&chrono::Utc)).num_days() < 7)
        .unwrap_or(false)
}

/// Group mentions under the post they point at: (post title, local item,
/// rows), in the order of each group's newest mention.
pub fn group_mentions<'a>(
    rows: Vec<(MentionRow, &'a Mention)>,
    items: &'a [Item],
) -> Vec<(String, Option<&'a Item>, Vec<MentionRow>)> {
    let mut out: Vec<(String, Option<&Item>, Vec<MentionRow>)> = Vec::new();
    let mut targets: Vec<String> = Vec::new();
    for (row, m) in rows {
        let at = match targets.iter().position(|t| *t == m.target_item_id) {
            Some(i) => i,
            None => {
                let item = items.iter().find(|i| {
                    i.server_id
                        .as_ref()
                        .is_some_and(|s| s.0 == m.target_item_id)
                });
                let title = item
                    .map(|i| i.title().to_string())
                    .unwrap_or_else(|| m.target_item_id.clone());
                targets.push(m.target_item_id.clone());
                out.push((title, item, Vec::new()));
                out.len() - 1
            }
        };
        out[at].2.push(row);
    }
    // A post's link notices come after its responses, each side in order.
    for (_, _, rows) in &mut out {
        rows.sort_by_key(|r| r.notice);
    }
    out
}

// ---------------------------------------------------------------- quote picker

/// Can `item` take a quote? Transclusion is valid only in threads.
pub fn can_quote_into(item: Option<&Item>) -> bool {
    item.is_some_and(|i| i.kind == Kind::Thread)
}

/// Insert `![[id]]` on its own line at byte `cursor`. Returns the new text
/// and the caret after the inserted line.
#[cfg(test)]
pub fn insert_transclusion(text: &str, cursor: usize, id: &str) -> (String, usize) {
    insert_directive(text, cursor, &format!("![[{id}]]"))
}

/// Insert a directive (`![[id]]` or `![[id | label]]`) on its own line at
/// byte `cursor`. Returns the new text and the caret after the inserted line.
pub fn insert_directive(text: &str, cursor: usize, directive: &str) -> (String, usize) {
    let cursor = floor_boundary(text, cursor.min(text.len()));
    let (before, after) = text.split_at(cursor);
    let mut out = String::with_capacity(text.len() + directive.len() + 2);
    out.push_str(before);
    if !before.is_empty() && !before.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(directive);
    let caret_line_end = out.len();
    if !after.starts_with('\n') {
        out.push('\n');
    }
    out.push_str(after);
    (out, caret_line_end + 1)
}

fn floor_boundary(s: &str, mut i: usize) -> usize {
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// A reply stub: a thread that transcludes what it answers, the whole post
/// (studio 0.31; the stub editor then offers a passage instead).
pub fn stub_body(remote_id: &str) -> String {
    blyg_render::stub_quote::stub_body(remote_id)
}

/// --- quote labels --- The label a quote of `r` is written with
/// (`![[id | label]]`, studio 0.47): the picker's rule
/// ([`blyg_core::pick::pick_label`]), so a quote from Reading and a pick
/// read the same: the opening heading, else the title (the quoted excerpt
/// when the title is too long to be a label).
pub fn quote_label(r: &ReadingItem) -> String {
    let html = if r.content_html.trim().is_empty() {
        blyg_render::render_markdown(&r.content_md)
    } else {
        r.content_html.clone()
    };
    let title = post_title(r);
    blyg_core::pick::pick_label(
        Some(title.as_str()).filter(|t| *t != "…"),
        blyg_core::pick::link_label(&html, r.kind),
    )
}

/// `![[id | label]]` for `r` ([`quote_label`]); bare `![[id]]` when the
/// blyg is below studio 0.47 (`below`), so the post doesn't wait.
pub fn quote_directive(r: &ReadingItem, below: bool) -> String {
    let label = quote_label(r);
    blyg_core::grammar::directive_source(
        &r.remote_id,
        blyg_core::floor::picker_label(below, &label),
    )
}

/// A link post: a new fragment holding `[[id]]`, a plain link that declares
/// nothing on the wire (no `stub_of`, no mention). Not a reply: that's a stub.
pub fn link_post_body(remote_id: &str) -> String {
    format!("{}\n\n", blyg_core::grammar::link_source(remote_id, None))
}

/// A partial transclusion: the directive with the (normalized) passage
/// attached as a blockquote, no blank line between (spec §16.4).
pub fn partial_quote(remote_id: &str, selection: &str) -> String {
    format!("![[{remote_id}]]\n{}", quote_lines(selection))
}

/// Where a quoted passage came from (universal quoting).
#[derive(Debug, Clone, PartialEq)]
pub enum QuoteSource {
    /// A blyg post we hold: its id, the HTML a passage is checked against,
    /// and its page (for the plain form).
    Blyg {
        id: String,
        html: String,
        title: String,
        url: Option<String>,
    },
    /// Any other page (or your notes: no `url`, maybe no title).
    Page { title: String, url: Option<String> },
}

/// A highlighted passage as Markdown to put in a draft, without the blank
/// line after it (the caller adds that); `None` for an empty selection.
///
/// - from a blyg post, into a thread, and the passage really is in the post
///   we hold: a partial transclusion, [`partial_quote`];
/// - otherwise (a fragment can't transclude, a web page, notes): the passage
///   as a blockquote, one `>` block per line ([`quote_lines`]), then a
///   source line inside the quote, `> — [title](url)`, when there's a page
///   to link (or just the title when there's only that).
pub fn quote_block(selection: &str, source: &QuoteSource, into_thread: bool) -> Option<String> {
    let typed = normalize_selection(selection);
    // NFC before the substring test (spec §5, decision #103): the source is
    // NFC when its publisher followed the SHOULD; the source itself is never
    // normalized (readers MUST NOT), so a selection from a source that isn't
    // NFC still matches as typed.
    let sel = blyg_core::text::nfc(&typed).into_owned();
    if sel.is_empty() {
        return None;
    }
    if let QuoteSource::Blyg { id, html, .. } = source
        && into_thread
    {
        let text = selection_text(html);
        if let Some(passage) = [&sel, &typed]
            .into_iter()
            .find(|p| text.contains(p.as_str()))
        {
            return Some(partial_quote(id, passage));
        }
    }
    let (title, url) = match source {
        QuoteSource::Blyg { title, url, .. } | QuoteSource::Page { title, url } => (title, url),
    };
    let q = quote_lines(&sel);
    Some(match url {
        Some(u) => format!("{q}\n>\n> — {}", crate::app::notes::link(title, u)),
        None if !title.trim().is_empty() => format!("{q}\n>\n> — {}", title.trim()),
        None => q,
    })
}

/// The held blyg post a web page shows, if any: same origin, and one of the
/// URL's path segments is the post's id (`/t/{id}/`, `/items/{id}.json`, …).
pub fn blyg_item_for_url<'a>(
    url: &str,
    rows: &'a [ReadingItem],
    subs: &[Subscription],
) -> Option<&'a ReadingItem> {
    let path_of = |u: &str| -> Option<(String, String)> {
        // A page's URL and an origin, both in the one spelling (§12.2,
        // §15.4 step 2) before they're compared.
        let u = &blyg_core::origin::fold_url(u)?;
        let host = crate::vm::url_host(u)?;
        let rest = u.split_once("://")?.1;
        let path = rest.split_once('/').map_or("", |(_, p)| p);
        let path = path.split(['?', '#']).next().unwrap_or("");
        Some((host, format!("/{path}")))
    };
    let (host, path) = path_of(url)?;
    rows.iter().find(|r| {
        let blyg = subs
            .iter()
            .find(|s| s.id == r.subscription_id)
            .is_none_or(|s| s.kind == SubscriptionKind::Blyg);
        let Some((rhost, base)) = path_of(&r.origin) else {
            return false;
        };
        blyg && rhost == host
            && path.starts_with(base.trim_end_matches('/'))
            && path
                .split('/')
                .any(|seg| seg.trim_end_matches(".json") == r.remote_id)
    })
}

/// A normalized selection as an attached blockquote: one `>` block per line,
/// a bare `>` line between them (studio `quoteLines`).
pub fn quote_lines(selection: &str) -> String {
    selection
        .split('\n')
        .map(|l| format!("> {l}"))
        .collect::<Vec<_>>()
        .join("\n>\n")
}

/// The studio's `selectionText` / `normalizeSelection`, shared with the
/// preview renderer so a stub is checked by the same rule publish uses.
pub use blyg_render::{normalize_selection, selection_text};

// ---------------------------------------------------------------- site settings

/// The schemes an author link may have: the ones the studio follows
/// (`FOLLOWABLE`, `src/util.ts:102`, other repo: blygger-studio), which its
/// `PATCH /api/settings` checks every link against.
const LINK_SCHEMES: [&str; 3] = ["http", "https", "mailto"];

/// An absolute URL a reader can follow without running anything (the
/// studio's `isFollowableUrl`): it parses, and its scheme is one of
/// [`LINK_SCHEMES`] (in any case: the parser lowers it).
fn followable(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| LINK_SCHEMES.contains(&u.scheme()))
}

/// `label | url` lines ⇄ author links (one per line; blank lines skipped).
pub fn parse_links(text: &str) -> Result<Vec<blyg_core::AuthorLink>, String> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let wrong = || {
            format!(
                "line {}: write it as  Label | https://… (or mailto:…)",
                n + 1
            )
        };
        let Some((label, url)) = line.split_once('|') else {
            return Err(wrong());
        };
        let (label, url) = (label.trim(), url.trim());
        if label.is_empty() || !followable(url) {
            return Err(wrong());
        }
        out.push(blyg_core::AuthorLink {
            label: label.into(),
            url: url.into(),
        });
    }
    Ok(out)
}

pub fn format_links(links: &[blyg_core::AuthorLink]) -> String {
    links
        .iter()
        .map(|l| format!("{} | {}", l.label, l.url))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rv(version: u32, pinned: bool, current: bool) -> RemoteVersion {
        RemoteVersion {
            version,
            at: "2026-09-20T10:00:00Z".into(),
            note: None,
            pinned,
            current,
            media: vec![],
            lineage: Default::default(),
        }
    }

    #[test]
    fn pill_never_contains_unpinned_versions() {
        let log = vec![
            rv(1, true, false),
            rv(2, false, false),
            rv(3, true, false),
            rv(4, false, false),
            rv(5, false, true),
        ];
        let s = shown(&log);
        assert_eq!(s.iter().map(|v| v.version).collect::<Vec<_>>(), [1, 3, 5]);
        let now = chrono::Utc::now();
        for ix in 0..s.len() {
            let p = pill(&s, ix, now).unwrap();
            for text in pill_strings(&p) {
                assert!(
                    !text.contains("v2") && !text.contains("v4"),
                    "unpinned version leaked: {text}"
                );
            }
        }
        let cur = pill(&s, 2, now).unwrap();
        assert_eq!(cur.label, "v5 · current ▾");
        assert_eq!(cur.actions, CURRENT_ACTIONS);
        assert!(cur.can_older && !cur.can_newer);
        let pinned = pill(&s, 1, now).unwrap();
        assert!(pinned.label.starts_with("📌 v3"));
        assert_eq!(pinned.actions, PINNED_ACTIONS);
    }

    #[test]
    fn transclusion_goes_on_its_own_line() {
        assert_eq!(insert_transclusion("", 0, "X").0, "![[X]]\n");
        let (t, c) = insert_transclusion("Hello world", 5, "X");
        assert_eq!(t, "Hello\n![[X]]\n world");
        assert_eq!(&t[c..], " world");
        assert_eq!(insert_transclusion("a\n", 2, "X").0, "a\n![[X]]\n");
        let (t, c) = insert_directive("Hello world", 5, "![[X | a note]]");
        assert_eq!(t, "Hello\n![[X | a note]]\n world");
        assert_eq!(&t[..c], "Hello\n![[X | a note]]\n");
    }

    #[test]
    fn links_round_trip() {
        let l =
            parse_links("Feed | https://blyg.example.com/feed.json\n\nHome | https://example.com")
                .unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(parse_links(&format_links(&l)).unwrap(), l);
        assert!(parse_links("nope").is_err());
    }

    #[test]
    fn pin_word() {
        assert!(pin_confirmed(" pin "));
        assert!(pin_confirmed("PIN"));
        assert!(!pin_confirmed("pi"));
        assert!(!pin_confirmed(""));
    }

    /// --- follow-ups --- Fork descends from pins only, and other people's
    /// unpinned versions never reach any control (pill, actions, AI reply).
    #[test]
    fn fork_and_ai_reply_only_where_allowed_on_others_posts() {
        let log = vec![
            rv(1, false, false),
            rv(2, true, false),
            rv(3, false, false),
            rv(4, false, false),
            rv(5, false, true),
        ];
        let s = shown(&log);
        assert!(s.iter().all(|v| v.pinned || v.current), "{s:?}");
        let now = chrono::Utc::now();
        for ix in 0..s.len() {
            let pm = pill(&s, ix, now).unwrap();
            let v = &s[ix];
            assert_eq!(
                pm.actions.contains(&"Fork this pin"),
                !v.current && v.pinned
            );
            // "AI reply" answers the current version only.
            assert_eq!(pm.actions.contains(&"AI reply"), v.current);
            for (label, _, i, _) in &pm.entries {
                assert!(s[*i].pinned || s[*i].current, "{label}");
                assert!(!label.contains("v1") && !label.contains("v3") && !label.contains("v4"));
            }
        }
        assert!(!CURRENT_ACTIONS.contains(&"Fork this pin"));
        assert!(!PINNED_ACTIONS.contains(&"AI reply"));
    }

    /// Your own history: every version can be restored or pinned; a pin
    /// offers "Fork this pin" (protocol 0.4 §5.6), an unpinned version shows
    /// it greyed with "Pin one in ⌘Y to fork it", a withdrawal marker not at
    /// all. This is the only Fork your own posts get.
    #[test]
    fn own_versions_fork_from_pins_only() {
        for (pinned, endcap, version) in [
            (false, false, 1),
            (true, false, 2),
            (false, false, 3),
            (false, true, 4),
            (false, false, 5),
        ] {
            let v = Version {
                version,
                published_at: "2026-09-20T10:00:00Z".into(),
                note: None,
                pinned,
                endcap,
            };
            let a = own_actions(&v, 5, false);
            let list = a.list();
            match (pinned, endcap) {
                (true, _) => {
                    assert!(list.contains(&OwnAction::Fork));
                    assert!(!list.contains(&OwnAction::ForkNeedsPin));
                }
                (false, false) => {
                    assert!(list.contains(&OwnAction::ForkNeedsPin));
                    assert_eq!(
                        OwnAction::ForkNeedsPin.tip(version),
                        OWN_FORK_NEEDS_PIN.get()
                    );
                }
                (false, true) => assert!(list.is_empty(), "{list:?}"),
            }
            if !pinned && !endcap && version != 5 {
                assert_eq!(
                    list,
                    [OwnAction::Pin, OwnAction::ForkNeedsPin, OwnAction::Restore]
                );
            }
        }
    }

    /// The current version offers no Restore, but with unpublished edits
    /// it offers Discard changes (the same path as ⌥⌘Z).
    #[test]
    fn the_current_version_discards_changes_when_dirty() {
        let v = |version, endcap| Version {
            version,
            published_at: "2026-09-20T10:00:00Z".into(),
            note: None,
            pinned: false,
            endcap,
        };
        assert_eq!(
            own_actions(&v(5, false), 5, false).list(),
            [OwnAction::Pin, OwnAction::ForkNeedsPin]
        );
        assert_eq!(
            own_actions(&v(5, false), 5, true).list(),
            [OwnAction::Pin, OwnAction::ForkNeedsPin, OwnAction::Discard]
        );
        assert_eq!(OwnAction::Discard.label(5), "Discard changes…");
        // A past version restores, edits or not; an endcap does neither.
        assert_eq!(
            own_actions(&v(4, false), 5, true).list(),
            [OwnAction::Pin, OwnAction::ForkNeedsPin, OwnAction::Restore]
        );
        assert!(own_actions(&v(5, true), 5, true).list().is_empty());
    }

    /// The reading search: title, author, origin and text, any case; an
    /// item held only as HTML is searched by its visible text, not its tags.
    #[test]
    fn search_matches_title_author_origin_and_text() {
        let r = ReadingItem {
            subscription_id: "s".into(),
            remote_id: "01K2KIT0KITES0000000000001".into(),
            subscription_title: "Kit's field notes".into(),
            origin: "https://kit.blyg.example.com/".into(),
            kind: Kind::Thread,
            state: "current".into(),
            version: 1,
            created: None,
            updated: None,
            observed_at: "2026-09-20T10:00:00Z".into(),
            content_md: String::new(),
            content_html: "<h1>On kites</h1><p class=\"lede\">Wind &amp; string.</p>".into(),
            author: Some(blyg_core::Author {
                name: Some("Kit Moreno".into()),
                extra: Default::default(),
                url: None,
            }),
            page: None,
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
        for q in [
            "",
            "  ",
            "KITES",
            "wind & string",
            "moreno",
            "field notes",
            "kit.blyg",
        ] {
            assert!(matches_query(&r, q), "{q:?}");
        }
        for q in ["lede", "class", "h1", "zeppelin"] {
            assert!(!matches_query(&r, q), "{q:?} is markup or absent");
        }
        let mut md = r.clone();
        md.content_md = "Paper and bamboo.".into();
        assert!(matches_query(&md, "bamboo"));
        assert_eq!(filter(&[r.clone(), md, r], "bamboo"), [1]);
        assert_eq!(no_match(" kites  "), "No posts match “kites”");
    }

    /// The quote picker offers someone else's post as the current version
    /// only (`![[id]]`, snapshotted at publish): no version choice at all.
    #[test]
    fn quote_picker_offers_only_current_posts() {
        let sub = Subscription {
            id: "s".into(),
            kind: SubscriptionKind::Blyg,
            origin: "https://rue.blyg.example.com/".into(),
            feed_url: "https://rue.blyg.example.com/".into(),
            title: "Rue".into(),
            status: "active".into(),
            in_blogroll: false,
            title_follows_source: true,
            poll: Default::default(),
        };
        let mut r = ReadingItem {
            subscription_id: "s".into(),
            remote_id: "01K2RUE0TRUST0000000000001".into(),
            subscription_title: "Rue".into(),
            origin: "https://rue.blyg.example.com/".into(),
            kind: Kind::Fragment,
            state: "current".into(),
            version: 5,
            created: None,
            updated: None,
            observed_at: "2026-09-20T10:00:00Z".into(),
            content_md: "Current words.".into(),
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
            lineage_known: false,
            source_url: None,
            generated: None,
            background: None,
        };
        let all = blyg_core::PickQuery::default();
        let q = blyg_core::pick::search_in(
            &[],
            std::slice::from_ref(&r),
            std::slice::from_ref(&sub),
            &all,
        );
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].title, "Current words.");
        assert!(!q[0].id.contains('@') && !q[0].id.contains("/v"));
        r.state = "tombstone".into();
        assert!(blyg_core::pick::search_in(&[], &[r], &[sub], &all).is_empty());
    }

    #[test]
    fn status_bar_per_screen() {
        use super::super::View;
        let s = screen_status(View::Reading, 12);
        assert!(!s.post, "no post counter on Reading");
        assert_eq!(s.to_read.as_deref(), Some("12 to read"));
        assert_eq!(screen_status(View::Reading, 0).to_read, None);
        // Mentions: a list, never a count.
        let m = screen_status(View::Mentions, 12);
        assert_eq!((m.post, m.to_read), (false, None));
        let s = screen_status(View::Subscriptions, 12);
        assert_eq!((s.post, s.to_read), (false, None));
        assert!(screen_status(View::Posts, 3).post);
    }

    /// Issue #6: a row shows the post's own date. Subscribing today never
    /// makes an old post say "now"; an author's edit says "edited …".
    #[test]
    fn rows_show_the_posts_own_date() {
        use chrono::{Duration, Utc};
        let now = Utc::now();
        let iso = |d: Duration| (now - d).to_rfc3339();
        let mut r = crate::fake::reading_seed::seed(now).reading.remove(0);
        r.observed_at = iso(Duration::seconds(5)); // just subscribed
        r.created = Some(iso(Duration::hours(3)));
        r.updated = r.created.clone();
        assert_eq!(when_label(&r, now), "3h");
        r.updated = Some(iso(Duration::minutes(20)));
        assert_eq!(when_label(&r, now), "edited 20m ago");
        r.updated = Some(iso(Duration::seconds(10)));
        assert_eq!(when_label(&r, now), "edited just now");
        r.created = Some(iso(Duration::days(40)));
        r.updated = Some(iso(Duration::days(30)));
        assert!(when_label(&r, now).starts_with("edited "));
        assert!(!when_label(&r, now).ends_with("ago"), "a date, not 'ago'");
        // A quick fix right after publishing isn't "edited".
        r.created = Some(iso(Duration::hours(2)));
        r.updated = Some(iso(Duration::hours(2) - Duration::minutes(3)));
        assert_eq!(when_label(&r, now), "1h");
        // No dates at all: the import time is all there is.
        r.created = None;
        r.updated = Some("not a date".into());
        assert_eq!(when_label(&r, now), "now");
    }

    const ID: &str = "0a1b2c3d4e5f6g7h8j9k0m1n2p";

    #[test]
    fn selection_text_keeps_blocks_as_lines() {
        let html = "<h1>On  Tides</h1>\n<p>The sea\nrises &amp; falls.<br/>Twice.</p>\
                    <p></p><script>x()</script><ul><li>one</li><li><em>two</em></li></ul>";
        assert_eq!(
            selection_text(html),
            "On Tides\nThe sea rises & falls.\nTwice.\none\ntwo"
        );
        assert_eq!(
            normalize_selection("  The sea \r\n\n rises  "),
            "The sea\nrises"
        );
    }

    /// Decision #103: a selection is put in NFC before the substring test;
    /// the source is never normalized, so a decomposed source still matches
    /// a selection as typed.
    #[test]
    fn a_selection_is_nfc_before_the_partial_quote_test() {
        let blyg = |html: &str| QuoteSource::Blyg {
            id: ID.into(),
            html: html.into(),
            title: "T".into(),
            url: None,
        };
        let composed = blyg("<p>A caf\u{e9} by the sea.</p>");
        assert_eq!(
            quote_block("cafe\u{301} by", &composed, true).as_deref(),
            Some(format!("![[{ID}]]\n> caf\u{e9} by").as_str())
        );
        let decomposed = blyg("<p>A cafe\u{301} by the sea.</p>");
        assert_eq!(
            quote_block("cafe\u{301} by", &decomposed, true).as_deref(),
            Some(format!("![[{ID}]]\n> cafe\u{301} by").as_str())
        );
        // Not in the post at all: a plain blockquote, in NFC.
        assert_eq!(
            quote_block("the cafe\u{301}", &composed, true).as_deref(),
            Some("> the caf\u{e9}\n>\n> — T")
        );
    }

    #[test]
    fn origins_compare_in_one_spelling_and_show_their_unicode_host() {
        assert_eq!(
            host("https://xn--bcher-kva.example/"),
            "bücher.example (xn--bcher-kva.example)"
        );
        assert_eq!(
            host("https://Rue.blyg.example.com/"),
            "rue.blyg.example.com"
        );
    }

    #[test]
    fn quote_lines_puts_a_bare_marker_between_paragraphs() {
        assert_eq!(quote_lines("one"), "> one");
        assert_eq!(quote_lines("one\ntwo"), "> one\n>\n> two");
    }

    /// Studio 0.8.2: a thread is named in its author's words; one that only
    /// quotes names what it answers.
    #[test]
    fn post_titles_are_the_authors_own_words() {
        let now = chrono::Utc::now();
        let mut r = crate::fake::reading_seed::seed(now).reading.remove(0);
        r.content_md = format!("![[{ID}]]\n> Their sentence.\n\nMy reply.");
        assert_eq!(post_title(&r), "My reply.");
        r.content_md = format!("![[{ID}]]\n> Their sentence.\n");
        r.stub_of = Some(blyg_core::StubOf {
            origin: Some("https://rue.blyg.example.com/".into()),
            id: Some(ID.into()),
            version: Some(1),
            url: None,
            cited: None,
        });
        assert_eq!(post_title(&r), "In response to rue.blyg.example.com");
        r.stub_of = None;
        assert_eq!(post_title(&r), "…");
    }

    #[test]
    fn quote_block_is_partial_only_where_it_can_be() {
        let blyg = QuoteSource::Blyg {
            id: ID.into(),
            html: "<p>High water at 6:12.</p><p>Low at noon.</p>".into(),
            title: "Tides".into(),
            url: Some("https://rue.blyg.example.com/t/x/".into()),
        };
        let sel = "High water at 6:12.\n\nLow at noon.";
        // Into a thread: the partial grammar, no blank line after ![[id]].
        assert_eq!(
            quote_block(sel, &blyg, true).unwrap(),
            format!("![[{ID}]]\n> High water at 6:12.\n>\n> Low at noon.")
        );
        // A fragment can't transclude: the plain quote with a link.
        assert_eq!(
            quote_block("Low at noon.", &blyg, false).unwrap(),
            "> Low at noon.\n>\n> — [Tides](https://rue.blyg.example.com/t/x/)"
        );
        // Not in the post we hold (edited since?): the plain form, even in a thread.
        assert!(
            quote_block("Something else", &blyg, true)
                .unwrap()
                .starts_with("> Something else\n>\n> — [Tides]")
        );
        // A web page: brackets escaped in the link.
        let page = QuoteSource::Page {
            title: "Tide tables [2026]".into(),
            url: Some("https://example.com/t".into()),
        };
        assert_eq!(
            quote_block("  a  passage ", &page, true).unwrap(),
            "> a passage\n>\n> — [Tide tables \\[2026\\]](https://example.com/t)"
        );
        // Notes without a source: the quote alone.
        let bare = QuoteSource::Page {
            title: String::new(),
            url: None,
        };
        assert_eq!(quote_block("mine", &bare, true).unwrap(), "> mine");
        assert_eq!(quote_block(" \n ", &bare, true), None);
    }

    #[test]
    fn a_page_is_a_held_blyg_post_by_origin_and_id() {
        let now = chrono::Utc::now();
        let seed = crate::fake::reading_seed::seed(now);
        let (rows, subs) = (&seed.reading, &seed.subs);
        let r = rows
            .iter()
            .find(|r| r.remote_id == crate::fake::reading_seed::LIN_GARDENS)
            .unwrap();
        let base = r.origin.trim_end_matches('/');
        let id = &r.remote_id;
        for url in [
            format!("{base}/t/{id}/"),
            format!("{base}/items/{id}.json"),
            format!("{base}/f/{id}?utm=x#top"),
        ] {
            assert_eq!(
                blyg_item_for_url(&url, rows, subs).map(|r| &r.remote_id),
                Some(id),
                "{url}"
            );
        }
        assert!(blyg_item_for_url(&format!("{base}/"), rows, subs).is_none());
        assert!(
            blyg_item_for_url(&format!("https://other.example.com/t/{id}/"), rows, subs).is_none()
        );
    }

    #[test]
    fn link_post_is_a_plain_link() {
        assert_eq!(link_post_body(ID), format!("[[{ID}]]\n\n"));
    }
}

#[cfg(test)]
mod search_tests {
    use super::lower_contains;

    /// Same answers as lowercasing the text first, the edge cases included.
    #[test]
    fn lower_contains_matches_lowercasing() {
        let cases = [
            ("The Garden", "garden"),
            ("THE GARDEN", "den"),
            ("gardener", "gardens"),
            ("", "a"),
            ("abc", ""),
            ("Café Society", "café"),
            ("CAFÉ", "café"),
            ("“Quoted” Words", "quoted"),
            ("20 \u{212A}elvin", "kelvin"),
            ("\u{130}stanbul", "i\u{307}stanbul"),
            ("\u{130}stanbul", "stanbul"),
            ("naïve", "naive"),
            ("ab", "abc"),
        ];
        for (hay, q) in cases {
            assert_eq!(
                lower_contains(hay, q),
                hay.to_lowercase().contains(q),
                "{hay:?} / {q:?}"
            );
        }
    }
}

#[cfg(test)]
mod link_notice_tests {
    use super::{Mention, group_mentions, mention_row};

    #[test]
    fn link_notices_are_labelled_and_listed_after_the_responses() {
        let now = chrono::Utc::now();
        let m = |id: &str, rel: &str, hours: i64| Mention {
            id: id.into(),
            target_item_id: "01OWN".into(),
            status: "verified".into(),
            relation: Some(rel.into()),
            source: format!("https://rue.blyg.example.com/t/{id}"),
            source_origin: Some("https://rue.blyg.example.com/".into()),
            source_id: Some(id.into()),
            source_kind: Some("thread".into()),
            source_version: Some(1),
            source_author: None,
            first_seen: (now - chrono::Duration::hours(hours)).to_rfc3339(),
            verified_at: None,
            hidden: false,
        };
        // Newest first, as the screen sorts them: a notice in between.
        let ms = [m("a", "stub", 1), m("b", "link", 2), m("c", "fork", 3)];
        let seen = Default::default();
        let rows: Vec<_> = ms.iter().map(|x| (mention_row(x, &seen, now), x)).collect();
        assert_eq!(rows[1].0.relation, "linked to this");
        assert!(rows[1].0.notice && !rows[0].0.notice);
        let groups = group_mentions(rows, &[]);
        let ids: Vec<&str> = groups[0].2.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["a", "c", "b"]);
    }
}
