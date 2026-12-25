//! Themes in the UI. The files, the vocabulary and the resolution rules live
//! in `blyg_core::config::theme`; this module turns a resolved theme into a
//! [`Palette`] (every colour the views use) and a [`Theme`] (the palette plus
//! radii, fonts and the ornament slots `crate::ornament` draws).
//!
//! The registry is a GPUI global ([`Themes`]), loaded at launch from the
//! built-ins and `~/.config/blygger/themes/`, and reloaded with the config.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use blyg_core::config::theme::{
    AccentChoice, Border, Family, Ornament, Registry, Resolved, Rgba as CoreRgba, Slot,
};
use gpui_kit::{App, Global, Hsla, Rgba, Styled, WindowAppearance, px, rgba};

use crate::prefs::{FontChoice, Prefs};
use crate::system_accent::SystemAccent;

/// Every colour the views draw with. `Copy`, so a view takes `let p =
/// self.palette;` and closures capture it freely.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub bg: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    /// The selected list row.
    pub sel: Hsla,
    pub accent: Hsla,
    /// The title bar.
    pub bar: Hsla,
    /// Text selection in the editor.
    pub text_selection: Hsla,
    pub warn: Hsla,
    pub over: Hsla,
    pub green: Hsla,
    pub amber: Hsla,
    pub grey: Hsla,
    pub ins_bg: Hsla,
    pub del_bg: Hsla,
    pub shadow: Hsla,
    /// The editor's paper.
    pub editor: Hsla,
    /// Dividers between panes (see [`Rule`]).
    pub divider: Hsla,
    /// The posts list (sidebar) and its text.
    pub side: Hsla,
    pub side_ink: Hsla,
    pub side_muted: Hsla,
    pub side_accent: Hsla,
    pub side_line: Hsla,
    /// Text in the selected row.
    pub sel_ink: Hsla,
    pub sel_muted: Hsla,
    /// The window title and the title bar's lower edge.
    pub bar_ink: Hsla,
    pub bar_line: Hsla,
    pub status: Hsla,
    pub status_ink: Hsla,
    pub status_line: Hsla,
    pub quote_bg: Hsla,
    pub quote_rule: Hsla,
    pub toast: Hsla,
    pub toast_ink: Hsla,
    /// The reading list's "edited" badge and the rule beside edit notes.
    pub edited: Hsla,
    pub edited_bg: Hsla,
    pub edited_rule: Hsla,
    /// Notices in the reader (a withdrawn post).
    pub notice: Hsla,
    pub notice_bg: Hsla,
    /// Drawn for Increase Contrast ([`Palette::increased`]): the derived
    /// grounds and text helpers hold text to [`IC_TEXT`] instead of 4.5:1.
    pub increased: bool,
    /// The accent is the system's or the config's, not the theme's own
    /// ([`Theme::with_accent`]): washes of it are only as deep as text on
    /// them allows ([`Palette::wash_depth`]).
    pub accented: bool,
    /// The sidebar's accent is that one too, not a colour of the theme's own.
    pub side_accented: bool,
    /// A theme of the user's own ([`Palette::with_readable_muted`]): a ground
    /// taken from one of its colours is checked for the text drawn on it.
    /// The built-ins are tuned, and held by the contrast oracle.
    pub user: bool,
    /// Drawn for a window behind another (`theme_inactive::quiet`, HIG
    /// 03:M-G): floating chrome's material goes flat and opaque (03:L-C).
    pub behind: bool,
}

/// Small text's contrast under Increase Contrast (HIG 03:M-D).
pub const IC_TEXT: f32 = 7.0;
/// A line's or a control edge's contrast under Increase Contrast.
pub const IC_EDGE: f32 = 3.0;

/// A ground `g` on which black or white text can read at `min`: as it is
/// when one of them already does, else moved away from the one that reads
/// better until it reads at `min` (a mid-tone bar or wash, where no text
/// colour could reach Increase Contrast's 7:1).
pub(crate) fn ground_for(g: Hsla, min: f32) -> Hsla {
    let (white, black) = (gpui_kit::white(), gpui_kit::black());
    let (best, away) = if contrast(white, g) >= contrast(black, g) {
        (white, black)
    } else {
        (black, white)
    };
    // Untouched when it reads (a mix at 0 would round-trip it through RGB).
    if contrast(best, g) >= min {
        return g;
    }
    for i in 1..=40 {
        let c = mix(g, away, i as f32 / 40.);
        if contrast(best, c) >= min {
            return c;
        }
    }
    away
}

/// A core colour as GPUI's.
pub fn hsla(c: CoreRgba) -> Hsla {
    rgba(c.0).into()
}

/// `a` moved `t` of the way to `b` (in RGB).
pub fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
    .into()
}

/// WCAG contrast between two colours (alpha ignored).
pub fn contrast(a: Hsla, b: Hsla) -> f32 {
    let lum = |c: Hsla| {
        let r = c.to_rgb();
        let ch = |v: f32| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(r.r) + 0.7152 * ch(r.g) + 0.0722 * ch(r.b)
    };
    let (x, y) = (lum(a), lum(b));
    let (hi, lo) = if x > y { (x, y) } else { (y, x) };
    (hi + 0.05) / (lo + 0.05)
}

/// `c` as it lies on `ground`: itself when opaque, else laid over it.
fn laid(c: Hsla, ground: Hsla) -> Hsla {
    if c.a >= 1.0 {
        return c;
    }
    mix(ground, Hsla { a: 1.0, ..c }, c.a)
}

/// How deep a wash of its ink a dark bar's active button is, at most.
const BAR_WASH: f32 = 0.16;

/// The ground of an active or hovered button on a bar (`surface`): a wash
/// of `ink` as deep as `most`, or shallower, where every one of `texts`
/// still reads on it and it still stands apart from the bar (1.12:1); when
/// no wash of ink does both (a cream label on Cutaway's mid-green meadow),
/// a wash away from the ink, which only raises the labels' contrast.
fn active_ground(surface: Hsla, ink: Hsla, texts: &[Hsla], most: f32, min: f32) -> Hsla {
    let ink = Hsla { a: 1.0, ..ink };
    let apart = |g: Hsla| contrast(g, surface) >= 1.12;
    let steps = (most * 100.).round() as u32;
    for i in (1..=steps).rev() {
        let g = mix(surface, ink, i as f32 / 100.);
        if apart(g) && texts.iter().all(|t| contrast(*t, g) >= min) {
            return g;
        }
    }
    let away = if contrast(gpui_kit::white(), ink) > contrast(gpui_kit::black(), ink) {
        gpui_kit::white()
    } else {
        gpui_kit::black()
    };
    (1..=40)
        .map(|i| mix(surface, away, i as f32 / 100.))
        .find(|g| apart(*g))
        .unwrap_or_else(|| mix(surface, away, 0.4))
}

/// The faintest wash of `ink` that stands apart from a bar (`surface`) as
/// its active button ([`active_ground`]), if one no deeper than
/// [`BAR_WASH`] does.
fn faintest_wash(surface: Hsla, ink: Hsla) -> Option<Hsla> {
    let ink = Hsla { a: 1.0, ..ink };
    (1..=(BAR_WASH * 100.).round() as u32)
        .map(|i| mix(surface, ink, i as f32 / 100.))
        .find(|g| contrast(*g, surface) >= 1.12)
}

impl Palette {
    pub fn from_resolved(t: &Resolved) -> Palette {
        let c = |n: &str| hsla(t.color(n));
        Palette {
            dark: t.is_dark(),
            bg: c("bg"),
            ink: c("ink"),
            muted: c("muted"),
            line: c("line"),
            sel: c("sel"),
            accent: c("accent"),
            bar: c("bar"),
            text_selection: c("text-selection"),
            warn: c("warn"),
            over: c("over"),
            green: c("green"),
            amber: c("amber"),
            grey: c("grey"),
            ins_bg: c("ins"),
            del_bg: c("del"),
            shadow: c("shadow"),
            editor: c("editor"),
            divider: c("divider"),
            side: c("side"),
            side_ink: c("side-ink"),
            side_muted: c("side-muted"),
            side_accent: c("side-accent"),
            side_line: c("side-line"),
            sel_ink: c("sel-ink"),
            sel_muted: c("sel-muted"),
            bar_ink: c("bar-ink"),
            bar_line: c("bar-line"),
            status: c("status"),
            status_ink: c("status-ink"),
            status_line: c("status-line"),
            quote_bg: c("quote-bg"),
            quote_rule: c("quote-rule"),
            toast: c("toast"),
            toast_ink: c("toast-ink"),
            edited: c("edited"),
            edited_bg: c("edited-bg"),
            edited_rule: c("edited-rule"),
            notice: c("notice"),
            notice_bg: c("notice-bg"),
            increased: false,
            accented: false,
            side_accented: false,
            user: false,
            behind: false,
        }
    }

