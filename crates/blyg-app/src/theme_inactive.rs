//! HIG 03:M-G: how a window looks while it isn't the one in front.
//!
//! The HIG's *windows* page gives inactive windows a subdued look, so they
//! read as further away than the key window; its *color* page names the
//! "unemphasized" colours a non-key window draws its selected content and
//! selected text in. [`Palette::unemphasized`] is that look for a theme:
//!
//! - the selected row goes quiet: `sel` is drawn toward the sidebar it sits
//!   on and greyed, its lightness kept;
//! - the sidebar's accent marks (`side_accent`, and the focus wash made from
//!   it) and the editor's text selection are greyed the same way;
//! - the title-bar ink is muted, as far as the title bar's buttons allow.
//!
//! Links keep their colour: the *color* page unemphasizes selection, not
//! links, and grey links are hard to find in a window someone reads beside
//! the active one.
//!
//! Greying keeps a colour's luminance (it is done in linear light), so a
//! greyed colour has the contrast it had with everything; the selected row
//! moves only as far as no selection ground ends further from its surface
//! (the row on the sidebar, a selected row on the page, a menu's chosen
//! row, the title bar's active button) and text on it still reads. A
//! translucent `sel` keeps its alpha. Every text pair that reads in a
//! theme's own palette reads in its quiet one, so a theme of the user's own
//! keeps the secondary-text floor `Palette::with_readable_muted` gave it
//! (running that again on the quiet palette moved the sidebar's muted text
//! for the new wash and off its hover). The contrast oracle
//! (`hig_visual_tests/contrast_tests.rs`) holds every built-in's quiet
//! palette to every pair.
//!
//! The theme for a frame is picked by `theme::resolve`, told whether the
//! window draws as the one in front ([`active`]): the main window in
//! `app/chrome.rs` (`MainView::frame_theme`, on opening and on every change
//! of activation), About and the capture panel in their own render (GPUI
//! redraws a window whose activation changed). What isn't covered: a
//! theme's `row.selected` ornament keeps the colours its file names (part
//! of the theme's look; it draws on the quiet `sel`), and the WebViews
//! (reader, browser) keep the active colours. THEMES.md says both.

use gpui_kit::{Hsla, Rgba, Window};

use crate::theme::{IC_EDGE, Palette, Theme, contrast, mix};
use crate::theme_ext::{TEXT, readable};

/// How much of its colour a sidebar accent keeps.
const ACCENT_SATURATION: f32 = 0.3;
/// How much of its colour the selected row (and selected text) keeps.
const SEL_SATURATION: f32 = 0.25;
/// How far `sel` is drawn toward the sidebar, at most.
const SEL_TOWARD_SIDE: f32 = 0.5;
/// How far the title-bar ink is drawn toward the bar, at most, before it is
/// made to read again.
const BAR_INK_TOWARD_BAR: f32 = 0.35;
/// The least a quiet ground stands apart from its surface (or what the
/// theme's own did, when that was less): the selected row on the sidebar,
/// the selected ground on the page (the oracle's 1.03, with room) and the
/// title bar's active button (the oracle's 1.1).
const SEL_APART: f32 = 1.08;
const PAGE_SEL_APART: f32 = 1.04;
const BAR_APART: f32 = 1.1;
/// Rounding room when a quiet ground is compared with the theme's own.
const SAME: f32 = 0.005;
/// How much further a colour may end from its surface behind than in front
/// under Increase Contrast, which moves colours in steps.
const LOUDER: f32 = 0.01;
/// How much of its colour the front look's selected row keeps when
/// [`quiet_increased`] falls back on it, step by step; then all of it.
const FRONT_SATURATION: [f32; 2] = [0.3, 0.6];
/// The steps in which its sidebar accent and title ink go to the front's.
const NEARER_STEPS: usize = 8;
/// The oracle's least for the page's selected ground and the title bar's
/// active button.
const PAGE_SEL_FLOOR: f32 = 1.03;
const BAR_FLOOR: f32 = BAR_APART;

