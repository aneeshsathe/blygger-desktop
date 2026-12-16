//! Walking a long list with a screen reader (HIG 01 R6). A virtual list
//! draws, and so puts in the accessibility tree, only the rows in its view:
//! GPUI's `list` measures rows past its edges (its overdraw) and then drops
//! them, and `uniform_list` has none. A screen reader at the last of them
//! finds nothing after it, and all it sends is "scroll this into view",
//! which a row in view has already had. So revealing a row also leaves a
//! strip of the rows on both sides of it, which puts them in the tree.
//!
//! A row taller than its view can't have both in at once. It shows its
//! top, with the row before it, and is followed by a stop of its own, "End
//! of the post", which shows its foot with the row after it (GPUI draws a
//! whole row, so that stop is in the tree as soon as the row is). Between
//! the two, each text of the row brings itself into view ([`Text`]).
//!
//! Where a request scrolls to is worked out from its target alone, not
//! from where the view was or how often it's asked: how many requests a
//! screen reader sends on a stop isn't ours to know.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    Bounds, EntityId, IntoElement, ListState, Pixels, Styled, UniformListScrollHandle, canvas,
    point, px,
};

/// How much of a neighbour is left showing.
pub const PEEK: f32 = 24.;

/// What the stop after a tall row says.
pub const END: &str = "End of the post";

/// The strips to show above and below row `ix`, `row` high: less than
/// [`PEEK`] where the view has no more to spare, down to a few points.
fn strips(ix: usize, count: usize, row: Pixels, height: Pixels) -> (Pixels, Pixels) {
    let spare = (height - row) / 2.;
    let peek = if spare < px(4.) {
        px(PEEK)
    } else {
        spare.min(px(PEEK))
    };
    let peek = |none: bool| if none { px(0.) } else { peek };
    (peek(ix == 0), peek(ix + 1 >= count))
}

/// How far to scroll (down is positive) to show what goes from `top` to
/// `bottom`, measured from the top of a view `height` high: no further
/// than it takes, and the top of what is taller than the view.
pub(crate) fn by(top: Pixels, bottom: Pixels, height: Pixels) -> Pixels {
    if top < px(0.) || bottom - top > height {
        top
    } else if bottom > height {
        bottom - height
    } else {
        px(0.)
    }
}

/// Row `ix`'s top and bottom, measured from the top of the view.
fn span(list: &ListState, ix: usize) -> Option<(Pixels, Pixels)> {
    let row = list.bounds_for_item(ix)?;
    let view = list.viewport_bounds().top();
    Some((row.top() - view, row.bottom() - view))
}

/// Bring row `ix` of `list` into view, with a strip of its neighbours.
pub fn in_list(list: &ListState, ix: usize) {
    let Some((top, bottom)) = span(list, ix) else {
        list.scroll_to_reveal_item(ix);
        return;
    };
    let height = list.viewport_bounds().size.height;
    let (before, after) = strips(ix, list.item_count(), bottom - top, height);
    list.scroll_by(by(top - before, bottom + after, height));
}

/// Whether row `ix`, `row` high, can't show both its strips.
pub(crate) fn too_tall(ix: usize, count: usize, row: Pixels, height: Pixels) -> bool {
    let (before, after) = strips(ix, count, row, height);
    // The strips are often all the room there is: sums may round over it.
    row + before + after > height + px(0.5)
}

/// The rows in view that are too tall to show with both neighbours: they
/// need the stop after them ([`Row::end`]). Asked before the list is drawn
/// (it can't be asked while it draws), of the rows as they were last.
pub fn tall(list: &ListState) -> Vec<usize> {
    let height = list.viewport_bounds().size.height;
    let count = list.item_count();
    (list.logical_scroll_top().item_ix..count)
        .map_while(|ix| Some((ix, span(list, ix).filter(|(top, _)| *top < height)?)))
        .filter(|(ix, (top, bottom))| too_tall(*ix, count, *bottom - *top, height))
        .map(|(ix, _)| ix)
        .collect()
}

