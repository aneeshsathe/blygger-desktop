//! Ornaments: the theme slots drawn natively (gradients, quads, paths and
//! monochrome SVG). Each function takes the resolved [`Theme`] and returns
//! the element for one slot, or `None` when the slot is empty, so a plain
//! theme draws exactly what it did before themes existed.
//!
//! Rules every ornament keeps: low contrast, deterministic (no flicker from
//! frame to frame), cheap (one path per colour, capped counts), and never
//! behind body text. The editor's ornaments are clipped to its margins.
//!
//! --- a11y images --- (HIG 01:A8) An ornament means nothing, so it stays
//! out of the accessibility tree: GPUI leaves out an element without both
//! an id and a role, and no ornament here sets a role (a marker's glyph is
//! plain text, which makes no node). The one exception shows data: the
//! status sparklines are [`crate::a11y::image`]s said in words
//! (`ax_marks::activity`). A mark that means something (unread, saved,
//! published) is said by its row (`ax_marks`), not by the ornament.

use blyg_core::config::theme::{Border, Kind, Ornament, Slot};
use gpui_kit::*;

use crate::theme::{Palette, Theme, hsla};
use crate::theme_ext::Selected;
use crate::type_scale::{TextSize, UiText as _, len};
use crate::under_rows::{Ink, RowsEnd, Stack, Strength};

// ------------------------------------------------------------------ helpers

/// A stable pseudo-random number in `0..1` for `i` (no RNG, no flicker).
fn noise(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x & 0xff_ffff) as f32 / 0x100_0000 as f32
}

/// The `i`th colour of an ornament, or `default`, at the ornament's opacity
/// (or `default_opacity`).
fn col(o: &Ornament, i: usize, default: Hsla, default_opacity: f32) -> Hsla {
    let c = o.color(i).map(hsla).unwrap_or(default);
    c.opacity(o.opacity.unwrap_or(default_opacity))
}

/// A colour without the ornament's opacity.
fn solid(o: &Ornament, i: usize, default: Hsla) -> Hsla {
    o.color(i).map(hsla).unwrap_or(default)
}

fn at(b: &Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    point(b.origin.x + px(x), b.origin.y + px(y))
}

fn wh(b: &Bounds<Pixels>) -> (f32, f32) {
    (f32::from(b.size.width), f32::from(b.size.height))
}

/// `c` at strength `s` for a shape between `top` and `bottom` of `b`.
fn ink(s: &Strength, c: Hsla, b: &Bounds<Pixels>, top: f32, bottom: f32) -> Background {
    let y = f32::from(b.origin.y);
    s.ink(c, y + top, y + bottom)
}

fn rect(b: &Bounds<Pixels>, x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
    Bounds {
        origin: at(b, x, y),
        size: size(px(w), px(h)),
    }
}

