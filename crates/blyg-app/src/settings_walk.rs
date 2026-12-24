//! --- settings walk --- ⇥ and ⇧⇥ on Settings reach every control of the
//! page, in the order the page draws them (top to bottom), each scrolled
//! into view and ringed; ⏎ or space presses the one the ring is on, and a
//! field is given the keys (⇥ in it goes on). Past the last, the keys rest
//! on the page; the next ⇥ starts again at the top.
//!
//! The appearance rows, READ MARKS and BACKGROUND (`pref_preview::Row`) are
//! one stop each, as they were: landing on one puts Settings' keyboard
//! cursor on it, and the arrows try its options (`pref_preview.rs`).
//!
//! What the stops are is what the window last drew: its window is drawn
//! walked (`a11y::frame_walked`), so each control notes where it is
//! (`a11y_scroll::walk`). The page's own bar (its close) isn't a stop: esc
//! closes the window.

use gpui_kit::*;

use super::super::pref_preview::Row;
use super::MainView;
use crate::a11y_scroll::{Stop, walk, walk_bounds, walk_press, walk_reveal};

/// Where the walk is: on one of the rows, or on a control.
#[derive(Debug, Clone, PartialEq)]
enum At {
    Row(Row),
    Control(GlobalElementId),
}

/// The row a control of the page is one of, by its id.
pub(crate) fn row_of(name: &str) -> Option<Row> {
    let n = name.strip_prefix("settings.")?;
    let is = |p: &str| n.starts_with(p);
    Some(if is("wf") {
        Row::WritingFont
    } else if is("uf") {
        Row::UiFont
    } else if is("sz-") || is("sz+") {
        Row::Size
    } else if is("usz-") {
        Row::UiSize
    } else if is("th-") || is("thd-") {
        Row::Theme
    } else if is("count-read-") {
        Row::CountRead
    } else if is("bg-rule-") {
        Row::Background
    } else {
        return None;
    })
}

/// The page's stops as last drawn, in order: a row once, at its first
/// control.
fn stops(window: &Window) -> Vec<(At, Stop)> {
    let mut out: Vec<(At, Stop)> = Vec::new();
    for s in walk(window).into_iter().filter(|s| s.scrolled) {
        let at = match row_of(&s.name).filter(|_| !s.field) {
            Some(r) => At::Row(r),
            None => At::Control(s.at.clone()),
        };
        if !out.iter().any(|(a, _)| *a == at) {
            out.push((at, s));
        }
    }
    out
}

impl MainView {
    /// Where the walk is now.
    fn walk_at(&self) -> Option<At> {
        match (&self.preview.cursor, &self.preview.walk) {
            (Some((r, _)), _) => Some(At::Row(*r)),
            (None, Some(at)) => Some(At::Control(at.clone())),
            (None, None) => None,
        }
    }

    /// ⇥ (or ⇧⇥, `back`) on Settings: the next stop of the page.
    pub(crate) fn settings_walk(
        &mut self,
        back: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let stops = stops(window);
        if stops.is_empty() {
            return;
        }
        let now = self.walk_at();
        let i = now.and_then(|n| stops.iter().position(|(a, _)| *a == n));
        let last = stops.len() - 1;
        let next = match (i, back) {
            (None, false) => Some(0),
            (None, true) => Some(last),
            (Some(i), false) => (i < last).then_some(i + 1),
            (Some(i), true) => i.checked_sub(1),
        };
        self.preview.walk = None;
        let page = self.settings.as_ref().map(|s| s.focus.clone());
        match next.map(|j| stops[j].clone()) {
            None => {
                self.settings_cursor_to(None, window, cx);
                if let Some(page) = page {
                    window.focus(&page, cx);
                }
            }
            Some((At::Row(r), _)) => {
                if let Some(page) = page {
                    window.focus(&page, cx);
                }
                self.settings_cursor_to(Some(r), window, cx);
            }
            Some((At::Control(at), stop)) => {
                self.settings_cursor_to(None, window, cx);
                self.preview.walk = Some(at.clone());
                if stop.field {
                    walk_press(window, cx, &at);
                } else if let Some(page) = page {
                    window.focus(&page, cx);
                }
                if walk_reveal(window, &at) {
                    window.refresh();
                }
            }
        }
        cx.notify();
    }

    /// ⏎ or space on the control the walk is on: pressed. False when the
    /// walk is on none.
    pub(crate) fn settings_walk_press(&mut self, window: &mut Window, cx: &mut App) -> bool {
        let Some(at) = self.preview.walk.clone() else {
            return false;
        };
        // After this key's handlers: the press is a click, which the page's
        // view answers.
        window.defer(cx, move |window, cx| walk_press(window, cx, &at));
        true
    }

    /// The ring around the control the walk is on, over the page, inside
    /// its scrolling part.
    pub(crate) fn render_walk_ring(&self, scroll: &ScrollHandle) -> impl IntoElement {
        let at = self
            .preview
            .walk
            .clone()
            .filter(|_| self.preview.cursor.is_none());
        let ring = crate::a11y::ring_colour(&self.palette);
        let scroll = scroll.clone();
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let Some(b) = at.as_ref().and_then(|at| walk_bounds(window, at)) else {
                    return;
                };
                let view = scroll.bounds();
                window.with_content_mask(Some(ContentMask { bounds: view }), |window| {
                    window.paint_quad(quad(
                        b.dilate(px(3.)),
                        px(4.),
                        transparent_black(),
                        px(2.),
                        ring,
                        BorderStyle::Solid,
                    ));
                });
            },
        )
        .absolute()
        .inset_0()
    }
}