/// sRGB to linear light, as `theme::contrast` reads it.
fn linear(v: f32) -> f32 {
    if v <= 0.03928 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear light back to sRGB (the inverse of [`linear`]).
fn encoded(l: f32) -> f32 {
    let v = if l <= 0.03928 / 12.92 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    v.clamp(0., 1.)
}

/// `c` with `keep` of its colour, its luminance (and so its contrast with
/// everything) and its alpha kept: each channel is drawn toward the grey of
/// the same luminance in linear light.
fn grey(c: Hsla, keep: f32) -> Hsla {
    let rgb = c.to_rgb();
    let (r, g, b) = (linear(rgb.r), linear(rgb.g), linear(rgb.b));
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let toward = |l: f32| encoded(y + (l - y) * keep);
    Rgba {
        r: toward(r),
        g: toward(g),
        b: toward(b),
        a: rgb.a,
    }
    .into()
}

/// `a` drawn `t` of the way to `b` in colour, keeping `a`'s alpha (a
/// translucent `sel` stays as translucent, so it never gets louder).
fn toward(a: Hsla, b: Hsla, t: f32) -> Hsla {
    mix(a, Hsla { a: a.a, ..b }, t)
}

/// `c` laid over the opaque `ground`.
fn over(c: Hsla, ground: Hsla) -> Hsla {
    mix(ground, Hsla { a: 1.0, ..c }, c.a)
}

/// The first of `most`, `most − 0.05`, … down to `least` that `try_at`
/// takes.
fn quietest<T>(most: f32, least: f32, mut try_at: impl FnMut(f32) -> Option<T>) -> Option<T> {
    let (hi, lo) = ((most / 0.05).round() as u32, (least / 0.05).round() as u32);
    (lo..=hi).rev().find_map(|i| try_at(i as f32 * 0.05))
}

impl Palette {
    /// This palette as an inactive window draws it (HIG *color*, *windows*):
    /// the selection unemphasized, the sidebar's accent desaturated, the
    /// title-bar ink muted, links and every text pair as they were.
    pub fn unemphasized(&self) -> Palette {
        let mut p = self.quiet_selection();
        p.bar_ink = quietest(BAR_INK_TOWARD_BAR, 0.05, |t| self.title_ink_step(&p, t))
            .unwrap_or(self.bar_ink);
        p.side_accent = self.quiet_side_accent(&p);
        p.behind = true;
        p
    }

    /// The selected row quieted: drawn toward the sidebar and greyed, as
    /// far as every selection ground stays no further from its surface and
    /// text on it still reads (greyed alone, it always does, up to
    /// rounding), its text made to read on it. The
    /// editor's text selection greyed too.
    fn quiet_selection(&self) -> Palette {
        let mut p = *self;
        p.sel = quietest(SEL_TOWARD_SIDE, 0., |t| {
            let mut c = *self;
            c.sel = grey(toward(self.sel, self.side, t), SEL_SATURATION);
            let fits = c.settles(self) && c.page_rows_read(self) && c.bar_buttons_read();
            (fits && c.row_accent_reads(self)).then_some(c.sel)
        })
        .unwrap_or(self.sel);
        let row = over(p.sel, self.side);
        // Its text: the theme's own where it reads, else the sidebar's, else
        // the theme's own made to read.
        let on_row = |own: Hsla, side: Hsla| {
            if contrast(own, row) >= TEXT {
                own
            } else if contrast(side, row) >= TEXT {
                side
            } else {
                readable(own, row, TEXT)
            }
        };
        (p.sel_ink, p.sel_muted) = (
            on_row(self.sel_ink, self.side_ink),
            on_row(self.sel_muted, self.side_muted),
        );
        p.text_selection = grey(self.text_selection, SEL_SATURATION);
        p
    }

    /// The sidebar's accent greyed, its lightness kept; and where the
    /// focused row's wash (an sRGB mix of it, which doesn't keep lightness)
    /// would end further from the sidebar, drawn a little toward the
    /// sidebar, or greyed a little less; always as long as it still reads
    /// where it did as text (on the sidebar, and on the selected row when
    /// that takes the sidebar's accent) and the sidebar's text still reads
    /// on the wash where it did.
    fn quiet_side_accent(&self, p: &Palette) -> Hsla {
        let reads = |c: &Palette, a: Hsla| {
            let row = over(c.sel, c.side);
            let own_row = over(self.sel, self.side);
            let held = |now: f32, was: f32| now >= TEXT || (was < TEXT && now + SAME >= was);
            // The focused row's text on its wash.
            let side = c.on_side();
            let own_side = self.on_side();
            let on_wash = |p: &Palette, t: Hsla| contrast(t, over(p.focus_wash(), p.bg));
            held(contrast(a, c.side), contrast(self.side_accent, self.side))
                && held(on_wash(&side, side.ink), on_wash(&own_side, own_side.ink))
                && held(
                    on_wash(&side, side.muted),
                    on_wash(&own_side, own_side.muted),
                )
                && held(
                    contrast(c.on_sel().accent, row),
                    contrast(self.on_sel().accent, own_row),
                )
        };
        let was = self.focus_contrast();
        (0..=14)
            .flat_map(|k| (0..=5).map(move |n| (k, n)))
            .map(|(k, n)| {
                let greyed = grey(self.side_accent, ACCENT_SATURATION + k as f32 * 0.05);
                mix(
                    greyed,
                    Hsla {
                        a: greyed.a,
                        ..self.side
                    },
                    n as f32 * 0.03,
                )
            })
            .find(|a| {
                let c = Palette {
                    side_accent: *a,
                    ..*p
                };
                c.focus_contrast() <= was + SAME && reads(&c, *a)
            })
            .unwrap_or(self.side_accent)
    }

    /// The selected row's accent (the page's, or the sidebar's where the
    /// page's doesn't stand out on it) reads on the quiet row where it read
    /// on the theme's own.
    fn row_accent_reads(&self, own: &Palette) -> bool {
        let now = contrast(self.on_sel().accent, over(self.sel, self.side));
        let was = contrast(own.on_sel().accent, over(own.sel, own.side));
        now >= TEXT || (was < TEXT && now + SAME >= was)
    }

    /// The title-bar ink drawn `t` of the way toward the bar, on `p` (this
    /// palette part-quieted), if the bar still works with it.
    fn title_ink_step(&self, p: &Palette, t: f32) -> Option<Hsla> {
        let mut c = *p;
        c.bar_ink = readable(mix(self.bar_ink, self.bar, t), self.bar, TEXT);
        // `readable` moves in steps, and can end past the theme's own.
        let louder = contrast(c.bar_ink, self.bar) > contrast(self.bar_ink, self.bar) + SAME;
        (!louder && c.settles(self) && c.bar_buttons_read()).then_some(c.bar_ink)
    }

    /// The title-bar ink drawn `t` of the way toward the bar in this
    /// palette's quiet version, or `None` when the bar refuses that step.
    #[cfg(test)]
    pub(crate) fn title_ink_at(&self, t: f32) -> Option<Hsla> {
        self.title_ink_step(&self.quiet_selection(), t)
    }

    /// How far each ground `sel` gives stands from its surface: the selected
    /// row on the sidebar, a selected row on the page, a menu's chosen row
    /// and the title bar's active button.
    fn sel_contrasts(&self) -> [f32; 4] {
        let raised = self.raised();
        [
            contrast(over(self.sel, self.side), self.side),
            contrast(over(self.page_sel(), self.bg), self.bg),
            contrast(over(self.pick(), raised), raised),
            contrast(self.bar_active(), self.bar),
        ]
    }

    /// How far the sidebar's focused row stands from the sidebar.
    fn focus_contrast(&self) -> f32 {
        contrast(over(self.on_side().focus_wash(), self.side), self.side)
    }

    /// Every selection ground ends no further from its surface than in the
    /// theme's own palette (`own`), and still stands apart from it as well as
    /// that did, up to the oracle's minimums.
    fn settles(&self, own: &Palette) -> bool {
        // For each of `sel_contrasts`: the apartness wanted, the oracle's
        // floor for it.
        let wanted = [
            (SEL_APART, 1.0),
            (PAGE_SEL_APART, PAGE_SEL_FLOOR),
            (1.0, 1.0),
            (BAR_APART, BAR_FLOOR),
        ];
        let grounds = self.sel_contrasts().into_iter().zip(own.sel_contrasts());
        grounds.zip(wanted).all(|((now, was), (min, floor))| {
            // No further than it was; apart by the minimum, or (where the
            // theme's own was under it) by what it was, never crossing the
            // oracle's floor the theme's own met.
            let kept = now + SAME >= was && (now >= floor || was < floor);
            now <= was + SAME && (now >= min || kept)
        })
    }

    /// Page text (body, secondary, links and the status colours through
    /// their helpers) reads on the grounds `sel` gives the page where it read
    /// on the theme's own: a selected row, a menu's chosen row and a
    /// toggle's trough; and on the page, a panel and a hovered row, which
    /// `sel` doesn't change but the status colours, made to read on it too,
    /// can come out differently for.
    fn page_rows_read(&self, own: &Palette) -> bool {
        let grounds = |p: &Palette| {
            [
                over(p.page_sel(), p.bg),
                over(p.pick(), p.raised()),
                over(p.well(), p.bg),
                p.bg,
                over(p.panel(), p.bg),
                over(p.hover(), p.bg),
            ]
        };
        let texts = |p: &Palette| {
            [
                p.ink,
                p.muted,
                p.accent,
                p.over_text(),
                p.warn_text(),
                p.amber_text(),
                p.green_text(),
            ]
        };
        let (now_texts, was_texts) = (texts(self), texts(own));
        let min = self.text_min();
        grounds(self)
            .iter()
            .zip(grounds(own))
            .all(|(g_now, g_was)| {
                now_texts.iter().zip(was_texts).all(|(t_now, t_was)| {
                    let (now, was) = (contrast(*t_now, *g_now), contrast(t_was, g_was));
                    now >= min || (was < min && now + SAME >= was)
                })
            })
    }

    /// Under Increase Contrast, what `sel` gives the page and the title bar
    /// still meets what the look in front (`front`) meets there: text on the
    /// selected, chosen and recessed grounds and on the bar's active button,
    /// those grounds' least apartness, and the bar's separator.
    fn keeps_increased(&self, front: &Palette) -> bool {
        let floors = |p: &Palette| {
            let [_, page, _, bar] = p.sel_contrasts();
            let (inks, g) = (p.on_bar(), p.bar_active());
            [
                (page, PAGE_SEL_FLOOR),
                (bar, BAR_FLOOR),
                (contrast(inks.ink, g), p.text_min()),
                (contrast(p.bar_ink, g), p.text_min()),
                (contrast(over(inks.line, p.bar), p.bar), IC_EDGE),
            ]
        };
        let mut both = floors(self).into_iter().zip(floors(front));
        self.page_rows_read(front) && both.all(|((now, min), (was, _))| now >= min || was < min)
    }

    /// The title bar's active button's ground, laid over the bar.
    fn bar_active(&self) -> Hsla {
        over(self.on_bar().sel, self.bar)
    }

    /// The title bar's ink and the blyg switcher read on its active ground,
    /// where they did (a quiet `sel` can become that ground).
    fn bar_buttons_read(&self) -> bool {
        let g = self.bar_active();
        contrast(self.on_bar().ink, g) >= TEXT && contrast(self.bar_ink, g) >= TEXT
    }
}

/// `theme` as an inactive window draws it: its palette
/// [unemphasized](Palette::unemphasized), so the ornaments that read the
/// theme's palette go quiet with the rest. `Themes` builds it once per
/// theme, and once more increased after (`Theme::increased`) for an inactive
/// window under Increase Contrast.
pub fn quiet(theme: &Theme) -> Theme {
    let mut quiet = theme.clone();
    quiet.palette = theme.palette.unemphasized();
    quiet
}

/// `quiet` (a theme's [`quiet`] look) for an inactive window under Increase
/// Contrast, where the theme draws as `front` when it isn't behind.
///
/// Links keep the colour they have in front: the increase starts from that
/// accent, not the theme's own, which the quieter selected row would let
/// stop short of it (Fortress). Where it would have to move on to read on
/// the quiet selected row (Konkan with a grey accent), the row gives way.
///
/// Increasing moves grounds and inks in steps, and from the quiet colours
/// it can step past where the front look stopped (Ink's title, Konkan's
/// focused row), or short of what reads there. So what ends louder than in
/// front, or loses a threshold the front look meets, is started nearer to
/// the front look and increased again, until nothing is: the selected row
/// from the front look's greyed, which keeps its lightness and so its
/// contrasts, then from that as it is; the sidebar's accent and the title's
/// ink a step of the way at a time.
pub fn quiet_increased(quiet: &Theme, front: &Theme) -> Theme {
    let (q, f) = (&quiet.palette, &front.palette);
    // `a` drawn `step` of the way to `b`, ending on it exactly.
    let nearer = |a: Hsla, b: Hsla, step: usize| match step {
        NEARER_STEPS => b,
        n => mix(a, b, n as f32 / NEARER_STEPS as f32),
    };
    let (mut sel, mut mark, mut title) = (0, 0, 0);
    loop {
        let mut both = quiet.clone();
        both.palette = Palette {
            accent: f.accent,
            sel: match sel {
                0 => q.sel,
                n => FRONT_SATURATION
                    .get(n - 1)
                    .map_or(f.sel, |keep| grey(f.sel, *keep)),
            },
            side_accent: nearer(q.side_accent, f.side_accent, mark),
            bar_ink: nearer(q.bar_ink, f.bar_ink, title),
            ..*q
        };
        if sel > 0 {
            (both.palette.sel_ink, both.palette.sel_muted) = (f.sel_ink, f.sel_muted);
        }
        let both = both.increased();
        let b = &both.palette;
        let further = |now: f32, was: f32| now > was + LOUDER;
        let mut grounds = b.sel_contrasts().into_iter().zip(f.sel_contrasts());
        let wrong = [
            b.accent != f.accent
                || grounds.any(|(now, was)| further(now, was))
                || !b.keeps_increased(f),
            further(b.focus_contrast(), f.focus_contrast()),
            further(contrast(b.bar_ink, b.bar), contrast(f.bar_ink, f.bar)),
        ];
        if wrong == [false; 3] {
            return both;
        }
        let mut moved = false;
        let steps = [
            (&mut sel, FRONT_SATURATION.len() + 1),
            (&mut mark, NEARER_STEPS),
            (&mut title, NEARER_STEPS),
        ];
        for (wrong, (step, last)) in wrong.into_iter().zip(steps) {
            if wrong && *step < last {
                *step += 1;
                moved = true;
            }
        }
        if !moved {
            return front.clone();
        }
    }
}

/// Whether `window` draws as the one in front: it is, or the app was told
/// never to take focus (`BLYGGER_NO_ACTIVATE`, which verification runs set,
/// so their shots show the theme's own colours). The focus ring asks it too
/// (`app/tab_order.rs`); `theme_sites_tests.rs` lists the few places that
/// ask the window itself.
pub fn active(window: &Window) -> bool {
    window.is_window_active() || crate::no_activate()
}