fn stroke(window: &mut Window, width: f32, color: Hsla, build: impl FnOnce(&mut PathBuilder)) {
    let mut pb = PathBuilder::stroke(px(width));
    build(&mut pb);
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

/// Paint between `top` and `bottom` of `b` at `s`: `paint(from, to,
/// strength, window)` once for each band of one strength the fade cuts it
/// into, clipped to that band (one band, where the fade doesn't cross it).
/// It draws what lies between `from` and `to` of `b`.
fn faded(
    b: &Bounds<Pixels>,
    (top, bottom): (f32, f32),
    s: &Strength,
    window: &mut Window,
    mut paint: impl FnMut(f32, f32, f32, &mut Window),
) {
    let y = f32::from(b.origin.y);
    let bands = s.bands(y + top, y + bottom);
    if let [(_, _, strength)] = bands[..] {
        return paint(top, bottom, strength, window);
    }
    for (from, to, strength) in bands {
        let bounds = Bounds::from_corners(point(b.left(), px(from)), point(b.right(), px(to)));
        window.with_content_mask(Some(ContentMask { bounds }), |w| {
            paint(from - y, to - y, strength, w)
        });
    }
}

fn fill_path(window: &mut Window, color: Hsla, build: impl FnOnce(&mut PathBuilder)) {
    let mut pb = PathBuilder::fill();
    build(&mut pb);
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

fn dot(
    window: &mut Window,
    b: &Bounds<Pixels>,
    x: f32,
    y: f32,
    r: f32,
    color: impl Into<Background>,
) {
    window.paint_quad(fill(rect(b, x - r, y - r, r * 2., r * 2.), color).corner_radii(px(r)));
}

/// A canvas that fills its parent and paints `f` into its bounds.
fn painter(f: impl 'static + FnOnce(Bounds<Pixels>, &mut Window, &mut App)) -> impl IntoElement {
    canvas(|_, _, _| (), move |b, (), window, cx| f(b, window, cx)).size_full()
}

/// An absolutely positioned layer over its (relative) parent.
fn layer() -> Div {
    div().absolute().top_0().left_0().size_full()
}

fn paint_svg_art(o: &Ornament, b: Bounds<Pixels>, color: Hsla, window: &mut Window, cx: &App) {
    let Some(svg) = &o.svg else { return };
    let key: SharedString = format!("theme-svg:{}", svg.path.display()).into();
    let _ = window.paint_svg(
        b,
        key,
        Some(&svg.bytes),
        TransformationMatrix::unit(),
        color,
        cx,
    );
}

// -------------------------------------------------------------------- inks
//
// What each ornament draws with, one fn a kind. Its painter and the law that
// text reads over it (`stacks`) both take it from here, so a colour, an
// opacity or a width can't change in one of them alone.

/// The rings of a moss cushion, as `(share of its radius, alpha)`: together
/// a soft edge.
const MOSS_RINGS: [(f32, f32); 4] = [(1.0, 0.18), (0.86, 0.22), (0.72, 0.26), (0.56, 0.3)];

/// The `i`th cushion's ink, a ring of [`MOSS_RINGS`] each.
fn moss_inks(o: &Ornament, i: usize) -> [Ink; 4] {
    let c = col(o, i % o.colors.len().max(1), gpui_kit::green(), 0.3);
    MOSS_RINGS.map(|(_, a)| Ink::filled(c.opacity(a)))
}

/// A seigaiha wave's outline.
fn wave_ink(o: &Ornament) -> Ink {
    Ink::thin(col(o, 0, white(), 0.14), 1.)
}

fn contour_ink(o: &Ornament) -> Ink {
    Ink::thin(col(o, 0, gpui_kit::blue(), 0.55), 0.8)
}

/// Wood's grain: uneven lines, `.width` at their widest, and fine even ones
/// over them.
fn grain_inks(o: &Ornament) -> [Ink; 2] {
    let c = col(o, 0, black(), 0.07);
    [Ink::thin(c, 2.5), Ink::thin(c.opacity(0.7), 1.)]
}

fn lattice_ink(o: &Ornament) -> Ink {
    Ink::thin(col(o, 0, black(), 0.35), 1.)
}

fn root_ink(o: &Ornament) -> Ink {
    Ink::thin(col(o, 0, black(), 0.55), 1.)
}

/// The strongest and largest of the salt grains ([`grains`]).
fn salt_ink(o: &Ornament) -> Ink {
    Ink::thin(col(o, 0, black(), 0.35), SALT)
}

/// One family of specks on a jittered grid: step, offset, and its ink (a
/// speck is as wide as its ink).
type Dots = ((f32, f32), (f32, f32), Ink);

/// The two families of specks a stone floor or laterite is pitted with.
fn specks(o: &Ornament) -> Option<[Dots; 2]> {
    let dots = |c: Hsla, share: f32, width: f32| Ink::thin(c.opacity(share), width);
    match o.kind {
        Kind::StoneSpeckle => {
            let c = col(o, 0, white(), 0.08);
            Some([
                ((7., 9.), (0., 0.), dots(c, 1., 1.8)),
                ((11., 6.), (3., 4.), dots(c, 0.6, 1.6)),
            ])
        }
        Kind::LateriteSpeckle => {
            let c = col(o, 0, gpui_kit::red(), 0.5).opacity(0.4);
            Some([
                ((9., 11.), (0., 0.), dots(c, 1., 2.2)),
                ((13., 7.), (4., 6.), dots(c, 0.66, 2.)),
            ])
        }
        _ => None,
    }
}

/// Art of the theme's own in one colour. Its shapes aren't known, so it
/// counts as filled.
fn svg_ink(o: &Ornament, slot: Slot, p: &Palette) -> Ink {
    Ink::filled(match slot {
        Slot::SidebarGround => col(o, 0, p.side_muted, 0.3),
        Slot::SidebarTop => col(o, 0, p.side_muted, 0.5),
        _ => col(o, 0, p.muted, 0.25),
    })
}

/// The ground under waves or contour lines, at its top and at its foot.
fn water(o: &Ornament, fallback: Hsla) -> (Hsla, Hsla) {
    let top = solid(o, 1, fallback);
    (top, solid(o, 2, top))
}

/// The earth under `strata`'s grass, top layer first.
fn soil(o: &Ornament) -> Vec<Hsla> {
    o.colors.iter().skip(1).map(|c| hsla(*c)).collect()
}

/// A gradient's two or three colours.
fn gradient_stops(o: &Ornament, fallback: Hsla) -> (Hsla, Hsla, Option<Hsla>) {
    let c0 = solid(o, 0, fallback);
    (c0, solid(o, 1, c0), o.color(2).map(hsla))
}

// ------------------------------------------------------------------ fields

fn gradient_bg(o: &Ornament, fallback: Hsla) -> Div {
    let (c0, c1, c2) = gradient_stops(o, fallback);
    match c2 {
        // Three colours: across (a chart's paper, lighter in the middle).
        Some(c2) => div()
            .flex()
            .child(div().h_full().flex_1().bg(linear_gradient(
                90.,
                linear_color_stop(c0, 0.),
                linear_color_stop(c1, 1.),
            )))
            .child(div().h_full().flex_1().bg(linear_gradient(
                90.,
                linear_color_stop(c1, 0.),
                linear_color_stop(c2, 1.),
            ))),
        None => div().bg(linear_gradient(
            180.,
            linear_color_stop(c0, 0.),
            linear_color_stop(c1, 1.),
        )),
    }
}

/// The grass along the top of `strata`, in points. No text reads on it, so
/// the rows start below ([`sidebar_inset`]).
const GRASS: f32 = 6.;

/// The least a `strata` pane's first two layers reach down (the posts list
/// above the editor in the smallest window is 122 points high).
/// `sidebar.top` hangs within them.
const ROOTS_OVER: usize = 2;

fn paint_strata(o: &Ornament, b: Bounds<Pixels>, window: &mut Window) {
    let (w, h) = wh(&b);
    let grass = solid(o, 0, gpui_kit::green());
    let layers = soil(o);
    let top = GRASS;
    window.paint_quad(fill(rect(&b, 0., 0., w, top), grass));
    // Deeper strata get thicker, as in a real section.
    let stops: Vec<f32> = match layers.len() {
        4 => vec![0.34, 0.62, 0.82, 1.0],
        n => (1..=n).map(|i| i as f32 / n as f32).collect(),
    };
    let mut y = top;
    for (c, s) in layers.iter().zip(stops) {
        let y1 = top + (h - top) * s;
        window.paint_quad(fill(rect(&b, 0., y, w, y1 - y + 1.), *c));
        y = y1;
    }
    // A wavering seam under the grass, faint bedding lines and pebbles.
    let seam = black().opacity(0.18);
    stroke(window, 1.5, seam, |pb| {
        pb.move_to(at(&b, 0., top + 1.));
        let mut x = 0.;
        let mut i = 0;
        while x < w {
            let nx = x + 18.;
            pb.curve_to(
                at(&b, nx, top + 1. + noise(i) * 2.),
                at(&b, x + 9., top + 3.),
            );
            x = nx;
            i += 1;
        }
    });
    let mut yy = top + 58.;
    while yy < h {
        window.paint_quad(fill(rect(&b, 0., yy, w, 2.), black().opacity(0.06)));
        yy += 60.;
    }
    let n = ((w * h) / 2600.).min(300.) as u32;
    for i in 0..n {
        let (x, y) = (
            noise(i * 3) * w,
            top + 8. + noise(i * 3 + 1) * (h - top - 8.),
        );
        let r = 1.0 + noise(i * 3 + 2) * 1.6;
        dot(window, &b, x, y, r, black().opacity(0.10));
    }
}

/// The moss cushions of a `w` by `h` pane as `(x, y, radius)`. They lie
/// side by side: one that would grow into another stops at its edge (so
/// text is never over more than one, and resizing moves them smoothly), and
/// one with no room isn't there.
pub fn cushions(w: f32, h: f32) -> Vec<(f32, f32, f32)> {
    let n = ((w * h) / 15000.).clamp(4., 30.) as u32;
    let mut out: Vec<(f32, f32, f32)> = Vec::new();
    for i in 0..n {
        let (x, y) = (noise(i * 5) * w, noise(i * 5 + 1) * h);
        let r = out
            .iter()
            .map(|(ox, oy, or)| (x - ox).hypot(y - oy) - or)
            .fold(16. + noise(i * 5 + 2) * 18., f32::min);
        // Kept with no room too, so the others' colours don't change.
        out.push((x, y, r.max(0.)));
    }
    out
}

fn paint_moss(o: &Ornament, b: Bounds<Pixels>, s: Strength, window: &mut Window) {
    let (w, h) = wh(&b);
    for (i, (x, y, r)) in cushions(w, h).into_iter().enumerate() {
        if r < 4. {
            continue;
        }
        for ((k, _), moss) in MOSS_RINGS.iter().zip(moss_inks(o, i)) {
            let rr = r * k;
            let c = ink(&s, moss.color, &b, y - rr, y + rr);
            dot(window, &b, x, y, rr, c);
        }
    }
}

/// Seigaiha scales, row by row: each scale covers the one behind it.
fn paint_seigaiha(
    o: &Ornament,
    b: Bounds<Pixels>,
    ground: (Hsla, Hsla),
    tile: f32,
    s: Strength,
    window: &mut Window,
) {
    let (w, h) = wh(&b);
    let line = wave_ink(o);
    let r = tile / 2.;
    let step = r / 2.;
    let mut row = 0;
    let mut y = step;
    while y < h + r {
        let t = (y / h.max(1.)).clamp(0., 1.);
        let g = lerp(ground.0, ground.1, t);
        let off = if row % 2 == 0 { 0. } else { r };
        let centers: Vec<f32> = {
            let mut v = Vec::new();
            let mut x = -r + off;
            while x < w + r {
                v.push(x);
                x += tile;
            }
            v
        };
        fill_path(window, g, |pb| {
            for &cx in &centers {
                pb.move_to(at(&b, cx - r, y));
                pb.arc_to(point(px(r), px(r)), px(0.), false, true, at(&b, cx + r, y));
                pb.close();
            }
        });
        faded(&b, (y - r, y + 1.), &s, window, |_, to, s, w| {
            stroke(w, line.width, line.color.opacity(s), |pb| {
                for rr in [1.0, 0.75, 0.5].map(|k| r * k - 0.5) {
                    // The inner waves start lower down.
                    if y - rr - 1. > to {
                        continue;
                    }
                    for &cx in &centers {
                        pb.move_to(at(&b, cx - rr, y));
                        pb.arc_to(
                            point(px(rr), px(rr)),
                            px(0.),
                            false,
                            true,
                            at(&b, cx + rr, y),
                        );
                    }
                }
            });
        });
        y += step;
        row += 1;
        if row > 400 {
            break;
        }
    }
}

fn lerp(a: Hsla, b: Hsla, t: f32) -> Hsla {
    crate::theme::mix(a, b, t)
}

fn paint_contours(line: Ink, b: Bounds<Pixels>, s: Strength, window: &mut Window) {
    let (w, h) = wh(&b);
    let mut k = 0u32;
    let mut y = 40.;
    while y < h + 20. && k < 60 {
        let a = 10. + noise(k) * 10.;
        // A line swings no further than its control points.
        faded(&b, (y - a, y + a), &s, window, |_, _, s, win| {
            stroke(win, line.width, line.color.opacity(s), |pb| {
                pb.move_to(at(&b, -10., y));
                let seg = 110.;
                let mut x = -10.;
                let mut i = 0;
                while x < w + 10. {
                    let dir = if i % 2 == 0 { -1. } else { 1. };
                    pb.cubic_bezier_to(
                        at(&b, x + seg, y + noise(k * 7 + i) * 6. - 3.),
                        at(&b, x + seg * 0.35, y + dir * a),
                        at(&b, x + seg * 0.65, y - dir * a),
                    );
                    x += seg;
                    i += 1;
                }
            });
        });
        y += 56. + noise(k + 99) * 10.;
        k += 1;
    }
}

fn paint_woodgrain(o: &Ornament, b: Bounds<Pixels>, s: Strength, window: &mut Window) {
    let (w, h) = wh(&b);
    let [uneven, even] = grain_inks(o);
    let mut x = 0.;
    let mut i = 0;
    while x < w {
        let wd = if noise(i) > 0.7 {
            uneven.width
        } else {
            uneven.width - 1.
        };
        window.paint_quad(fill(
            rect(&b, x, 0., wd, h),
            ink(&s, uneven.color, &b, 0., h),
        ));
        x += 5. + noise(i + 500) * 5.;
        i += 1;
    }
    let mut x = 11.;
    while x < w {
        window.paint_quad(fill(
            rect(&b, x, 0., even.width, h),
            ink(&s, even.color, &b, 0., h),
        ));
        x += 23.;
    }
}

/// The lines of a lattice over a `w` by `h` pane, cut to what lies between
/// `from` and `to` (and a point either side, so a cut's ends don't show).
pub fn lattice_lines(
    (w, h): (f32, f32),
    asanoha: bool,
    (from, to): (f32, f32),
) -> Vec<[(f32, f32); 2]> {
    let mut lines = Vec::new();
    if asanoha {
        // Three families of lines: the triangular lattice asanoha is cut from.
        let s = 10.;
        let dx = h / 3f32.sqrt();
        let mut y = s;
        while y < h {
            lines.push([(0., y), (w, y)]);
            y += s;
        }
        let step = 2. * s / 3f32.sqrt();
        let mut x = -dx;
        while x < w + dx {
            lines.push([(x, 0.), (x + dx, h)]);
            lines.push([(x + dx, 0.), (x, h)]);
            x += step;
        }
    } else {
        // Square cells with both diagonals (kaku-asanoha).
        let s = 12.;
        let mut x = 0.;
        while x <= w {
            lines.push([(x, 0.), (x, h)]);
            x += s;
        }
        let mut y = 0.;
        while y <= h {
            lines.push([(0., y), (w, y)]);
            y += s;
        }
        let mut d = -h;
        while d < w + h {
            lines.push([(d, 0.), (d + h, h)]);
            lines.push([(d + h, 0.), (d, h)]);
            d += s;
        }
    }
    let (from, to) = (from - 1., to + 1.);
    lines
        .into_iter()
        .filter(|[a, b]| b.1 >= from && a.1 <= to)
        .map(|[a, b]| {
            if a.1 == b.1 {
                return [a, b];
            }
            let x = |y: f32| a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1);
            let (y0, y1) = (a.1.max(from), b.1.min(to));
            [(x(y0), y0), (x(y1), y1)]
        })
        .collect()
}

fn paint_lattice(o: &Ornament, b: Bounds<Pixels>, s: Strength, window: &mut Window) {
    let line = lattice_ink(o);
    let asanoha = o.variant.as_deref() != Some("kumiko");
    faded(&b, (0., wh(&b).1), &s, window, |from, to, s, win| {
        stroke(win, line.width, line.color.opacity(s), |pb| {
            for [(x0, y0), (x1, y1)] in lattice_lines(wh(&b), asanoha, (from, to)) {
                pb.move_to(at(&b, x0, y0));
                pb.line_to(at(&b, x1, y1));
            }
        });
    });
}

/// Root hairlines hanging from the top edge, repeating every 220 points.
fn paint_roots(o: &Ornament, b: Bounds<Pixels>, s: Strength, window: &mut Window) {
    let (w, h) = wh(&b);
    let root = root_ink(o);
    // (start, [end, control a, control b]) from the mock's SVG, per 220-point tile.
    type Pt = (f32, f32);
    #[rustfmt::skip]
    const ROOTS: &[(Pt, [Pt; 3])] = &[
        ((30., 0.), [(26., 44.), (32., 18.), (22., 26.)]),
        ((26., 30.), [(44., 46.), (34., 36.), (40., 34.)]),
        ((90., 0.), [(90., 52.), (86., 16.), (96., 30.)]),
        ((92., 22.), [(70., 40.), (80., 30.), (76., 38.)]),
        ((160., 0.), [(160., 48.), (164., 20.), (154., 28.)]),
        ((158., 28.), [(180., 50.), (170., 34.), (176., 44.)]),
    ];
    faded(&b, (0., h), &s, window, |from, to, s, win| {
        stroke(win, root.width, root.color.opacity(s), |pb| {
            let mut ox = 0.;
            while ox < w {
                for ((sx, sy), [end, a, bb]) in ROOTS {
                    if end.1 + 1. < from || *sy - 1. > to {
                        continue;
                    }
                    pb.move_to(at(&b, ox + sx, *sy));
                    pb.cubic_bezier_to(
                        at(&b, ox + end.0, end.1),
                        at(&b, ox + a.0, a.1),
                        at(&b, ox + bb.0, bb.1),
                    );
                }
                ox += 220.;
            }
        });
    });
}

/// The largest salt grain, in points.
const SALT: f32 = 1.7;

/// Salt grains over a `w` by `h` pane as `(x, y, side, alpha)`, each at its
/// own place in its own cell, so no two pile up.
pub fn grains(w: f32, h: f32) -> Vec<(f32, f32, f32, f32)> {
    let cell = (w * h / 4000.).max(90.).sqrt();
    let (nx, ny) = ((w / cell).ceil() as u32, (h / cell).ceil() as u32);
    (0..nx * ny)
        .map(|i| {
            let side = 0.8 + noise(i * 4 + 2) * (SALT - 0.8);
            let room = cell - side;
            (
                (i % nx) as f32 * cell + noise(i * 4) * room,
                (i / nx) as f32 * cell + noise(i * 4 + 1) * room,
                side,
                0.25 + noise(i * 4 + 3) * 0.75,
            )
        })
        .collect()
}

/// Specks: stone floor, laterite pitting or salt grain.
fn paint_speckle(o: &Ornament, b: Bounds<Pixels>, s: Strength, window: &mut Window) {
    let (w, h) = wh(&b);
    let y0 = f32::from(b.origin.y);
    if let Some(families) = specks(o) {
        for (step, offset, speck) in families {
            for (x, y) in dots(w, h, step, offset) {
                let c = speck.color.opacity(s.at(y0 + y));
                dot(window, &b, x, y, speck.width / 2., c);
            }
        }
        return;
    }
    match o.kind {
        Kind::SaltGrain => {
            let c = salt_ink(o).color;
            for (x, y, side, a) in grains(w, h) {
                let c = c.opacity(a * s.at(y0 + y));
                window.paint_quad(fill(rect(&b, x, y, side, side), c));
            }
        }
        Kind::Woodgrain => paint_woodgrain(o, b, s, window),
        _ => {}
    }
}

/// Dots on a jittered grid (capped at a few thousand per surface).
pub fn dots(w: f32, h: f32, (sx, sy): (f32, f32), (ox, oy): (f32, f32)) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut i = 0u32;
    let mut y = oy;
    while y < h {
        let mut x = ox;
        while x < w {
            let jx = (noise(i * 2) - 0.5) * sx * 0.6;
            let jy = (noise(i * 2 + 1) - 0.5) * sy * 0.6;
            out.push((x + jx, y + jy));
            x += sx;
            i += 1;
            if i > 4000 {
                return out;
            }
        }
        y += sy;
    }
    out
}

