//! --- in response to --- What a stub in Reading answers (studio 0.79,
//! ROADMAP row 183; `ReadingEntry.inResponseTo`, contract 7.6.0). A stub
//! (spec §10.6) names the one item it answers in `stub_of` and may quote
//! none of it, so a one-line reply read on its own looks like a non
//! sequitur. Its card and full view lead with "↩ in response to …": the
//! target's heading, or a quoted excerpt, when a copy is held here, and
//! otherwise its id and blyg. A reply that quotes nothing also shows the
//! opening of what it answers; one that quotes its target (a transclusion
//! of it, or any blockquote) keeps just the link.
//!
//! The studio works this out from its own copies, fetching nothing
//! (blygger-studio `src/in-response-to.ts`), and only on `GET /reading`,
//! which Burrow doesn't walk: its reading list comes from `GET
//! /reading/imported`, which carries `stub_of` and `transclusions` but not
//! `inResponseTo`. Burrow holds the same copies, so it works the answer out
//! the same way ([`describe`] over [`Held`]), when it is asked
//! (`Store::in_response_to`), from what is held then: a target imported
//! after its reply is labelled from the moment it is held, where a stored
//! snapshot would stay unlabelled. The e2e compares the two answers on one
//! studio (`tests/it/e2e/studio080.rs`).
//!
//! Each answer costs two indexed lookups whatever the size of the reading
//! list (`reading_remote`, schema v26; `store/in_response_to_tests.rs`
//! counts them).
//!
//! Burrow draws the excerpt from Markdown ([`InResponseTo::excerpt_md`]),
//! so it reads no `excerptHtml`.

use serde::{Deserialize, Serialize};

use crate::model::{Kind, ReadingItem, StubOf, SubId};

/// The studio's cap on the plain excerpt (`EXCERPT_CHARS`, UTF-16 units).
pub const EXCERPT_CHARS: usize = 200;
/// The longest Markdown opening handed to a reader to draw (it clamps by
/// height); cut at a paragraph's end where one falls under it.
pub const EXCERPT_MD_CHARS: usize = 600;

/// The `sub` of a target that is one of your own posts.
pub const OWN_SUB: &str = crate::model::OWN_SUBSCRIPTION;

/// What a stub answers, labelled from the copy held here.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InResponseTo {
    /// The target's blyg; `None` for a stub of a post on the stub's own blyg
    /// (§5.9) or of a web page.
    pub origin: Option<String>,
    pub id: Option<String>,
    pub version: Option<u32>,
    /// A cited web page, when the stub answers one instead of an item.
    pub url: Option<String>,
    /// The target's heading, else a quoted excerpt (beside an excerpt, "a
    /// thread" or "a fragment"); `None` when no copy is held.
    pub label: Option<String>,
    /// Where the held copy reads here: its subscription, or [`OWN_SUB`];
    /// `None` when not held.
    pub sub: Option<SubId>,
    /// The reply quotes its target: the link is enough.
    pub quoted: bool,
    /// The target's opening text (up to [`EXCERPT_CHARS`]), only when the
    /// reply quotes nothing and a copy is held.
    pub excerpt: Option<String>,
    /// The same opening as Markdown, for a reader to draw (Burrow renders
    /// it itself; the studio's `excerptHtml` is the HTML of the same).
    pub excerpt_md: Option<String>,
}

impl InResponseTo {
    /// A copy of the target is held here.
    pub fn held(&self) -> bool {
        self.sub.is_some()
    }
}

/// A held copy of the target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub sub: SubId,
    pub kind: Kind,
    /// Its published HTML; empty when only Markdown is held (your own).
    pub html: String,
    pub md: String,
}

/// The stub's target, as `stubTarget` reads `stub_of`: an item (an id,
/// with its origin when it names one), else a web page. `None` when the
/// reply names neither.
pub fn target(stub: &StubOf) -> Option<InResponseTo> {
    fn text(s: &Option<String>) -> Option<&str> {
        s.as_deref().map(str::trim).filter(|s| !s.is_empty())
    }
    let id = text(&stub.id).map(str::to_string);
    let url = text(&stub.url).map(str::to_string);
    if id.is_none() && url.is_none() {
        return None;
    }
    Some(InResponseTo {
        origin: id.as_ref().and(text(&stub.origin).map(str::to_string)),
        version: id.as_ref().and(stub.version),
        url: if id.is_some() { None } else { url },
        id,
        ..InResponseTo::default()
    })
}