    /// The contrast small text needs on this palette: 4.5:1, or
    /// [`IC_TEXT`] when it is drawn for Increase Contrast.
    pub fn text_min(&self) -> f32 {
        if self.increased {
            IC_TEXT
        } else {
            crate::theme_ext::TEXT
        }
    }

    /// The palette for the sidebar: its ground, text and marks.
    pub fn on_side(&self) -> Palette {
        Palette {
            bg: self.side,
            ink: self.side_ink,
            muted: self.side_muted,
            accent: self.side_accent,
            accented: self.side_accented,
            line: self.side_line,
            edited: self.edited_on(self.side),
            ..*self
        }
    }

    /// The edited mark's colour on `ground`, made to show there: the sidebar
    /// and its selected row may be nothing like the page it was chosen for
    /// (a user's theme, Konkan's lantern).
    fn edited_on(&self, ground: Hsla) -> Hsla {
        crate::theme_ext::readable(self.edited, ground, crate::theme_ext::MARK)
    }

    /// The palette inside the selected row.
    pub fn on_sel(&self) -> Palette {
        let side = self.on_side();
        if self.user && !self.increased {
            // Measured as the row lies on the sidebar, and the accent (a
            // search match, a published chip) made to read there.
            let row = laid(self.sel, self.side);
            let shows = [self.accent, side.accent]
                .into_iter()
                .find(|a| contrast(*a, row) >= crate::theme_ext::MARK)
                .unwrap_or(side.accent);
            return Palette {
                bg: row,
                ink: self.sel_ink,
                muted: self.sel_muted,
                accent: crate::theme_ext::readable(shows, row, self.text_min()),
                edited: self.edited_on(row),
                ..side
            };
        }
        Palette {
            bg: self.sel,
            ink: self.sel_ink,
            muted: self.sel_muted,
            // The page's accent when it reads on the row, else the sidebar's
            // (under Increase Contrast, else the row's own ink).
            accent: if !self.increased {
                if contrast(self.accent, self.sel) >= 3.0 {
                    self.accent
                } else {
                    side.accent
                }
            } else {
                [self.accent, side.accent]
                    .into_iter()
                    .find(|a| contrast(*a, self.sel) >= self.text_min())
                    .unwrap_or(self.sel_ink)
            },
            edited: self.edited_on(self.sel),
            ..side
        }
    }

    /// The palette in a sheet's row whose selected ground is the raw `sel`
    /// (`.selected_on(&p, p.sel)`): every text in the row takes it, key caps
    /// and chips too, or in Konkan it lies in the page's ink on a dark
    /// lantern.
    pub fn in_row(&self, selected: bool) -> Palette {
        if selected { self.on_sel() } else { *self }
    }

    /// The palette on a chrome surface (`surface` with `ink` on it): the
    /// same palette when body text already reads there, otherwise text,
    /// hover and selection derived from `ink` (a dark title bar).
    fn on_chrome(&self, surface: Hsla, ink: Hsla) -> Palette {
        let min = self.text_min();
        if contrast(self.ink, surface) >= min {
            return Palette {
                muted: ink,
                ..*self
            };
        }
        // Labels are the ink a little dimmed, but never below the text
        // floor: on a mid-tone bar (Cutaway's meadow, Shola's laterite)
        // 78% of the ink didn't read.
        let dimmed = mix(surface, Hsla { a: 1.0, ..ink }, 0.78);
        let muted = crate::theme_ext::readable(dimmed, surface, min);
        // Separators: a wash of the ink, or under Increase Contrast a
        // solid line that shows at 3:1.
        let line = if self.increased {
            let solid = mix(surface, Hsla { a: 1.0, ..ink }, 0.5);
            crate::theme_ext::readable(solid, surface, IC_EDGE)
        } else {
            ink.opacity(0.3)
        };
        // What is active is labelled in the ink. Ordinarily the dimmed
        // labels read on its ground too; at Increase Contrast's 7:1 that
        // left a fainter ground than without it, so there the ink alone does.
        let labels = [ink, if self.increased { ink } else { muted }];
        Palette {
            bg: surface,
            ink,
            muted,
            sel: self.button_ground(surface, ink, &labels, &[ink], BAR_WASH),
            line,
            accent: ink,
            ..*self
        }
    }

    /// The palette on the title bar (the toolbar and the view switcher).
    pub fn on_bar(&self) -> Palette {
        let mut p = self.on_chrome(self.bar, self.bar_ink);
        let min = self.text_min();
        // The plain look keeps its muted title-bar labels, when they read
        // there; on a patterned or deeper bar they take the bar's own ink.
        if contrast(self.ink, self.bar) >= min {
            p.muted = if contrast(self.muted, self.bar) >= min {
                self.muted
            } else {
                self.bar_ink
            };
            // The active button's ground: `sel` when it shows on the bar,
            // else a faint wash of ink (Paper's and Ink's `sel` are nearly
            // their bar's colour), as deep as the labels on it allow (the
            // blyg switcher's own `bar_ink` among them). In a user's theme,
            // the wash too where the bar's text doesn't read on `sel` (a
            // pale row in a dark theme).
            if contrast(self.sel, self.bar) < 1.15 || (self.user && self.sel_hides_bar()) {
                let most = if self.dark { 0.14 } else { 0.09 };
                p.sel = self.button_ground(
                    self.bar,
                    self.ink,
                    &[self.ink, p.muted, self.bar_ink],
                    &[self.ink, self.bar_ink],
                    most,
                );
            }
        }
        p
    }

    /// [`active_ground`] with `texts` reading on it; in a user's theme, where
    /// that leaves nothing that shows (its dimmed labels only just read on a
    /// near-white bar, or `most` is too shallow for a dark bar in a light
    /// theme), with only what an active button is labelled in, and a wash as
    /// deep as any bar's.
    fn button_ground(
        &self,
        surface: Hsla,
        ink: Hsla,
        texts: &[Hsla],
        active: &[Hsla],
        most: f32,
    ) -> Hsla {
        let min = self.text_min();
        let ground = active_ground(surface, ink, texts, most, min);
        if self.user && contrast(ground, surface) < 1.1 {
            return active_ground(surface, ink, active, BAR_WASH, min);
        }
        ground
    }

    /// Whether `sel`, as it lies on the title bar, leaves the bar's text
    /// unreadable or (a translucent one) doesn't show there.
    fn sel_hides_bar(&self) -> bool {
        let ground = laid(self.sel, self.bar);
        let min = self.text_min();
        let reads = |c: &Hsla| contrast(*c, ground) >= min;
        contrast(ground, self.bar) < 1.15 || ![self.ink, self.bar_ink].iter().all(reads)
    }

    /// A tinted panel inside page content (cards, popovers, banners, the
    /// address field): the title bar's colour when page text reads on it,
    /// else a faint tint of the page, so a dark title bar never puts
    /// dark text on dark.
    pub fn panel(&self) -> Hsla {
        let min = self.text_min();
        if contrast(self.ink, self.bar) >= min && contrast(self.muted, self.bar) >= min {
            self.bar
        } else {
            let toward = if self.dark {
                gpui_kit::white()
            } else {
                gpui_kit::black()
            };
            mix(self.bg, toward, 0.05)
        }
    }

    /// The palette on the status bar.
    pub fn on_status(&self) -> Palette {
        self.on_chrome(self.status, self.status_ink)
    }

    /// The selected-row surface for a list on the page (the Reader's post
    /// list, the stream, Subscriptions, versions, profiles): `sel` when page
    /// text reads on it and it stands apart from the page, else a tint of
    /// the page toward it (or toward the sidebar, when `sel` is the page's
    /// own colour). A theme's `sel` is chosen for its sidebar, so a dark
    /// lantern row (Konkan) would otherwise put dark text on dark.
    pub fn page_sel(&self) -> Hsla {
        let apart = contrast(self.sel, self.bg) >= 1.04;
        let min = self.text_min();
        if apart && contrast(self.ink, self.sel) >= min && contrast(self.muted, self.sel) >= min {
            return self.sel;
        }
        let toward = if apart { self.sel } else { self.side };
        mix(self.bg, toward, if self.dark { 0.14 } else { 0.1 })
    }

    /// The palette for page content: `sel` is [`Palette::page_sel`], so
    /// hovered and selected rows keep page text readable.
    pub fn on_page(&self) -> Palette {
        Palette {
            sel: self.page_sel(),
            ..*self
        }
    }

