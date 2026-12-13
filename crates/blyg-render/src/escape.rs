//! Backslash escapes as markdown-it 15 reads them (`rules_inline/escape.ts`),
//! in place of markdown-it.rs's rule. One difference (markdown-it 14.3.0,
//! #1185): a backslash before a space is a literal backslash on its own,
//! and the space stays text. markdown-it.rs took both as one token, so the
//! space could not end a line (`a\  ` + newline is a hard break) or come
//! before a link (`\ example.com` links `example.com`).

use markdown_it::parser::inline::{InlineRule, InlineState, TextSpecial};
use markdown_it::plugins::cmark::inline::newline::Hardbreak;
use markdown_it::{MarkdownIt, Node};

pub(crate) fn add(md: &mut MarkdownIt) {
    md.inline.add_rule::<Escape>();
}

struct Escape;
impl InlineRule for Escape {
    const MARKER: char = '\\';

    fn run(state: &mut InlineState) -> Option<(Node, usize)> {
        let mut chars = state.src[state.pos..state.pos_max].chars();
        if chars.next()? != '\\' {
            return None;
        }
        match chars.next()? {
            '\n' => {
                let mut len = 2;
                while let Some(' ' | '\t') = chars.next() {
                    len += 1;
                }
                Some((Node::new(Hardbreak), len))
            }
            ' ' => Some((
                Node::new(TextSpecial {
                    content: "\\".into(),
                    markup: "\\".into(),
                    info: "escape",
                }),
                1,
            )),
            chr => {
                let orig = format!("\\{chr}");
                let content = if chr.is_ascii_punctuation() {
                    chr.to_string()
                } else {
                    orig.clone()
                };
                Some((
                    Node::new(TextSpecial {
                        content,
                        markup: orig,
                        info: "escape",
                    }),
                    1 + chr.len_utf8(),
                ))
            }
        }
    }
}
