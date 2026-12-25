//! The Read tab, the shelf, quick capture and the editor bar's link and quote
//! pickers, as more `Burrow` methods. The rules are the native ones: the
//! reading list's order, titles, badges and dates, reply stubs and partial
//! quotes come from `crates/blyg-app/src/reading/vm.rs` (`crate::reading::vm`);
//! the capture counter from `vm::capture_counter`; the shelf's order from
//! `WebStore::arrange`.

use blyg_core::profile::Relation;
use blyg_core::{Item, Kind, LocalId, ReadingItem, RemoteRef, Status, post_key};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::reading::vm as rvm;
use crate::{Burrow, Outcome, at, json, rfc, vm};

/// Your post's mark in Reading while its working copy isn't what's public.
const UNPUBLISHED: &str = "unpublished edits";

/// One reading row's key, `"subscription id|remote id"`.
pub fn key_of(r: &ReadingItem) -> String {
    format!("{}|{}", r.subscription_id, r.remote_id)
}

#[derive(Serialize)]
pub struct ShelfRow {
    id: String,
    title: String,
    kind: &'static str,
    pill: String,
    when: String,
}

#[derive(Serialize)]
struct ReadRow {
    key: String,
    who: String,
    host: String,
    when: String,
    unread: bool,
    badge: Option<String>,
    title: String,
    /// --- web 0.80 fixes --- The title drawn as written, where marks a
    /// plain title keeps (`~~struck~~`, `^sup^`, `~sub~`, `==mark==`) would
    /// show raw: a card isn't a plain destination. Rendered here and passed
    /// through `sanitize_at`, so it may be `innerHTML`. Null when the
    /// plain title has nothing to draw.
    #[serde(rename = "titleHtml")]
    title_html: Option<String>,
    excerpt: String,
    /// The lineage glyph: `↩` a reply, `⑂` a fork, `❝2` quotes two posts.
    glyph: String,
    hoppers: Vec<String>,
    kind: &'static str,
    /// --- contacts --- In the Mentions feed: why the row is there
    /// ("named you", "quoted you"…). Empty elsewhere.
    why: Vec<&'static str>,
    /// Your own post: never read or unread, so no read controls.
    own: bool,
    /// --- private items --- one of your private posts: no public link,
    /// reply or quote (`parity::notebook`).
    private: bool,
    /// --- web 0.80 --- a stub's "↩ in response to …", or null.
    irt: Option<Irt>,
}

#[derive(Serialize)]
struct ReadView {
    unread: usize,
    /// How many rows match; `rows` holds the first `limit` of them.
    total: usize,
    rows: Vec<ReadRow>,
    empty: Option<String>,
    /// Live, before the reading list was first read: draw a placeholder,
    /// not the empty note (it flashed before the first page arrived).
    loading: bool,
}

#[derive(Serialize)]
struct Lineage {
    text: String,
    /// The key of the row it points at, when that post is held here.
    key: Option<String>,
}

#[derive(Serialize)]
struct ReadPost {
    key: String,
    title: String,
    by: String,
    html: String,
    lineage: Vec<Lineage>,
    drawn_on_by: Vec<Lineage>,
    hoppers: Vec<String>,
    kind: &'static str,
    unread: bool,
    /// A thread can take a quote; Quote opens a new thread either way.
    web_url: Option<String>,
    /// Your own post: no ● Unread, no Background.
    own: bool,
    /// --- private items --- one of your private posts.
    private: bool,
    /// --- web 0.80 --- a stub's "↩ in response to …", or null.
    irt: Option<Irt>,
}

/// --- web 0.80 --- What a stub answers (studio 0.79's `inResponseTo`),
/// worked out from the copies held here with blyg-core's rule
/// (`blyg_core::in_response_to`, as the desktop does): the web reads its
/// list from `GET /api/reading/imported`, which doesn't carry it.
#[derive(Serialize, Clone, Debug)]
pub struct Irt {
    /// "↩ in response to Tide tables".
    text: String,
    /// What comes before the label: "↩ in response to", or "↩ in response
    /// to your post" when it answers a post of yours.
    lead: String,
    /// The target's heading, an excerpt, "a thread"/"a fragment", or (not
    /// held here) its id and blyg.
    label: String,
    /// The reply quotes its target: the link is enough.
    quoted: bool,
    /// The target's opening, only when the reply quotes nothing.
    excerpt: Option<String>,
    /// The same opening as written (formatting, formulas and images kept),
    /// as HTML: the target's Markdown rendered here and passed through
    /// `sanitize_at`, so it may be `innerHTML`. The page clamps it.
    #[serde(rename = "excerptHtml")]
    excerpt_html: Option<String>,
    /// The held copy's reading key, to open it.
    key: Option<String>,
    /// Not held: `{origin, id}` to read it on the peek page.
    peek: Option<serde_json::Value>,
    /// A cited web page, when the stub answers one.
    url: Option<String>,
}

#[derive(Serialize)]
struct Target {
    id: String,
    title: String,
    sub: String,
    label: String,
}

#[derive(Serialize)]
struct HopperRow {
    id: String,
    name: String,
    on: bool,
}

/// A stub the page makes here (`Burrow::reply_to`), not on the blyg.
const LOCAL: &str = r#"{"local":true}"#;

/// Studio's note when a selected passage can't be matched.
pub const STUB_UNMATCHED: &str = "That passage could not be matched to the version this node \
     holds, so the stub quotes the whole post. Choose the passage in the stub editor.";