    /// A small badge's text and ground (`new`, `edited`, `paused`): the
    /// accent on a wash of it (amber on a light row did not read), the
    /// accent taken just far enough to read on its own wash.
    pub fn badge(&self) -> (Hsla, Hsla) {
        let mut ground = mix(self.bg, self.accent, if self.dark { 0.18 } else { 0.12 });
        if self.increased {
            ground = ground_for(ground, IC_TEXT);
        }
        let text = crate::theme_ext::readable(self.accent, ground, self.text_min());
        (text, ground)
    }

    /// The focused list's selected row in the plain look (the Reader's
    /// post list with the keys): a wash of the accent, as deep as 0.14 where
    /// its dates and hints still read on it, or under Increase Contrast that
    /// wash laid solid on the page.
    pub fn focus_sel(&self) -> Hsla {
        let wash = self.accent.opacity(self.readable_wash(0.14));
        if self.increased {
            mix(
                self.bg,
                Hsla {
                    a: 1.0,
                    ..self.accent
                },
                wash.a,
            )
        } else {
            wash
        }
    }

    /// How deep the focused Sources row's wash is: `most` with the theme's
    /// own accent, tuned beside its sidebar, else [`Palette::readable_wash`].
    pub(crate) fn wash_depth(&self, most: f32) -> f32 {
        if self.accented {
            self.readable_wash(most)
        } else {
            most
        }
    }

    /// How deep a wash of the accent on this ground is: `most`, or less
    /// where this palette's text stops reading on it (a near-black accent on
    /// a light page). Where text doesn't read on the bare ground either, and
    /// under Increase Contrast (which moves the text), `most`.
    fn readable_wash(&self, most: f32) -> f32 {
        let solid = Hsla {
            a: 1.0,
            ..self.accent
        };
        let reads = |t: f32| {
            let ground = mix(self.bg, solid, t);
            [self.ink, self.muted]
                .iter()
                .all(|c| contrast(*c, ground) >= self.text_min())
        };
        if self.increased || !reads(0.0) {
            return most;
        }
        let steps = (most * 100.).round() as u32;
        (0..=steps)
            .rev()
            .map(|i| i as f32 / 100.)
            .find(|t| reads(*t))
            .unwrap_or(0.0)
    }

    /// This palette with an accent that isn't the theme's own (the
    /// system's, or the config's: HIG 03:M-H) made to read where it is
    /// drawn, moved toward black or white only as far as it must:
    /// `accent` as text (4.5:1) on the page and the grounds on it, and
    /// `side_accent` on the sidebar, the page and the sidebar winning over a
    /// ground that pulls the other way (as [`Palette::with_readable_muted`]).
    /// `takes` says which colours take the accent here, so one the theme set
    /// itself is left as it is. What is made from the accent takes the
    /// adjusted one, so a pale accent's selection still shows: the quote
    /// rule, and the selected text (at its own alpha, less where ink stops
    /// reading on it).
    fn with_readable_accent(mut self, accent: Hsla, takes: impl Fn(&str) -> bool) -> Palette {
        use crate::theme_ext::{TEXT, readable};
        self.accented = true;
        self.side_accented = takes("side-accent");
        let wins = |c: Hsla, home: Hsla, grounds: &[Hsla]| {
            let mut c = readable(c, home, TEXT);
            for g in grounds {
                let moved = readable(c, *g, TEXT);
                if contrast(moved, home) >= TEXT {
                    c = moved;
                }
            }
            c
        };
        self.accent = wins(
            accent,
            self.bg,
            &[
                self.editor,
                self.quote_bg,
                self.sel,
                self.page_sel(),
                self.panel(),
                self.pick(),
                self.hover(),
            ],
        );
        if self.side_accented {
            self.side_accent = wins(accent, self.side, &[self.sel]);
        }
        if takes("quote-rule") {
            self.quote_rule = self.accent;
        }
        if takes("text-selection") {
            let solid = self.accent;
            let alpha = self.text_selection.a;
            let reads = |a: f32| contrast(self.ink, mix(self.editor, solid, a)) >= TEXT;
            let a = (1..=20)
                .rev()
                .map(|i| alpha * i as f32 / 20.)
                .find(|a| reads(*a))
                .unwrap_or(alpha);
            self.text_selection = Hsla { a, ..solid };
        }
        self
    }

    /// This palette for Increase Contrast (HIG 03:M-D): every ground
    /// opaque; ink, muted and every other text token at least [`IC_TEXT`]
    /// on each ground it is drawn on; lines, dividers and control edges at
    /// least [`IC_EDGE`]; the text selection solid. The derived grounds and
    /// helpers then hold their text to `IC_TEXT` too ([`Palette::text_min`]).
    /// Colours move toward black or white only as far as they must
    /// (`readable`), so each theme keeps its hues. The contrast oracle holds
    /// every built-in to it, with no baseline.
    pub fn increased(&self) -> Palette {
        use crate::theme_ext::readable;
        // `c` made to read on every one of `grounds`, the hardest first. The
        // first is the surface it sits on, which wins: once `c` reads there,
        // a move for another ground that would lose it isn't taken.
        let on_all = |c: Hsla, grounds: &[Hsla], min: f32| {
            let home = grounds[0];
            let mut g = grounds.to_vec();
            g.sort_by(|a, b| contrast(c, *a).total_cmp(&contrast(c, *b)));
            g.iter().fold(c, |c, g| {
                let moved = readable(c, *g, min);
                let lost = contrast(c, home) >= min && contrast(moved, home) < min;
                if lost { c } else { moved }
            })
        };
        let solid = |c: Hsla| Hsla { a: 1.0, ..c };
        let over = |c: Hsla, g: Hsla| {
            if c.a >= 1.0 {
                c
            } else {
                mix(solid(g), solid(c), c.a)
            }
        };
        let mut p = Palette {
            increased: true,
            ..*self
        };
        // Grounds opaque, and dark or light enough that text can reach
        // 7:1 on them (with room for the washes drawn over them).
        for g in [
            &mut p.bg,
            &mut p.editor,
            &mut p.side,
            &mut p.sel,
            &mut p.bar,
            &mut p.status,
            &mut p.quote_bg,
            &mut p.toast,
        ] {
            *g = ground_for(solid(*g), IC_TEXT + 1.0);
        }
        p.text_selection = ground_for(over(p.text_selection, p.editor), IC_TEXT + 1.0);
        // Page text is one colour on all of the page's own grounds, so one
        // at the other end from the page (a dark quote box on a light page)
        // is drawn toward the page until text that reads there can read on
        // it too.
        let (white, black) = (gpui_kit::white(), gpui_kit::black());
        let end = if contrast(white, p.bg) >= contrast(black, p.bg) {
            white
        } else {
            black
        };
        let page = p.bg;
        for g in [
            &mut p.editor,
            &mut p.quote_bg,
            &mut p.ins_bg,
            &mut p.del_bg,
            &mut p.notice_bg,
            &mut p.text_selection,
        ] {
            let laid = over(*g, page);
            let reads = |c: &Hsla| contrast(end, *c) >= IC_TEXT + 1.0;
            if contrast(end, laid) < IC_TEXT {
                *g = (1..=40)
                    .map(|i| mix(laid, page, i as f32 / 40.))
                    .find(reads)
                    .unwrap_or(page);
            }
        }
        // Text moves the derived grounds (a hovered row is a tint toward
        // the ink), so settle: rounds until nothing moves (two or three for
        // the built-ins; `the_increased_palette_is_settled` holds that it
        // ends settled, not cut off).
        for _ in 0..12 {
            let before = p;
            let (t, e) = (IC_TEXT, IC_EDGE);
            let side = p.on_side();
            let focused = over(p.focus_sel(), p.bg);
            let page = [
                p.bg,
                p.editor,
                p.quote_bg,
                p.panel(),
                p.page_sel(),
                p.well(),
                p.pick(),
                p.hover(),
                p.raised(),
                focused,
            ];
            let mut inked = page.to_vec();
            inked.extend([over(p.ins_bg, p.bg), over(p.del_bg, p.bg), p.text_selection]);
            p.ink = on_all(p.ink, &inked, t);
            // The title bar's active button: a faint wash of ink its
            // labels must read on.
            let bar_wash = mix(p.bar, solid(p.ink), if p.dark { 0.14 } else { 0.09 });
            let mut muted = page.to_vec();
            muted.push(p.quiet_badge().1);
            if contrast(p.ink, p.bar) >= t {
                muted.push(bar_wash);
            }
            p.muted = on_all(p.muted, &muted, t);
            let linked = [
                p.bg,
                p.editor,
                p.quote_bg,
                p.page_sel(),
                p.panel(),
                p.pick(),
                p.hover(),
            ];
            p.accent = on_all(p.accent, &linked, t);
            p.notice = on_all(p.notice, &[p.bg, over(p.notice_bg, p.bg)], t);
            p.edited = on_all(p.edited, &[over(p.edited_bg, p.bg)], t);
            let side_grounds = [p.side, side.hover(), side.focus_wash()];
            p.side_ink = on_all(p.side_ink, &side_grounds, t);
            p.side_muted = on_all(p.side_muted, &side_grounds, t);
            p.side_accent = on_all(p.side_accent, &[p.side], t);
            p.sel_ink = on_all(p.sel_ink, &[p.sel], t);
            p.sel_muted = on_all(p.sel_muted, &[p.sel], t);
            let mut barred = vec![p.bar, over(p.on_bar().sel, p.bar), bar_wash];
            // A dark bar's ink reads on the full wash of itself, so its
            // active button needn't be fainter than without Increase
            // Contrast; not on a bar too pale for any ink to.
            let full = mix(p.bar, solid(p.bar_ink), BAR_WASH);
            if contrast(p.ink, p.bar) < t && ground_for(full, t) == full {
                barred.push(full);
            }
            p.bar_ink = on_all(p.bar_ink, &barred, t);
            p.status_ink = on_all(p.status_ink, &[p.status], t);
            p.toast_ink = on_all(p.toast_ink, &[p.toast], t);
            // The page's line is the title bar's too where page text reads
            // there (`on_chrome`); the divider is the page's and editor's
            // edge (the sidebar has its own line).
            let mut lined = vec![p.bg, p.raised()];
            if contrast(p.ink, p.bar) >= t {
                lined.push(p.bar);
            }
            p.line = on_all(solid(p.line), &lined, e);
            p.divider = on_all(solid(p.divider), &[p.bg, p.editor], e);
            p.side_line = on_all(solid(p.side_line), &[p.side], e);
            p.bar_line = on_all(solid(p.bar_line), &[p.bar], e);
            p.status_line = on_all(solid(p.status_line), &[p.status], e);
            p.quote_rule = on_all(solid(p.quote_rule), &[p.quote_bg], e);
            if p == before {
                break;
            }
        }
        p
    }