/// A compass rose centred at `(cx, cy)` (relative to `b`).
fn paint_rose(o: &Ornament, b: Bounds<Pixels>, (cx, cy): (f32, f32), r: f32, window: &mut Window) {
    let red = col(o, 0, gpui_kit::red(), 0.75);
    let ink = col(o, 1, gpui_kit::black(), 0.6);
    stroke(window, 0.8, ink, |pb| {
        for rr in [r, r * 0.8] {
            pb.move_to(at(&b, cx + rr, cy));
            pb.arc_to(
                point(px(rr), px(rr)),
                px(0.),
                false,
                true,
                at(&b, cx - rr, cy),
            );
            pb.arc_to(
                point(px(rr), px(rr)),
                px(0.),
                false,
                true,
                at(&b, cx + rr, cy),
            );
        }
    });
    let k = r * 1.16;
    let s = r * 0.16;
    // The four cardinal points, then the four minor ones.
    fill_path(window, red, |pb| {
        for (dx, dy) in [(0., -1.), (0., 1.), (-1., 0.), (1., 0.)] {
            let (px_, py) = (-dy, dx);
            pb.move_to(at(&b, cx + dx * k, cy + dy * k));
            pb.line_to(at(&b, cx + px_ * s, cy + py * s));
            pb.line_to(at(&b, cx, cy));
            pb.line_to(at(&b, cx - px_ * s, cy - py * s));
            pb.close();
        }
    });
    let m = r * 0.62;
    fill_path(window, ink, |pb| {
        let d = std::f32::consts::FRAC_1_SQRT_2;
        for (dx, dy) in [(d, d), (d, -d), (-d, d), (-d, -d)] {
            let (px_, py) = (-dy, dx);
            pb.move_to(at(&b, cx + dx * m, cy + dy * m));
            pb.line_to(at(&b, cx + px_ * s * 0.7, cy + py * s * 0.7));
            pb.line_to(at(&b, cx - px_ * s * 0.7, cy - py * s * 0.7));
            pb.close();
        }
    });
}

/// Rhumb lines fanning from a rose near the pane's lower right.
fn paint_rhumb(o: &Ornament, b: Bounds<Pixels>, (cx, cy): (f32, f32), r: f32, window: &mut Window) {
    let (w, h) = wh(&b);
    let red = col(o, 0, gpui_kit::red(), 0.5).opacity(0.6);
    let ink = col(o, 1, gpui_kit::black(), 0.5).opacity(0.45);
    let len = (w + h) * 1.2;
    for (i, c) in [(0, red), (1, ink)] {
        stroke(window, 0.6, c, |pb| {
            for k in 0..32 {
                // The cardinal lines would read as rules; a chart's rhumbs fan.
                if k % 2 != i || k % 8 == 0 {
                    continue;
                }
                let a = k as f32 * std::f32::consts::TAU / 32.;
                pb.move_to(at(&b, cx, cy));
                pb.line_to(at(&b, cx + a.cos() * len, cy + a.sin() * len));
            }
        });
    }
    paint_rose(o, b, (cx, cy), r, window);
}

