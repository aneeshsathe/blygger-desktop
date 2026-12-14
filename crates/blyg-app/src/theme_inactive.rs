//! HIG 03:M-G: how a window looks while it isn't the one in front.
//!
//! The HIG's *windows* page gives inactive windows a subdued look, so they
//! read as further away than the key window; its *color* page names the
//! "unemphasized" selection colours a non-key window draws its selected
//! content and selected text in. [`Palette::unemphasized`] is that look for
//! a theme: the selected row goes quiet (`sel` drawn toward the page and
//! greyed), the accent marks lose most of their colour, and the title-bar
//! ink is muted. Everything else is the theme's own.
//!
//! Every text pair the contrast oracle (`hig_visual_tests/contrast_tests.rs`)
//! holds the active palette to, it holds this one to as well: each colour
//! that moves is moved back to read where it is drawn (`readable`), so the
//! quiet look never costs legibility.
//!
//! The theme for a frame is picked by [`for_window`]: the main window in
//! `app/chrome.rs` (`MainView::follow_activation`, which runs on every
//! change of activation), About and the capture panel in their own render
//! (GPUI redraws a window whose activation changed). What isn't covered: a theme's selected-row
//! ornament (`row.selected`) keeps its own drawing, the WebViews (reader,
//! browser) keep the active colours, and the system draws the window's own
//! traffic lights grey by itself.

use std::sync::Arc;

use gpui_kit::Hsla;

use crate::theme::{Palette, Theme, contrast, mix};
use crate::theme_ext::{TEXT, readable};

/// How much of its colour an accent keeps.
const ACCENT_SATURATION: f32 = 0.3;
/// How much of its colour the selected row keeps.
const SEL_SATURATION: f32 = 0.25;
/// How far `sel` is drawn toward the page (or the sidebar), at most.
const SEL_TOWARD_PAGE: f32 = 0.5;
/// How far the title-bar ink is drawn toward the bar, before it is made to
/// read again.
const BAR_INK_TOWARD_BAR: f32 = 0.35;
/// The least a quiet selected row stands apart from the sidebar (or what
/// the theme's own row did, when that was less).
const SEL_APART: f32 = 1.08;
/// The same for the selected ground on the page (the oracle's 1.03, with
/// room).
const PAGE_SEL_APART: f32 = 1.04;
/// The same for the title bar's active button (the oracle's 1.1).
const BAR_APART: f32 = 1.1;

/// `c` with `keep` of its saturation.
fn grey(c: Hsla, keep: f32) -> Hsla {
    Hsla { s: c.s * keep, ..c }
}

/// `fg` made to read on every one of `grounds`, the hardest first (as
/// `Palette::text_on_page` does).
fn reads_on(fg: Hsla, grounds: &mut [Hsla]) -> Hsla {
    grounds.sort_by(|a, b| contrast(fg, *a).total_cmp(&contrast(fg, *b)));
    grounds.iter().fold(fg, |c, g| readable(c, *g, TEXT))
}

impl Palette {
    /// This palette as an inactive window draws it (HIG *color*, *windows*):
    /// the selection unemphasized, the accents desaturated, the title-bar
    /// ink muted, every text pair still reading.
    pub fn unemphasized(&self) -> Palette {
        let mut p = *self;

        // The selected row: drawn toward the page and greyed, as far as it
        // still stands apart where it is drawn and text on it still reads.
        // A row in the sidebar's own shade (Konkan's dark lantern on its dark
        // sidebar) is drawn toward the sidebar instead: toward a light page
        // it would turn a muddy mid-grey.
        let toward = if contrast(self.sel, self.bg) <= contrast(self.sel, self.side) {
            self.bg
        } else {
            self.side
        };
        p.sel = quietest(SEL_TOWARD_PAGE, |t| {
            let mut c = p;
            c.sel = grey(mix(self.sel, toward, t), SEL_SATURATION);
            (c.grounds_apart(self) && c.page_rows_read()).then_some(c.sel)
        })
        .unwrap_or(self.sel);
        // Its text: the sidebar's own when that reads on the quiet row.
        let on_sel = |side: Hsla, own: Hsla| {
            if contrast(side, p.sel) >= TEXT {
                side
            } else {
                readable(own, p.sel, TEXT)
            }
        };
        (p.sel_ink, p.sel_muted) = (
            on_sel(self.side_ink, self.sel_ink),
            on_sel(self.side_muted, self.sel_muted),
        );
        // Selected text in the editor: the same wash, greyed.
        p.text_selection = grey(self.text_selection, SEL_SATURATION);

        // The title-bar ink: drawn toward the bar, as far as it still reads
        // there and on the active button's ground (which the bar derives
        // from it), and that ground still shows.
        p.bar_ink = quietest(BAR_INK_TOWARD_BAR, |t| self.title_ink_step(&p, t))
            .unwrap_or(self.bar_ink);

        // The accents, greyed, then made to read wherever they are text:
        // links on the page, the reader's paper and quote boxes, a selected
        // row on the page and in the sidebar.
        let ps = p.page_sel();
        p.accent = reads_on(
            grey(self.accent, ACCENT_SATURATION),
            &mut [p.bg, p.editor, p.quote_bg, ps, p.sel],
        );
        // The sidebar's accent; on the selected row too when the page's
        // doesn't stand out there (`Palette::on_sel` takes the sidebar's).
        let side_hover = p.on_side().hover();
        let mut side_grounds = vec![p.side, side_hover];
        if contrast(p.accent, p.sel) < 3.0 {
            side_grounds.push(p.sel);
        }
        p.side_accent = reads_on(grey(self.side_accent, ACCENT_SATURATION), &mut side_grounds);
        p
    }