    /// A theme of the user's own with its secondary text made to read
    /// (4.5:1, as dates, hints and labels are small) on the grounds it is
    /// drawn on: `muted` on the page, the editor's paper, quote boxes, a
    /// panel, a selected, chosen or hovered row and a toggle's trough;
    /// `side_muted` on the sidebar, a hovered row there and the focus wash;
    /// `sel_muted` on the selected row; the title and status bars' ink on
    /// their bars, and the title's on the bar's active button. The built-ins are tuned to read as they are (the
    /// contrast oracle holds them), so this runs on user themes alone,
    /// where it is the same `readable()` adjustment accent and status text
    /// get.
    ///
    /// The page wins: muted is first made to read on the page, and a move
    /// for another ground is taken only if the page still reads after it
    /// (a dark quote box on a light page would otherwise pull the page's
    /// dates light). The derived grounds are measured once muted reads on
    /// the page: those that depend on muted (`panel`, `page_sel`) only take
    /// the theme's own colour when muted already reads there.
    ///
    /// Colours no file sets (`derived`) are another's by default, and are
    /// held where that one wasn't chosen for the ground they are drawn on: a
    /// quote box is `sel`, and where the page's ink doesn't read there (a
    /// dark selected row in a light theme) a tint of the page toward `sel`
    /// instead, as [`Palette::page_sel`] is; the sidebar's text and accent
    /// are the page's, the selected row's text the sidebar's, and a toast's
    /// the page's ground, each made to read on its own. One a file sets is
    /// kept.
    fn with_readable_muted(mut self, derived: impl Fn(&str) -> bool) -> Palette {
        use crate::theme_ext::{TEXT, readable};
        self.user = true;
        let reads = |g: Hsla| contrast(self.ink, g) >= TEXT;
        if derived("quote-bg") && reads(self.bg) && !reads(laid(self.sel, self.bg)) {
            let sel = Hsla { a: 1.0, ..self.sel };
            let most = if self.dark { 14 } else { 10 };
            self.quote_bg = (1..=most)
                .rev()
                .map(|i| mix(self.bg, sel, i as f32 / 100.))
                .find(|g| reads(*g))
                .unwrap_or(self.bg);
        }
        // Toward the end (black or white) that reads better on the page, so
        // a mid-tone wash, which the other end may suit better, doesn't send
        // it where the page would refuse it.
        let end_for = |page: Hsla| {
            let (white, black) = (gpui_kit::white(), gpui_kit::black());
            if contrast(white, page) >= contrast(black, page) {
                white
            } else {
                black
            }
        };
        let page_wins = |c: Hsla, page: Hsla, grounds: &[Hsla]| {
            let end = end_for(page);
            grounds.iter().fold(readable(c, page, TEXT), |c, g| {
                (0..=40)
                    .map(|i| {
                        if i == 0 {
                            c
                        } else {
                            mix(c, end, i as f32 / 40.)
                        }
                    })
                    .find(|m| contrast(*m, *g) >= TEXT && contrast(*m, page) >= TEXT)
                    .unwrap_or(c)
            })
        };
        self.bar_ink = readable(self.bar_ink, self.bar, TEXT);
        // And on the active button, whose faintest ground is a wash of the
        // ink it is labelled in: the page's where that reads on the bar, else
        // this one, which moves its own wash (so, a few rounds).
        for _ in 0..4 {
            let own = contrast(self.ink, self.bar) < TEXT;
            let label = if own { self.bar_ink } else { self.ink };
            if let Some(wash) = faintest_wash(self.bar, label) {
                let moved = readable(self.bar_ink, wash, TEXT);
                if contrast(moved, self.bar) >= TEXT {
                    self.bar_ink = moved;
                }
            }
        }
        self.status_ink = readable(self.status_ink, self.status, TEXT);
        self.muted = readable(self.muted, self.bg, TEXT);
        let grounds = [
            self.quote_bg,
            self.editor,
            self.panel(),
            self.page_sel(),
            self.well(),
            self.pick(),
            self.hover(),
        ];
        self.muted = page_wins(self.muted, self.bg, &grounds);
        // A sidebar of the page's own colour takes its text as it is.
        if self.side != self.bg {
            if derived("side-accent") {
                self.side_accent = readable(self.side_accent, self.side, TEXT);
            }
            if derived("side-ink") {
                self.side_ink = readable(self.side_ink, self.side, TEXT);
                // Until it settles: a hovered row is a tint toward this ink.
                for _ in 0..12 {
                    let (side, before) = (self.on_side(), self.side_ink);
                    let grounds = [side.hover(), side.focus_wash()];
                    self.side_ink = page_wins(self.side_ink, self.side, &grounds);
                    if self.side_ink == before {
                        // A wash of a mid-tone sidebar on which nothing the
                        // sidebar takes reads: as near to it as there is.
                        let faint = |g: &Hsla| contrast(before, *g) < TEXT;
                        if grounds.iter().any(faint) {
                            self.side_ink = end_for(self.side);
                        }
                        break;
                    }
                }
            }
        }
        let side = self.on_side();
        self.side_muted = page_wins(
            self.side_muted,
            self.side,
            &[side.hover(), side.focus_wash()],
        );
        let row = laid(self.sel, self.side);
        self.sel_muted = readable(self.sel_muted, row, TEXT);
        if derived("sel-ink") {
            self.sel_ink = readable(self.sel_ink, row, TEXT);
        }
        if derived("toast-ink") {
            self.toast_ink = readable(self.toast_ink, laid(self.toast, self.bg), TEXT);
        }
        self
    }

    /// A recessed ground on the page (a segmented toggle's trough):
    /// [`Palette::page_sel`] when it stands apart from the page, else a
    /// faint wash of ink.
    pub fn well(&self) -> Hsla {
        let s = self.page_sel();
        if contrast(s, self.bg) >= 1.12 {
            s
        } else {
            mix(self.bg, self.ink, if self.dark { 0.1 } else { 0.07 })
        }
    }

    /// A quiet badge (`withdrawn`, `paused`): muted text on a wash of it.
    pub fn quiet_badge(&self) -> (Hsla, Hsla) {
        (self.muted, mix(self.bg, self.muted, 0.12))
    }