/// `quotesTarget`: the reply quotes its target (a transclusion of it) or
/// holds any blockquote of its own.
pub fn quotes_target(reply: &ReadingItem, id: Option<&str>) -> bool {
    let transcluded = id.is_some_and(|id| {
        reply
            .transclusions
            .iter()
            .any(|t| t.id.eq_ignore_ascii_case(id))
    });
    transcluded
        || reply
            .content_html
            .to_ascii_lowercase()
            .contains("<blockquote")
}

/// `describeTarget`: label the answer from a held copy, and give an
/// unquoted reply the target's opening.
pub fn describe(mut answer: InResponseTo, held: Option<Held>) -> InResponseTo {
    let Some(held) = held else {
        return answer;
    };
    let html = if held.html.trim().is_empty() {
        md_as_html(&held.md)
    } else {
        held.html.clone()
    };
    let label = crate::pick::link_label(&html, held.kind);
    if answer.quoted {
        answer.label = Some(label);
    } else {
        let (title, body) = split_heading(&html);
        let excerpt = blyg_render::excerpt_from_html(body, EXCERPT_CHARS);
        let kind_word = match held.kind {
            Kind::Thread => "a thread",
            Kind::Fragment => "a fragment",
        };
        answer.label = Some(match title {
            Some(t) => t,
            None if !excerpt.is_empty() => kind_word.to_string(),
            None => label,
        });
        if !excerpt.is_empty() {
            answer.excerpt = Some(excerpt);
            answer.excerpt_md = Some(md_opening(&held.md));
        }
    }
    answer.sub = Some(held.sub);
    answer
}

/// Your own post's Markdown as the HTML a label reads: TK reduced to its
/// output and quote directives left out, as `pick::link_label_md` does.
fn md_as_html(md: &str) -> String {
    let kept: String = md
        .split('\n')
        .filter(|l| crate::grammar::directive_ref(l).is_none())
        .collect::<Vec<_>>()
        .join("\n");
    blyg_render::render_markdown(&crate::model::strip_tk(&kept))
}

/// preview.ts `LEADING_HEADING`: an opening `<h1>`–`<h6>` (also as the
/// first thing in a generated block), as its plain title, and the HTML
/// after it.
fn split_heading(html: &str) -> (Option<String>, &str) {
    const GENERATED: &str = "<div class=\"blyg-tk-gen\">";
    let mut s = html.trim_start();
    if s.get(..GENERATED.len())
        .is_some_and(|p| p.eq_ignore_ascii_case(GENERATED))
    {
        s = s[GENERATED.len()..].trim_start();
    }
    let b = s.as_bytes();
    let opens = b.len() > 3
        && b[0] == b'<'
        && b[1].eq_ignore_ascii_case(&b'h')
        && (b'1'..=b'6').contains(&b[2])
        && !b[3].is_ascii_alphanumeric()
        && b[3] != b'_';
    if !opens {
        return (None, html);
    }
    let lower = s.to_ascii_lowercase();
    let Some(close) = (1..=6)
        .filter_map(|n| lower.find(&format!("</h{n}>")))
        .min()
    else {
        return (None, html);
    };
    let Some(inner_start) = s[..close].find('>').map(|i| i + 1) else {
        return (None, html);
    };
    let title = blyg_render::excerpt_from_html(&s[inner_start..close], 80);
    let body = &s[close + 5..];
    (Some(title).filter(|t| !t.is_empty()), body)
}

/// The Markdown opening after a leading heading line, whole paragraphs
/// while they fit under [`EXCERPT_MD_CHARS`] (at least the first, clipped).
fn md_opening(md: &str) -> String {
    let body = md.trim_start();
    let body = match body.split_once('\n') {
        Some((first, rest)) if first.starts_with('#') => rest.trim_start(),
        None if body.starts_with('#') => "",
        _ => body,
    };
    let mut out = String::new();
    for para in body.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
        if crate::grammar::directive_ref(para.lines().next().unwrap_or("")).is_some() {
            continue; // someone else's words
        }
        if !out.is_empty() && out.chars().count() + para.chars().count() > EXCERPT_MD_CHARS {
            break;
        }
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(para);
        if out.chars().count() >= EXCERPT_MD_CHARS {
            break;
        }
    }
    crate::text::clip(&out, EXCERPT_MD_CHARS).into_owned()
}
