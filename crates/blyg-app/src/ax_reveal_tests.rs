//! `ax_reveal`: which rows need the stop after them. (What the stops do is
//! walked in `reading/a11y_walk_tests.rs`.)

use gpui_kit::px;

use super::ax_reveal::too_tall;

/// A row that fits with its strips fits, whatever the sizes round to.
#[test]
fn a_row_that_just_fits_is_not_tall() {
    for view in 200..900 {
        let height = px(view as f32 * 1.1);
        for tenths in 41..600 {
            // Down from as high as still leaves a strip on both sides.
            let row = height - px(tenths as f32 * 0.2);
            assert!(!too_tall(1, 3, row, height), "{row} in {height}");
        }
    }
    assert!(too_tall(1, 3, px(395.), px(400.)), "no room for strips");
    assert!(too_tall(1, 3, px(900.), px(400.)));
}