    /// The title-bar ink drawn `t` of the way toward the bar, on `p` (this
    /// palette part-quieted), if the bar still works with it.
    fn title_ink_step(&self, p: &Palette, t: f32) -> Option<Hsla> {
        let mut c = *p;
        c.bar_ink = readable(mix(self.bar_ink, self.bar, t), self.bar, TEXT);
        (c.grounds_apart(self) && c.bar_buttons_read()).then_some(c.bar_ink)
    }

    /// The title-bar ink drawn `t` of the way toward the bar in this
    /// palette's quiet version, or `None` when the bar refuses that step.
    pub(crate) fn title_ink_at(&self, t: f32) -> Option<Hsla> {
        self.title_ink_step(&self.unemphasized(), t)
    }

    /// The grounds that must stand apart still do, at least as well as the
    /// theme's own did, up to the oracle's minimums: the selected row on the
    /// sidebar, the selected ground on the page, and the title bar's active
    /// button on the bar.
    fn grounds_apart(&self, own: &Palette) -> bool {
        let keeps = |now: f32, was: f32, min: f32| now + 1e-3 >= was.min(min);
        keeps(
            contrast(self.sel, self.side),
            contrast(own.sel, own.side),
            SEL_APART,
        ) && keeps(
            contrast(self.page_sel(), self.bg),
            contrast(own.page_sel(), own.bg),
            PAGE_SEL_APART,
        ) && keeps(self.bar_active_apart(), own.bar_active_apart(), BAR_APART)
    }

    /// Page text reads on the rows `sel` gives the page: a selected row,
    /// and a menu's chosen row.
    fn page_rows_read(&self) -> bool {
        let (ps, pick) = (self.page_sel(), self.pick());
        [self.ink, self.muted]
            .iter()
            .all(|t| contrast(*t, ps) >= TEXT && contrast(*t, pick) >= TEXT)
    }

    /// The title bar's active button's ground, laid over the bar.
    fn bar_active(&self) -> Hsla {
        let sel = self.on_bar().sel;
        mix(self.bar, Hsla { a: 1.0, ..sel }, sel.a)
    }

    fn bar_active_apart(&self) -> f32 {
        contrast(self.bar_active(), self.bar)
    }

    /// The title bar's ink and the button labels read on its active ground.
    fn bar_buttons_read(&self) -> bool {
        let g = self.bar_active();
        contrast(self.on_bar().ink, g) >= TEXT && contrast(self.bar_ink, g) >= TEXT
    }
}

/// The first of `most`, `most − 0.05`, … down to 0.05 that `try_at` takes.
fn quietest<T>(most: f32, mut try_at: impl FnMut(f32) -> Option<T>) -> Option<T> {
    let steps = (most / 0.05).round() as u32;
    (1..=steps).rev().find_map(|i| try_at(i as f32 * 0.05))
}

/// `theme` as an inactive window draws it: its palette
/// [unemphasized](Palette::unemphasized), so the ornaments that read the
/// theme's palette go quiet with the rest.
pub fn quiet(theme: &Theme) -> Theme {
    let mut quiet = theme.clone();
    quiet.palette = theme.palette.unemphasized();
    quiet
}

/// `theme` as a window draws it: its own when the window is `active`, else
/// [`quiet`].
pub fn for_window(theme: Arc<Theme>, active: bool) -> Arc<Theme> {
    if active {
        return theme;
    }
    Arc::new(quiet(&theme))
}
