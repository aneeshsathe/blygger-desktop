//! --- web 0.78 --- The *Aa* formatting row's edits (studio 0.78,
//! `more-tools.tsx`): the desktop's own text transforms,
//! `crates/blyg-app/src/app/format_text.rs`, compiled unchanged, so the web
//! and the desktop write the same Markdown for the same press.
//!
//! The page asks [`format_edit`] with the textarea's text and selection (in
//! UTF-16 units, as the browser counts) and applies the one replacement it
//! answers as one undoable edit (`www/format-row.js`). The transforms count
//! bytes; this converts at the edge, and never splits a character.

use serde_json::json;
use wasm_bindgen::prelude::*;

use crate::json;
use crate::writing::{byte_of, u16_of};

/// --- editor 0.80 --- The block buttons' transforms (blockquote, code
/// block), compiled unchanged too.
#[path = "../../blyg-app/src/app/text_blocks.rs"]
pub mod blocks;
/// The desktop's transforms, compiled unchanged.
#[path = "../../blyg-app/src/app/format_text.rs"]
pub mod text;

use blocks::{QUOTE_IN_CODE, blockquote_edit, code_block_edit};

use text::{
    Emphasis, FormatEdit, ImageSize, Mark, NO_IMAGE, emphasis, image_size_edit, link_edit,
    mark_edit, table_edit, task_edit,
};

/// The row's kinds, in studio's order (the image size is one button with
/// three choices), with studio 0.80's blockquote and code block before the
/// image size.
pub const KINDS: [&str; 14] = [
    "bold",
    "italic",
    "link",
    "strike",
    "sup",
    "sub",
    "mark",
    "task",
    "table",
    "quote",
    "code",
    "image-small",
    "image-medium",
    "image-full",
];

/// `kind`'s edit of `text` with the selection `from..to` (bytes, on
/// character boundaries): `Ok(edit)`, or `Err(toast)` when the button
/// can't act here (studio's refusal), or `Err("")` for an unknown kind.
pub fn edit(kind: &str, text: &str, from: usize, to: usize) -> Result<FormatEdit, &'static str> {
    let (from, to) = (from.min(to), from.max(to));
    let mark = |m: Mark| mark_edit(text, from, to, m).ok_or(m.refused().unwrap_or_default());
    let size = |s: ImageSize| image_size_edit(text, from, s).ok_or(NO_IMAGE);
    match kind {
        "bold" => Ok(emphasis(text, from, to, Emphasis::Bold)),
        "italic" => Ok(emphasis(text, from, to, Emphasis::Italic)),
        "link" => Ok(link_edit(text, from, to)),
        "strike" => mark(Mark::Strike),
        "sup" => mark(Mark::Superscript),
        "sub" => mark(Mark::Subscript),
        "mark" => mark(Mark::Highlight),
        "task" => Ok(task_edit(text, from, to)),
        "table" => Ok(table_edit(text, from, to)),
        "quote" => blockquote_edit(text, from, to).ok_or(QUOTE_IN_CODE),
        "code" => Ok(code_block_edit(text, from, to)),
        "image-small" => size(ImageSize::Small),
        "image-medium" => size(ImageSize::Medium),
        "image-full" => size(ImageSize::Full),
        _ => Err(""),
    }
}

/// The row's edit for the page: `{from, to, insert, start, end}` in UTF-16
/// units of `text` (replace `from..to` with `insert`, then select
/// `start..end` in the new text), or `{refused}` with the toast to show
/// (empty: say nothing).
#[wasm_bindgen]
pub fn format_edit(kind: &str, text: &str, from: u32, to: u32) -> String {
    let (a, b) = (byte_of(text, from), byte_of(text, to));
    match edit(kind, text, a, b) {
        Ok(e) => {
            let after = e.apply(text);
            json(&json!({
                "from": u16_of(text, e.from),
                "to": u16_of(text, e.to),
                "insert": e.insert,
                "start": u16_of(&after, e.start),
                "end": u16_of(&after, e.end),
            }))
        }
        Err(why) => json(&json!({ "refused": why })),
    }
}
