//! The scroll edge effect (HIG 03:L-B, G2; `scroll-views § Scroll edge
//! effects`): the title row has no ground of its own now, so what tells the
//! panes' content from the chrome above it is a fade at the top of each
//! pane whose content scrolls up under that chrome, not a bar or a line.
//! One per pane, all one height ([`edge_h`]), so the panes side by side
//! (the posts list and the editor) end their chrome at the same depth.
//!
//! It isn't the `scroll.edge` ornament, which is a theme's decoration at
//! the foot of the posts list and stays content.

use gpui_kit::{Div, Hsla, InteractiveElement as _, Styled, div, px};

use crate::type_scale::UiScale;

/// The edge's depth at 100%.
const EDGE_H: f32 = 12.;

/// The edge's depth: the same in every pane, growing with the interface's
/// text as the chrome above it does.
pub(crate) fn edge_h(scale: UiScale) -> f32 {
    EDGE_H * scale.get()
}

/// The edge along the top of `pane` (its debug selector is
/// `scroll-edge-<pane>`), fading from the pane's own `ground`. It is
/// drawn over the pane's content and takes no pointer events: a click goes
/// through to what lies under it.
pub(crate) fn edge(pane: &'static str, ground: Hsla, scale: UiScale) -> Div {
    div()
        .debug_selector(move || format!("scroll-edge-{pane}"))
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(edge_h(scale)))
        .bg(crate::theme_ext::edge_fade(ground))
}
