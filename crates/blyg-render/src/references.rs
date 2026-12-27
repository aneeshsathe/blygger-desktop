//! Reference definitions (`[label]: <href> "title"`) as markdown-it 15.0.3
//! reads them (`rules_block/reference.ts`), in place of markdown-it.rs's
//! rule, which follows an older markdown-it: it joins the lines it might
//! use and parses the destination and title over the joined string. 15.0.3
//! (as 14.3 before it) reads the source line by line, so:
//!
//! - a destination ends with its line (`[r]: /u\` followed by a line
//!   defines `/u%5C%0A` and keeps the next line, where the joined string
//!   ran on into it and defined nothing);
//! - a title runs on over lines only as a title (`can_continue`);
//! - a label of more than 999 code points (CommonMark §4.7) defines
//!   nothing, and the line is a paragraph;
//! - an empty title (`""`) is no title.
//!
//! markdown-it 15.2 (studio 0.85) changed two more things, ported here:
//!
//! - a setext underline (`===`, `-`) ends a definition's lines, as any
//!   block that may end one does ([`setext_marker`]);
//! - the line after a definition is read as markdown-it 15.2's
//!   `afterReference` state reads it ([`Reference::run`]): unless a block
//!   that may interrupt a paragraph starts there, it is another definition
//!   (indented or not), a setext heading or a paragraph, never indented
//!   code, a list or a table, and an outdented or lazy line stays in the
//!   list item or quote the definition is in.
//!
//! The destination parser is `crate::full_link`'s. Definitions are
//! markdown-it.rs's own [`Definition`] nodes in its [`ReferenceMap`],
//! which links read.

use markdown_it::common::utils::unescape_all;
use markdown_it::parser::block::{BlockRule, BlockState};
use markdown_it::plugins::cmark::block::lheading::LHeadingScanner;
use markdown_it::plugins::cmark::block::paragraph::ParagraphScanner;
use markdown_it::plugins::cmark::block::reference::{
    CustomReferenceMap, DefaultReferenceMap, Definition, ReferenceMap,
};
use markdown_it::{MarkdownIt, Node};

/// markdown-it 15.0.3 `MAX_LABEL_LENGTH`.
const MAX_LABEL_CODE_POINTS: usize = 999;

#[derive(Debug, Default)]
struct LimitedReferenceMap(DefaultReferenceMap);

impl CustomReferenceMap for LimitedReferenceMap {
    fn insert(&mut self, label: String, destination: String, title: Option<String>) -> bool {
        label.chars().count() <= MAX_LABEL_CODE_POINTS && self.0.insert(label, destination, title)
    }

    fn get(&self, label: &str) -> Option<(&str, Option<&str>)> {
        self.0.get(label)
    }
}

/// In place of markdown-it.rs's `block::reference::add`.
pub(crate) fn add(md: &mut MarkdownIt) {
    md.block.add_rule::<Reference>();
}

/// `lineEnd`: the end of `line`, after its newline when it has one.
fn line_end(state: &BlockState, line: usize) -> usize {
    (state.line_offsets[line].line_end + 1).min(state.src.len())
}

/// `getNextLinePos`: where a definition may go on at `line`, or `None`
/// (an empty line, the end, or a line another block starts).
fn next_line_pos(state: &mut BlockState, line: usize) -> Option<usize> {
    if line >= state.line_max || state.is_empty(line) {
        return None;
    }
    let continuation = state.line_indent(line) >= state.md.max_indent
        || state.line_offsets[line].indent_nonspace < 0;
    if !continuation {
        let old = state.line;
        state.line = line;
        let terminated = state.test_rules_at_line();
        state.line = old;
        // markdown-it 15.2: `lheading` is among the rules that end a
        // definition.
        if terminated || setext_marker(state, line) {
            return None;
        }
    }
    Some(state.line_offsets[line].first_nonspace)
}