fn paint_shoji(o: &Ornament, b: Bounds<Pixels>, window: &mut Window) {
    let (w, h) = wh(&b);
    let c = col(o, 0, gpui_kit::black(), 1.0);
    let mut x = 0.;
    while x < w {
        window.paint_quad(fill(rect(&b, x, 0., 1., h), c));
        x += 60.;
    }
    let mut y = 0.;
    while y < h {
        window.paint_quad(fill(rect(&b, 0., y, w, 1.), c));
        y += 80.;
    }
}

// ------------------------------------------------------------------ slots

/// `titlebar.band`: a layer behind the title bar's contents.
pub fn titlebar_band(t: &Theme) -> Option<AnyElement> {
    let o = t.slot(Slot::TitlebarBand).clone();
    let p = t.palette;
    let el = match o.kind {
        Kind::None => return None,
        Kind::Gradient | Kind::IndigoDye => gradient_bg(&o, p.bar).size_full().into_any_element(),
        Kind::Lattice => {
            painter(move |b, w, _| paint_lattice(&o, b, Strength::FULL, w)).into_any_element()
        }
        Kind::Horizon => {
            let c = solid(&o, 0, p.muted);
            div()
                .size_full()
                .flex()
                .items_center()
                .child(div().flex_1().h(px(1.)).bg(linear_gradient(
                    90.,
                    linear_color_stop(c.opacity(0.), 0.),
                    linear_color_stop(c, 1.),
                )))
                .child(div().flex_1().h(px(1.)).bg(linear_gradient(
                    90.,
                    linear_color_stop(c, 0.),
                    linear_color_stop(c.opacity(0.), 1.),
                )))
                .into_any_element()
        }
        Kind::Svg => {
            let c = col(&o, 0, p.bar_ink, 0.5);
            painter(move |b, w, cx| paint_svg_art(&o, b, c, w, cx)).into_any_element()
        }
        _ => return None,
    };
    Some(layer().child(el).into_any_element())
}

/// Whether the title needs a plate of the bar colour behind it (a busy band).
pub fn title_plate(t: &Theme) -> bool {
    matches!(
        t.slot(Slot::TitlebarBand).kind,
        Kind::Lattice | Kind::Horizon | Kind::Svg
    )
}

/// How far down a sidebar its rows start: below the grass of `strata`.
pub fn sidebar_inset(t: &Theme) -> Pixels {
    match t.slot(Slot::SidebarGround).kind {
        Kind::Strata => px(GRASS),
        _ => px(0.),
    }
}

/// Everything that can lie under one point of a sidebar's rows: each ground,
/// with the inks of its three ornaments ([`crate::under_rows::Shares`]'
/// order, which is the order they're painted in) where they pile up most.
/// Shapes of one ornament don't overlap ([`cushions`], [`grains`], [`dots`];
/// a path covers a point once), but a cushion's rings do, and so do the two
/// families of specks and of grain. What only darkens the soil under light
/// text (pebbles, bedding) isn't here.
pub fn stacks(t: &Theme) -> Vec<Stack> {
    let p = &t.palette;
    let ground = t.slot(Slot::SidebarGround);
    let top = t.slot(Slot::SidebarTop);
    let texture = t.slot(Slot::Texture);
    let grounds: Vec<Hsla> = match ground.kind {
        Kind::Gradient | Kind::IndigoDye => {
            let (c0, c1, c2) = gradient_stops(ground, p.side);
            [c0, c1].into_iter().chain(c2).collect()
        }
        Kind::Strata => soil(ground),
        Kind::Seigaiha | Kind::Contours => {
            let (g0, g1) = water(ground, p.side);
            vec![g0, g1]
        }
        _ => vec![p.side],
    };
    // One list for each colour the ground's ornament can have at a point.
    let over: Vec<Vec<Ink>> = match ground.kind {
        Kind::Moss => (0..ground.colors.len().max(1))
            .map(|i| moss_inks(ground, i).to_vec())
            .collect(),
        Kind::Seigaiha => vec![vec![wave_ink(ground)]],
        Kind::Contours => vec![vec![contour_ink(ground)]],
        Kind::Woodgrain => vec![grain_inks(ground).to_vec()],
        Kind::Lattice => vec![vec![lattice_ink(ground)]],
        Kind::Svg => vec![vec![svg_ink(ground, Slot::SidebarGround, p)]],
        _ => vec![vec![]],
    };
    let grit = match texture.kind {
        Kind::SaltGrain => vec![salt_ink(texture)],
        Kind::Woodgrain => grain_inks(texture).to_vec(),
        Kind::Svg => vec![svg_ink(texture, Slot::Texture, p)],
        _ => specks(texture).map_or(vec![], |f| f.iter().map(|d| d.2).collect()),
    };
    let hung = match top.kind {
        Kind::Roots => vec![root_ink(top)],
        Kind::Svg => vec![svg_ink(top, Slot::SidebarTop, p)],
        _ => vec![],
    };
    let mut out = Vec::new();
    for (i, g) in grounds.iter().enumerate() {
        let hung = match ground.kind {
            Kind::Strata if i >= ROOTS_OVER => vec![],
            _ => hung.clone(),
        };
        for inks in &over {
            out.push(Stack {
                ground: *g,
                inks: [inks.clone(), grit.clone(), hung.clone()],
            });
        }
    }
    out
}

/// `sidebar.ground` + `sidebar.top` + `texture`: the layer behind the posts
/// list's rows, quieter where they are (`under_rows`).
pub fn sidebar_ground(t: &Theme, rows: RowsEnd) -> Option<AnyElement> {
    let ground = t.slot(Slot::SidebarGround).clone();
    let top = t.slot(Slot::SidebarTop).clone();
    let texture = t.slot(Slot::Texture).clone();
    if ground.is_none() && top.is_none() && texture.is_none() {
        return None;
    }
    let p = t.palette;
    // Each ornament at its own share behind the rows.
    let [on_ground, on_texture, on_top] = crate::under_rows::shares(t);
    let art = {
        let rows = rows.clone();
        move |o: &Ornament,
              quiet: f32,
              paint: fn(&Ornament, Bounds<Pixels>, Strength, &mut Window)| {
            let (o, rows) = (o.clone(), rows.clone());
            painter(move |b, w, _| paint(&o, b, Strength::new(quiet, &rows), w)).into_any_element()
        }
    };
    let svg = {
        let rows = rows.clone();
        move |o: &Ornament, quiet: f32, slot: Slot| {
            let (o, rows, c) = (o.clone(), rows.clone(), svg_ink(o, slot, &p).color);
            painter(move |b, w, cx| {
                let (_, h) = wh(&b);
                faded(
                    &b,
                    (0., h),
                    &Strength::new(quiet, &rows),
                    w,
                    |_, _, s, w| paint_svg_art(&o, b, c.opacity(s), w, cx),
                );
            })
            .into_any_element()
        }
    };
    let base: Option<AnyElement> = match ground.kind {
        Kind::None => None,
        Kind::Gradient | Kind::IndigoDye => {
            Some(gradient_bg(&ground, p.side).size_full().into_any_element())
        }
        Kind::Strata => {
            let o = ground.clone();
            Some(painter(move |b, w, _| paint_strata(&o, b, w)).into_any_element())
        }
        Kind::Moss => Some(art(&ground, on_ground, paint_moss)),
        Kind::Woodgrain => Some(art(&ground, on_ground, paint_woodgrain)),
        Kind::Lattice => Some(art(&ground, on_ground, paint_lattice)),
        Kind::Seigaiha => {
            let g = water(&ground, p.side);
            let (o, rows) = (ground.clone(), rows.clone());
            Some(
                painter(move |b, w, _| {
                    paint_seigaiha(&o, b, g, 40., Strength::new(on_ground, &rows), w)
                })
                .into_any_element(),
            )
        }
        Kind::Contours => {
            let (g0, g1) = water(&ground, p.side);
            let line = contour_ink(&ground);
            let rows = rows.clone();
            Some(
                div()
                    .size_full()
                    .relative()
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(g0, 0.),
                        linear_color_stop(g1, 1.),
                    ))
                    // No depth numbers: behind the rows they sat where
                    // counts go, and read as counts (ux 0.29).
                    .child(painter(move |b, w, _| {
                        paint_contours(line, b, Strength::new(on_ground, &rows), w)
                    }))
                    .into_any_element(),
            )
        }
        Kind::Svg => Some(svg(&ground, on_ground, Slot::SidebarGround)),
        _ => None,
    };
    let top_el = match top.kind {
        Kind::Roots => Some(art(&top, on_top, paint_roots)),
        Kind::Svg => Some(svg(&top, on_top, Slot::SidebarTop)),
        _ => None,
    }
    .map(|el| {
        div()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(px(60.))
            .child(el)
    });
    let tex = match texture.kind {
        Kind::StoneSpeckle | Kind::LateriteSpeckle | Kind::SaltGrain | Kind::Woodgrain => {
            Some(layer().child(art(&texture, on_texture, paint_speckle)))
        }
        Kind::Svg => Some(layer().child(svg(&texture, on_texture, Slot::Texture))),
        // Soundings only in the editor's margins: on the sidebar they'd sit
        // among the titles.
        _ => None,
    };
    Some(
        layer()
            .overflow_hidden()
            .children(base.map(|b| layer().child(b)))
            .children(tex)
            .children(top_el)
            .into_any_element(),
    )
}