#[cfg(test)]
thread_local! {
    /// How many excerpts were worked out (each renders the post's
    /// Markdown): counted where the work is done, for the work tests.
    pub(crate) static EXCERPTS_MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The post's text without its markup, for the stream's excerpt: its own
/// words after the title (studio 0.80.0's rule, `excerpt_from_html`): a
/// block quoted from another item is left out, unless the post is only
/// that, and struck, raised and lowered text and images stay visible.
fn excerpt(r: &ReadingItem, title: &str) -> String {
    const CHARS: usize = 220;
    #[cfg(test)]
    EXCERPTS_MADE.with(|n| n.set(n.get() + 1));
    let md = r.content_md.trim();
    // A thread's title is its first line, `# Title`, and `title` is that
    // line's *plain* text: compare the two the same way, or a heading
    // written with Markdown in it ("# A *third* view", a labelled link,
    // inline code) isn't recognised and the card reads its title twice.
    let titled = md
        .lines()
        .next()
        .and_then(blyg_core::plain_title)
        .is_some_and(|l| l == title);
    // The published HTML, where its title is a heading (or there is none):
    // its baked quotes are marked as such. A fragment's title is its first
    // line, which the Markdown says where it ends.
    let heading_title = md
        .lines()
        .next()
        .is_some_and(|l| l.trim_start().starts_with('#'));
    if !r.content_html.trim().is_empty() && (!titled || heading_title) {
        let html = r.content_html.trim_start();
        let html = if titled || heading_text(html).is_some_and(|h| h == title) {
            after_heading(html)
        } else {
            html
        };
        return blyg_render::excerpt_from_html(html, CHARS);
    }
    let body: Vec<&str> = md
        .lines()
        .skip_while(|l| l.trim().is_empty())
        .skip(usize::from(titled))
        .collect();
    // Markdown alone: a quote is its `![[id]]` line and the `>` lines of
    // its passage under it (someone else's words).
    let mut own = Vec::new();
    let mut quoted = Vec::new();
    let mut in_quote = false;
    for l in &body {
        if blyg_core::grammar::directive_ref(l.trim()).is_some() {
            in_quote = true;
            continue;
        }
        if in_quote && l.trim_start().starts_with('>') {
            quoted.push(*l);
            continue;
        }
        in_quote = false;
        own.push(*l);
    }
    let text = |lines: &[&str]| {
        let html = blyg_render::render_markdown(&lines.join("\n"));
        blyg_render::excerpt_from_html(&html, CHARS)
    };
    let mine = text(&own);
    if mine.is_empty() { text(&quoted) } else { mine }
}

/// The plain text of an opening `<h1>`–`<h6>`, if the HTML starts with one.
fn heading_text(html: &str) -> Option<String> {
    let end = heading_end(html)?;
    Some(blyg_render::plain_text_from_html(&html[..end]))
}

/// The HTML after an opening heading (all of it when there's none).
fn after_heading(html: &str) -> &str {
    heading_end(html).map_or(html, |e| &html[e..])
}

fn heading_end(html: &str) -> Option<usize> {
    let b = html.as_bytes();
    let opens = b.len() > 3
        && b[0] == b'<'
        && b[1].eq_ignore_ascii_case(&b'h')
        && (b'1'..=b'6').contains(&b[2])
        && !b[3].is_ascii_alphanumeric();
    if !opens {
        return None;
    }
    let lower = html.to_ascii_lowercase();
    let close = lower.find(&format!("</h{}", b[2] as char))?;
    Some(close + lower[close..].find('>')? + 1)
}

fn glyph(r: &ReadingItem) -> String {
    let refs = r.references();
    if refs.iter().any(|p| p.relation == Relation::Forks) {
        return "⑂".into();
    }
    if refs.iter().any(|p| p.relation == Relation::Stubs) {
        return "↩".into();
    }
    let quotes = refs
        .iter()
        .filter(|p| p.relation == Relation::Quotes)
        .count();
    if quotes > 0 {
        format!("❝{quotes}")
    } else {
        String::new()
    }
}

fn author(r: &ReadingItem) -> String {
    r.author
        .as_ref()
        .and_then(|a| a.name.clone())
        .unwrap_or_else(|| r.subscription_title.clone())
}

impl Burrow {
    /// The stream's excerpt for `r`, made once per text: kept by a
    /// fingerprint of what it's made from (the version, the title, the
    /// Markdown and the HTML), so a list read again works out only the
    /// rows that are new or changed. Each one renders the post's Markdown,
    /// which is most of what a cold open spends drawing the stream.
    fn excerpt_of(&self, r: &ReadingItem, title: &str) -> String {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (r.version, title, &r.content_md, &r.content_html).hash(&mut h);
        let print = h.finish();
        let key = key_of(r);
        if let Some((p, e)) = self.excerpts.borrow().get(&key)
            && *p == print
        {
            return e.clone();
        }
        let e = excerpt(r, title);
        self.excerpts.borrow_mut().insert(key, (print, e.clone()));
        e
    }

    /// `POST /api/items {mode: "response", source, selection?}` for the
    /// imported post `key`, or [`LOCAL`].
    fn stub_response(&self, key: &str, selection: Option<&str>) -> String {
        if !self.is_live() || self.offline || self.is_private_key(key) {
            return LOCAL.into();
        }
        let Some(r) = self.row(key).filter(|r| !blyg_core::own::is_own_row(r)) else {
            return LOCAL.into();
        };
        let mut body = serde_json::json!({
            "mode": "response",
            "source": { "subscriptionId": r.subscription_id, "remoteId": r.remote_id },
        });
        if let Some(sel) = selection {
            body["selection"] = sel.into();
        }
        json(&serde_json::json!({
            "req": { "method": "POST", "path": "/api/items", "body": body },
        }))
    }

    /// --- web 0.80 --- What stub `r` answers, labelled from the copy held
    /// here (`blyg_core::in_response_to`); `None` when it isn't a stub.
    /// Worked out once per change of the rows.
    pub(crate) fn irt_of(&self, r: &ReadingItem) -> Option<Irt> {
        r.stub_of.as_ref()?;
        let key = key_of(r);
        if let Some(i) = self.irts.borrow().get(&key) {
            return i.clone();
        }
        let i = self.irt_worked_out(r);
        self.irts.borrow_mut().insert(key, i.clone());
        i
    }

    fn irt_worked_out(&self, r: &ReadingItem) -> Option<Irt> {
        use blyg_core::in_response_to::{Held, describe, quotes_target, target};
        let mut answer = target(r.stub_of.as_ref()?)?;
        answer.quoted = quotes_target(r, answer.id.as_deref());
        let held_row = answer
            .id
            .as_deref()
            .and_then(|id| self.irt_held(answer.origin.as_deref(), id));
        let held = held_row.map(|h| Held {
            sub: h.subscription_id.clone(),
            kind: h.kind,
            html: h.content_html.clone(),
            md: h.content_md.clone(),
        });
        let a = describe(answer, held);
        let label = match (&a.label, &a.id, &a.url) {
            (Some(l), _, _) => l.clone(),
            (None, Some(id), _) => {
                let short: String = id.chars().take(8).collect();
                match &a.origin {
                    Some(o) => format!("{short}… on {}", rvm::host(o)),
                    None => format!("{short}… on your blyg"),
                }
            }
            (None, None, Some(url)) => url::Url::parse(url)
                .ok()
                .and_then(|u| u.host_str().map(str::to_string))
                .unwrap_or_else(|| url.clone()),
            (None, None, None) => return None,
        };
        // Someone else's words as HTML: rendered here, then cleaned.
        let excerpt_html = a.excerpt_md.as_ref().zip(held_row).map(|(md, h)| {
            crate::studio::sanitize::sanitize_at_playing(
                &blyg_render::render_markdown(md),
                &h.origin,
            )
        });
        let peek = match (&a.origin, &a.id, held_row) {
            (Some(o), Some(id), None) => Some(serde_json::json!({ "origin": o, "id": id })),
            _ => None,
        };
        let lead = if held_row.is_some_and(blyg_core::own::is_own_row) {
            "↩ in response to your post"
        } else {
            "↩ in response to"
        };
        Some(Irt {
            text: format!("{lead} {label}"),
            lead: lead.into(),
            label,
            quoted: a.quoted,
            excerpt: a.excerpt.clone(),
            excerpt_html,
            key: held_row.map(key_of),
            peek,
            url: a.url.clone(),
        })
    }

    /// The held copy of `(origin, id)`: another subscription's post (the
    /// lowest subscription id first, as the studio picks), else one of your
    /// own published posts by id. Never a private one.
    fn irt_held(&self, origin: Option<&str>, id: &str) -> Option<&ReadingItem> {
        let private = self.private_keys();
        let usable = |o: &&ReadingItem| rvm::visible(o) && !private.contains(&key_of(o));
        let imported = origin.and_then(|origin| {
            let want = post_key(origin, id);
            self.rd
                .rows
                .iter()
                .filter(|o| !blyg_core::own::is_own_row(o))
                .filter(|o| post_key(&o.origin, &o.remote_id) == want)
                .filter(usable)
                .min_by(|a, b| a.subscription_id.cmp(&b.subscription_id))
        });
        imported.or_else(|| {
            self.rd
                .rows
                .iter()
                .filter(|o| blyg_core::own::is_own_row(o))
                .filter(|o| o.remote_id.eq_ignore_ascii_case(id))
                .find(usable)
        })
    }

    pub(crate) fn row(&self, key: &str) -> Option<&ReadingItem> {
        self.rd.rows.iter().find(|r| key_of(r) == key)
    }

    /// --- private items --- A reply, quote or link would name a private
    /// post in something published, which the blyg refuses: said here, and
    /// nothing is made.
    fn refuse_private(&self, key: &str) -> Option<String> {
        self.is_private_key(key).then(|| {
            json(&Outcome::Toast {
                message: crate::parity::notebook::NO_PUBLIC_PAGE.into(),
            })
        })
    }

    fn row_by_post(&self, origin: &str, id: &str) -> Option<&ReadingItem> {
        let k = post_key(origin, id);
        self.rd
            .rows
            .iter()
            .find(|r| post_key(&r.origin, &r.remote_id) == k)
    }

    pub(crate) fn shelf_rows(&self, now: chrono::DateTime<chrono::Utc>) -> Vec<ShelfRow> {
        self.store
            .own_shelf()
            .iter()
            .filter_map(|id| self.store.item(id))
            .map(|it| ShelfRow {
                id: it.local_id.0.clone(),
                title: vm::truncate_chars(&vm::item_title(&it), 60),
                kind: vm::kind_label(it.kind),
                pill: vm::pill(&it).0,
                when: vm::relative_time(&it.updated, now),
            })
            .collect()
    }

    /// "Replying to rue.blyg.example.com · title" for a reply stub.
    pub(crate) fn stub_label(&self, it: &Item) -> Option<String> {
        let of = it.stub_of.as_ref()?;
        let host = rvm::host(&of.origin);
        Some(match self.row_by_post(&of.origin, &of.id) {
            Some(r) => format!("↩ Replying to {} · {}", author(r), rvm::post_title(r)),
            None => format!("↩ Replying to {host}"),
        })
    }

    fn open_new(&mut self, id: LocalId) {
        self.new_post = None;
        self.before_new = None;
        self.list.set_query("", self.results(""));
        self.list.select(&id);
        self.touched();
    }

    /// A row of yours whose working copy has edits you haven't published:
    /// its text is the working copy, so it's labelled as such (the
    /// desktop's `vm::version_label`), never as the public version alone.
    fn own_has_edits(&self, r: &ReadingItem) -> bool {
        blyg_core::own::is_own_row(r)
            && self.store.raw().iter().any(|i| {
                i.server_id.as_ref().is_some_and(|s| *s.0 == *r.remote_id)
                    && vm::has_unpublished_edits(i)
            })
    }

    /// Live mode: the reading list in the one list order
    /// (`blyg_core::order`), with your published posts among the rows as
    /// native Burrow lists them (`blyg_core::own`): read, never thumbed,
    /// nothing about them sent. Built again from the posts each time, so a
    /// post you withdrew or edited follows; the hoppers a row of yours was
    /// put in here stay with it. The blyg's own order is never kept.
    pub(crate) fn place_reading_rows(&mut self) {
        self.rows_changed();
        let rows = std::mem::take(&mut self.rd.rows);
        let (old_own, mut theirs): (Vec<_>, Vec<_>) =
            rows.into_iter().partition(blyg_core::own::is_own_row);
        blyg_core::order::sort_reading(&mut theirs);
        let mut own = if self.is_live() {
            let items = self.store.items();
            let origin = self.origin_str();
            // Your published and --- private items --- private posts (in
            // the Feed, Your blyg and Private), never Background.
            let mut own = blyg_core::own::reading_rows(&items, &origin);
            // --- background --- your withdrawn posts, for the Background
            // lens (hidden until the studio's lens places them).
            own.extend(
                items
                    .iter()
                    .filter_map(|i| blyg_core::own::withdrawn_row(i, &origin)),
            );
            own
        } else {
            vec![]
        };
        let mut hoppers: std::collections::HashMap<blyg_core::RemoteId, Vec<String>> = old_own
            .into_iter()
            .map(|o| (o.remote_id, o.hoppers))
            .collect();
        for r in &mut own {
            if let Some(h) = hoppers.remove(&r.remote_id) {
                r.hoppers = h;
            }
        }
        self.rd.rows = blyg_core::own::merge(theirs, own);
        // --- private items --- a private row's version stays 0 whatever
        // its text, so its excerpt isn't kept by version.
        let private = self.private_keys();
        self.excerpts
            .borrow_mut()
            .retain(|k, _| !private.contains(k));
        // --- background --- each row's place, from the lens already held.
        // The lens is NOT stale here. It's worked out from the reading
        // list, the subscriptions and the settings, never from your own
        // posts (native sync's `BACKGROUND_DEPS`, docs/SPEC.md: "not
        // `items`"), and this runs on every own-posts install — so marking
        // it stale here read the whole lens again on every start and after
        // every publish, each read a full scan the studio doesn't
        // short-circuit. `live_reading` marks it stale.
        self.bg_annotate();
    }

    /// The reading rows changed (which there are, or a row's read state,
    /// thumb, hoppers or withdrawal): the stream's order is worked out
    /// again on the next draw.
    pub(crate) fn rows_changed(&mut self) {
        *self.placed.get_mut() = None;
        self.irts.get_mut().clear(); // --- web 0.80 ---
        self.wr.feed.rows_changed(); // --- reader order ---
    }

    /// The stream in its order: [`rvm::ordered`] (withdrawn posts hidden
    /// unless kept, one row per post, edited-since-read first, otherwise
    /// the list order `place_reading_rows` sorted the rows into). Worked
    /// out once per change of the rows, not on every redraw.
    fn placed(&self) -> Vec<&ReadingItem> {
        let rows = &self.rd.rows;
        let mut cache = self.placed.borrow_mut();
        // The length is a guard, not the key: a change keeps it, and every
        // change calls `rows_changed`. Under test each use checks that.
        let order = match cache.take() {
            Some((n, order)) if n == rows.len() => order,
            _ => order_indices(rows),
        };
        #[cfg(test)]
        assert_eq!(
            order,
            order_indices(rows),
            "the reading rows changed without `rows_changed`"
        );
        let out = order.iter().filter_map(|&i| rows.get(i)).collect();
        *cache = Some((rows.len(), order));
        out
    }

    /// --- unread kept --- The unread-only view being drawn (`""`: the view
    /// shows read posts too): unread only, or the All unread source, with
    /// its lens and query.
    fn unread_view(&self, unread_only: bool, query: &str) -> String {
        let unread_source = self.wr.source
            == crate::reading::sources_vm::Source::Smart(crate::reading::sources_vm::Smart::Unread);
        if !unread_only && !unread_source {
            return String::new();
        }
        format!(
            "{}|{:?}|{}|{}",
            crate::web_reading::source_key(&self.wr.source),
            self.wr.lens,
            unread_only,
            query.trim()
        )
    }

    fn set_read_state(&mut self, key: &str, read: Option<u32>) {
        if let Some(r) = self.rd.rows.iter_mut().find(|r| key_of(r) == key) {
            // Yours are never unread, and no read state is sent for them.
            if blyg_core::own::is_own_row(r) {
                return;
            }
            let changed = r.read_version != read;
            r.read_version = read;
            // --- unread kept --- read while an unread-only view shows it.
            if read.is_some() {
                let mut kept = self.unread_kept.borrow_mut();
                if !kept.0.is_empty() {
                    kept.1.insert(key.to_string());
                }
            }
            self.store.read.insert(key.to_string(), read);
            if changed {
                self.rows_changed();
                self.queue_read(key, read);
                self.reading_dirty = true;
            }
        }
    }
}

#[wasm_bindgen]
impl Burrow {
    // ------------------------------------------------------------ reading

    /// The stream: the native order (edited-since-read first, withdrawn
    /// posts hidden unless kept), the reading search, unread only or all.
    pub fn reading_view(&self, now_ms: f64, query: &str, unread_only: bool) -> String {
        self.reading_page(now_ms, query, unread_only, usize::MAX)
    }

    /// [`Burrow::reading_view`]'s first `limit` rows, with the unread count
    /// and how many match in all. The page draws a page of the stream and
    /// asks for more as you scroll, so a redraw costs the rows it shows,
    /// not the thousands it holds.
    pub fn reading_page(
        &self,
        now_ms: f64,
        query: &str,
        unread_only: bool,
        limit: usize,
    ) -> String {
        self.reading_range(now_ms, query, unread_only, 0, limit)
    }

    /// Rows `from..from + limit` of [`Burrow::reading_page`]'s stream: the
    /// next page as you scroll, added below the cards already drawn rather
    /// than drawing them all again.
    pub fn reading_range(
        &self,
        now_ms: f64,
        query: &str,
        unread_only: bool,
        from: usize,
        limit: usize,
    ) -> String {
        let now = at(now_ms);
        let rows = self.placed();
        let unread = rows.iter().filter(|r| r.is_unread()).count();
        // --- unread kept --- a new unread-only view keeps nothing yet.
        let view = self.unread_view(unread_only, query);
        {
            let mut kept = self.unread_kept.borrow_mut();
            if kept.0 != view {
                *kept = (view, Default::default());
            }
        }
        // --- web-reading --- the chosen source and lens.
        let rows = self.wr_filter(rows, now);
        // --- end web-reading ---
        let kept = self.unread_kept.borrow();
        let matching: Vec<&ReadingItem> = rows
            .into_iter()
            .filter(|r| !unread_only || r.is_unread() || kept.1.contains(&key_of(r)))
            .filter(|r| rvm::matches_query(r, query))
            .collect();
        drop(kept);
        let total = matching.len();
        let private = self.private_keys(); // --- private items ---
        let shown: Vec<ReadRow> = matching
            .into_iter()
            .skip(from)
            .take(limit)
            .map(|r| {
                let title = rvm::post_title(r);
                let key = key_of(r);
                ReadRow {
                    why: self.wr_mention_tags(&key),
                    private: private.contains(&key),
                    who: author(r),
                    host: rvm::host(&r.origin),
                    when: rvm::when_label(r, now),
                    unread: r.is_unread(),
                    badge: if private.contains(&key) {
                        Some(crate::parity::notebook::BADGE.into())
                    } else if self.own_has_edits(r) {
                        Some(UNPUBLISHED.into())
                    } else {
                        rvm::badge(r)
                    },
                    own: blyg_core::own::is_own_row(r),
                    excerpt: self.excerpt_of(r, &title),
                    title_html: title_html(r, &title),
                    title,
                    glyph: glyph(r),
                    hoppers: r
                        .hoppers
                        .iter()
                        .filter_map(|h| self.rd.hoppers.iter().find(|x| &x.id == h))
                        .map(|h| h.name.clone())
                        .collect(),
                    kind: vm::kind_label(r.kind),
                    irt: self.irt_of(r),
                    key,
                }
            })
            .collect();
        let loading = self.is_live() && !self.reading_in;
        let empty = (total == 0 && !loading).then(|| {
            if !query.trim().is_empty() {
                rvm::no_match(query)
            } else if let Some(e) = self.wr_empty() {
                // --- web-reading --- what the chosen source says. --- end web-reading ---
                e
            } else if unread_only {
                "Nothing unread. ● shows everything again.".into()
            } else {
                "Nothing to read yet".into()
            }
        });
        json(&ReadView {
            unread,
            total,
            rows: shown,
            empty,
            loading,
        })
    }

    /// A post at full size, marked read. Its HTML is the author's, cleaned
    /// by the app's own sanitiser; a feed item with only text is rendered.
    pub fn open_reading(&mut self, key: &str, now_ms: f64) -> String {
        let Some(r) = self.row(key).cloned() else {
            return "null".into();
        };
        let now = at(now_ms);
        // --- web reading --- unless the blyg counts a post read only
        // when it's marked (`parity::count_read`).
        if self.cr_opening_counts() {
            self.set_read_state(key, Some(r.version));
        }
        // Someone else's words become `innerHTML`: through `sanitize_at_playing`
        // either way, the Markdown rendered here as much as the HTML they
        // sent (a relative link would otherwise point at this origin).
        let html = crate::studio::sanitize::sanitize_at_playing(
            &if r.content_html.trim().is_empty() {
                blyg_render::render_markdown(&r.content_md)
            } else {
                r.content_html.clone()
            },
            &r.origin,
        );
        let label = |rel: Relation, partial: bool| match (rel, partial) {
            (Relation::Stubs, _) => "↩ replies to",
            (Relation::Forks, _) => "⑂ forked from",
            (Relation::Quotes, true) => "❝ quotes a passage of",
            (Relation::Quotes, false) => "❝ quotes",
        };
        let irt = self.irt_of(&r);
        let lineage = r
            .references()
            .into_iter()
            // The "in response to" bar names what a stub answers: not twice.
            .filter(|p| !(irt.is_some() && p.relation == Relation::Stubs))
            .map(|p| {
                let held = self.row_by_post(&p.origin, &p.id);
                let what = match held {
                    Some(t) => format!("{} · {}", author(t), rvm::post_title(t)),
                    None => rvm::host(&p.origin),
                };
                let v = p.version.map(|v| format!(" v{v}")).unwrap_or_default();
                Lineage {
                    text: format!("{} {what}{v}", label(p.relation, p.partial)),
                    key: held.map(key_of),
                }
            })
            .collect();
        let me = post_key(&r.origin, &r.remote_id);
        let private = self.is_private_key(key); // --- private items ---
        let drawn_on_by = self
            .rd
            .rows
            .iter()
            .filter(|o| rvm::visible(o))
            .filter_map(|o| {
                let p = o
                    .references()
                    .into_iter()
                    .find(|p| (p.origin.clone(), p.id.clone()) == me)?;
                let verb = match p.relation {
                    Relation::Stubs => "↩ replied to by",
                    Relation::Forks => "⑂ forked by",
                    Relation::Quotes => "❝ quoted by",
                };
                Some(Lineage {
                    text: format!("{verb} {} · {}", author(o), rvm::post_title(o)),
                    key: Some(key_of(o)),
                })
            })
            .collect();
        json(&ReadPost {
            key: key.to_string(),
            title: rvm::post_title(&r),
            by: format!(
                "{} · {} · {} · {}{}",
                author(&r),
                rvm::host(&r.origin),
                rvm::when_label(&r, now),
                // --- private items --- no public version to name.
                if private {
                    crate::parity::notebook::BADGE.to_string()
                } else {
                    format!("v{}", r.version)
                },
                if self.own_has_edits(&r) {
                    format!(" · {UNPUBLISHED}")
                } else {
                    String::new()
                }
            ),
            html,
            lineage,
            drawn_on_by,
            hoppers: r.hoppers.clone(),
            kind: vm::kind_label(r.kind),
            // --- web reading --- opened, but not counted read.
            unread: !self.cr_opening_counts() && r.to_read(),
            // --- private items --- no public route serves it.
            web_url: if private { None } else { rvm::web_url(&r) },
            own: blyg_core::own::is_own_row(&r),
            private,
            irt,
        })
    }

    /// Swipe right (read) or "mark unread".
    pub fn set_read(&mut self, key: &str, read: bool) -> String {
        let Some(v) = self.row(key).map(|r| r.version) else {
            return json(&Outcome::Nothing);
        };
        self.set_read_state(key, read.then_some(v));
        json(&Outcome::Toast {
            message: if read { "Marked read" } else { "Marked unread" }.into(),
        })
    }

    /// ↩ Reply: a stub thread answering the post, quoting `passage` of it
    /// when one is given (a partial quote, spec §16.4), else the whole post.
    /// It opens in the editor with the caret at the end.
    pub fn reply_to(&mut self, key: &str, passage: &str, now_ms: f64) -> String {
        if let Some(no) = self.refuse_private(key) {
            return no;
        }
        let Some(r) = self.row(key).cloned() else {
            return json(&Outcome::Nothing);
        };
        let body = self
            .quote_md(&r, passage)
            .unwrap_or_else(|| rvm::stub_body(&r.remote_id));
        let stub_of = RemoteRef {
            origin: r.origin.clone(),
            id: r.remote_id.to_string(),
            version: r.version,
            cited: None,
        };
        let id = self.store.insert_thread(
            &format!("{}\n\n", body.trim_end()),
            Some(stub_of),
            &rfc(now_ms),
            now_ms as i64,
        );
        self.open_new(id.clone());
        json(&Outcome::Create { id: id.0 })
    }

    /// ❝ Quote: a new thread quoting the post (labelled, as the picker
    /// labels it) or just `passage` of it.
    pub fn quote_new(&mut self, key: &str, passage: &str, now_ms: f64) -> String {
        if let Some(no) = self.refuse_private(key) {
            return no;
        }
        let Some(r) = self.row(key).cloned() else {
            return json(&Outcome::Nothing);
        };
        let quote = self
            .quote_md(&r, passage)
            .unwrap_or_else(|| rvm::quote_directive(&r, false));
        let id = self.store.insert_thread(
            &format!("\n\n{quote}\n\n"),
            None,
            &rfc(now_ms),
            now_ms as i64,
        );
        self.open_new(id.clone());
        json(&Outcome::Create { id: id.0 })
    }

    /// --- web 0.80 --- What the post `key` answers, for its full view:
    /// the [`Irt`] as JSON, or `null`.
    pub fn rd_irt(&self, key: &str) -> String {
        json(&self.row(key).and_then(|r| self.irt_of(r)))
    }

    /// --- web 0.80 --- Stub on a selected passage, made by the blyg
    /// (studio 0.80.0): `createItem {mode: "response", source, selection}`,
    /// so the passage is checked against the snapshot publish will check.
    /// `{req}`, or `{local: true}` where the stub is made here as before
    /// (nothing selected, the demo, offline, your own post).
    pub fn rd_stub_request(&self, key: &str, passage: &str) -> String {
        let passage = passage.trim();
        if passage.is_empty() {
            return LOCAL.into();
        }
        self.stub_response(key, Some(passage))
    }

    /// The fallback when the blyg can't match the passage: the stub on the
    /// whole post, and studio's words for why. `{req, toast}` or
    /// `{local: true}`.
    pub fn rd_stub_whole_request(&self, key: &str) -> String {
        let r: serde_json::Value =
            serde_json::from_str(&self.stub_response(key, None)).unwrap_or(serde_json::Value::Null);
        if r.get("req").is_none() {
            return LOCAL.into();
        }
        json(&serde_json::json!({ "req": r["req"], "toast": STUB_UNMATCHED }))
    }

    /// The blyg's new stub: into the store and open. `{id}` or `{error}`.
    pub fn rd_stub_answer(&mut self, status: u16, body: &str) -> String {
        self.w_fork_answer(status, body)
    }

    /// The Markdown a passage of `r` becomes in a thread, when there is one.
    fn quote_md(&self, r: &ReadingItem, passage: &str) -> Option<String> {
        if passage.trim().is_empty() {
            return None;
        }
        let html = if r.content_html.trim().is_empty() {
            blyg_render::render_markdown(&r.content_md)
        } else {
            r.content_html.clone()
        };
        let source = rvm::QuoteSource::Blyg {
            id: r.remote_id.to_string(),
            html,
            title: rvm::post_title(r),
            url: rvm::web_url(r),
        };
        rvm::quote_block(passage, &source, true)
    }

    /// Copy [[id]]: the post as a labelled link, for the clipboard.
    pub fn link_markup(&self, key: &str) -> String {
        // --- private items --- a publish naming a private post is refused.
        if self.is_private_key(key) {
            return String::new();
        }
        match self.row(key) {
            Some(r) => blyg_render::link_source(&r.remote_id, Some(&rvm::quote_label(r))),
            None => String::new(),
        }
    }

    /// The hoppers, and whether `key` is in each.
    pub fn hoppers(&self, key: &str) -> String {
        let on = self.row(key).map(|r| r.hoppers.clone()).unwrap_or_default();
        json(
            &self
                .rd
                .hoppers
                .iter()
                .map(|h| HopperRow {
                    id: h.id.clone(),
                    name: h.name.clone(),
                    on: on.contains(&h.id),
                })
                .collect::<Vec<_>>(),
        )
    }

    pub fn toggle_hopper(&mut self, key: &str, hopper: &str) -> String {
        let Some(name) = self
            .rd
            .hoppers
            .iter()
            .find(|h| h.id == hopper)
            .map(|h| h.name.clone())
        else {
            return json(&Outcome::Nothing);
        };
        self.rows_changed(); // its hoppers change
        let Some(r) = self.rd.rows.iter_mut().find(|r| key_of(r) == key) else {
            return json(&Outcome::Nothing);
        };
        let added = if let Some(ix) = r.hoppers.iter().position(|h| h == hopper) {
            r.hoppers.remove(ix);
            false
        } else {
            r.hoppers.push(hopper.to_string());
            true
        };
        self.store.hopped.insert(key.to_string(), r.hoppers.clone());
        self.reading_dirty = true;
        self.queue_hop(key, hopper, added);
        // --- hoppers --- on top of the hopper from now.
        self.hopper_member_put(hopper, key, added, chrono::Utc::now());
        json(&Outcome::Toast {
            message: if added {
                format!("In {name}")
            } else {
                format!("Taken out of {name}")
            },
        })
    }

    // ------------------------------------------------------------ pickers

    /// What [[ link and ❝ quote offer: your published posts, then what you
    /// read, matching `query`.
    pub fn pick_targets(&self, query: &str) -> String {
        let q = query.trim().to_lowercase();
        let own = self
            .store
            .items()
            .into_iter()
            .filter(|i| i.status == Status::Public)
            .filter_map(|i| {
                let sid = i.server_id.clone()?;
                let title = vm::item_title(&i);
                Some(Target {
                    id: sid.0,
                    sub: format!("yours · {}", vm::kind_label(i.kind)),
                    label: blyg_core::pick::pick_label(
                        Some(&title),
                        blyg_core::pick::link_label_md(&i.content_md, i.kind),
                    ),
                    title,
                })
            });
        let theirs = rvm::order(self.rd.rows.clone())
            .into_iter()
            .filter(|r| !blyg_core::own::is_own_row(r))
            .map(|r| Target {
                id: r.remote_id.to_string(),
                title: rvm::post_title(&r),
                sub: format!("{} · {}", author(&r), rvm::host(&r.origin)),
                label: rvm::quote_label(&r),
            });
        let rows: Vec<Target> = own
            .chain(theirs)
            .filter(|t| {
                q.is_empty()
                    || t.title.to_lowercase().contains(&q)
                    || t.sub.to_lowercase().contains(&q)
            })
            .take(40)
            .collect();
        json(&rows)
    }

    /// --- web 0.78 --- [`Self::pick_targets`] in date order, as the
    /// desktop's `[[` picker lists them: `sort` is `newest` or `oldest`
    /// (the page keeps the last choice in this browser), by the post's
    /// date (your posts' last change, a read post's place in the order),
    /// then id.
    pub fn pick_targets_by(&self, query: &str, sort: &str) -> String {
        let oldest = sort == "oldest";
        let q = query.trim().to_lowercase();
        let ms = |s: &str| {
            chrono::DateTime::parse_from_rfc3339(s)
                .map(|d| d.timestamp_millis())
                .unwrap_or(0)
        };
        let own = self
            .store
            .items()
            .into_iter()
            .filter(|i| i.status == Status::Public)
            .filter_map(|i| {
                let sid = i.server_id.clone()?;
                let title = vm::item_title(&i);
                Some((
                    ms(&i.updated),
                    Target {
                        id: sid.0,
                        sub: format!("yours · {}", vm::kind_label(i.kind)),
                        label: blyg_core::pick::pick_label(
                            Some(&title),
                            blyg_core::pick::link_label_md(&i.content_md, i.kind),
                        ),
                        title,
                    },
                ))
            });
        let theirs = self
            .rd
            .rows
            .iter()
            .filter(|r| !blyg_core::own::is_own_row(r))
            .map(|r| {
                (
                    ms(&r.sort_at()),
                    Target {
                        id: r.remote_id.to_string(),
                        title: rvm::post_title(r),
                        sub: format!("{} · {}", author(r), rvm::host(&r.origin)),
                        label: rvm::quote_label(r),
                    },
                )
            });
        let mut rows: Vec<(i64, Target)> = own
            .chain(theirs)
            .filter(|(_, t)| {
                q.is_empty()
                    || t.title.to_lowercase().contains(&q)
                    || t.sub.to_lowercase().contains(&q)
            })
            .collect();
        rows.sort_by(|a, b| {
            let o = a.0.cmp(&b.0).then_with(|| a.1.id.cmp(&b.1.id));
            if oldest { o } else { o.reverse() }
        });
        let rows: Vec<Target> = rows.into_iter().take(40).map(|(_, t)| t).collect();
        json(&rows)
    }

    /// The markup a pick inserts: `[[id | label]]`, or `![[id | label]]` for
    /// a quote. A quote needs a thread: `Err` toast for a fragment.
    pub fn pick_markup(&self, id: &str, label: &str, quote: bool) -> String {
        if quote && !rvm::can_quote_into(self.current_item().as_ref()) {
            return json(&Outcome::Toast {
                message: "Quotes live in threads. ◦⇄≡ makes this one a thread.".into(),
            });
        }
        let label = Some(label).filter(|l| !l.trim().is_empty());
        let text = if quote {
            blyg_core::grammar::directive_source(id, label)
        } else {
            blyg_render::link_source(id, label)
        };
        json(&serde_json::json!({ "action": "insert", "text": text, "block": quote }))
    }

    // ------------------------------------------------------------ shelf

    /// Shelve the open post, or take it off.
    pub fn toggle_shelf(&mut self) -> String {
        let Some(id) = self.current_id() else {
            return json(&Outcome::Toast {
                message: "Open a post to save it".into(),
            });
        };
        let on = !self.store.is_shelved(&id);
        match self.store.set_on_shelf(&id, on) {
            Ok(_) => {
                self.keep_open(&id);
                json(&Outcome::Toast {
                    message: if on {
                        "Saved 📚"
                    } else {
                        "Removed from Saved"
                    }
                    .into(),
                })
            }
            Err(message) => json(&Outcome::Toast { message }),
        }
    }

    pub fn set_on_shelf(&mut self, id: &str, on: bool) -> String {
        let id = LocalId(id.into());
        match self.store.set_on_shelf(&id, on) {
            Ok(_) => {
                self.refresh();
                json(&Outcome::Nothing)
            }
            Err(message) => json(&Outcome::Toast { message }),
        }
    }

    pub fn move_on_shelf(&mut self, id: &str, index: usize) {
        self.store.move_on_shelf(&LocalId(id.into()), index);
        self.refresh();
    }

    /// Open a shelved post, clearing a search that hides it.
    pub fn open_from_shelf(&mut self, id: &str) {
        let id = LocalId(id.into());
        self.leave_new_post();
        if !self.list.results().iter().any(|i| i.local_id == id) {
            self.list.set_query("", self.results(""));
        }
        self.list.select(&id);
    }

    // ------------------------------------------------------------ capture

    /// The capture sheet's counter: `fragment · 214 / 1000` and its level.
    pub fn capture_counter(text: &str) -> String {
        let (label, level) = vm::capture_counter(blyg_core::published_len(text));
        json(&serde_json::json!({ "label": label, "level": crate::level_class(level) }))
    }

    /// Quick capture: keep the text as a scratch note, or publish it (a
    /// long one as a thread, as promotion chooses). Offline, publishing
    /// keeps it as a note.
    pub fn capture(&mut self, text: &str, publish: bool, now_ms: f64) -> String {
        if text.trim().is_empty() {
            return json(&Outcome::Toast {
                message: "Nothing to keep yet".into(),
            });
        }
        let now = rfc(now_ms);
        if !publish || self.offline {
            self.store
                .insert(Kind::Fragment, text, Status::Scratch, &now, now_ms as i64);
            self.refresh();
            return json(&Outcome::Toast {
                message: if publish {
                    "Offline, so it's kept as a note. Publish it when you're back."
                } else {
                    "Kept as a note in this browser"
                }
                .into(),
            });
        }
        let kind = blyg_core::promotion_kind(Kind::Fragment, text);
        let id = self
            .store
            .insert(kind, text, Status::Draft, &now, now_ms as i64);
        if self.is_live() {
            self.refresh();
            return json(&Outcome::RemotePublish {
                id: id.0,
                note: None,
            });
        }
        let done = self.store.publish(&id, None, &now);
        self.refresh();
        match done {
            Some(it) => json(&Outcome::Published {
                version: it.version,
                permalink: it.permalink.unwrap_or_default(),
                note: None,
            }),
            None => json(&Outcome::Nothing),
        }
    }

    /// For the phone's editor: the sample blyg's address for a permalink.
    pub fn origin(&self) -> String {
        self.origin_str()
    }
}

/// [`rvm::ordered`] as indices into `rows` (the rows it returns are
/// `rows`' own, so each one's place is its offset in the slice).
fn order_indices(rows: &[ReadingItem]) -> Vec<usize> {
    let base = rows.as_ptr().addr();
    let size = std::mem::size_of::<ReadingItem>().max(1);
    rvm::ordered(rows.iter())
        .into_iter()
        .map(|r| (std::ptr::from_ref(r).addr() - base) / size)
        .collect()
}

/// --- web 0.80 fixes --- A card's title drawn as written (`ReadRow::
/// title_html`): only where the plain title keeps marks that would read
/// raw, and only when its line renders as one paragraph; else `None` and
/// the plain title is shown.
fn title_html(r: &ReadingItem, title: &str) -> Option<String> {
    if !title.contains(['~', '^', '=']) {
        return None;
    }
    let md = blyg_core::model::strip_tk(&r.content_md);
    let line = md
        .lines()
        .filter(|l| !l.trim_start().starts_with('>'))
        .find(|l| blyg_core::plain_title(l).as_deref() == Some(title))?;
    let t = line.trim().trim_start_matches('#').trim_start();
    let t = t
        .strip_prefix("- ")
        .or_else(|| t.strip_prefix("* "))
        .unwrap_or(t);
    let html = blyg_render::render_markdown(t);
    let inner = html.trim().strip_prefix("<p>")?.strip_suffix("</p>")?;
    if inner.contains("<p>") {
        return None;
    }
    Some(crate::studio::sanitize::sanitize_at_playing(
        inner, &r.origin,
    ))
}
