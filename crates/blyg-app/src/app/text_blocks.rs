//! The row's block buttons as plain text transforms: a blockquote (studio
//! 0.80's `blockquote-edit.ts`) and a code block (studio's `codeBlockEdit`,
//! `format-shortcuts.ts`). Like `format_text.rs`, nothing but `std`, so the
//! web app includes this file by path too
//! (`crates/blyg-web/src/web_format.rs`); both front ends name the shared
//! transforms' module `text`, which is where [`FormatEdit`] comes from.
//!
//! Offsets are bytes where the studio counts UTF-16 units; every offset
//! these answer is on a character boundary.

use super::text::FormatEdit;

/// The toast when the blockquote button is pressed in a code block
/// (studio's words).
pub const QUOTE_IN_CODE: &str = "A quote cannot go inside a code block.";

/// `codeBlockEdit`: the selected lines in a fenced code block, or an empty
/// one with the caret inside. The block gets a blank line before and after
/// where the text doesn't already have one, and a fence longer than any
/// run of backticks in the selection, so a fence in it stays literal code.
/// One trailing line break of the selection is left out of the block. Not
/// a toggle, and never refused: pressed inside a code block it writes
/// another fence there, as the studio's does.
pub fn code_block_edit(text: &str, from: usize, to: usize) -> FormatEdit {
    let picked = &text[from..to];
    let lead = if from == 0 || text[..from].ends_with("\n\n") {
        ""
    } else if text[..from].ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let rest = &text[to..];
    let tail = if rest.is_empty() || rest.starts_with("\n\n") {
        ""
    } else if rest.starts_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let body = picked.strip_suffix('\n').unwrap_or(picked);
    let longest = body
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat((longest + 1).max(3));
    let insert = format!("{lead}{fence}\n{body}\n{fence}{tail}");
    let inside = from + lead.len() + fence.len() + 1;
    FormatEdit {
        from,
        to,
        insert,
        start: inside,
        end: inside + body.len(),
    }
}

/// `^( {0,3})> ?`: a quoted line's indent and the length of the indent and
/// marker together.
fn quoted(line: &str) -> Option<(usize, usize)> {
    let indent = line.bytes().take(4).take_while(|b| *b == b' ').count();
    if indent > 3 || line.as_bytes().get(indent) != Some(&b'>') {
        return None;
    }
    let space = usize::from(line.as_bytes().get(indent + 1) == Some(&b' '));
    Some((indent, indent + 1 + space))
}

fn blank(line: &str) -> bool {
    line.trim().is_empty()
}