/// `texture` in the editor's left and right margins, `g` wide (never behind
/// the text).
fn texture_layer(o: &Ornament, p: Palette, g: f32) -> Option<AnyElement> {
    let o = o.clone();
    match o.kind {
        Kind::None => None,
        Kind::Soundings => {
            let c = col(&o, 0, p.muted, 0.6);
            let labels = ["7", "12", "19", "23", "31", "9", "15"];
            Some(
                layer()
                    .children(gutter_labels(g, c, &labels, true))
                    .children(gutter_labels(g, c, &labels, false))
                    .into_any_element(),
            )
        }
        Kind::StoneSpeckle | Kind::LateriteSpeckle | Kind::SaltGrain | Kind::Woodgrain => Some(
            layer()
                .child(painter(move |b, w, _| {
                    for m in gutters(b, g) {
                        w.with_content_mask(Some(ContentMask { bounds: m }), |w| {
                            paint_speckle(&o, m, Strength::FULL, w)
                        });
                    }
                }))
                .into_any_element(),
        ),
        Kind::Svg => {
            let c = svg_ink(&o, Slot::Texture, &p).color;
            Some(
                layer()
                    .child(painter(move |b, w, cx| {
                        for m in gutters(b, g) {
                            paint_svg_art(&o, m, c, w, cx);
                        }
                    }))
                    .into_any_element(),
            )
        }
        _ => None,
    }
}

