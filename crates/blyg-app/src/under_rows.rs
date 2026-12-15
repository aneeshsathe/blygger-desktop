//! How strong a sidebar's ornament is where its rows are, and where they
//! end.
//!
//! The moss, waves, contour lines, roots, grain and specks of a theme lie
//! behind the posts list and the Reader's sources, so titles and dates run
//! over them. There each is only as strong as the list's text reads on
//! ([`shares`], by the rule in [`needed`]); below the last row, where there
//! is nothing to read, they are as strong as the theme says, with a short
//! fade between ([`Strength`]).
//!
//! Nothing is measured for this: an ornament paints after the whole frame
//! is laid out, and asks the list's scroll handle where its rows ended
//! ([`RowsEnd`]).

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::*;

use crate::theme::{Palette, Theme, contrast, mix};

/// The height of the fade under the last row, in points.
pub const FADE: f32 = 24.;

/// The steps [`shares`] looks through, strongest first.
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

/// The widest mark that counts as thin, in points: a line or a speck, which
/// can't fill a letter's stroke and the gaps beside it.
pub const THIN: f32 = 2.5;

/// How far an outline stands apart from what it lies on.
const EDGE: f32 = 1.5;

/// The contrast text needs against a thin mark it crosses.
const ON_THIN: f32 = 3.;

/// What an ornament draws with: a colour (its alpha the theme's opacity) and
/// how wide its marks are, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub color: Hsla,
    pub width: f32,
}

impl Ink {
    /// A line or a speck.
    pub fn thin(color: Hsla, width: f32) -> Self {
        Self { color, width }
    }

    /// A shape wide enough to lie behind a whole letter.
    pub fn filled(color: Hsla) -> Self {
        Self::thin(color, f32::INFINITY)
    }
}

/// How strong a sidebar's ornaments are behind its rows, as shares of their
/// own opacity: `sidebar.ground`'s, `texture`'s, `sidebar.top`'s.
pub type Shares = [f32; 3];

/// What can lie under one point of a row: a ground, and the inks of each
/// ornament over it, in [`Shares`]' order, first painted first.
#[derive(Clone, Debug)]
pub struct Stack {
    pub ground: Hsla,
    pub inks: [Vec<Ink>; 3],
}

/// The ground under the text once `inks` lie on it.
pub fn laid(ground: Hsla, inks: &[Ink]) -> Hsla {
    inks.iter()
        .fold(ground, |g, i| mix(g, Hsla { a: 1., ..i.color }, i.color.a))
}

/// The contrast the list's text needs where `inks` lie under it.
///
/// A filled shape (a cushion, a theme's own art) is a ground: whole words
/// sit on it, so it takes what any ground does, 4.5:1. A line or a speck up
/// to [`THIN`] wide is never behind a whole letter: each stroke it touches
/// is read against the plain ground on either side, so the mark only has to
/// stay apart from the letter, at the 3:1 the HIG asks of a thing that isn't
/// text. Held to 4.5:1 they all but vanished from a full list, which is most
/// of what a theme looks like. Thin marks that meet can make a wide one:
/// together wider than [`THIN`], they are filled.
pub fn needed(p: &Palette, inks: &[Ink]) -> f32 {
    let thin = inks.iter().map(|i| i.width).filter(|w| *w <= THIN);
    let wide: f32 = thin.sum();
    if wide > 0. && wide <= THIN {
        ON_THIN
    } else {
        p.text_min()
    }
}

/// The marks of one ornament that can lie under a point: none, all of a
/// filled shape's, or any of its thin ones (a dark speck over a light
/// cushion makes it easier to read, so fewer can be worse).
fn some_of(inks: &[Ink], share: f32) -> Vec<Vec<Ink>> {
    let at = |i: &Ink| Ink {
        color: i.color.opacity(share),
        ..*i
    };
    if inks.iter().any(|i| i.width > THIN) {
        return vec![vec![], inks.iter().map(at).collect()];
    }
    (0..1u32 << inks.len())
        .map(|some| {
            let here = |(n, _): &(usize, &Ink)| some >> n & 1 == 1;
            inks.iter()
                .enumerate()
                .filter(here)
                .map(|(_, i)| at(i))
                .collect()
        })
        .collect()
}

/// The outline of a chip on a sidebar's rows (`draft`): the sidebar's
/// [`Palette::edge`], taken just far enough to stand out as much from the
/// ornaments it crosses, at their strength behind the rows, as from the
/// plain ground. Aizome's waves were as strong as the outline.
pub fn edge(t: &Theme) -> Hsla {
    let shares = shares(t);
    let mut grounds: Vec<Hsla> = crate::ornament::stacks(t)
        .iter()
        .flat_map(|s| {
            let pile: Vec<Ink> = s
                .inks
                .iter()
                .zip(shares)
                .flat_map(|(inks, share)| {
                    inks.iter().map(move |i| Ink {
                        color: i.color.opacity(share),
                        ..*i
                    })
                })
                .collect();
            (0..1u32 << pile.len()).map(move |some| {
                let here: Vec<Ink> = (0..pile.len())
                    .filter(|n| some >> n & 1 == 1)
                    .map(|n| pile[n])
                    .collect();
                laid(s.ground, &here)
            })
        })
        .collect();
    let own = t.palette.on_side().edge();
    grounds.sort_by(|a, b| contrast(own, *a).total_cmp(&contrast(own, *b)));
    grounds
        .iter()
        .fold(own, |c, g| crate::theme_ext::readable(c, *g, EDGE))
}

/// Each ornament's strongest share, up to all of its own opacity, at which
/// the sidebar's ink and secondary text read ([`needed`]) wherever it lies
/// on the ground and on the ornaments painted before it. Each has its own:
/// one that reads as it is isn't quieted for another's sake.
pub fn shares(t: &Theme) -> Shares {
    let p = &t.palette;
    let reads = |ground: Hsla, inks: &[Ink]| {
        let (under, least) = (laid(ground, inks), needed(p, inks));
        [p.side_ink, p.side_muted]
            .iter()
            .all(|text| contrast(*text, under) >= least)
    };
    // What can lie under the ornament being fitted.
    let stacks = crate::ornament::stacks(t);
    let mut below: Vec<Vec<Vec<Ink>>> = vec![vec![vec![]]; stacks.len()];
    let mut shares = [1.; 3];
    for (n, share) in shares.iter_mut().enumerate() {
        let with = |below: &[Vec<Ink>], inks: &[Ink], share: f32| -> Vec<Vec<Ink>> {
            let some = some_of(inks, share);
            below
                .iter()
                .flat_map(|b| some.iter().map(|s| [&b[..], s].concat()))
                .collect()
        };
        if stacks.iter().all(|s| s.inks[n].is_empty()) {
            continue;
        }
        *share = (1..=STEPS)
            .rev()
            .map(|i| i as f32 / STEPS as f32)
            .find(|share| {
                stacks.iter().zip(&below).all(|(s, b)| {
                    with(b, &s.inks[n], *share)
                        .iter()
                        // With no mark of this one, it isn't this one's to fix.
                        .all(|inks| b.contains(inks) || reads(s.ground, inks))
                })
            })
            .unwrap_or(1. / STEPS as f32);
        for (s, b) in stacks.iter().zip(&mut below) {
            *b = with(b, &s.inks[n], *share);
        }
    }
    shares
}
