//! --- title marks --- A post's title as studio 0.80 shows it: struck
//! words struck, `x^2^` raised, `H~2~O` lowered, `==noon==` highlighted,
//! the marks themselves gone (`blyg_core::title_spans`). The posts list,
//! the Reader's rows, the Stream's headings, hover cards and the pickers
//! draw a title through [`spans`] and `crate::excerpt::styled` (the
//! excerpts' own inline styling). What a post is written with (a link's or
//! quote's label) stays `blyg_core::plain_title`, marks as typed.
//!
//! Rows are drawn every frame and the Reading list holds thousands, so a
//! title is parsed once: [`spans`] keeps each parse, by the Markdown it
//! came from, on the UI thread.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use blyg_render::Span;

/// The titles kept; past this the cache starts again (a list's titles
/// come back in one frame).
const KEPT: usize = 8192;

type Kept = HashMap<(u64, bool), Option<Rc<[Span]>>>;

thread_local! {
    static KEPT_TITLES: RefCell<Kept> = RefCell::new(HashMap::new());
}

/// `md`'s title as styled runs, parsed once: formulas as the text they say
/// (`read`), else as their TeX. `None` when it has no line of its own.
pub fn spans(md: &str, read: bool) -> Option<Rc<[Span]>> {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    md.hash(&mut h);
    let key = (h.finish(), read);
    if let Some(hit) = KEPT_TITLES.with(|k| k.borrow().get(&key).cloned()) {
        return hit;
    }
    let parsed = if read {
        blyg_core::title_spans_read(md)
    } else {
        blyg_core::title_spans(md)
    };
    let parsed: Option<Rc<[Span]>> = parsed.map(Rc::from);
    KEPT_TITLES.with(|k| {
        let mut k = k.borrow_mut();
        if k.len() >= KEPT {
            k.clear();
        }
        k.insert(key, parsed.clone());
    });
    parsed
}

/// Your post's title as the posts list draws it (`crate::vm::item_title`,
/// formulas as their TeX as before).
pub fn item(item: &blyg_core::Item) -> Rc<[Span]> {
    spans(&item.content_md, false).unwrap_or_else(|| plain(crate::vm::item_title(item)))
}

/// A reading row's title as the Reader's row and the Stream's heading
/// draw it (`row_title`: formulas as the text they say).
pub fn row(r: &blyg_core::ReadingItem) -> Rc<[Span]> {
    spans(&r.content_md, true).unwrap_or_else(|| plain(crate::app::reading::vm::post_title(r)))
}

/// A title with no marks (a fallback: "In response to …", "Untitled").
pub fn plain(text: impl Into<String>) -> Rc<[Span]> {
    Rc::from(vec![Span {
        text: text.into(),
        ..Default::default()
    }])
}
