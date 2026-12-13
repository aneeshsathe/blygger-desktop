//! Code spans as markdown-it 15 reads them (`rules_inline/backticks.ts`),
//! in place of markdown-it.rs's `code_pair`, which keeps markdown-it 14's
//! cache. That cache records where a closer of each length was last seen
//! while scanning; a scan made during a link label's lookahead (`[foo `,
//! never closed) could find its closer, record nothing, and still mark the
//! line scanned, so the real pass took the same span for text
//! (markdown-it 15.0.1, #1201). markdown-it 15 instead records where the
//! last run of each length starts in the whole inline source, once.

use std::collections::HashMap;

use markdown_it::parser::extset::InlineRootExt;
use markdown_it::parser::inline::{InlineRule, InlineState, Text};
use markdown_it::plugins::cmark::inline::backticks::CodeInline;
use markdown_it::{MarkdownIt, Node};

/// `buildLastRuns`: run length → where the last run of that length starts.
#[derive(Debug, Default)]
struct LastRuns(HashMap<usize, usize>);
impl InlineRootExt for LastRuns {}

fn last_runs(src: &str) -> HashMap<usize, usize> {
    let b = src.as_bytes();
    let mut runs = HashMap::new();
    let mut pos = 0;
    while let Some(off) = src[pos..].find('`') {
        let start = pos + off;
        pos = start + 1;
        while pos < b.len() && b[pos] == b'`' {
            pos += 1;
        }
        runs.insert(pos - start, start);
    }
    runs
}

pub(crate) fn add(md: &mut MarkdownIt) {
    md.inline.add_rule::<CodeSpan>();
}

struct CodeSpan;
impl InlineRule for CodeSpan {
    const MARKER: char = '`';

    fn run(state: &mut InlineState) -> Option<(Node, usize)> {
        let b = state.src.as_bytes();
        let start = state.pos;
        let max = state.pos_max;
        if b.get(start) != Some(&b'`') {
            return None;
        }
        // The rest of a run that already failed to open (markdown-it adds
        // the whole run to the pending text at once).
        if state.trailing_text_get().ends_with('`') {
            return None;
        }
        let mut pos = start + 1;
        while pos < max && b[pos] == b'`' {
            pos += 1;
        }
        let opener = pos - start;
        if state.inline_ext.get::<LastRuns>().is_none() {
            let runs = last_runs(&state.src);
            state.inline_ext.insert(LastRuns(runs));
        }
        let last = *state.inline_ext.get::<LastRuns>()?.0.get(&opener)?;
        if last < pos {
            return None;
        }
        let b = state.src.as_bytes();
        let mut match_end = pos;
        while let Some(off) = state.src[match_end..].find('`') {
            let match_start = match_end + off;
            if match_start >= max {
                break;
            }
            match_end = match_start + 1;
            while match_end < b.len() && b[match_end] == b'`' {
                match_end += 1;
            }
            if match_end > max {
                break;
            }
            if match_end - match_start == opener {
                let mut content = state.src[pos..match_start].replace('\n', " ");
                let (mut from, mut to) = (pos, match_start);
                if content.len() > 1
                    && content.starts_with(' ')
                    && content.ends_with(' ')
                    && content.bytes().any(|c| c != b' ')
                {
                    content = content[1..content.len() - 1].to_string();
                    from += 1;
                    to -= 1;
                }
                let mut node = Node::new(CodeInline {
                    marker: '`',
                    marker_len: opener,
                });
                let mut inner = Node::new(Text { content });
                inner.srcmap = state.get_map(from, to);
                node.children.push(inner);
                return Some((node, match_end - start));
            }
        }
        None
    }
}
