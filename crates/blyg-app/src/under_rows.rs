//! How strong a sidebar's ornament is where its rows are, and where they
//! end.
//!
//! The moss, waves, contour lines, roots, grain and specks of a theme lie
//! behind the posts list and the Reader's sources, so titles and dates run
//! over them. There they are only as strong as the list's secondary text
//! reads on ([`quiet`]); below the last row, where there is nothing to
//! read, they are as strong as the theme says, with a short fade between
//! ([`Strength`]).
//!
//! Nothing is measured for this: an ornament paints after the whole frame
//! is laid out, and asks the list's scroll handle where its rows ended
//! ([`RowsEnd`]).

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::*;

use crate::theme::{Theme, contrast, mix};

/// The height of the fade under the last row, in points.
pub const FADE: f32 = 24.;

/// The steps [`quiet`] looks through, strongest first.
const STEPS: i32 = 40;

/// Where a sidebar's rows end, in the window's coordinates, as of this
/// frame's layout. `None`: the pane hasn't said, so all of it may be rows.
#[derive(Clone)]
pub struct RowsEnd(Rc<dyn Fn() -> Option<Pixels>>);

impl RowsEnd {
    /// The end of a `uniform_list` tracked by `handle`.
    pub fn list(handle: &UniformListScrollHandle) -> Self {
        let handle = handle.clone();
        Self(Rc::new(move || {
            let s = handle.0.borrow();
            let rows = s.last_item_size?.contents.height;
            Some(s.base_handle.bounds().top() + s.base_handle.offset().y + rows)
        }))
    }

    /// The end of the last of `n` children of a scroller tracked by
    /// `handle`.
    pub fn children(handle: &ScrollHandle, n: usize) -> Self {
        let handle = handle.clone();
        Self(Rc::new(move || {
            let last = handle.bounds_for_item(n.checked_sub(1)?)?;
            Some(last.bottom() + handle.offset().y)
        }))
    }

    /// The end of the element the returned probe is a child of (it must be
    /// `relative`): a pane with a message in place of rows.
    pub fn probe() -> (Self, impl IntoElement) {
        let end = Rc::new(Cell::new(None));
        let seen = end.clone();
        let probe = canvas(move |b, _, _| seen.set(Some(b.bottom())), |_, (), _, _| ())
            .absolute()
            .inset_0();
        (Self(Rc::new(move || end.get())), probe)
    }

    pub fn get(&self) -> Option<Pixels> {
        (self.0)()
    }
}

/// An ornament's strength down a pane: `quiet` of its own down to `end`
/// (a window y), then up to all of it over [`FADE`].
#[derive(Clone, Copy, Debug)]
pub struct Strength {
    pub quiet: f32,
    pub end: Option<f32>,
}

impl Strength {
    /// As strong as the theme says everywhere: no rows lie over it.
    pub const FULL: Strength = Strength {
        quiet: 1.,
        end: None,
    };

    pub fn new(quiet: f32, rows: &RowsEnd) -> Self {
        Self {
            quiet,
            end: rows.get().map(f32::from),
        }
    }

    /// The share of its own strength at window y `y`.
    pub fn at(&self, y: f32) -> f32 {
        let t = self.end.map_or(0., |end| ((y - end) / FADE).clamp(0., 1.));
        self.quiet + (1. - self.quiet) * t
    }

    /// `c` for a quad between the window's `top` and `bottom`: one colour,
    /// or a gradient where the fade crosses it. (A gradient's stops are
    /// shares of the shape's own height, and may lie outside it.)
    pub fn ink(&self, c: Hsla, top: f32, bottom: f32) -> Background {
        let (a, b) = (self.at(top), self.at(bottom));
        let (Some(end), true) = (self.end, a != b) else {
            return c.opacity(a).into();
        };
        let h = bottom - top;
        linear_gradient(
            180.,
            linear_color_stop(c.opacity(self.quiet), (end - top) / h),
            linear_color_stop(c, (end + FADE - top) / h),
        )
    }

    /// The window's `top` to `bottom` cut into bands of one strength each,
    /// as `(top, bottom, strength)`: one where the fade doesn't cross it.
    /// For a path or an SVG, whose painted height GPUI doesn't say, so a
    /// gradient can't be placed on it.
    pub fn bands(&self, top: f32, bottom: f32) -> Vec<(f32, f32, f32)> {
        const BANDS: i32 = 8;
        let Some(end) = self.end.filter(|_| self.at(top) != self.at(bottom)) else {
            return vec![(top, bottom, self.at(top))];
        };
        let mut cuts = vec![top];
        cuts.extend(
            (0..=BANDS)
                .map(|i| end + FADE * i as f32 / BANDS as f32)
                .filter(|y| *y > top && *y < bottom),
        );
        cuts.push(bottom);
        cuts.windows(2)
            .map(|w| (w[0], w[1], self.at((w[0] + w[1]) / 2.)))
            .collect()
    }
}

/// The strongest share of the theme's own opacity, up to all of it, at
/// which the sidebar's ink and secondary text read on its ornaments where
/// they pile up most (`ornament::piles`).
pub fn quiet(t: &Theme) -> f32 {
    let p = &t.palette;
    let piles = crate::ornament::piles(t);
    let reads = |s: f32| {
        piles.iter().all(|pile| {
            let under = pile.at(s);
            [p.side_ink, p.side_muted]
                .iter()
                .all(|text| contrast(*text, under) >= p.text_min())
        })
    };
    (1..=STEPS)
        .rev()
        .map(|i| i as f32 / STEPS as f32)
        .find(|s| reads(*s))
        .unwrap_or(1. / STEPS as f32)
}

/// What can lie under one point of a row: a ground, and the translucent
/// layers over it, first painted first.
#[derive(Clone, Debug)]
pub struct Pile {
    pub ground: Hsla,
    pub layers: Vec<Hsla>,
}

impl Pile {
    /// The colour it makes with its layers at `strength` of their own.
    pub fn at(&self, strength: f32) -> Hsla {
        self.layers.iter().fold(self.ground, |g, c| {
            mix(g, Hsla { a: 1., ..*c }, c.a * strength)
        })
    }
}