    /// The plain light theme (Paper).
    #[cfg(test)]
    pub fn light() -> Self {
        builtins().get("light").palette
    }

    /// The plain dark theme (Ink).
    #[cfg(test)]
    pub fn dark() -> Self {
        builtins().get("dark").palette
    }

    /// CSS custom properties for the reader's fallback stylesheet
    /// (`studio::style_cache::BUILTIN_CSS` and `studio::reader::reader_css`
    /// read these names): the page, its text, quote boxes, selection, and
    /// the diff and highlight colours, all from the palette.
    pub fn reader_css_vars(&self) -> String {
        let hex = css_color;
        let paper = self.editor;
        format!(
            ":root {{ --paper: {}; --ink: {}; --muted: {}; --accent: {}; --rule: {}; \
             --wash: {}; --quote-bg: {}; --quote-rule: {}; --selection: {}; \
             --ins: {}; --del: {}; --over: {}; --mark: {}; \
             --alert: {}; --alert-wash: {}; color-scheme: {}; }}\n",
            hex(paper),
            hex(self.ink),
            hex(self.muted),
            hex(self.accent),
            hex(self.line),
            hex(mix(paper, self.ink, 0.05)),
            hex(self.quote_bg),
            hex(self.quote_rule),
            hex(self.text_selection),
            hex(self.ins_bg),
            hex(self.del_bg),
            hex(self.over),
            hex(self.accent.opacity(if self.dark { 0.3 } else { 0.18 })),
            hex(self.over),
            hex(self.del_bg),
            if self.dark { "dark" } else { "light" }
        )
    }
}

/// `c` as CSS writes it: `#rrggbb`, or `rgba(…)` when translucent.
fn css_color(c: Hsla) -> String {
    let r = c.to_rgb();
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    if r.a >= 0.999 {
        format!("#{:02x}{:02x}{:02x}", b(r.r), b(r.g), b(r.b))
    } else {
        format!(
            "rgba({}, {}, {}, {:.3})",
            b(r.r),
            b(r.g),
            b(r.b),
            r.a.clamp(0.0, 1.0)
        )
    }
}

/// A resolved theme, ready to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub family: Family,
    pub builtin: bool,
    pub palette: Palette,
    pub radius: f32,
    pub sheet_radius: f32,
    pub toast_radius: f32,
    pub chip_radius: f32,
    pub sheet_border: Border,
    pub chip_border: Border,
    pub toast_border: Border,
    /// Fonts the theme suggests (the user's `font-family-*` wins).
    pub font_writing: Option<FontChoice>,
    pub font_ui: Option<FontChoice>,
    pub font_chrome: Option<FontChoice>,
    resolved: Resolved,
    /// Ornaments switched off (Increase Contrast: [`Theme::increased`]).
    ornaments_off: bool,
}

impl Theme {
    pub fn from_resolved(r: Resolved) -> Theme {
        let find = |list: &[FontChoice], name: &Option<String>| {
            name.as_deref().and_then(|n| crate::prefs::find(list, n))
        };
        Theme {
            id: r.id.clone(),
            name: r.name.clone(),
            family: r.family,
            builtin: r.builtin,
            palette: Theme::tuned(&r),
            radius: r.radius,
            sheet_radius: r.sheet_radius,
            toast_radius: r.toast_radius,
            chip_radius: r.chip_radius,
            sheet_border: r.sheet_border,
            chip_border: r.chip_border,
            toast_border: r.toast_border,
            font_writing: find(crate::prefs::WRITING_FONTS, &r.font_writing),
            font_ui: find(crate::prefs::UI_FONTS, &r.font_ui),
            font_chrome: find(crate::prefs::UI_FONTS, &r.font_chrome),
            resolved: r,
            ornaments_off: false,
        }
    }

    /// A theme of the user's own has its secondary text, and what it leaves
    /// to a default, made to read; the built-ins are tuned.
    fn tuned(r: &Resolved) -> Palette {
        let p = Palette::from_resolved(r);
        if r.builtin {
            p
        } else {
            p.with_readable_muted(|name| r.is_derived(name))
        }
    }

    /// This theme with another accent (the system's, or the config's: HIG
    /// 03:M-H), made to read wherever the theme draws its accent. It goes
    /// over the palette as [tuned](Theme::tuned), so secondary text is the
    /// same whatever the accent. Its ornaments keep the colours its file
    /// names.
    fn with_accent(&self, accent: CoreRgba) -> Theme {
        let takes = |name: &str| self.resolved.takes_accent(name);
        Theme {
            palette: self.palette.with_readable_accent(hsla(accent), takes),
            ..self.clone()
        }
    }

    /// This theme for Increase Contrast (HIG 03:M-D): its palette
    /// [`Palette::increased`], and its ornaments off (a pattern behind
    /// text, a tinted band or a shaped row lowers the contrast the palette
    /// was raised for), so it draws in the plain look with its own colours.
    pub fn increased(&self) -> Theme {
        Theme {
            palette: self.palette.increased(),
            ornaments_off: true,
            ..self.clone()
        }
    }

    /// The ornament in `slot` (`none` when unset or switched off).
    pub fn slot(&self, slot: Slot) -> &Ornament {
        static NONE: OnceLock<Ornament> = OnceLock::new();
        if self.ornaments_off {
            return NONE.get_or_init(Ornament::none);
        }
        self.resolved.slot(slot)
    }

    pub fn has(&self, slot: Slot) -> bool {
        !self.slot(slot).is_none()
    }

    /// The font for the status bar, pills and hints: the theme's, unless the
    /// user chose an interface font; otherwise Inter.
    pub fn chrome_font(&self, prefs: &Prefs) -> &'static str {
        match self.font_chrome {
            Some(f) if !prefs.ui_font_set => f.family,
            _ => "Inter",
        }
    }

    /// Every corner this theme draws ([`Radii`]), from its `radius`,
    /// `sheet.radius`, `toast.radius` and `chip.radius` and the window's
    /// own corner.
    pub fn radii(&self) -> Radii {
        self.radii_on(cfg!(target_os = "macos"))
    }

    /// [`Theme::radii`] as macOS (`mac`) or Windows draws them: the window's
    /// and the capture panel's corners differ.
    pub fn radii_on(&self, mac: bool) -> Radii {
        Radii::of(self, mac)
    }

    /// A few colours for a swatch preview: paper, sidebar, bar, accent, ink.
    pub fn swatch(&self) -> [Hsla; 5] {
        let p = &self.palette;
        [p.editor, p.side, p.bar, p.accent, p.ink]
    }
}

/// A theme as each kind of window draws it, built once: {its own,
/// increased} × {in front, behind}.
#[derive(Clone)]
struct Looks {
    own: Arc<Theme>,
    /// For Increase Contrast ([`Theme::increased`]).
    increased: Arc<Theme>,
    /// Behind another window (`theme_inactive::quiet`).
    quiet: Arc<Theme>,
    /// Both: quieted first and increased after, so Increase Contrast's 7:1
    /// has the last word (the quiet title ink is muted to 4.5:1).
    quiet_increased: Arc<Theme>,
}

impl Looks {
    fn new(own: Theme) -> Looks {
        let quiet = crate::theme_inactive::quiet(&own);
        let increased = own.increased();
        let both = crate::theme_inactive::quiet_increased(&quiet, &increased);
        Looks {
            increased: Arc::new(increased),
            quiet_increased: Arc::new(both),
            quiet: Arc::new(quiet),
            own: Arc::new(own),
        }
    }

    fn get(&self, increase_contrast: bool, active: bool) -> &Arc<Theme> {
        match (increase_contrast, active) {
            (false, true) => &self.own,
            (false, false) => &self.quiet,
            (true, true) => &self.increased,
            (true, false) => &self.quiet_increased,
        }
    }
}

/// The loaded themes (a GPUI global): the registry plus every theme
/// resolved once, in each of its looks.
pub struct Themes {
    pub registry: Registry,
    looks: HashMap<String, Looks>,
    /// Each theme's looks with the accent last put over it (the system's or
    /// the config's), built when first drawn and again when that changes.
    accented: Mutex<HashMap<String, (CoreRgba, Looks)>>,
    /// The plain light theme, for an id that isn't loaded.
    fallback: Looks,
}

impl Global for Themes {}

impl Themes {
    pub fn new(registry: Registry) -> Themes {
        let looks = registry
            .ids()
            .into_iter()
            .filter_map(|id| {
                let r = registry.resolve(&id)?;
                Some((id, Looks::new(Theme::from_resolved(r))))
            })
            .collect::<HashMap<_, _>>();
        let fallback = looks.get("light").cloned().unwrap_or_else(|| {
            Looks::new(Theme::from_resolved(registry.pick("light", None, false)))
        });
        Themes {
            accented: Mutex::default(),
            fallback,
            registry,
            looks,
        }
    }