/// Depth numbers down one margin of an editor.
fn gutter_labels(g: f32, color: Hsla, labels: &[&'static str], left: bool) -> Vec<AnyElement> {
    if g < 30. {
        return Vec::new();
    }
    let seed = if left { 0 } else { 50 };
    (0..6u32)
        .map(|i| {
            let x = 8. + noise(seed + i) * (g - 26.);
            let y = 60. + i as f32 * 110. + noise(seed + i + 20) * 40.;
            let el = div()
                .absolute()
                .top(px(y))
                .italic()
                .font_family("ETBembo")
                .ui_text(TextSize::CaptionLarge)
                .text_color(color)
                .child(labels[(i as usize + seed as usize) % labels.len()]);
            if left {
                el.left(px(x)).into_any_element()
            } else {
                el.right(px(x)).into_any_element()
            }
        })
        .collect()
}

/// The rects of the margins (both sides).
fn gutters(b: Bounds<Pixels>, g: f32) -> Vec<Bounds<Pixels>> {
    let (w, h) = wh(&b);
    let g = g.min(w / 2.).max(0.);
    if g < 1. {
        return Vec::new();
    }
    vec![rect(&b, 0., 0., g, h), rect(&b, w - g, 0., g, h)]
}

/// How high `scroll.edge`'s mist stands, in points.
const MIST: f32 = 70.;

/// The colour of `scroll.edge`'s mist at the foot of a pane that ends at
/// `bottom` (`None`: the theme has no mist). Over a list with more rows
/// below it says so, and goes as the last of them comes up. Under a short
/// list it is atmosphere, and goes as the last row comes down to it. Between
/// the two, where the last row would lie in it for good, there is none.
pub fn mist(t: &Theme, rows: &RowsEnd, bottom: Pixels) -> Option<Hsla> {
    let o = t.slot(Slot::ScrollEdge);
    if o.kind != Kind::Mist {
        return None;
    }
    let share = rows.get().map_or(1., |end| {
        let below = f32::from(end - bottom);
        // How far the last row ends past the pane, or short of the mist.
        (below.max(-below - MIST) / MIST).clamp(0., 1.)
    });
    Some(col(o, 0, t.palette.side, 0.55).opacity(share))
}

/// `scroll.edge`: a fade at the bottom of the posts list, where no row rests
/// in it ([`mist`]).
pub fn scroll_edge(t: &Theme, rows: RowsEnd) -> Option<AnyElement> {
    if t.slot(Slot::ScrollEdge).kind != Kind::Mist {
        return None;
    }
    let t = t.clone();
    Some(
        div()
            .absolute()
            .bottom_0()
            .left_0()
            .w_full()
            .h(px(MIST))
            .child(painter(move |b, w, _| {
                let Some(c) = mist(&t, &rows, b.bottom()).filter(|c| c.a > 0.) else {
                    return;
                };
                let fade = linear_gradient(
                    180.,
                    linear_color_stop(c.opacity(0.), 0.),
                    linear_color_stop(c, 1.),
                );
                w.paint_quad(fill(b, fade));
            }))
            .into_any_element(),
    )
}

/// Whether the theme draws the selected row of the list with the keys in a
/// shape and ground of its own. `inset` doesn't: it places the posts list's
/// rows, and leaves the plain look's grounds (the accent wash among them).
pub fn row_shaped(t: &Theme) -> bool {
    !matches!(t.slot(Slot::RowSelected).kind, Kind::None | Kind::Inset)
}

/// Whether rows are drawn as inset cells (then every row gets the same
/// inset, so titles line up).
pub fn row_inset(t: &Theme) -> bool {
    matches!(
        t.slot(Slot::RowSelected).kind,
        Kind::LitCell | Kind::Cushion | Kind::Outline | Kind::Inset | Kind::Lantern
    )
}

/// `row.selected`: style a list row (selected or not).
pub fn row(t: &Theme, d: Stateful<Div>, selected: bool) -> Stateful<Div> {
    let d = if row_inset(t) {
        d.px(px(8.))
    } else {
        d.px(px(14.))
    };
    if !selected {
        return d;
    }
    let d = match t.slot(Slot::RowSelected).kind {
        Kind::Inset => d.rounded(px(t.radius)),
        _ => d,
    };
    selected_surface(t, d, t.palette.side, t.palette.sel)
}

/// `row.selected` for a list on the page (the Reader's posts, the stream):
/// the theme's shape on [`Palette::page_sel`], so page text reads on it.
/// No padding: the caller's row keeps its own.
pub fn page_row<E: Styled>(t: &Theme, d: E, selected: bool) -> E {
    if !selected {
        return d;
    }
    selected_surface(t, d, t.palette.bg, t.palette.page_sel())
}

/// The selected row's shape and ground (`sel`), without its padding: the
/// sidebar's rows, the Reader's sources and the lists on the page share it.
/// `around` is the surface the row sits on.
pub fn selected_surface<E: Styled>(t: &Theme, d: E, around: Hsla, sel: Hsla) -> E {
    let o = t.slot(Slot::RowSelected);
    let p = Palette { sel, ..t.palette };
    let r = t.radius;
    match o.kind {
        Kind::LitCell => {
            let c0 = solid(o, 0, p.sel);
            let c1 = solid(o, 1, c0);
            d.bg(linear_gradient(
                180.,
                linear_color_stop(c0, 0.),
                linear_color_stop(c1, 1.),
            ))
            .rounded_tl(px(16.))
            .rounded_tr(px(16.))
            .rounded_bl(px(7.))
            .rounded_br(px(7.))
            .shadow(vec![
                BoxShadow {
                    color: c1.opacity(0.55),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(14.),
                    spread_radius: px(0.),
                    inset: false,
                },
                BoxShadow {
                    color: black().opacity(0.15),
                    offset: point(px(0.), px(-3.)),
                    blur_radius: px(0.),
                    spread_radius: px(0.),
                    inset: true,
                },
            ])
        }
        Kind::Cushion => d
            .bg(p.sel)
            .rounded_tl(px(14.))
            .rounded_tr(px(22.))
            .rounded_br(px(14.))
            .rounded_bl(px(18.))
            .shadow(vec![BoxShadow {
                color: solid(o, 0, p.accent),
                offset: point(px(0.), px(2.)),
                blur_radius: px(0.),
                spread_radius: px(0.),
                inset: false,
            }]),
        Kind::Outline => d
            .bg(p.sel)
            .rounded(px(r))
            .border_1()
            .border_color(solid(o, 0, p.line)),
        Kind::Lantern => d
            .bg(p.sel)
            .rounded(px(r))
            .border_1()
            .border_color(solid(o, 0, p.line))
            .shadow(vec![BoxShadow {
                color: solid(o, 1, p.accent).opacity(0.25),
                offset: point(px(0.), px(0.)),
                blur_radius: px(12.),
                spread_radius: px(0.),
                inset: false,
            }]),
        // An inset shadow, not a border: the row's own hairline (a list on
        // the page has one along its foot) keeps its colour.
        Kind::InsetBar => d.bg(p.sel).shadow(vec![BoxShadow {
            color: solid(o, 0, p.accent),
            offset: point(px(3.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: true,
        }]),
        _ => d.selected_over(&p, around, sel),
    }
}

/// Seat a row made by [`row`] in the list: inset cells get a margin (list
/// items fill the list's width, so the margin is a wrapper's padding).
pub fn row_wrap(t: &Theme, cell: Stateful<Div>) -> AnyElement {
    if row_inset(t) {
        div().px(px(6.)).py(px(1.)).child(cell).into_any_element()
    } else {
        cell.into_any_element()
    }
}

/// `editor.frame` `harbour-glow`: the sea around the editor and the glow.
pub fn harbour(t: &Theme) -> Option<(Hsla, Hsla)> {
    let o = t.slot(Slot::EditorFrame);
    (o.kind == Kind::HarbourGlow)
        .then(|| (solid(o, 0, t.palette.side), solid(o, 1, t.palette.accent)))
}

/// `editor.frame` (grid, rhumb lines, rose, your SVG) and `texture`, in the
/// editor's margins of width `gutter` only.
pub fn editor_margins(t: &Theme, gutter: f32) -> Option<AnyElement> {
    let frame = t.slot(Slot::EditorFrame).clone();
    let texture = t.slot(Slot::Texture).clone();
    let p = t.palette;
    let frame_el = match frame.kind {
        Kind::ShojiGrid | Kind::RhumbLines | Kind::CompassRose | Kind::Svg => {
            let c = col(&frame, 0, p.muted, 0.35);
            Some(
                layer()
                    .child(painter(move |b, w, cx| {
                        for (side, g) in gutters(b, gutter).into_iter().enumerate() {
                            w.with_content_mask(Some(ContentMask { bounds: g }), |w| {
                                match frame.kind {
                                    Kind::ShojiGrid => paint_shoji(&frame, b, w),
                                    Kind::RhumbLines => {
                                        let (bw, bh) = wh(&b);
                                        let r = (gutter / 2. - 6.).clamp(10., 34.);
                                        let c = if side == 0 {
                                            (gutter / 2., 150.)
                                        } else {
                                            (bw - gutter / 2., bh - 90.)
                                        };
                                        paint_rhumb(&frame, b, c, r, w)
                                    }
                                    Kind::CompassRose => {
                                        let (bw, bh) = wh(&b);
                                        paint_rose(&frame, b, (bw - gutter / 2., bh - 70.), 30., w)
                                    }
                                    _ => {
                                        let (bw, bh) = wh(&b);
                                        let s = (gutter - 16.).clamp(0., 160.);
                                        let r = rect(&b, bw - gutter + 8., bh - s - 16., s, s);
                                        paint_svg_art(&frame, r, c, w, cx);
                                    }
                                }
                            });
                        }
                    }))
                    .into_any_element(),
            )
        }
        _ => None,
    };
    let tex = texture_layer(&texture, p, gutter);
    if frame_el.is_none() && tex.is_none() {
        return None;
    }
    Some(layer().children(frame_el).children(tex).into_any_element())
}

/// `divider`: the band under the editor and between stream posts, and its
/// height (`None`: a plain hairline does the job).
pub fn divider(t: &Theme) -> Option<AnyElement> {
    let o = t.slot(Slot::Divider).clone();
    let p = t.palette;
    let (h, el): (AbsoluteLength, AnyElement) = match o.kind {
        Kind::None | Kind::Line => return None,
        Kind::Kintsugi => {
            let c = col(&o, 0, p.amber, 1.0);
            (
                px(10.).into(),
                painter(move |b, w, _| {
                    let (bw, _) = wh(&b);
                    stroke(w, 1.6, c, |pb| {
                        let mut x = 0.;
                        let mut i = 0u32;
                        pb.move_to(at(&b, 0., 5.));
                        while x < bw {
                            x += 12. + noise(i) * 30.;
                            pb.line_to(at(&b, x, 2. + noise(i + 300) * 6.));
                            i += 1;
                        }
                    });
                    // A few hairline branches off the main seam.
                    stroke(w, 0.8, c.opacity(0.7), |pb| {
                        let mut x = 60.;
                        let mut i = 0u32;
                        while x < bw {
                            pb.move_to(at(&b, x, 5.));
                            pb.line_to(at(&b, x + 6. + noise(i) * 8., 1. + noise(i + 7) * 2.));
                            x += 140. + noise(i + 11) * 120.;
                            i += 1;
                        }
                    });
                })
                .into_any_element(),
            )
        }
        Kind::Roots => {
            let c = col(&o, 0, p.line, 1.0);
            (
                px(12.).into(),
                painter(move |b, w, _| {
                    let (bw, _) = wh(&b);
                    stroke(w, 1., c, |pb| {
                        pb.move_to(at(&b, 0., 1.));
                        pb.line_to(at(&b, bw, 1.));
                        let mut x = 30.;
                        let mut i = 0u32;
                        while x < bw {
                            let d = 5. + noise(i) * 6.;
                            pb.move_to(at(&b, x, 1.));
                            pb.curve_to(
                                at(&b, x + 4. - noise(i + 3) * 8., 1. + d),
                                at(&b, x + 3., 1. + d * 0.5),
                            );
                            x += 50. + noise(i + 9) * 60.;
                            i += 1;
                        }
                    });
                })
                .into_any_element(),
            )
        }
        Kind::TideLine => {
            let c0 = col(&o, 0, p.line, 1.0);
            let c1 = col(&o, 1, c0.opacity(0.6), 1.0);
            (
                px(14.).into(),
                painter(move |b, w, _| {
                    let (bw, _) = wh(&b);
                    for (c, y, a, wd, seed) in [(c0, 6., 3., 1.2, 0u32), (c1, 10., 2., 1.0, 40)] {
                        stroke(w, wd, c, |pb| {
                            pb.move_to(at(&b, 0., y));
                            let mut x = 0.;
                            let mut i = seed;
                            while x < bw {
                                let seg = 40. + noise(i) * 30.;
                                pb.curve_to(
                                    at(&b, x + seg, y + (noise(i + 1) - 0.5) * a),
                                    at(&b, x + seg / 2., y + (noise(i + 2) - 0.5) * a * 2.),
                                );
                                x += seg;
                                i += 3;
                            }
                        });
                    }
                })
                .into_any_element(),
            )
        }
        Kind::Seigaiha => {
            let paper = p.editor;
            (
                px(18.).into(),
                painter(move |b, w, _| {
                    let o = Ornament {
                        opacity: Some(o.opacity.unwrap_or(0.9)),
                        ..o
                    };
                    let (bw, _) = wh(&b);
                    let line = col(&o, 0, p.ink, 0.9);
                    let r = 12.;
                    // The back row first, then the front row over it.
                    for (y, off) in [(11., r), (18., 0.)] {
                        let xs: Vec<f32> = (0..)
                            .map(|k| off + k as f32 * 2. * r)
                            .take_while(|x| *x < bw + r)
                            .collect();
                        fill_path(w, paper, |pb| {
                            for &x in &xs {
                                pb.move_to(at(&b, x - r, y));
                                pb.arc_to(
                                    point(px(r), px(r)),
                                    px(0.),
                                    false,
                                    true,
                                    at(&b, x + r, y),
                                );
                                pb.close();
                            }
                        });
                        stroke(w, 1., line, |pb| {
                            for &x in &xs {
                                for rr in [r - 0.5, r * 0.66, r * 0.33] {
                                    pb.move_to(at(&b, x - rr, y));
                                    pb.arc_to(
                                        point(px(rr), px(rr)),
                                        px(0.),
                                        false,
                                        true,
                                        at(&b, x + rr, y),
                                    );
                                }
                            }
                        });
                    }
                })
                .into_any_element(),
            )
        }
        Kind::Sashiko => {
            let c = col(&o, 0, p.ink, 0.8);
            (
                px(6.).into(),
                painter(move |b, w, _| {
                    let (bw, _) = wh(&b);
                    let mut pb = PathBuilder::stroke(px(1.5)).dash_array(&[px(6.), px(4.)]);
                    pb.move_to(at(&b, 0., 3.));
                    pb.line_to(at(&b, bw, 3.));
                    if let Ok(path) = pb.build() {
                        w.paint_path(path, c);
                    }
                })
                .into_any_element(),
            )
        }
        Kind::Horizon => {
            let c = solid(&o, 0, p.muted);
            (
                px(1.).into(),
                div()
                    .size_full()
                    .flex()
                    .child(div().flex_1().bg(linear_gradient(
                        90.,
                        linear_color_stop(c.opacity(0.), 0.),
                        linear_color_stop(c, 1.),
                    )))
                    .child(div().flex_1().bg(linear_gradient(
                        90.,
                        linear_color_stop(c, 0.),
                        linear_color_stop(c.opacity(0.), 1.),
                    )))
                    .into_any_element(),
            )
        }
        Kind::GlyphDivider => {
            let c = col(&o, 0, p.muted, 0.8);
            let g = o.text.clone().unwrap_or_else(|| "≈".into());
            // A line of text, so it grows with the text as the drawn ones
            // don't.
            (
                len(16.).into(),
                div()
                    .size_full()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .font_family("Menlo")
                    .ui_text(TextSize::Callout)
                    .line_height(len(16.))
                    .text_color(c)
                    .child(g.repeat(400 / g.chars().count().max(1)))
                    .into_any_element(),
            )
        }
        Kind::Svg => {
            let c = col(&o, 0, p.muted, 0.6);
            (
                px(16.).into(),
                painter(move |b, w, cx| paint_svg_art(&o, b, c, w, cx)).into_any_element(),
            )
        }
        _ => return None,
    };
    Some(
        div()
            .flex_none()
            .w_full()
            .h(h)
            .overflow_hidden()
            .child(el)
            .into_any_element(),
    )
}

/// What the status ornaments can show.
pub struct StatusData {
    /// Posts written per day, oldest first (the tide and block sparklines).
    pub activity: Vec<u32>,
}

/// The block sparkline's tooltip.
pub const BLOCK_SPARKLINE_TIP: &str = "Your posts, last 14 days · today on the right";

/// `block-sparkline`: a day per character, oldest first, `▁`…`█` scaled to
/// the busiest day and `·` for a day with none.
pub fn block_strip(values: &[u32]) -> String {
    const BLOCKS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let max = values.iter().copied().max().unwrap_or(0).max(1);
    values
        .iter()
        .map(|&v| match v {
            0 => '·',
            v => BLOCKS[((v * 8).div_ceil(max) as usize).clamp(1, 8) - 1],
        })
        .collect()
}

/// `status.ornament`.
pub fn status(t: &Theme, data: StatusData, chrome_font: &'static str) -> Option<AnyElement> {
    let o = t.slot(Slot::StatusOrnament).clone();
    let p = t.palette;
    match o.kind {
        Kind::TideSparkline => {
            let line = col(&o, 0, p.accent, 1.0);
            let buoy = solid(&o, 1, p.bg);
            let described = crate::ax_marks::activity(&data.activity);
            let values = data.activity;
            Some(
                // --- a11y images --- a chart: said in words (HIG 01:A8).
                crate::a11y::image("status.activity", described)
                    .debug_selector(|| "tide-sparkline".into())
                    .w(px(120.))
                    .h(px(14.))
                    .flex_none()
                    .child(painter(move |b, w, _| {
                        let (bw, bh) = wh(&b);
                        let max = values.iter().copied().max().unwrap_or(0).max(1) as f32;
                        let n = values.len().max(2);
                        let pts: Vec<(f32, f32)> = (0..n)
                            .map(|i| {
                                let v = values.get(i).copied().unwrap_or(0) as f32 / max;
                                let x = 2. + (bw - 4.) * i as f32 / (n - 1) as f32;
                                (x, bh - 2. - v * (bh - 4.))
                            })
                            .collect();
                        stroke(w, 1.2, line, |pb| {
                            pb.move_to(at(&b, pts[0].0, pts[0].1));
                            for win in pts.windows(2) {
                                let (a, c) = (win[0], win[1]);
                                let mid = ((a.0 + c.0) / 2., (a.1 + c.1) / 2.);
                                pb.curve_to(at(&b, mid.0, mid.1), at(&b, a.0, a.1));
                            }
                            let last = pts[pts.len() - 1];
                            pb.line_to(at(&b, last.0, last.1));
                        });
                        let last = pts[pts.len() - 1];
                        dot(w, &b, last.0, last.1, 2., buoy);
                    }))
                    .into_any_element(),
            )
        }
        Kind::BlockSparkline => {
            let c = solid(&o, 0, p.accent);
            Some(
                // --- a11y images --- a chart: said in words (HIG 01:A8).
                crate::a11y::image("status.activity", crate::ax_marks::activity(&data.activity))
                    .debug_selector(|| "block-sparkline".into())
                    .font_family(chrome_font)
                    .text_color(c)
                    .child(block_strip(&data.activity))
                    .tooltip(|_, cx| {
                        cx.new(|_| crate::app::reading::Tip(BLOCK_SPARKLINE_TIP.into()))
                            .into()
                    })
                    .into_any_element(),
            )
        }
        _ => None,
    }
}

/// `marker.pinned` / `marker.new`: the mark in a list row. `None` from a
/// `none` slot; the caller draws its default when the slot is unset.
pub fn marker(t: &Theme, slot: Slot, color: Hsla, chrome_font: &'static str) -> Option<AnyElement> {
    let o = t.slot(slot);
    match o.kind {
        Kind::Glyph => Some(
            div()
                .font_family(chrome_font)
                .text_color(solid(o, 0, color))
                .child(o.text.clone().unwrap_or_default())
                .into_any_element(),
        ),
        Kind::Dot => Some(
            div()
                .size(px(6.))
                .rounded_full()
                .bg(solid(o, 0, color))
                .into_any_element(),
        ),
        _ => None,
    }
}

/// `empty.art`: a small picture above an empty list's message (on the
/// sidebar).
pub fn empty_art(t: &Theme) -> Option<AnyElement> {
    empty_art_on(t, t.palette.side)
}

/// `empty.art` on `ground` (the page, for the reading side's empty states):
/// waves are drawn on it rather than on a tile of the sidebar.
pub fn empty_art_on(t: &Theme, ground: Hsla) -> Option<AnyElement> {
    let o = t.slot(Slot::EmptyArt).clone();
    let p = t.palette;
    let s = 72.;
    let el: AnyElement = match o.kind {
        Kind::None => return None,
        Kind::Glyph => div()
            .ui_text(TextSize::Display40)
            .font_family("Menlo")
            .text_color(solid(&o, 0, p.side_accent))
            .child(o.text.clone().unwrap_or_default())
            .into_any_element(),
        Kind::LitCell => {
            let (c0, c1) = (solid(&o, 0, p.sel), solid(&o, 1, p.accent));
            let soil = p.side_muted.opacity(0.5);
            painter(move |b, w, _| {
                // A room dug into the soil: an arch with the lamp on.
                fill_path(w, c1.opacity(0.35), |pb| arch(pb, &b, 6., 10., 60., 54.));
                fill_path(w, c0, |pb| arch(pb, &b, 12., 18., 48., 42.));
                stroke(w, 1., soil, |pb| {
                    pb.move_to(at(&b, 0., 66.));
                    pb.line_to(at(&b, 72., 66.));
                });
                dot(w, &b, 36., 40., 4., c1);
            })
            .into_any_element()
        }
        Kind::CompassRose => {
            painter(move |b, w, _| paint_rose(&o, b, (36., 36.), 28., w)).into_any_element()
        }
        Kind::Moss => painter(move |b, w, _| {
            let c = col(&o, 0, p.green, 0.6);
            for (x, y, r) in [(22., 46., 16.), (44., 40., 20.), (34., 54., 12.)] {
                dot(w, &b, x, y, r, c.opacity(0.5));
                dot(w, &b, x, y, r * 0.7, c.opacity(0.7));
            }
        })
        .into_any_element(),
        Kind::Seigaiha => {
            let paper = ground;
            painter(move |b, w, _| {
                paint_seigaiha(
                    &Ornament {
                        opacity: Some(o.opacity.unwrap_or(0.8)),
                        ..o
                    },
                    b,
                    (paper, paper),
                    24.,
                    Strength::FULL,
                    w,
                )
            })
            .into_any_element()
        }
        Kind::Lattice => painter(move |b, w, _| {
            paint_lattice(
                &Ornament {
                    opacity: Some(o.opacity.unwrap_or(0.6)),
                    ..o
                },
                b,
                Strength::FULL,
                w,
            )
        })
        .into_any_element(),
        Kind::Contours => {
            let line = contour_ink(&o);
            painter(move |b, w, _| paint_contours(line, b, Strength::FULL, w)).into_any_element()
        }
        Kind::Svg => {
            let c = col(&o, 0, p.side_muted, 0.8);
            painter(move |b, w, cx| paint_svg_art(&o, b, c, w, cx)).into_any_element()
        }
        _ => return None,
    };
    Some(
        div()
            .id("empty-art")
            .size(px(s))
            .overflow_hidden()
            .rounded(px(t.radius))
            .flex()
            .items_center()
            .justify_center()
            .child(el)
            .into_any_element(),
    )
}

/// An arch (rounded top, flat bottom) at `(x, y)` of `w × h`.
fn arch(pb: &mut PathBuilder, b: &Bounds<Pixels>, x: f32, y: f32, w: f32, h: f32) {
    let r = w / 2.;
    pb.move_to(at(b, x, y + h));
    pb.line_to(at(b, x, y + r));
    pb.arc_to(
        point(px(r), px(r)),
        px(0.),
        false,
        true,
        at(b, x + w, y + r),
    );
    pb.line_to(at(b, x + w, y + h));
    pb.close();
}

/// `quote.frame`: frame a stream quote box. `none` keeps the classic box.
pub fn quote_frame(t: &Theme, d: Stateful<Div>) -> AnyElement {
    let o = t.slot(Slot::QuoteFrame);
    let p = t.palette;
    let rule = solid(o, 0, p.quote_rule);
    let d = d.px(px(12.)).py(px(8.));
    match o.kind {
        Kind::None => d
            .rounded(px(6.))
            .bg(p.muted.opacity(0.09))
            .border_l_2()
            .border_color(p.muted.opacity(0.5))
            .into_any_element(),
        Kind::Rule => d
            .rounded(px(t.radius.min(6.)))
            .bg(p.quote_bg)
            .border_l_2()
            .border_color(rule)
            .into_any_element(),
        Kind::Arch => d
            .bg(p.quote_bg)
            .rounded_tl(px(14.))
            .rounded_tr(px(14.))
            .rounded_bl(px(6.))
            .rounded_br(px(6.))
            .border_1()
            .border_color(rule)
            .into_any_element(),
        Kind::Cushion => d
            .bg(p.quote_bg)
            .rounded_tl(px(22.))
            .rounded_tr(px(12.))
            .rounded_br(px(18.))
            .rounded_bl(px(10.))
            .border_2()
            .border_color(rule)
            .shadow(vec![BoxShadow {
                color: rule.opacity(0.35),
                offset: point(px(0.), px(4.)),
                blur_radius: px(10.),
                spread_radius: px(-4.),
                inset: true,
            }])
            .into_any_element(),
        Kind::Outline => d
            .bg(p.quote_bg)
            .rounded(px(t.radius))
            .border_1()
            .border_color(rule)
            .into_any_element(),
        Kind::InsetBar => d
            .bg(p.quote_bg)
            .border_l(px(3.))
            .border_color(rule)
            .into_any_element(),
        Kind::Buoy => d
            .bg(p.quote_bg)
            .rounded(px(1.))
            .border_t_2()
            .border_color(rule)
            .shadow(vec![
                BoxShadow {
                    color: p.line,
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(1.),
                    inset: false,
                },
                BoxShadow {
                    color: p.line.opacity(0.6),
                    offset: point(px(2.), px(2.)),
                    blur_radius: px(0.),
                    spread_radius: px(1.),
                    inset: false,
                },
            ])
            .into_any_element(),
        Kind::DoubleRule => div()
            .p(px(3.))
            .border_1()
            .border_color(rule)
            .child(d.bg(p.quote_bg).border_1().border_color(rule))
            .into_any_element(),
        Kind::Sashiko => div()
            .p(px(3.))
            .rounded(px(3.))
            .bg(p.quote_bg)
            .child(d.border_1().border_dashed().border_color(rule))
            .into_any_element(),
        Kind::BoxCorners => {
            let corner = |g: &'static str| {
                div()
                    .absolute()
                    .font_family("Menlo")
                    .ui_text(TextSize::Callout)
                    .line_height(len(12.))
                    .text_color(rule)
                    .child(g)
            };
            div()
                .relative()
                .child(
                    d.bg(p.quote_bg)
                        .rounded(px(2.))
                        .border_1()
                        .border_color(p.quote_rule),
                )
                .child(corner("╔").top(px(-6.)).left(px(-4.)))
                .child(corner("╝").bottom(px(-6.)).right(px(-4.)))
                .into_any_element()
        }
        _ => d
            .rounded(px(6.))
            .bg(p.quote_bg)
            .border_l_2()
            .border_color(rule)
            .into_any_element(),
    }
}

/// Apply a theme border style (`solid`, `dashed`, `double`, `none`). A
/// `double` border is the inner rule here; its outer rule is a ring of
/// shadows ([`border_rings`]) that the caller puts in its `shadow` list
/// (GPUI keeps one list, and sheets and toasts have a drop shadow too).
pub fn border<E: Styled>(e: E, style: Border, color: Hsla) -> E {
    match style {
        Border::None => e,
        Border::Solid | Border::Double => e.border_1().border_color(color),
        Border::Dashed => e.border_1().border_dashed().border_color(color),
    }
}

/// The shadows a border style adds outside the element: for `double`, a
/// second thin rule 2px out, the gap in `ground` (a chart's double rule).
/// Painted in order, so put the drop shadow first and these after it.
pub fn border_rings(style: Border, color: Hsla, ground: Hsla) -> Vec<BoxShadow> {
    if style != Border::Double {
        return Vec::new();
    }
    let ring = |spread: f32, color: Hsla| BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(spread),
        inset: false,
    };
    vec![ring(3., color), ring(2., ground)]
}

/// [`border`] with its rings and a drop shadow: the whole edge of a sheet
/// or a toast on `ground`.
pub fn border_with_shadow<E: Styled>(
    e: E,
    style: Border,
    color: Hsla,
    ground: Hsla,
    drop: Option<BoxShadow>,
) -> E {
    let mut shadows: Vec<BoxShadow> = drop.into_iter().collect();
    shadows.extend(border_rings(style, color, ground));
    border(e, style, color).shadow(shadows)
}

/// A hairline that stands out at least 1.5:1 from `ground`: toward black
/// on a light ground, toward white on a dark one.
pub fn edge_on(ground: Hsla) -> Hsla {
    let toward =
        if crate::theme::contrast(ground, black()) > crate::theme::contrast(ground, white()) {
            black()
        } else {
            white()
        };
    let mut k = 0.15;
    let mut c = crate::theme::mix(ground, toward, k);
    while crate::theme::contrast(c, ground) < 1.5 && k < 1.0 {
        k += 0.05;
        c = crate::theme::mix(ground, toward, k);
    }
    c
}

/// A small swatch of a theme for Settings (five colour chips in a row) on
/// `ground`, the sheet it sits on: its edge reads there, dark or light.
pub fn swatch_on(t: &Theme, ground: Hsla) -> AnyElement {
    div()
        .flex()
        .rounded(px(3.))
        .overflow_hidden()
        .border_1()
        .border_color(edge_on(ground))
        .children(
            t.swatch()
                .into_iter()
                .map(|c| div().w(px(7.)).h(px(12.)).bg(c)),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{
        divider, editor_margins, gutters, harbour, noise, row_inset, sidebar_ground, titlebar_band,
    };
    use crate::under_rows::RowsEnd;
    use gpui_kit::{Bounds, point, px, size};

    #[test]
    fn noise_is_stable_and_in_range() {
        for i in 0..1000 {
            let n = noise(i);
            assert!((0.0..1.0).contains(&n));
            assert_eq!(n, noise(i));
        }
        assert_ne!(noise(1), noise(2));
    }

    #[test]
    fn plain_themes_have_no_ornaments() {
        let t = crate::theme::builtins();
        for id in ["light", "dark", "mac-light", "mac-dark"] {
            let th = t.get(id);
            assert!(titlebar_band(&th).is_none());
            assert!(sidebar_ground(&th, RowsEnd::probe().0).is_none());
            assert!(divider(&th).is_none());
            assert!(editor_margins(&th, 100.).is_none());
            assert!(harbour(&th).is_none());
            assert_eq!(row_inset(&th), id.starts_with("mac-"));
            assert!(!super::row_shaped(&th));
        }
        assert!(harbour(&t.get("konkan")).is_some());
        assert!(row_inset(&t.get("cutaway")) && super::row_shaped(&t.get("cutaway")));
        assert!(divider(&t.get("kumiko")).is_some());
    }

    #[test]
    fn a_double_border_is_two_thin_rules_with_a_gap() {
        use blyg_core::config::theme::Border;
        let (line, ground) = (gpui_kit::black(), gpui_kit::white());
        let rings = super::border_rings(Border::Double, line, ground);
        assert_eq!(rings.len(), 2);
        // The outer rule, then the gap painted over its inner part.
        assert_eq!((rings[0].spread_radius, rings[0].color), (px(3.), line));
        assert_eq!((rings[1].spread_radius, rings[1].color), (px(2.), ground));
        assert!(super::border_rings(Border::Solid, line, ground).is_empty());
    }

    #[test]
    fn margins_split_into_two_gutters() {
        let b = Bounds {
            origin: point(px(10.), px(0.)),
            size: size(px(800.), px(600.)),
        };
        let g = gutters(b, 120.);
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].origin.x, px(10.));
        assert_eq!(g[1].origin.x, px(690.));
        assert_eq!(g[1].size.width, px(120.));
        assert!(gutters(b, 0.).is_empty(), "no margin: nothing drawn");
    }

    /// Fortress's status strip: a character a day, scaled to the busiest.
    #[test]
    fn the_block_sparkline_draws_a_character_a_day() {
        use super::block_strip;
        assert_eq!(block_strip(&[0, 1, 2, 4, 8]), "·▁▂▄█");
        assert_eq!(block_strip(&[3, 0, 3]), "█·█");
        assert_eq!(block_strip(&[1, 7]), "▂█", "the least day still shows");
        assert_eq!(block_strip(&[0; 14]).chars().count(), 14);
        assert_eq!(block_strip(&[]), "");
    }
}