/// `getSetextMarkerCode` (markdown-it 15.2): `line`, not outdented, is a
/// run of `=` or `-` and nothing after it but spaces.
fn setext_marker(state: &BlockState, line: usize) -> bool {
    if state.line_indent(line) < 0 {
        return false;
    }
    let o = &state.line_offsets[line];
    let rest = &state.src.as_bytes()[o.first_nonspace..o.line_end];
    let Some(&marker) = rest.first() else {
        return false;
    };
    (marker == b'=' || marker == b'-')
        && rest
            .iter()
            .skip_while(|&&b| b == marker)
            .all(|&b| is_space(b))
}

/// Whether `line` is read in markdown-it 15.2's `afterReference` state,
/// a definition having ended just above it: it isn't empty or past the
/// end, and (unless lazy, or indented as code would be) no block that may
/// interrupt a paragraph starts there.
fn after_reference(state: &mut BlockState, line: usize) -> bool {
    if line >= state.line_max || state.is_empty(line) {
        return false;
    }
    if state.line_offsets[line].indent_nonspace >= 0
        && state.line_indent(line) < state.md.max_indent
    {
        let old = state.line;
        state.line = line;
        let interrupts = state.test_rules_at_line();
        state.line = old;
        if interrupts {
            return false;
        }
    }
    true
}