    /// Built-ins, plus the user's themes when `dir` is given.
    pub fn load(dir: Option<PathBuf>) -> Themes {
        Themes::new(match dir {
            Some(d) => Registry::load(&d),
            None => Registry::builtin(),
        })
    }

    /// A theme by id (never `system`); the plain light theme if unknown.
    pub fn get(&self, id: &str) -> Arc<Theme> {
        self.looks(id).own.clone()
    }

    fn looks(&self, id: &str) -> &Looks {
        self.looks.get(id).unwrap_or(&self.fallback)
    }

    /// The accent to draw theme `t` with in place of its own: the config's
    /// colour; else the system's, when the config or the theme says to
    /// follow it. `None`: the theme's own (the system's is Multicolour, or
    /// the theme keeps its brand accent).
    fn accent_over(
        t: &Theme,
        choice: Option<AccentChoice>,
        system: Option<SystemAccent>,
    ) -> Option<CoreRgba> {
        let follows = match choice {
            Some(AccentChoice::Color(c)) => return Some(c),
            Some(AccentChoice::System) => true,
            None => t.resolved.accent_follows_system,
        };
        system.filter(|_| follows).map(|s| s.on(t.palette.dark))
    }

    /// Theme `id`'s looks with the accent `prefs` and the system ask for.
    fn looks_for(&self, id: &str, prefs: &Prefs, system: Option<SystemAccent>) -> Looks {
        let own = self.looks(id);
        let Some(accent) = Self::accent_over(&own.own, prefs.accent, system) else {
            return own.clone();
        };
        let mut built = self.accented.lock().unwrap_or_else(|e| e.into_inner());
        match built.get(&own.own.id) {
            Some((c, looks)) if *c == accent => looks.clone(),
            _ => {
                let looks = Looks::new(own.own.with_accent(accent));
                built.insert(own.own.id.clone(), (accent, looks.clone()));
                looks
            }
        }
    }

    /// Theme `id` with the accent it would be drawn with, for its swatch in
    /// Settings.
    pub fn shown(&self, id: &str, prefs: &Prefs) -> Arc<Theme> {
        self.looks_for(id, prefs, crate::a11y_display::get().accent)
            .own
    }

    /// The theme `prefs` asks for under this appearance and the display
    /// settings `d` (the system's accent among them), for a window that is
    /// `active` (in front) or not: the
    /// increased theme while Increase Contrast is on, the quiet one behind,
    /// and quieted then increased when both hold.
    pub fn pick_for(
        &self,
        prefs: &Prefs,
        appearance: WindowAppearance,
        d: crate::a11y_display::Display,
        active: bool,
    ) -> Arc<Theme> {
        let dark = matches!(
            appearance,
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let id = self
            .registry
            .pick_id(&prefs.theme, prefs.theme_dark.as_deref(), dark);
        self.looks_for(id, prefs, d.accent)
            .get(d.increase_contrast, active)
            .clone()
    }

    /// Every theme, grouped for Settings: Plain, Woody, Oceanic (built-ins
    /// in their order, then the user's).
    pub fn grouped(&self) -> Vec<(Family, Vec<Arc<Theme>>)> {
        let ids = self.registry.ids();
        [Family::Plain, Family::Woody, Family::Oceanic]
            .into_iter()
            .map(|f| {
                let list = ids
                    .iter()
                    .map(|id| self.get(id))
                    .filter(|t| t.family == f)
                    .collect();
                (f, list)
            })
            .collect()
    }
}

/// The built-in themes alone (headless tests and windows opened before the
/// global exists).
pub fn builtins() -> &'static Themes {
    static B: OnceLock<Themes> = OnceLock::new();
    B.get_or_init(|| Themes::load(None))
}

/// Re-read the themes folder (with the config).
pub fn reload(cx: &mut App) {
    let dir = cx
        .try_global::<Themes>()
        .and_then(|t| t.registry.dir.clone());
    if dir.is_some() {
        cx.set_global(Themes::load(dir));
    }
}

/// The loaded themes (the built-ins when none were loaded).
pub fn themes(cx: &App) -> &Themes {
    cx.try_global::<Themes>().unwrap_or_else(|| builtins())
}

/// The theme for `prefs` in this window's appearance, under the system's
/// display settings (Increase Contrast: `a11y_display`), for a window that
/// draws as `active` or not (`theme_inactive::active`).
pub fn resolve(prefs: &Prefs, appearance: WindowAppearance, active: bool, cx: &App) -> Arc<Theme> {
    themes(cx).pick_for(prefs, appearance, crate::a11y_display::get(), active)
}

// What the reader's page is drawn with, the main thread's, which alone
// draws: a test, on a thread of its own, never sees another's.
thread_local! {
    /// The reader's CSS variables for the current theme.
    static READER_VARS: RefCell<String> = const { RefCell::new(String::new()) };

    /// The reader's text font: the writing font (the theme's, unless the
    /// config sets one). `None`: the fallback stylesheet's own (Literata).
    static READER_FONT: Cell<Option<FontChoice>> = const { Cell::new(None) };
}

/// The CSS variables the reader's fallback stylesheet takes for `t`.
pub fn reader_theme_css(t: &Theme) -> String {
    let p = &t.palette;
    if t.builtin && matches!(t.id.as_str(), "light" | "dark") && !p.increased {
        // Paper and Ink are the fallback stylesheet's own colours, pinned to
        // this theme's light or dark rather than the WebView's
        // `prefers-color-scheme`.
        let own = crate::app::studio::style_cache::builtin_scheme_css(p.dark);
        if !p.accented {
            return own;
        }
        // The same page with the system's (or the config's) accent.
        let (accent, selection) = (css_color(p.accent), css_color(p.text_selection));
        return format!("{own}:root {{ --accent: {accent}; --selection: {selection}; }}\n");
    }
    format!(
        "{}:root {{ --radius: {}px; }}\n{}",
        p.reader_css_vars(),
        t.radius.min(12.),
        reader_quote_css(t)
    )
}

/// Remember the theme the reader's fallback stylesheet should take, and
/// the writing font (`Prefs::writing`, after `adopt_theme_fonts`) its text
/// is set in.
pub fn set_reader_theme(t: &Theme, writing: FontChoice) {
    READER_VARS.set(reader_theme_css(t));
    READER_FONT.set((writing.family != "Literata").then_some(writing));
    // The same colours as `Palette::tip()` (theme_ext), which the toolbar
    // and composer tooltips use: toast ground, ink made to read on it.
    let (tip_bg, tip_ink) = t.palette.tip();
    *TIP.lock().unwrap_or_else(|e| e.into_inner()) = Some(TipStyle {
        bg: tip_bg,
        ink: tip_ink,
        font: t.font_chrome.map(|f| f.family).unwrap_or("Inter"),
        radius: t.radii().tip,
    });
}

/// How tooltips look: the theme's toast colours, its chrome font and a
/// corner no rounder than its toasts'.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TipStyle {
    pub bg: Hsla,
    pub ink: Hsla,
    pub font: &'static str,
    pub radius: Radius,
}

static TIP: std::sync::Mutex<Option<TipStyle>> = std::sync::Mutex::new(None);

/// The tooltip style [`set_reader_theme`] chose (the plain look's dark
/// pill before any theme is applied).
pub fn tip_style() -> TipStyle {
    (*TIP.lock().unwrap_or_else(|e| e.into_inner())).unwrap_or(TipStyle {
        bg: crate::a11y_display::surface(gpui_kit::black().opacity(0.85), gpui_kit::black()),
        ink: gpui_kit::white(),
        font: "Inter",
        radius: Radius::Pt(TIP_BEFORE_A_THEME),
    })
}

