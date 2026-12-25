//! A post as plain text, for pasting into another app: Copy + Link's text
//! (blygger-studio 0.83 `src/ui/plain-text.ts`, other repo:
//! blygger-studio). Pure: the caller says what it knows of other posts
//! through `resolve`.
//!
//! - Markdown syntax goes: the text is rendered and read back, so
//!   emphasis, links, headings and escapes come out as their words.
//! - A quote (`![[id]]`, with or without its `>` passage, or an ordinary
//!   blockquote) becomes “…”.
//! - Generated text stays (TK output and `impyrt` text alike); a scope with
//!   no output yet contributes nothing.
//! - `[[id]]` becomes its label, else the linked post's name, else its id.
//!
//! Not ported: the studio's comments to self (`/* … */`, `comments.ts`),
//! which Burrow doesn't write; a published version holds none.

use crate::util::is_js_ws;

/// What `resolve` is asked for: a quoted post's text, or a linked post's
/// name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Quote,
    Link,
}

/// JavaScript's `trim()`.
fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_ws)
}

/// Every TK scope replaced by its output (nothing, if it has none yet).
fn with_outputs(md: &str) -> String {
    let (scopes, _) = crate::parse_scopes(md);
    let mut out = String::with_capacity(md.len());
    let mut last = 0;
    for s in scopes {
        out.push_str(&md[last..s.start]);
        out.push_str(s.output.as_deref().unwrap_or(""));
        last = s.end;
    }
    out.push_str(&md[last..]);
    out
}

/// tangle.ts `withoutTangleMarkers`: a `![[+ …]]` span reads as its words.
fn without_tangle_markers(md: &str) -> String {
    let mut out = String::with_capacity(md.len());
    let mut last = 0;
    for span in crate::tangle::parse_tangles(md).spans {
        out.push_str(&md[last..span.start]);
        out.push_str(&span.text);
        last = span.end;
    }
    out.push_str(&md[last..]);
    out
}

/// `“text”`, its line breaks (and the whitespace around them) one space
/// (`/\s*\n\s*/g`), trimmed.
fn curly(text: &str) -> String {
    let mut flat = String::with_capacity(text.len());
    let mut run = String::new();
    for c in text.chars() {
        if is_js_ws(c) {
            run.push(c);
            continue;
        }
        flat.push_str(if run.contains('\n') { " " } else { &run });
        run.clear();
        flat.push(c);
    }
    flat.push_str(if run.contains('\n') { " " } else { &run });
    format!("“{}”", js_trim(&flat))
}

/// Paragraphs of rendered prose, blockquotes as “…”.
fn prose(md: &str, resolve: &dyn Fn(&str, Form) -> Option<String>) -> Vec<String> {
    // A link reads as its author's label when it has one (§10.1, #70), as
    // it does on the page.
    let mut linked = String::with_capacity(md.len());
    let mut last = 0;
    for r in crate::link_refs(md) {
        linked.push_str(&md[last..r.range.start]);
        let name = r
            .label
            .clone()
            .filter(|l| !l.is_empty())
            .or_else(|| resolve(&r.id, Form::Link).filter(|n| !n.is_empty()))
            .unwrap_or_else(|| r.id.clone());
        linked.push_str(&name);
        last = r.range.end;
    }
    linked.push_str(&md[last..]);
    let html = crate::render_markdown(&linked);
    // `/<blockquote>([\s\S]*?)<\/blockquote>/g`
    const OPEN: &str = "<blockquote>";
    const CLOSE: &str = "</blockquote>";
    let mut quoted = String::with_capacity(html.len());
    let mut rest = html.as_str();
    while let Some(s) = rest.find(OPEN) {
        let after = &rest[s + OPEN.len()..];
        let Some(e) = after.find(CLOSE) else {
            break;
        };
        quoted.push_str(&rest[..s]);
        quoted.push_str("<p>");
        quoted.push_str(&curly(&crate::selection_text(&after[..e])));
        quoted.push_str("</p>");
        rest = &after[e + CLOSE.len()..];
    }
    quoted.push_str(rest);
    crate::selection_text(&quoted)
        .split('\n')
        .filter(|l| !js_trim(l).is_empty())
        .map(str::to_string)
        .collect()
}

/// The studio's `plainText`: `md` as paragraphs of plain text, a blank
/// line between them.
pub fn plain_text(md: &str, resolve: &dyn Fn(&str, Form) -> Option<String>) -> String {
    let text = with_outputs(&without_tangle_markers(md));
    let lines: Vec<&str> = text.split('\n').collect();
    let mut starts = Vec::with_capacity(lines.len());
    let mut at = 0;
    for l in &lines {
        starts.push(at);
        at += l.len() + 1;
    }
    let code = crate::code_ranges(&text);
    let in_code = |pos: usize| code.iter().any(|&(s, e)| pos >= s && pos < e);
    let mut out: Vec<String> = Vec::new();
    let mut pending: Vec<&str> = Vec::new();
    let flush = |pending: &mut Vec<&str>, out: &mut Vec<String>| {
        if !js_trim(&pending.concat()).is_empty() {
            out.extend(prose(&pending.join("\n"), resolve));
        }
        pending.clear();
    };
    let mut i = 0;
    while i < lines.len() {
        let directive = if in_code(starts[i]) {
            None
        } else {
            crate::directive_ref(lines[i])
        };
        let Some(d) = directive else {
            pending.push(lines[i]);
            i += 1;
            continue;
        };
        flush(&mut pending, &mut out);
        // The passage publish would select (§10.1: CommonMark's extent,
        // lazy lines included).
        let (quote_md, next) = crate::transclusion::attached_quote(&lines, i);
        i = next;
        let quoted = match quote_md {
            Some(q) => crate::selection_text(&crate::render_markdown(&q)),
            None => resolve(&d.id, Form::Quote).unwrap_or_default(),
        };
        if !js_trim(&quoted).is_empty() {
            out.push(curly(&quoted));
        }
    }
    flush(&mut pending, &mut out);
    out.join("\n\n")
}

/// Text, a blank line, then the permalink: what Copy + Link puts on the
/// clipboard (the studio's `textWithLink`).
pub fn text_with_link(text: &str, url: &str) -> String {
    if text.is_empty() {
        url.to_string()
    } else {
        format!("{text}\n\n{url}")
    }
}
