//! The heights of the main window's bars, which what hangs under them is
//! placed by: the title bar, the omnibar (and a reading screen's header),
//! and the status bar. Each holds one line of text, and grows with it (HIG
//! `01:A17`). In points, for the arithmetic they go into.

use crate::a11y::{Scroller, Scrolls as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::MainView;
use crate::type_scale::{TextSize, UiScale, grown, line};

/// The bars at 100%. On a Mac the title bar is macOS 27's unified
/// toolbar, 52 pt, its groups 36 pt platters 8 pt from its top and foot
/// (HIG 03:L-B, spike L0).
pub(crate) const TITLEBAR_H_MAC: f32 = 52.;
/// Windows draws the same row under its own caption, where nothing asks
/// for macOS's height: a group (a 28 pt item and its padding) with 4 pt
/// above and below.
pub(crate) const TITLEBAR_H_WINDOWS: f32 = 44.;
/// The title bar on this platform.
pub(crate) const TITLEBAR_H: f32 = if cfg!(target_os = "windows") {
    TITLEBAR_H_WINDOWS
} else {
    TITLEBAR_H_MAC
};
pub(crate) const OMNI_H: f32 = 46.;
pub(crate) const STATUS_H: f32 = 30.;
const CHROME_H: f32 = 38.;

/// The title bar's height: the unified toolbar's at 100%, growing by half
/// what its groups do with larger text, their insets giving up the rest
/// (8 pt at 100%, 3.5 at 200%; the row has no edge to show them by). A bar
/// grown by the groups' whole growth (71 pt at 200%, 18 more than the old
/// one) left the least window at 200% no room for a line of the tour
/// card's words. It always holds a line of its largest text, the title.
pub(crate) fn titlebar_h(scale: UiScale) -> f32 {
    let grew = crate::app::toolbar::item_h(scale) - crate::app::toolbar::ITEM_H;
    let title = f32::from(crate::type_scale::line(TextSize::Callout.pt(), scale));
    (TITLEBAR_H + grew / 2.).max(title)
}

/// Where the window's close, minimise and zoom buttons go: where macOS 27
/// puts them in a unified toolbar, the close button at (19, 19), on the
/// bar's centre line (spike L0). macOS draws them at one size, so they keep
/// to the middle of the taller title bar.
pub(crate) fn traffic_lights(scale: UiScale) -> Point<Pixels> {
    point(px(19.), px(19. + (titlebar_h(scale) - TITLEBAR_H) / 2.))
}

/// Words in a pane's middle, where its content would be: larger text wraps
/// inside the pane.
pub(crate) fn pane_words(words: impl Into<SharedString>, scale: UiScale) -> Div {
    div()
        .when(scale.is_large(), |d| d.max_w_full().text_center())
        .child(words.into())
}

/// A web page's own bar, in the browser pane and the reader's: one line.
pub(crate) fn page_bar_h(scale: UiScale) -> f32 {
    grown(CHROME_H, TextSize::Label, scale).into()
}

impl MainView {
    pub(crate) fn titlebar_h(&self) -> f32 {
        titlebar_h(self.prefs.ui_scale)
    }

    /// The omnibar's, whose text is a point under the writing size, and a
    /// reading screen's header's.
    pub(crate) fn omni_h(&self) -> f32 {
        let pt = self.prefs.font_size - 1.;
        let grew: Pixels = line(pt, self.prefs.ui_scale) - line(pt, UiScale::DEFAULT);
        // (From a writing size of 30 a line is higher than the bar was.)
        let holds = f32::from(line(pt, self.prefs.ui_scale)) + crate::theme::RULE_W;
        (OMNI_H + f32::from(grew)).max(holds)
    }

    pub(crate) fn status_h(&self) -> f32 {
        grown(STATUS_H, TextSize::Label, self.prefs.ui_scale).into()
    }

    /// How much of the window from its top larger text keeps for the title
    /// bar: nothing lies over it. At 100% what is too tall for the window
    /// may, as it always did.
    fn kept_for_titlebar(&self) -> Option<f32> {
        (self.prefs.ui_scale.get() > 1.).then(|| self.titlebar_h())
    }

    /// `menu`, over everything at `at` (or where it is laid out), inside the
    /// window. One the window is too low for scrolls.
    pub(crate) fn drop_menu(&self, at: Option<Point<Pixels>>, menu: Stateful<Div>) -> Deferred {
        let mut margin = Edges::all(px(8.));
        let menu = match self.kept_for_titlebar() {
            Some(top) => {
                margin.top = px(top);
                menu.max_h(self.nearby.window.height - margin.top - margin.bottom)
                    .scrolls_y()
            }
            None => menu.scrolls_y_when(false),
        };
        let mut place = anchored().snap_to_window_with_margin(margin);
        if let Some(at) = at {
            place = place.position(at);
        }
        deferred(place.child(menu)).with_priority(2)
    }

    /// A card in the middle of the window, clear of the title bar. One the
    /// window is too low for scrolls.
    pub(crate) fn centred_card(&self, card: Stateful<Div>) -> Scroller {
        match self.kept_for_titlebar() {
            Some(top) => card
                .max_h(self.nearby.window.height - px(top * 2.))
                .scrolls_y(),
            None => card.scrolls_y_when(false),
        }
    }
}