/// `blockquoteEdit`: `> ` before each line the selection touches, or the
/// caret's line; pressed on lines that are all quoted (blank lines aside),
/// it takes one level off instead. The quote is always a block of its own:
/// a blank line goes above it when the line above has words (so the `>`
/// lines can't attach to a `![[id]]` line as a partial quote of it) and
/// below it when the line below has words (so that line doesn't run into
/// the quote). Blank lines inside the selection become `>`, keeping the
/// passage one quote. `None` with the caret in a fenced code block, where
/// `>` is literal (the caller says [`QUOTE_IN_CODE`]).
///
/// With nothing selected on an empty line it writes `> ` with the caret
/// after it; otherwise the quoted (or unquoted) lines are selected.
pub fn blockquote_edit(text: &str, from: usize, to: usize) -> Option<FormatEdit> {
    if in_fence(text, from) {
        return None;
    }
    let start = text[..from].rfind('\n').map_or(0, |i| i + 1);
    let stop = if to > from && text.as_bytes()[to - 1] == b'\n' {
        to - 1
    } else {
        to
    };
    let end = text[stop..].find('\n').map_or(text.len(), |i| stop + i);
    let lines: Vec<&str> = text[start..end].split('\n').collect();
    let all_quoted =
        lines.iter().any(|l| !blank(l)) && lines.iter().all(|l| blank(l) || quoted(l).is_some());
    if all_quoted {
        let body = lines
            .iter()
            .map(|l| match quoted(l) {
                Some((indent, cut)) => format!("{}{}", &l[..indent], &l[cut..]),
                None => (*l).to_string(),
            })
            .collect::<Vec<_>>()
            .join("\n");
        let n = body.len();
        return Some(FormatEdit {
            from: start,
            to: end,
            insert: body,
            start,
            end: start + n,
        });
    }
    let empty = lines.len() == 1 && blank(lines[0]);
    let body = if empty {
        "> ".to_string()
    } else {
        lines
            .iter()
            .map(|l| {
                if blank(l) {
                    ">".to_string()
                } else {
                    format!("> {l}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let above = if start > 0 {
        let before = &text[..start - 1];
        &before[before.rfind('\n').map_or(0, |i| i + 1)..]
    } else {
        ""
    };
    let below = if end < text.len() {
        let after = &text[end + 1..];
        &after[..after.find('\n').unwrap_or(after.len())]
    } else {
        ""
    };
    let lead = if blank(above) { "" } else { "\n" };
    let tail = if blank(below) { "" } else { "\n" };
    let at = start + lead.len();
    let (sel_start, sel_end) = if empty {
        (at + 2, at + 2)
    } else {
        (at, at + body.len())
    };
    Some(FormatEdit {
        from: start,
        to: end,
        insert: format!("{lead}{body}{tail}"),
        start: sel_start,
        end: sel_end,
    })
}

// ------------------------------------------------------------ fences

/// A fence line's character, run and indent (spaces before it).
#[derive(Debug, Clone, Copy)]
struct Fence {
    mark: u8,
    run: usize,
}

/// A line's text after its `>` markers: how many, and the rest.
fn unquote_all(mut line: &str) -> (usize, &str) {
    let mut depth = 0;
    while let Some((_, cut)) = quoted(line) {
        depth += 1;
        line = &line[cut..];
    }
    (depth, line)
}

/// Up to `depth` `>` markers taken off `line`, or `None` when it has
/// fewer (its quote has ended).
fn unquote_to(mut line: &str, depth: usize) -> Option<&str> {
    for _ in 0..depth {
        let (_, cut) = quoted(line)?;
        line = &line[cut..];
    }
    Some(line)
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// A fence opener at the start of `line` (no indent): three or more of
/// `` ` `` or `~`; a backtick fence's info string has no backtick.
fn opener(line: &str) -> Option<Fence> {
    let mark = *line.as_bytes().first()?;
    if mark != b'`' && mark != b'~' {
        return None;
    }
    let run = line.bytes().take_while(|b| *b == mark).count();
    if run < 3 || (mark == b'`' && line[run..].contains('`')) {
        return None;
    }
    Some(Fence { mark, run })
}

/// Whether `line` (indent taken off) closes `open`.
fn closes(line: &str, open: Fence) -> bool {
    let run = line.bytes().take_while(|b| *b == open.mark).count();
    run >= open.run && line[run..].trim_matches([' ', '\t']).is_empty()
}

/// A list item's marker at the start of `line` (no indent): `-`, `*`, `+`
/// or 1–9 digits and `.` or `)`, then a space. Its width with the spaces
/// after it (one, when there are five or more, or none before the end).
fn list_marker(line: &str) -> Option<usize> {
    let b = line.as_bytes();
    let marker = match b.first()? {
        b'-' | b'*' | b'+' => 1,
        b'0'..=b'9' => {
            let digits = b.iter().take_while(|c| c.is_ascii_digit()).count();
            if digits > 9 || !matches!(b.get(digits), Some(b'.' | b')')) {
                return None;
            }
            digits + 1
        }
        _ => return None,
    };
    let spaces = b[marker..].iter().take_while(|c| **c == b' ').count();
    if spaces == 0 && marker < b.len() {
        return None;
    }
    let spaces = if spaces == 0 || spaces >= 5 || marker + spaces == b.len() {
        1
    } else {
        spaces
    };
    Some(marker + spaces)
}

/// Where an open fence lives: its quote depth, its list item's content
/// column (none at the top level), and the depth of a quote inside that
/// item holding it (`- item` then `` > ``` ``; 0 when the fence is the
/// item's own).
#[derive(Debug, Clone, Copy)]
struct Open {
    fence: Fence,
    depth: usize,
    column: usize,
    inner: usize,
}

/// Whether the caret at `at` is in a fenced code block: studio's `inFence`,
/// which parses the text before the caret (completed by a blank line) and
/// asks whether a fence covers the caret's line, the fence lines included.
/// Fences in blockquotes and list items count; an indented code block
/// doesn't (it isn't a fence). A model of markdown-it's block rules for
/// fences, quotes and list items, not a parser: other blocks (tables,
/// HTML, which the studio turns off) can't hold a fence.
///
/// Not modelled (the fence law's line sets don't reach them): a list
/// inside a quote inside a list item (`- item` then `` > - ``` ``),
/// nested lists (one item is tracked at a time), tabs, and a fence line
/// indented four or more past the `>` of a quote inside a list item.
pub fn in_fence(text: &str, at: usize) -> bool {
    fence_model(text, at, true)
}

/// [`in_fence`]; `quotes_in_items`: whether a fence may open in a quote
/// inside a list item (`- item` then `` > ``` ``). Always, but for the
/// fence law's mutant (`text_blocks_tests.rs`), which is the model as it
/// was before it saw one.
pub(crate) fn fence_model(text: &str, at: usize, quotes_in_items: bool) -> bool {
    let prefix = &text[..at];
    let mut open: Option<Open> = None;
    // The current list item's content column, and the quote depth it's in.
    let mut item: Option<(usize, usize)> = None;
    let mut after_blank = false;
    // Whether the last line left a paragraph open: only then can a line
    // not indented to the item's content continue it (lazily).
    let mut para = false;
    let mut last_closed = false;
    for line in prefix.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        last_closed = false;
        if let Some(o) = open {
            // A quote inside the item ends at a line without its `>`s
            // (a blank line too), and its fence with it.
            let inside = unquote_to(line, o.depth)
                .filter(|rest| blank(rest) || indent_of(rest) >= o.column)
                .map(|rest| rest.get(o.column..).unwrap_or(""))
                .and_then(|rest| unquote_to(rest, o.inner));
            if let Some(rest) = inside {
                if indent_of(rest) <= 3 && closes(rest.trim_start_matches(' '), o.fence) {
                    open = None;
                    last_closed = true;
                }
                after_blank = false;
                para = false;
                continue;
            }
            // The fence's quote or list item ended on this line. (A quote
            // inside the item can end with the item going on: the lines
            // below say.)
            open = None;
            if o.column > 0 && o.inner == 0 {
                item = None;
            }
        }
        let (depth, rest) = unquote_all(line);
        // A quote opened inside the item: its `>` is indented to the
        // item's content column (at the item's own quote depth), so the
        // item goes on, and a fence may open inside that quote.
        if let Some((c, d)) = item
            && depth > d
            && let Some(r) = unquote_to(line, d).filter(|r| indent_of(r) >= c)
        {
            after_blank = false;
            let (inner, body) = unquote_all(&r[c..]);
            let lead = indent_of(body);
            if quotes_in_items
                && inner > 0
                && lead <= 3
                && let Some(fence) = opener(&body[lead..])
            {
                open = Some(Open {
                    fence,
                    depth: d,
                    column: c,
                    inner,
                });
                para = false;
                continue;
            }
            para = !blank(rest);
            continue;
        }
        if blank(rest) {
            after_blank = true;
            para = false;
            // Blank only after its `>` markers: a line at another quote
            // depth than the item's, not indented into it (a bare `>`
            // under `- item`, or a blank line after a quoted item), ends
            // the item, as a line of words there does below.
            if item.is_some_and(|(_, d)| d != depth) {
                item = None;
            }
            continue;
        }
        if item.is_some_and(|(_, d)| d != depth) {
            item = None;
        }
        let indent = indent_of(rest);
        // A line under a list item, indented to its content: the item's.
        let mut column = 0;
        if let Some((c, _)) = item {
            if indent >= c {
                column = c;
            } else if after_blank || !para || opener(rest.trim_start_matches(' ')).is_some() {
                item = None;
            }
        }
        after_blank = false;
        let body = &rest[column..];
        let lead = indent_of(body);
        if lead > 3 {
            continue;
        }
        let body = &body[lead..];
        if let Some(fence) = opener(body) {
            open = Some(Open {
                fence,
                depth,
                column,
                inner: 0,
            });
            para = false;
            continue;
        }
        para = true;
        if let Some(width) = list_marker(body) {
            let c = column + lead + width;
            item = Some((c, depth));
            let inner = &body[width.min(body.len())..];
            para = !blank(inner);
            // `- ```` opens a fence in the new item.
            if let Some(fence) = opener(inner) {
                para = false;
                open = Some(Open {
                    fence,
                    depth,
                    column: c,
                    inner: 0,
                });
            }
        }
    }
    open.is_some() || last_closed
}