/// The reader's quote boxes in the shape of the theme's `quote.frame`, as
/// the stream draws them natively (a chart's double rule, a sashiko stitch,
/// a buoy's top edge…). Empty for the plain left rule.
pub fn reader_quote_css(t: &Theme) -> String {
    use blyg_core::config::theme::Kind;
    let o = t.slot(Slot::QuoteFrame);
    let rule = o.color(0).map(hsla).unwrap_or(t.palette.quote_rule);
    let r = rule.to_rgb();
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let c = format!("#{:02x}{:02x}{:02x}", b(r.r), b(r.g), b(r.b));
    let rad = t.radius.min(12.);
    let body = match o.kind {
        Kind::Arch => format!("border: 1px solid {c}; border-radius: 14px 14px 6px 6px;"),
        Kind::Cushion => format!("border: 2px solid {c}; border-radius: 22px 12px 18px 10px;"),
        Kind::Outline | Kind::BoxCorners => {
            format!("border: 1px solid {c}; border-radius: {rad}px;")
        }
        Kind::InsetBar => format!("border: 0; border-left: 3px solid {c}; border-radius: 0;"),
        Kind::Buoy => format!(
            "border: 0; border-top: 2px solid {c}; border-radius: 1px; \
             box-shadow: 0 0 0 1px var(--rule), 2px 2px 0 1px var(--rule);"
        ),
        Kind::DoubleRule => format!("border: 3px double {c}; border-radius: 0;"),
        Kind::Sashiko => format!(
            "border: 1px dashed {c}; border-radius: 3px; \
             box-shadow: 0 0 0 3px var(--quote-bg);"
        ),
        _ => return String::new(),
    };
    format!("blockquote {{ {body} }}\n")
}

/// The font [`set_reader_theme`] chose (`None`: Literata).
pub fn reader_font() -> Option<FontChoice> {
    READER_FONT.get()
}

/// The CSS [`set_reader_theme`] chose.
pub fn reader_vars() -> String {
    READER_VARS.with_borrow(String::clone)
}

/// What [`set_reader_theme`] chose, as one number: a page made under another
/// is loaded again. It moves with the theme, the accent, Increase Contrast
/// and the font, and not with what the page doesn't show.
pub fn reader_look() -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    READER_VARS.with_borrow(|css| css.hash(&mut h));
    READER_FONT.get().map(|f| f.family).hash(&mut h);
    h.finish()
}

// --- radii --- HIG plan 03:L-A: the concentric radius system.

/// One corner: a number of points, or a capsule (half the element's
/// height, whatever that is). Built only here, from a theme's radii
/// ([`Radii`]), a nesting ([`Radius::inside`]) or an ornament's shape
/// ([`Corners`]); drawn through `theme_ext::Round`. GPUI's own `rounded*`
/// methods are refused by clippy everywhere else (`clippy.toml`), so a
/// corner nobody derived from the theme can't be drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Radius {
    Pt(f32),
    Capsule,
}

impl Radius {
    pub const SQUARE: Radius = Radius::Pt(0.);
    /// The Windows Menu panel's items and button: the system's control
    /// corner there, the same in every theme (Fluent's 4 px; recalled, not
    /// measured: spike L0).
    #[cfg(windows)]
    pub const WINDOWS_CONTROL: Radius = Radius::Pt(4.);
    /// What follows the pointer while a row, a quote or a stop is dragged:
    /// like its ground (`theme_ext::drag_chip_ground`), the same in every
    /// theme.
    pub const DRAG_CHIP: Radius = Radius::Pt(6.);
    /// The Windows Menu panel itself.
    #[cfg(windows)]
    pub const WINDOWS_MENU: Radius = Radius::Pt(6.);

    /// The corner concentric with this one for a child inset `inset`
    /// points from both its edges: `max(R − inset, 0)`. A capsule's child
    /// is a capsule (its height falls by twice what its radius does).
    pub fn inside(self, inset: f32) -> Radius {
        match self {
            Radius::Pt(r) => Radius::Pt((r - inset).max(0.)),
            Radius::Capsule => Radius::Capsule,
        }
    }

    /// The points, or `None` for a capsule.
    #[cfg(test)]
    pub fn pt(self) -> Option<f32> {
        match self {
            Radius::Pt(r) => Some(r),
            Radius::Capsule => None,
        }
    }

    /// The squarer of the two (a capsule is the roundest).
    pub fn at_most(self, other: Radius) -> Radius {
        match (self, other) {
            (Radius::Pt(a), Radius::Pt(b)) => Radius::Pt(a.min(b)),
            (Radius::Capsule, o) | (o, Radius::Capsule) => o,
        }
    }
}

/// The window's own corner, which the system draws and no theme changes.
/// macOS 27.2.1 measured 16 pt for every window style, with a toolbar or
/// without (HIG plan 03, spike L0). When a macOS release changes it, this
/// is the one line to change, after the spike's reference app is run again.
pub const WINDOW_RADIUS_MACOS: f32 = 16.;
/// Windows 11's rounded window corner: 8 px, not measured (spike L0
/// recalls it; Burrow keeps the OS caption there).
pub const WINDOW_RADIUS_WINDOWS: f32 = 8.;
/// The least a floating capture panel is rounded on macOS: rounder than
/// the window, as macOS draws its own panels.
pub const CAPTURE_PANEL_MIN_MACOS: f32 = 18.;
/// The capture card's corner: the theme's sheet corner, and on macOS
/// (`mac`) no tighter than [`CAPTURE_PANEL_MIN_MACOS`], clear of the corner
/// the system cuts off every titled window, which the panel's is though it
/// shows no title bar (16 pt on macOS 27, easing into the sides a little
/// further out). A tighter card lost its edge in all four corners.
pub(crate) fn capture_panel_radius(sheet: f32, mac: bool) -> f32 {
    if mac {
        sheet.max(CAPTURE_PANEL_MIN_MACOS)
    } else {
        sheet
    }
}

/// A tooltip before any theme is applied.
const TIP_BEFORE_A_THEME: f32 = 5.;

/// The space above and below a toolbar group: (the bar's 52 pt less the
/// group's 36) / 2, as macOS 27 places its unified toolbar's platters
/// (spike L0).
pub const BAR_BUTTON_INSET: f32 = 8.;
/// The padding between a toolbar group's edge and its items: (the group's
/// 36 pt less an item's 28) / 2.
pub const BAR_GROUP_PAD: f32 = 4.;
/// The padding between a popover's edge and its rows (title-bar menus).
pub const MENU_PAD: f32 = 4.;
/// The padding between the command palette's sheet and its field and rows.
pub const PALETTE_PAD: f32 = 10.;
/// The padding between the capture panel's edge and its footer's chips and
/// buttons (above and below; the sides have more).
pub const CAPTURE_FOOTER_PAD: f32 = 8.;

/// The plain look's `radius`, against which the small corners scale.
const PLAIN: f32 = 8.;

/// Every corner a theme draws, derived from its four radius keys and the
/// window's corner; nothing else in the app writes a radius. The small
/// corners scale with `radius` (8 in the plain look, where they are the
/// numbers in their docs), so a chart's are square and moss's soft. A
/// corner nested close in another is `parent.inside(inset)`, concentric
/// by construction (the O4 oracle, `hig_visual_tests/concentric_tests.rs`,
/// holds the nestings it lists). Radii don't grow with the interface's
/// text size: a corner stays the same as its box grows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Radii {
    /// The window's own corner ([`WINDOW_RADIUS_MACOS`]).
    pub window: Radius,
    /// `sheet.radius`: sheets, the palette, cards.
    pub sheet: Radius,
    /// The capture panel: the sheet's corner, on macOS at least
    /// [`CAPTURE_PANEL_MIN_MACOS`].
    pub capture_panel: Radius,
    /// `toast.radius`.
    pub toast: Radius,
    /// A tooltip: the toast's, at most 6.
    pub tip: Radius,
    /// `chip.radius` (a pill unless the theme says otherwise).
    pub chip: Radius,
    /// A key cap: the chip's, at most 5.
    pub kbd: Radius,
    /// `radius`: rows, cards on the page, quote boxes in a frame.
    pub row: Radius,
    /// A menu or popup: `radius`, at most 10.
    pub popover: Radius,
    /// A text field's box: `radius`, at most 8.
    pub field: Radius,
    /// A plain quote box: `radius`, at most 6.
    pub quote: Radius,
    /// A box, a banner, a menu or a larger button: 6 in the plain look.
    pub control: Radius,
    /// A button, a hint, a pill-sized box: 5 in the plain look.
    pub button: Radius,
    /// A badge, a tag, a swatch, a thumbnail: 4 in the plain look.
    pub small: Radius,
    /// A bar, a tick, a dot that isn't round: 2 in the plain look.
    pub mark: Radius,
    /// A toolbar group's ground, and a title-bar button alone: a capsule,
    /// as macOS draws its toolbar platters, in a theme whose `radius` is 6
    /// or more; a square theme's own `radius` otherwise (portolan's 0,
    /// fortress's 2), no rounder than concentric with the window's corner
    /// at [`BAR_BUTTON_INSET`].
    pub bar_group: Radius,
    /// A pill-shaped push button outside the toolbar (the tour's, a
    /// version's arrows): a capsule in a theme whose `radius` is 6 or more,
    /// the theme's own `radius` in a square one, as [`Radii::bar_group`].
    pub pill: Radius,
    /// An item on a toolbar group's ground: concentric with the group at
    /// [`BAR_GROUP_PAD`] (a capsule in a capsule).
    pub bar_item: Radius,
    /// A row in a title-bar menu: concentric with the popover at
    /// [`MENU_PAD`].
    pub menu_row: Radius,
    /// The palette's field and rows: concentric with its sheet at
    /// [`PALETTE_PAD`].
    pub palette_row: Radius,
    /// The capture panel's footer chips and buttons: concentric with the
    /// panel at [`CAPTURE_FOOTER_PAD`].
    pub capture_inner: Radius,
}