/// Goes after `list`, drawn with stops for the rows in `drawn`: once it is
/// laid out, asks for another frame when [`tall`] says others now. (A row
/// grew, the view shrank, or it's the first time they are measured, and
/// nothing else need draw it again.) The stops take no room, so the next
/// frame's answer is this one's and it ends there.
pub fn check(list: &ListState, drawn: Vec<usize>, view: EntityId) -> impl IntoElement + use<> {
    let list = list.clone();
    canvas(
        move |_, _, cx| {
            if tall(&list) != drawn {
                cx.defer(move |cx| cx.notify(view));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_0()
}

/// A row of a list as it is being drawn.
#[derive(Clone)]
pub struct Row {
    list: ListState,
    ix: usize,
    /// Where it was drawn.
    top: Rc<Cell<Pixels>>,
}

impl Row {
    pub fn new(list: &ListState, ix: usize) -> Self {
        Self {
            list: list.clone(),
            ix,
            top: Rc::default(),
        }
    }

    /// Goes at the top of the row, and notes where that is.
    pub fn mark(&self) -> impl IntoElement + use<> {
        let top = self.top.clone();
        canvas(move |b, _, _| top.set(b.top()), |_, _, _, _| {})
            .absolute()
            .top_0()
            .left_0()
            .size_0()
    }

    /// Show the row's foot, with a strip of the row after it.
    pub fn end(&self) {
        if let Some((top, bottom)) = span(&self.list, self.ix) {
            let height = self.list.viewport_bounds().size.height;
            let (_, after) = strips(self.ix, self.list.item_count(), bottom - top, height);
            self.list.scroll_by(bottom + after - height);
        }
    }
}

/// A block of a row's text, which brings its parts into view.
#[derive(Clone)]
pub struct Text {
    row: Row,
    at: Rc<Cell<Bounds<Pixels>>>,
}

impl Text {
    pub fn new(row: &Row) -> Self {
        Self {
            row: row.clone(),
            at: Rc::default(),
        }
    }

    /// Lies under the block, and notes where it is.
    pub fn mark(&self) -> impl IntoElement + use<> {
        let at = self.at.clone();
        canvas(move |b, _, _| at.set(b), |_, _, _, _| {})
            .absolute()
            .inset_0()
    }

    /// Show its `i`th part of `of`. The list says where the row is now:
    /// it may have scrolled since it was drawn.
    pub fn show(&self, i: usize, of: usize) {
        let list = &self.row.list;
        let Some((row, _)) = span(list, self.row.ix) else {
            return;
        };
        let at = self.at.get();
        let part = at.size.height / of.max(1) as f32;
        let top = row + at.top() - self.row.top.get() + part * i as f32;
        let height = list.viewport_bounds().size.height;
        list.scroll_by(by(top, top + part, height));
    }
}

/// [`in_list`] for a list of `count` rows of one height.
pub fn in_uniform(list: &UniformListScrollHandle, ix: usize, count: usize) {
    let state = list.0.borrow();
    let Some(size) = state.last_item_size.filter(|_| ix < count) else {
        return;
    };
    let row = size.contents.height / count as f32;
    let at = state.base_handle.offset();
    let top = row * ix as f32 + at.y;
    let (height, first, last) = (size.item.height, ix == 0, ix + 1 == count);
    let spare = (height - row) / 2.;
    let down = if spare < px(0.5) {
        // A view no higher than a row (stacked in a small window, in large
        // type) can't hold a strip on both sides: there is a way on.
        let after = if last {
            px(0.)
        } else {
            px(PEEK).min(height / 2.)
        };
        top + row + after - height
    } else {
        let strip = |none: bool| if none { px(0.) } else { spare.min(px(PEEK)) };
        by(top - strip(first), top + row + strip(last), height)
    };
    state.base_handle.set_offset(point(at.x, at.y - down));
}
