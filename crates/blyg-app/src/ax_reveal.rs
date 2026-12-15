//! Walking a long list with a screen reader (HIG 01 R6). A virtual list
//! draws, and so puts in the accessibility tree, only the rows in its view:
//! GPUI's `list` measures rows past its edges (its overdraw) and then drops
//! them, and `uniform_list` has none. A screen reader at the last of them
//! finds nothing after it, and all it sends is "scroll this row into view",
//! which a row in view has already had. So revealing a row also leaves a
//! strip of the row after it, or of the one before, which puts that one in
//! the tree to go on to.

use gpui_kit::{ListState, Pixels, UniformListScrollHandle, point, px};

/// How much of a neighbour is left showing.
const PEEK: f32 = 24.;

/// How far to scroll (down is positive) for a row from `top` to `bottom`,
/// measured from the top of a view `height` high. The end below comes
/// first; a row taller than its view shows its other end when asked again.
fn by(top: Pixels, bottom: Pixels, height: Pixels, first: bool, last: bool) -> Pixels {
    let peek = |none: bool| if none { px(0.) } else { px(PEEK) };
    let (top, bottom) = (top - peek(first), bottom + peek(last));
    if bottom > height {
        bottom - height
    } else if top < px(0.) {
        top
    } else {
        px(0.)
    }
}

/// Bring row `ix` of `list` into view, with a strip of its neighbour.
pub fn in_list(list: &ListState, ix: usize) {
    let Some(row) = list.bounds_for_item(ix) else {
        list.scroll_to_reveal_item(ix);
        return;
    };
    let view = list.viewport_bounds();
    let last = ix + 1 >= list.item_count();
    list.scroll_by(by(
        row.top() - view.top(),
        row.bottom() - view.top(),
        view.size.height,
        ix == 0,
        last,
    ));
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
    let down = by(top, top + row, size.item.height, ix == 0, ix + 1 == count);
    state.base_handle.set_offset(point(at.x, at.y - down));
}