impl Radii {
    fn of(t: &Theme, mac: bool) -> Radii {
        Radii::from_keys(t.radius, t.sheet_radius, t.toast_radius, t.chip_radius, mac)
    }

    /// The plain look's, for what draws before it has a theme.
    pub fn plain() -> Radii {
        Radii::from_keys(PLAIN, PLAIN + 4., PLAIN, 99., cfg!(target_os = "macos"))
    }

    /// From a theme's `radius`, `sheet.radius`, `toast.radius` and
    /// `chip.radius`, as macOS (`mac`) or Windows draws them.
    fn from_keys(r: f32, sheet_r: f32, toast_r: f32, chip_r: f32, mac: bool) -> Radii {
        let pt = Radius::Pt;
        let scaled = |plain: f32| pt(plain * r / PLAIN);
        let window = pt(if mac {
            WINDOW_RADIUS_MACOS
        } else {
            WINDOW_RADIUS_WINDOWS
        });
        let sheet = pt(sheet_r);
        let capture_panel = pt(capture_panel_radius(sheet_r, mac));
        let popover = pt(r.min(10.));
        let pill = if r >= 6. { Radius::Capsule } else { pt(r) };
        let bar_group = match pill {
            Radius::Capsule => Radius::Capsule,
            square => square.at_most(window.inside(BAR_BUTTON_INSET)),
        };
        Radii {
            window,
            sheet,
            capture_panel,
            toast: pt(toast_r),
            tip: pt(toast_r.min(6.)),
            chip: pt(chip_r),
            kbd: pt(chip_r.min(5.)),
            row: pt(r),
            popover,
            field: pt(r.min(8.)),
            quote: pt(r.min(6.)),
            control: scaled(6.),
            button: scaled(5.),
            small: scaled(4.),
            mark: scaled(2.),
            bar_group,
            pill,
            bar_item: bar_group.inside(BAR_GROUP_PAD),
            menu_row: popover.inside(MENU_PAD),
            palette_row: sheet.inside(PALETTE_PAD),
            capture_inner: capture_panel.inside(CAPTURE_FOOTER_PAD),
        }
    }
}

/// Four corners of their own: an ornament's shape, which its theme names
/// by kind (`row.selected = lit-cell`, `quote.frame = arch`), not a radius.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corners {
    pub tl: Radius,
    pub tr: Radius,
    pub br: Radius,
    pub bl: Radius,
}

impl Corners {
    const fn of(tl: f32, tr: f32, br: f32, bl: f32) -> Corners {
        Corners {
            tl: Radius::Pt(tl),
            tr: Radius::Pt(tr),
            br: Radius::Pt(br),
            bl: Radius::Pt(bl),
        }
    }
    /// `row.selected = lit-cell`: a lit window, round above.
    pub const LIT_CELL: Corners = Corners::of(16., 16., 7., 7.);
    /// `row.selected = cushion`: a hand-sewn, uneven cushion.
    pub const CUSHION_ROW: Corners = Corners::of(14., 22., 14., 18.);
    /// `quote.frame = arch`.
    pub const ARCH_QUOTE: Corners = Corners::of(14., 14., 6., 6.);
    /// `quote.frame = cushion`.
    pub const CUSHION_QUOTE: Corners = Corners::of(22., 12., 18., 10.);
}

/// How thick a [`Rule`] is.
pub const RULE_W: f32 = 1.;

/// A divider: one hairline in the theme's divider colour. Every pane edge
/// goes through these, so a theme recolours them all in one place.
pub trait Rule: Styled + Sized {
    fn rule_b(self, p: &Palette) -> Self {
        self.border_b(px(RULE_W)).border_color(p.divider)
    }
    fn rule_t(self, p: &Palette) -> Self {
        self.border_t(px(RULE_W)).border_color(p.divider)
    }
    fn rule_l(self, p: &Palette) -> Self {
        self.border_l(px(RULE_W)).border_color(p.divider)
    }
    fn rule_r(self, p: &Palette) -> Self {
        self.border_r(px(RULE_W)).border_color(p.divider)
    }
}

impl<T: Styled> Rule for T {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paper_and_ink_keep_the_original_palettes() {
        let l = Palette::light();
        assert!(!l.dark);
        assert_eq!(l.bg, hsla(CoreRgba(0xfffff8ff)));
        assert_eq!(l.accent, hsla(CoreRgba(0xa4271bff)));
        assert_eq!(l.side, l.bg, "the plain list sits on the page");
        assert_eq!(l.editor, l.bg);
        let d = Palette::dark();
        assert!(d.dark);
        assert_eq!(d.bg, hsla(CoreRgba(0x161513ff)));
        assert_eq!(d.warn, l.warn);
    }

    #[test]
    fn every_builtin_resolves_with_known_fonts() {
        let t = builtins();
        for id in t.registry.ids() {
            let th = t.get(&id);
            assert_eq!(th.id, id);
            let r = t.registry.resolve(&id).unwrap();
            for (name, got) in [
                (&r.font_writing, th.font_writing),
                (&r.font_ui, th.font_ui),
                (&r.font_chrome, th.font_chrome),
            ] {
                assert_eq!(name.is_some(), got.is_some(), "{id}: font {name:?} unknown");
            }
        }
        assert_eq!(t.get("portolan").font_writing.unwrap().family, "ETBembo");
        // Windows has no Menlo: the theme gets its substitute.
        let menlo = if cfg!(target_os = "windows") {
            "Consolas"
        } else {
            "Menlo"
        };
        assert_eq!(t.get("fortress").font_ui.unwrap().family, menlo);
        let groups = t.grouped();
        let names = |f: usize| groups[f].1.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
        assert_eq!(names(0), ["light", "dark", "mac-light", "mac-dark"]);
        assert_eq!(
            names(1),
            ["cutaway", "kumiko", "shola", "shola-night", "fortress"]
        );
        assert_eq!(
            names(2),
            ["portolan", "aizome", "saltspace", "konkan", "konkan-night"]
        );
    }

    #[test]
    fn pick_uses_theme_dark_in_dark_mode() {
        let t = builtins();
        let mut p = Prefs {
            theme: "cutaway".into(),
            theme_dark: Some("fortress".into()),
            ..Prefs::default()
        };
        let pick = |p: &Prefs, a| t.pick_for(p, a, Default::default(), true);
        assert_eq!(pick(&p, WindowAppearance::Light).id, "cutaway");
        assert_eq!(pick(&p, WindowAppearance::Dark).id, "fortress");
        p.theme = "system".into();
        p.theme_dark = None;
        assert_eq!(pick(&p, WindowAppearance::VibrantDark).id, "dark");
        assert_eq!(pick(&p, WindowAppearance::VibrantLight).id, "light");
    }

    // The contrast law over every built-in theme is the HIG oracle O1:
    // `hig_visual_tests/contrast_tests.rs`.

    #[test]
    fn reader_css_takes_the_palette() {
        let css = builtins().get("aizome").palette.reader_css_vars();
        assert!(css.contains("--paper: #f6f3ea"), "{css}");
        assert!(css.contains("--ink: #1c2340"), "{css}");
        assert!(css.contains("color-scheme: light"));
        // Quote boxes and diff marks from the palette, not generic.
        assert!(css.contains("--quote-bg: #eef0f6"), "{css}");
        assert!(css.contains("--quote-rule: #1f2c5c"), "{css}");
        assert!(css.contains("--selection: rgba("), "{css}");
        assert!(css.contains("--ins: rgba("), "{css}");
        // The reader's quote boxes take the theme's `quote.frame` shape.
        let t = builtins();
        assert!(reader_quote_css(&t.get("portolan")).contains("3px double #cdb887"));
        assert!(reader_quote_css(&t.get("aizome")).contains("1px dashed #1f2c5c"));
        assert!(reader_quote_css(&t.get("light")).is_empty());
    }
}