fn is_space(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

/// `parseLinkTitle` with `prev_state`: a title may stop at the end of a
/// line and go on on the next (`can_continue`).
#[derive(Default)]
struct Title {
    ok: bool,
    can_continue: bool,
    pos: usize,
    text: String,
    marker: u8,
}

fn parse_title(src: &str, start: usize, max: usize, prev: Option<Title>) -> Title {
    let b = src.as_bytes();
    let mut start = start;
    let mut pos = start;
    let mut out = Title::default();
    if let Some(prev) = prev {
        out.text = prev.text;
        out.marker = prev.marker;
    } else {
        if pos >= max {
            return out;
        }
        out.marker = match b[pos] {
            b'"' => b'"',
            b'\'' => b'\'',
            b'(' => b')',
            _ => return out,
        };
        start += 1;
        pos += 1;
    }
    while pos < max {
        let code = b[pos];
        if code == out.marker {
            out.pos = pos + 1;
            out.text.push_str(&unescape_all(&src[start..pos]));
            out.ok = true;
            return out;
        } else if code == b'(' && out.marker == b')' {
            return out;
        } else if code == b'\\' && pos + 1 < max {
            pos += 1;
        }
        pos += 1;
    }
    out.can_continue = true;
    out.text.push_str(&unescape_all(&src[start..pos.min(max)]));
    out
}

struct Reference;
impl BlockRule for Reference {
    fn check(_: &mut BlockState) -> Option<()> {
        None // can't interrupt anything
    }

    /// A definition, then, while the line after the last one is read in
    /// markdown-it 15.2's `afterReference` state ([`after_reference`]),
    /// what that state lets start there: another definition (indented
    /// too), else a setext heading or a paragraph (each rule's own run),
    /// which ends the state. The nodes are added here, each with its own
    /// lines, and the rule answers an empty node for all the lines taken.
    fn run(state: &mut BlockState) -> Option<(Node, usize)> {
        let start_line = state.line;
        let (first, mut end) = definition(state, start_line, false)?;
        if !after_reference(state, end) {
            return Some((first, end - start_line));
        }
        let mut taken = vec![(first, start_line, end)];
        while after_reference(state, end) {
            let line = end;
            if let Some((node, next)) = definition(state, line, true) {
                taken.push((node, line, next));
                end = next;
                continue;
            }
            let old = state.line;
            state.line = line;
            let block = LHeadingScanner::run(state).or_else(|| ParagraphScanner::run(state));
            state.line = old;
            if let Some((node, len)) = block {
                end = line + len;
                taken.push((node, line, end));
            }
            break;
        }
        for (mut node, from, to) in taken {
            node.srcmap = state.get_map(from, to - 1);
            state.node.children.push(node);
        }
        Some((Node::default(), end - start_line))
    }
}

/// `reference` at `start_line`: a definition and the line after it.
/// `after_reference`: in that state, an indented line may be one too.
fn definition(
    state: &mut BlockState,
    start_line: usize,
    after_reference: bool,
) -> Option<(Node, usize)> {
    let src: &str = state.src;
    let b = src.as_bytes();
    if !after_reference && state.line_indent(start_line) >= state.md.max_indent {
        return None;
    }
    let mut pos = state.line_offsets[start_line].first_nonspace;
    let mut next_line = start_line + 1;
    if b.get(pos) != Some(&b'[') {
        return None;
    }
    let mut max = line_end(state, start_line);

    // The label, over as many lines as it takes.
    let mut raw_label = String::new();
    let mut label_end = None;
    pos += 1;
    let mut segment = pos;
    while pos < max {
        let mut ch = b[pos];
        if ch == b'[' {
            return None;
        }
        if ch == b']' {
            label_end = Some(pos);
            break;
        }
        if ch == b'\\' {
            pos += 1;
            ch = b.get(pos).copied().unwrap_or(0);
        }
        if ch == b'\n' && pos < max {
            let next = next_line_pos(state, next_line)?;
            raw_label.push_str(&src[segment..max]);
            pos = next;
            segment = next;
            max = line_end(state, next_line);
            next_line += 1;
            continue;
        }
        pos += 1;
    }
    let label_end = label_end?;
    if b.get(label_end + 1) != Some(&b':') {
        return None;
    }
    raw_label.push_str(&src[segment..label_end]);

    // Whitespace, a line break included, before the destination.
    pos = label_end + 2;
    while pos < max {
        let ch = b[pos];
        if ch == b'\n' {
            let Some(next) = next_line_pos(state, next_line) else {
                break;
            };
            pos = next;
            max = line_end(state, next_line);
            next_line += 1;
        } else if is_space(ch) {
            pos += 1;
        } else {
            break;
        }
    }

    let dest = crate::full_link::parse_link_destination(src, pos, max)?;
    if dest.pos == pos {
        return None;
    }
    let href = state.md.link_formatter.normalize_link(&dest.str);
    state.md.link_formatter.validate_link(&href)?;
    pos = dest.pos;
    let (dest_end_pos, dest_end_max, dest_end_line) = (pos, max, next_line);

    while pos < max {
        let ch = b[pos];
        if ch == b'\n' {
            let Some(next) = next_line_pos(state, next_line) else {
                break;
            };
            pos = next;
            max = line_end(state, next_line);
            next_line += 1;
        } else if is_space(ch) {
            pos += 1;
        } else {
            break;
        }
    }

    let title_start = pos;
    let mut title_res = parse_title(src, pos, max, None);
    while title_res.can_continue {
        let Some(next) = next_line_pos(state, next_line) else {
            break;
        };
        pos = next;
        max = line_end(state, next_line);
        next_line += 1;
        title_res = parse_title(src, pos, max, Some(title_res));
    }
    let mut title;
    if title_start != dest_end_pos && title_res.ok {
        title = title_res.text;
        pos = title_res.pos;
    } else {
        title = String::new();
        pos = dest_end_pos;
        max = dest_end_max;
        next_line = dest_end_line;
    }

    while pos < max && is_space(b[pos]) {
        pos += 1;
    }
    if pos < max && b[pos] != b'\n' && !title.is_empty() {
        // Garbage after the title: it may still be a definition
        // without one.
        title.clear();
        pos = dest_end_pos;
        max = dest_end_max;
        next_line = dest_end_line;
        while pos < max && is_space(b[pos]) {
            pos += 1;
        }
    }
    if pos < max && b[pos] != b'\n' {
        return None;
    }

    if state.root_ext.get::<ReferenceMap>().is_none() {
        state
            .root_ext
            .insert(ReferenceMap::new(LimitedReferenceMap::default()));
    }
    let title = (!title.is_empty()).then_some(title);
    let references = state.root_ext.get_mut::<ReferenceMap>()?;
    if !references.insert(raw_label.clone(), href.clone(), title.clone()) {
        return None;
    }
    Some((
        Node::new(Definition {
            label: raw_label,
            destination: href,
            title,
        }),
        next_line,
    ))
}
