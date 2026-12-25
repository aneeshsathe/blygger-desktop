//! --- themes --- Chrome surfaces: the colours and shapes that sheets,
//! popovers, menus, fields, chips, key caps, tooltips and scrims take from
//! a theme. `theme.rs` owns the palette itself; these helpers derive what
//! the chrome needs from it, so that every theme (a dark selected row, a
//! laterite status bar, a pale accent) still gives text that reads:
//! at least 4.5:1 for all small text, secondary labels and placeholders
//! included, and 3:1 for marks that aren't text (icons, field edges).

use gpui_kit::base::input::{Input, InputEditorStyle, InputState, Textarea, TextareaState};
use gpui_kit::{
    App, Background, BoxShadow, Entity, Hsla, IntoElement, RenderOnce, Styled, Window, black,
    linear_color_stop, linear_gradient, point, px, white,
};

use crate::theme::{Corners, Palette, Radius, Theme, contrast, mix};
use crate::type_scale::{TextSize, UiText as _};
use material::{Material, Surface};

/// Body text.
pub const TEXT: f32 = 4.5;
/// Marks that aren't text but carry meaning: icons and component edges.
/// (Secondary labels are text, and take [`TEXT`].)
pub const MARK: f32 = 3.0;

/// `fg` if it reads on `bg` at `min`; otherwise `fg` moved toward black or
/// white (whichever is further from `bg`) just far enough.
pub fn readable(fg: Hsla, bg: Hsla, min: f32) -> Hsla {
    if contrast(fg, bg) >= min {
        return fg;
    }
    let target = if contrast(white(), bg) >= contrast(black(), bg) {
        white()
    } else {
        black()
    };
    for i in 1..=40 {
        let c = mix(fg, target, i as f32 / 40.);
        if contrast(c, bg) >= min {
            return c;
        }
    }
    target
}

/// `bg` nudged toward `ink` until the two grounds differ by `min` (a hover
/// or a chosen row that must show against the surface around it).
fn tint(bg: Hsla, ink: Hsla, min: f32) -> Hsla {
    for i in 1..=40 {
        let c = mix(bg, ink, i as f32 / 100.);
        if contrast(c, bg) >= min {
            return c;
        }
    }
    mix(bg, ink, 0.4)
}

impl Palette {
    /// The accent as text on the page (links, a chosen chip).
    pub fn accent_text(&self) -> Hsla {
        readable(self.accent, self.bg, self.text_min())
    }

    /// `fg` as text on any ground of the page it may sit on: the page, a
    /// panel, a selected list row, and a menu's hovered and chosen rows.
    /// Made to read on the hardest of them first; on a theme whose grounds
    /// are all light (or all dark) that one move satisfies the rest. On one
    /// where they aren't (a mid-tone page) the page wins: once it reads
    /// there, a move for another ground that would lose it isn't taken.
    pub fn text_on_page(&self, fg: Hsla) -> Hsla {
        let mut grounds = [
            self.bg,
            self.panel(),
            self.page_sel(),
            self.hover(),
            self.pick(),
        ];
        grounds.sort_by(|a, b| contrast(fg, *a).total_cmp(&contrast(fg, *b)));
        let min = self.text_min();
        grounds.iter().fold(fg, |c, g| {
            let moved = readable(c, *g, min);
            let lost = contrast(c, self.bg) >= min && contrast(moved, self.bg) < min;
            if lost { c } else { moved }
        })
    }

    /// Error text on the page.
    pub fn over_text(&self) -> Hsla {
        self.text_on_page(self.over)
    }

    /// Warning text on the page (`warn` is a pale amber in light themes).
    pub fn warn_text(&self) -> Hsla {
        self.text_on_page(self.warn)
    }

    /// "Waiting" text on the page (`amber` is the sync dot's colour, 2:1 on
    /// Paper's page).
    pub fn amber_text(&self) -> Hsla {
        self.text_on_page(self.amber)
    }

    /// Success text on the page.
    pub fn green_text(&self) -> Hsla {
        self.text_on_page(self.green)
    }

    /// The focused row in the sidebar's Sources list, for a theme whose
    /// `row.selected` has no ground of its own (`ornament::row_shaped`): a
    /// wash of the accent on the ground ([`Palette::wash_depth`]), with the
    /// ground's own text on it.
    pub fn focus_wash(&self) -> Hsla {
        let wash = mix(
            self.bg,
            Hsla {
                a: 1.0,
                ..self.accent
            },
            self.wash_depth(0.12),
        );
        if !self.increased {
            return wash;
        }
        // Dark or light enough for 7:1 text; where that took it back to the
        // ground it lies on (a mid-tone sidebar), as far off the other way.
        let ground = crate::theme::ground_for(wash, crate::theme::IC_TEXT + 0.5);
        let stood = contrast(wash, self.bg);
        if contrast(ground, self.bg) >= stood {
            return ground;
        }
        let away = if contrast(white(), self.ink) >= contrast(black(), self.ink) {
            white()
        } else {
            black()
        };
        (1..=40)
            .map(|i| mix(self.bg, away, i as f32 / 100.))
            .find(|g| contrast(*g, self.bg) >= stood)
            .unwrap_or(ground)
    }

    /// `fg` as text on the status bar's ground.
    pub fn on_status_text(&self, fg: Hsla) -> Hsla {
        readable(fg, self.status, self.text_min())
    }

    /// The chosen row in a menu, popup or palette on the page. The theme's
    /// `sel` when page text reads on it; else a tint of the page (Konkan's
    /// selected row is a dark lantern, meant for the sidebar's light text).
    pub fn pick(&self) -> Hsla {
        // Measured against the raised ground too, so it shows in a popover.
        let raised = self.raised();
        if contrast(self.ink, self.sel) >= self.text_min()
            && contrast(self.sel, self.bg) >= 1.08
            && contrast(self.sel, raised) >= 1.08
        {
            self.sel
        } else {
            tint(raised, self.ink, 1.12)
        }
    }

    /// A hover ground on the page or a popover: visible, fainter than
    /// [`Palette::pick`].
    pub fn hover(&self) -> Hsla {
        tint(self.raised(), self.ink, 1.07)
    }

    /// The edge of a field, chip, popover or sheet on the page: a hairline
    /// that still shows on a dark ground.
    pub fn edge(&self) -> Hsla {
        readable(self.line, self.bg, 1.5)
    }

    /// The ground of a floating menu or popup: the page, lifted a little on
    /// a dark theme so it separates from the page under it.
    pub fn raised(&self) -> Hsla {
        if self.dark {
            mix(self.bg, white(), 0.05)
        } else {
            self.bg
        }
    }

    /// A drop shadow that shows on dark grounds too.
    pub fn drop(&self) -> Hsla {
        if self.dark {
            black().opacity(0.6)
        } else {
            self.shadow
        }
    }

    /// The veil behind a modal card: always a darkening (a light veil
    /// over a dark theme washes it out).
    pub fn scrim(&self) -> Hsla {
        self.veil(black().opacity(if self.dark { 0.45 } else { 0.14 }))
    }

    /// A veil of `c` over the window behind a modal card or sheet. It
    /// stays a translucent dim under Reduce Transparency: no text sits on
    /// it and it is no material, and laid solid it hid the whole app behind
    /// every modal (HIG plan 03:M-E). Every veil goes through here, so the
    /// translucency scan can tell a veil from a ground.
    pub fn veil(&self, c: Hsla) -> Hsla {
        c
    }

    /// A sheet's, a card's and the capture panel's ground: the page,
    /// opaque under Reduce Transparency (a theme of the user's own may
    /// give its page an alpha).
    pub fn sheet_ground(&self) -> Hsla {
        crate::a11y_display::surface(self.bg, self.bg)
    }

    /// A menu's or popover's ground ([`Palette::raised`]), opaque under
    /// Reduce Transparency.
    pub fn popover_ground(&self) -> Hsla {
        crate::a11y_display::surface(self.raised(), self.bg)
    }

    /// A toast's ground, opaque under Reduce Transparency.
    pub fn toast_ground(&self) -> Hsla {
        crate::a11y_display::surface(self.toast, self.bg)
    }

    /// A toolbar button's hover on this bar palette (`on_bar`): a wash of
    /// the ink, laid solid on the bar under Reduce Transparency. (The bar,
    /// not `bg`: where page text reads on the bar, `on_bar` keeps the
    /// page's `bg`.)
    pub fn bar_hover(&self) -> Hsla {
        crate::a11y_display::surface(self.ink.opacity(0.1), self.bar)
    }

    /// Whether an unread mark (the accent) could be taken for an edited one
    /// (`edited`): an accent that isn't the theme's own (its own was chosen
    /// beside its marks) and is within 30° of `edited`'s hue, or so grey
    /// that it looks like secondary text. The two marks then take shapes
    /// (`ax_marks::unread_shape`); the accent keeps its hue.
    pub fn marks_alike(&self) -> bool {
        let rgb = self.accent.to_rgb();
        let most = rgb.r.max(rgb.g).max(rgb.b);
        let chroma = most - rgb.r.min(rgb.g).min(rgb.b);
        let apart = (self.accent.h - self.edited.h).abs();
        self.accented && (chroma < 0.1 || apart.min(1. - apart) < 30. / 360.)
    }

    /// The text caret: the accent when it shows on the page, else ink.
    pub fn caret(&self) -> Hsla {
        if contrast(self.accent, self.bg) >= MARK {
            self.accent
        } else {
            self.ink
        }
    }

    /// Placeholder text in a field: text, so 4.5:1 like any other.
    pub fn placeholder(&self) -> Hsla {
        readable(self.muted, self.bg, self.text_min())
    }

    /// How a single-line field on the page draws (transparent: the field
    /// box behind it gives the ground).
    pub fn field(&self) -> InputEditorStyle {
        InputEditorStyle {
            foreground: self.ink,
            muted_foreground: self.placeholder(),
            background: gpui_kit::transparent_black(),
            border: self.edge(),
            selection: self.text_selection,
            caret: self.caret(),
            ..Default::default()
        }
    }

    /// The edge round what is selected under Increase Contrast: `ground`
    /// drawn on `around`, less than 3:1 from it. The least of this palette's
    /// ink (else of black or white) laid over the ground that is 3:1 from
    /// both. An edge, not a deeper ground: one at 3:1 from a light page
    /// would be a mid grey, where no text reads at 7:1. `None` in the
    /// ordinary look, and where the ground itself stands out.
    pub fn selected_edge(&self, around: Hsla, ground: Hsla) -> Option<Hsla> {
        if !self.increased || contrast(ground, around) >= MARK {
            return None;
        }
        let least = |c: Hsla| contrast(c, ground).min(contrast(c, around));
        let toward = |ink: Hsla| {
            (1..=40)
                .map(move |i| mix(ground, Hsla { a: 1.0, ..ink }, i as f32 / 40.))
                .find(|c| least(*c) >= MARK)
        };
        let ends = [white(), black()];
        [self.ink, ends[0], ends[1]]
            .into_iter()
            .find_map(toward)
            .or_else(|| {
                ends.into_iter()
                    .max_by(|a, b| least(*a).total_cmp(&least(*b)))
            })
    }

    /// A tooltip's ground and text: the theme's toast colours.
    pub fn tip(&self) -> (Hsla, Hsla) {
        let ground = self.toast_ground();
        (ground, readable(self.toast_ink, ground, self.text_min()))
    }
}

/// The toolbar's one prominent action (HIG 03:L-B, `toolbars § Actions`):
/// its ground, the accent made solid (and moved toward black or white just
/// far enough for text to read on it at `p.text_min()`, 7:1 under Increase
/// Contrast), and the one colour its label and symbol take, black or white:
/// colour on the action's background, never on its symbol.
pub fn prominent(p: &Palette) -> (Hsla, Hsla) {
    let accent = Hsla { a: 1.0, ..p.accent };
    let ground = crate::theme::ground_for(accent, p.text_min());
    let ink = if contrast(white(), ground) >= contrast(black(), ground) {
        white()
    } else {
        black()
    };
    (ground, ink)
}

/// The prominent action's ground under the pointer: [`prominent`]'s,
/// moved away from its ink (darker under white, lighter under black) so
/// the hover shows and the ink reads on it at least as well; where the
/// ground can't move that way (black under white), it moves toward the
/// ink only as far as `p.text_min()` allows.
pub fn prominent_hover(p: &Palette) -> Hsla {
    let (ground, ink) = prominent(p);
    let away = if ink.l > 0.5 { -0.08 } else { 0.08 };
    let moved = Hsla {
        l: (ground.l + away).clamp(0., 1.),
        ..ground
    };
    if contrast(moved, ground) >= 1.1 {
        return moved;
    }
    // Toward the ink, while it still reads.
    let mut toward = ground;
    for step in 1..=20 {
        let try_ = Hsla {
            l: (ground.l - away * step as f32 / 2.).clamp(0., 1.),
            ..ground
        };
        if contrast(ink, try_) < p.text_min() {
            break;
        }
        toward = try_;
        if contrast(toward, ground) >= 1.1 {
            break;
        }
    }
    toward
}

/// A toolbar group's ground (HIG 03:L-B): the material (03:L-C) tinted
/// with the bar's colour, `bar_group`'s corner (a capsule in a round
/// theme), and under Increase Contrast a 3:1 edge (from `bar_line`) drawn
/// inside, so nothing in the group moves.
pub fn bar_group<E: Styled>(e: E, t: &Theme) -> E {
    let m = Material::of(Surface::Bar, &t.palette);
    m.draw(e.corner(t.radii().bar_group), None, Vec::new())
}

/// The scroll edge effect's fade (HIG 03:L-B, G2): `ground`, the pane's own,
/// solid at the edge and gone at its foot, so content scrolling up under
/// the chrome fades into the pane rather than meeting a line.
pub fn edge_fade(ground: Hsla) -> Background {
    let solid = Hsla { a: 1.0, ..ground };
    linear_gradient(
        180.,
        linear_color_stop(solid, 0.),
        linear_color_stop(solid.opacity(0.), 1.),
    )
}

/// The ground of what is selected, chosen or active: a list's row, a tab, a
/// button. Under Increase Contrast it comes with an edge
/// ([`Palette::selected_edge`]), so every such ground is drawn through here
/// (`hig_visual_tests/selection_tests.rs` scans for one that isn't); a
/// hover's is a plain `.bg(…)`.
pub trait Selected: Styled + Sized {
    /// `ground`, on the palette's own surface (`p.bg`).
    fn selected_on(self, p: &Palette, ground: Hsla) -> Self {
        self.selected_over(p, p.bg, ground)
    }

    /// `ground`, with `around` the surface it sits on (the title bar's, when
    /// `p.bg` is still the page's).
    fn selected_over(self, p: &Palette, around: Hsla, ground: Hsla) -> Self {
        let el = self.bg(ground);
        match p.selected_edge(around, ground) {
            // An inset shadow, not a border: nothing in it moves.
            Some(color) => el.shadow(vec![BoxShadow {
                color,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.),
                inset: true,
            }]),
            None => el,
        }
    }
}

impl<E: Styled> Selected for E {}

/// A text field drawn in the theme's colours: it gives its state the style
/// as it renders, before the field reads it.
#[derive(IntoElement)]
pub struct Field {
    state: FieldState,
    style: InputEditorStyle,
}

enum FieldState {
    Line(Entity<InputState>),
    Area(Entity<TextareaState>),
}

impl RenderOnce for Field {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let style = self.style;
        match self.state {
            FieldState::Line(s) => {
                s.update(cx, |s, _| s.set_editor_style(style));
                Input::new(&s).into_any_element()
            }
            FieldState::Area(s) => {
                s.update(cx, |s, _| s.set_editor_style(style));
                Textarea::new(&s).into_any_element()
            }
        }
    }
}

/// --- radii --- Corners, drawn only from a [`Radius`] (`theme::Radii`, HIG
/// plan 03:L-A). GPUI's `rounded*` methods are refused by clippy outside
/// this impl (`clippy.toml`; `radii_tests.rs` scans for them too), so
/// every corner comes from the theme and a nested one can be concentric.
pub trait Round: Styled + Sized {
    /// All four corners.
    fn corner(self, r: Radius) -> Self;
    /// The bottom two.
    fn corner_b(self, r: Radius) -> Self;
    /// Each of its own (an ornament's shape).
    fn corners(self, c: Corners) -> Self;
    /// A capsule: a pill, or a dot when the box is square.
    fn capsule(self) -> Self {
        self.corner(Radius::Capsule)
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "the one place a Radius becomes GPUI's corner"
)]
impl<E: Styled> Round for E {
    fn corner(self, r: Radius) -> Self {
        match r {
            Radius::Pt(v) => self.rounded(px(v)),
            Radius::Capsule => self.rounded_full(),
        }
    }
    fn corner_b(self, r: Radius) -> Self {
        match r {
            Radius::Pt(v) => self.rounded_b(px(v)),
            Radius::Capsule => self.rounded_b_full(),
        }
    }
    fn corners(self, c: Corners) -> Self {
        let one = |r: Radius| match r {
            Radius::Pt(v) => px(v),
            Radius::Capsule => px(9999.),
        };
        self.rounded_tl(one(c.tl))
            .rounded_tr(one(c.tr))
            .rounded_br(one(c.br))
            .rounded_bl(one(c.bl))
    }
}

/// A single-line text field on the page, in the theme's colours
/// ([`Palette::field`]). Every field is drawn through here: one that nothing
/// styles draws its placeholder, caret and selection in gpui-base's own
/// colours, the same in every theme
/// (`hig_visual_tests/surface_tests.rs` scans for one).
pub fn input(state: &Entity<InputState>, p: &Palette) -> Field {
    Field {
        state: FieldState::Line(state.clone()),
        style: p.field(),
    }
}

/// [`input`], for a text area in a field box. One with a ground or margins
/// of its own (the editor, the notes, a reply) sets its style itself.
pub fn area(state: &Entity<TextareaState>, p: &Palette) -> Field {
    Field {
        state: FieldState::Area(state.clone()),
        style: p.field(),
    }
}

/// A sheet's box: the material tinted with the page, its ink, the theme's
/// `sheet.border` and `sheet.radius` (square top: it hangs from the title
/// bar), and a shadow that shows on dark themes.
pub fn sheet<E: Styled>(e: E, t: &Theme) -> E {
    let p = &t.palette;
    let m = Material::of(Surface::Sheet, p);
    // The edge and the drop shadow go together: a double rule is drawn as
    // rings in the same shadow list, so a later `.shadow()` would erase it.
    let drop = BoxShadow {
        color: p.drop(),
        offset: point(px(0.), px(18.)),
        blur_radius: px(40.),
        spread_radius: px(-12.),
        inset: false,
    };
    let e = crate::ornament::border(e.text_color(p.ink), t.sheet_border, p.edge());
    let rings = crate::ornament::border_rings(t.sheet_border, p.edge(), p.bg);
    m.draw(e, Some(drop), rings)
        .border_t_0()
        .corner_b(t.radii().sheet)
}

/// --- ux 0.29 --- "↓ more below" over the foot of a sheet that scrolls
/// (`scroll` tracks it), while there is more under the fold: nothing else
/// said a cut list went on. Its holder is `relative`.
pub fn more_below(
    scroll: &gpui_kit::ScrollHandle,
    p: &Palette,
    chip: Radius,
) -> Option<gpui_kit::AnyElement> {
    use gpui_kit::{InteractiveElement, IntoElement, ParentElement, div};
    let left = scroll.max_offset().y + scroll.offset().y;
    (left > px(4.)).then(|| {
        div()
            .debug_selector(|| "more-below".into())
            .absolute()
            .bottom(px(8.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .px(px(8.))
                    .py(px(2.))
                    .corner(chip)
                    .bg(p.bg)
                    .border_1()
                    .border_color(p.line)
                    .ui_text(TextSize::Small)
                    .text_color(p.muted)
                    .child("↓ more below"),
            )
            .into_any_element()
    })
}

/// A floating card (onboarding, the tour): like a sheet, rounded all round.
pub fn card<E: Styled>(e: E, t: &Theme) -> E {
    let p = &t.palette;
    let m = Material::of(Surface::Sheet, p);
    let drop = BoxShadow {
        color: p.drop(),
        offset: point(px(0.), px(16.)),
        blur_radius: px(44.),
        spread_radius: px(-10.),
        inset: false,
    };
    let e = crate::ornament::border(e.text_color(p.ink), t.sheet_border, p.edge());
    let rings = crate::ornament::border_rings(t.sheet_border, p.edge(), p.bg);
    m.draw(e, Some(drop), rings).corner(t.radii().sheet)
}

/// A menu or popup over the page: the material tinted with the raised
/// ground, a visible edge, the theme's radius and a shadow that falls
/// below.
pub fn popover<E: Styled>(e: E, t: &Theme) -> E {
    let p = &t.palette;
    let m = Material::of(Surface::Popover, p);
    let drop = BoxShadow {
        color: p.drop().opacity(if p.dark { 0.7 } else { 0.45 }),
        offset: point(px(0.), px(8.)),
        blur_radius: px(18.),
        spread_radius: px(-6.),
        inset: false,
    };
    let e = e
        .text_color(p.ink)
        .border_1()
        .border_color(p.edge())
        .corner(t.radii().popover);
    m.draw(e, Some(drop), Vec::new())
}

/// [`popover`]'s material, edge and `drop` for a popup that sets its own
/// corner and has only the palette (the hover card, the writing popups).
pub fn popover_with<E: Styled>(e: E, p: &Palette, drop: BoxShadow) -> E {
    let m = Material::of(Surface::Popover, p);
    m.draw(e.border_1().border_color(p.edge()), Some(drop), Vec::new())
}

/// A toast: the material tinted with the theme's toast colour, its ink,
/// `toast.radius` and `toast.border`, and a shadow that falls below.
pub fn toast<E: Styled>(e: E, t: &Theme) -> E {
    let p = &t.palette;
    let m = Material::of(Surface::Toast, p);
    let drop = BoxShadow {
        color: black().opacity(0.1),
        offset: point(px(0.), px(4.)),
        blur_radius: px(6.),
        spread_radius: px(-1.),
        inset: false,
    };
    let edge = p.toast_ink.opacity(0.4);
    let e = crate::ornament::border(e.text_color(p.toast_ink), t.toast_border, edge)
        .corner(t.radii().toast);
    let rings = crate::ornament::border_rings(t.toast_border, edge, p.bg);
    m.draw(e, Some(drop), rings)
}

/// The capture panel's card (its own pop-up window, transparent around the
/// corners): the material tinted with the page, a visible edge and the
/// panel's corner. What lies under it is the desktop.
pub fn capture_card<E: Styled>(e: E, t: &Theme) -> E {
    let p = &t.palette;
    let m = Material::of(Surface::Capture, p);
    let e = e
        .corner(t.radii().capture_panel)
        .border_1()
        .border_color(p.edge())
        .text_color(p.ink);
    m.draw(e, None, Vec::new())
}

/// What follows the pointer while a row, a quote or a stop is dragged: a
/// dark pill, opaque under Reduce Transparency.
pub fn drag_chip_ground() -> Hsla {
    crate::a11y_display::surface(black().opacity(0.78), black())
}

/// A chip (a choice, a small button): `chip.radius`, `chip.border`, and
/// the accent (as readable text) when it's the chosen one.
pub fn chip<E: Styled>(e: E, t: &Theme, on: bool) -> E {
    chip_in(e, t, &t.palette, on)
}

/// [`chip`] on a ground of its own, with the palette that reads there
/// (`Palette::in_row`).
pub fn chip_in<E: Styled>(e: E, t: &Theme, p: &Palette, on: bool) -> E {
    let edge = if on { p.accent } else { p.edge() };
    let e = crate::ornament::border(e, t.chip_border, edge).corner(t.radii().chip);
    if on { e.text_color(p.accent_text()) } else { e }
}

/// A key cap ("⏎", "esc").
pub fn kbd<E: Styled>(e: E, t: &Theme) -> E {
    kbd_in(e, t, &t.palette)
}

/// [`kbd`] on a ground of its own, with the palette that reads there
/// (`Palette::in_row`).
pub fn kbd_in<E: Styled>(e: E, t: &Theme, p: &Palette) -> E {
    e.corner(t.radii().kbd)
        .border_1()
        .border_b_2()
        .border_color(p.edge())
        .text_color(p.ink)
}

/// The box around a text field: the theme's radius and a visible edge.
pub fn field_box<E: Styled>(e: E, t: &Theme) -> E {
    let p = &t.palette;
    e.corner(t.radii().field).border_1().border_color(p.edge())
}

/// --- material --- HIG 03:L-C, the glass-in-spirit material (the plan's
/// section 2, option B): one "regular" material for floating chrome, a
/// tint a little see-through, a 1 px highlight along its top edge and a
/// soft shadow. GPUI has no backdrop blur, so it is translucency without
/// blur, and only as see-through as lets its text read on the worst that
/// can lie beneath it (black or white: an image, the desktop under the
/// capture panel). Only this module can make one, and only the helpers
/// above draw one (`bar_group`, `sheet`, `card`, `popover`,
/// `popover_with`, `toast`, `capture_card`); `material_tests.rs` keeps
/// those out of content (the posts list's rows, the editor, the reader,
/// the stream, quote boxes, ornaments).
mod material {
    use gpui_kit::{BoxShadow, Hsla, Rgba, Styled, black, point, px, white};

    use crate::theme::{IC_EDGE, Palette, contrast, mix};

    /// The most see-through the regular variant gets: 15% of what is under
    /// it shows (the HIG's regular glass is for text-heavy chrome; there is
    /// no clear variant, as Burrow has no media chrome).
    pub(in crate::theme_ext) const MOST_SEE_THROUGH: f32 = 0.85;

    /// What floats.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(in crate::theme_ext) enum Surface {
        /// A toolbar group.
        Bar,
        /// A sheet or a floating card.
        Sheet,
        /// A menu, popup or hover card.
        Popover,
        /// A toast.
        Toast,
        /// The capture panel, over the desktop.
        Capture,
    }

    impl Surface {
        #[cfg(test)]
        pub(in crate::theme_ext) const ALL: [Surface; 5] = [
            Surface::Bar,
            Surface::Sheet,
            Surface::Popover,
            Surface::Toast,
            Surface::Capture,
        ];

        #[cfg(test)]
        pub(in crate::theme_ext) fn name(self) -> &'static str {
            match self {
                Surface::Bar => "bar",
                Surface::Sheet => "sheet",
                Surface::Popover => "popover",
                Surface::Toast => "toast",
                Surface::Capture => "capture",
            }
        }

        /// Its tint: the ground it had before it was a material, opaque.
        fn tint(self, p: &Palette) -> Hsla {
            let c = match self {
                Surface::Bar => p.bar,
                Surface::Sheet | Surface::Capture => p.bg,
                Surface::Popover => p.raised(),
                Surface::Toast => p.toast,
            };
            if c.a >= 1.0 {
                return c;
            }
            mix(Hsla { a: 1.0, ..p.bg }, Hsla { a: 1.0, ..c }, c.a)
        }

        /// The text it carries, each of which must read on it.
        pub(in crate::theme_ext) fn texts(self, p: &Palette) -> Vec<(&'static str, Hsla)> {
            match self {
                Surface::Bar => {
                    let b = p.on_bar();
                    vec![("ink", b.ink), ("label", b.muted)]
                }
                Surface::Sheet | Surface::Capture => vec![
                    ("ink", p.ink),
                    ("muted", p.muted),
                    ("placeholder", p.placeholder()),
                    ("accent text", p.accent_text()),
                    ("error text", p.over_text()),
                    ("warning text", p.warn_text()),
                    ("success text", p.green_text()),
                    ("waiting text", p.amber_text()),
                ],
                Surface::Popover => vec![
                    ("ink", p.ink),
                    ("muted", p.muted),
                    ("accent text", p.accent_text()),
                ],
                Surface::Toast => vec![("ink", p.toast_ink)],
            }
        }

        /// Where its Increase Contrast edge starts.
        fn line(self, p: &Palette) -> Hsla {
            match self {
                Surface::Bar => p.bar_line,
                _ => p.edge(),
            }
        }
    }

    /// The material for one surface in one palette.
    pub(in crate::theme_ext) struct Material {
        tint: Hsla,
        alpha: f32,
        highlight: Option<Hsla>,
        edge: Option<Hsla>,
        shadow: Option<BoxShadow>,
    }

    impl Material {
        /// `s`'s material in `p`: opaque under Reduce Transparency, under
        /// Increase Contrast (with an edge 3:1 from its tint, and the group
        /// 3:1 from the page by that edge or its tint) and behind another
        /// window, where it is flat too.
        pub(in crate::theme_ext) fn of(s: Surface, p: &Palette) -> Material {
            let tint = s.tint(p);
            let flat = p.behind;
            let opaque = flat || p.increased || crate::a11y_display::reduce_transparency();
            let alpha = if opaque {
                1.0
            } else {
                see_through(tint, &s.texts(p), p.text_min())
            };
            Material {
                tint,
                alpha,
                highlight: (!flat).then(|| highlight(p)),
                edge: p.increased.then(|| edge(s.line(p), tint, p.bg)),
                shadow: (!flat).then(|| soft(p)),
            }
        }

        /// Its ground: the tint at its alpha.
        pub(in crate::theme_ext) fn fill(&self) -> Hsla {
            Hsla {
                a: self.alpha,
                ..self.tint
            }
        }

        /// `e` on this material: its ground, then `drop` (the surface's own
        /// fall), its soft shadow, `rings` (a double border), and inside,
        /// its highlight and its Increase Contrast edge, which move nothing.
        pub(in crate::theme_ext) fn draw<E: Styled>(
            &self,
            e: E,
            drop: Option<BoxShadow>,
            rings: Vec<BoxShadow>,
        ) -> E {
            let inset = |color: Hsla, y: f32, spread: f32| BoxShadow {
                color,
                offset: point(px(0.), px(y)),
                blur_radius: px(0.),
                spread_radius: px(spread),
                inset: true,
            };
            let mut shadows: Vec<BoxShadow> = drop.into_iter().collect();
            shadows.extend(self.shadow.clone());
            shadows.extend(rings);
            shadows.extend(self.highlight.map(|c| inset(c, 1., 0.)));
            shadows.extend(self.edge.map(|c| inset(c, 0., 1.)));
            e.bg(self.fill()).shadow(shadows)
        }

        #[cfg(test)]
        pub(in crate::theme_ext) fn tint(&self) -> Hsla {
            self.tint
        }
        #[cfg(test)]
        pub(in crate::theme_ext) fn alpha(&self) -> f32 {
            self.alpha
        }
        #[cfg(test)]
        pub(in crate::theme_ext) fn highlight(&self) -> Option<Hsla> {
            self.highlight
        }
        #[cfg(test)]
        pub(in crate::theme_ext) fn edge(&self) -> Option<Hsla> {
            self.edge
        }
        #[cfg(test)]
        pub(in crate::theme_ext) fn shadow(&self) -> Option<BoxShadow> {
            self.shadow.clone()
        }
    }

    /// `fill` laid over `back` in linear light (`theme::mix` blends in
    /// sRGB; which a frame does isn't ours to say, so both are measured).
    fn over_linear(fill: Hsla, back: Hsla) -> Hsla {
        let lin = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let enc = |l: f32| {
            let v = if l <= 0.003_130_8 {
                l * 12.92
            } else {
                1.055 * l.powf(1. / 2.4) - 0.055
            };
            v.clamp(0., 1.)
        };
        let (f, b, a) = (fill.to_rgb(), back.to_rgb(), fill.a);
        let ch = |x: f32, y: f32| enc(lin(x) * a + lin(y) * (1. - a));
        Rgba {
            r: ch(f.r, b.r),
            g: ch(f.g, b.g),
            b: ch(f.b, b.b),
            a: 1.,
        }
        .into()
    }

    /// The least alpha, from [`MOST_SEE_THROUGH`] up, at which every one of
    /// `texts` reads at `min` on `tint` laid over black and over white, in
    /// either blend (rule 7 of the plan's section 2).
    fn see_through(tint: Hsla, texts: &[(&str, Hsla)], min: f32) -> f32 {
        let reads = |alpha: f32| {
            let fill = Hsla { a: alpha, ..tint };
            let grounds = [black(), white()].into_iter().flat_map(|back| {
                [
                    mix(back, Hsla { a: 1.0, ..fill }, alpha),
                    over_linear(fill, back),
                ]
            });
            grounds
                .collect::<Vec<_>>()
                .iter()
                .all(|g| texts.iter().all(|(_, t)| contrast(*t, *g) >= min))
        };
        let from = (MOST_SEE_THROUGH * 100.).round() as u32;
        (from..100)
            .map(|i| i as f32 / 100.)
            .find(|a| reads(*a))
            .unwrap_or(1.0)
    }

    /// The 1 px highlight along the top edge, inside: light catching it.
    fn highlight(p: &Palette) -> Hsla {
        Hsla {
            a: if p.dark { 0.12 } else { 0.6 },
            ..white()
        }
    }

    /// The material's own soft shadow, close under it.
    fn soft(p: &Palette) -> BoxShadow {
        BoxShadow {
            color: Hsla {
                a: if p.dark { 0.35 } else { 0.12 },
                ..black()
            },
            offset: point(px(0.), px(1.)),
            blur_radius: px(3.),
            spread_radius: px(0.),
            inset: false,
        }
    }

    /// An edge 3:1 from the tint inside it and, where one can be, from the
    /// page around it too: `line` when it is, else the tint moved toward
    /// that line, white or black until it is. Where none is (a mid-tone
    /// tint on a light page: Cutaway's meadow-green groups), one 3:1 from
    /// the tint, which itself then stands 3:1 from the page; else whichever
    /// of white and black stands furthest from the tint.
    fn edge(line: Hsla, tint: Hsla, page: Hsla) -> Hsla {
        let line = Hsla { a: 1.0, ..line };
        let both = |c: Hsla| contrast(c, tint).min(contrast(c, page));
        let inside = |c: Hsla| contrast(c, tint);
        let find = |least: &dyn Fn(Hsla) -> f32| {
            if least(line) >= IC_EDGE {
                return Some(line);
            }
            [line, white(), black()].into_iter().find_map(|to| {
                (1..=40)
                    .map(|i| mix(tint, to, i as f32 / 40.))
                    .find(|c| least(*c) >= IC_EDGE)
            })
        };
        find(&both).or_else(|| find(&inside)).unwrap_or_else(|| {
            if inside(white()) >= inside(black()) {
                white()
            } else {
                black()
            }
        })
    }
}

#[cfg(test)]
mod material_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::builtins;

    /// Every chrome pair these helpers hand out reads in every built-in:
    /// text 4.5:1 (secondary labels too), the caret 3:1, and hover / chosen
    /// grounds that show against the page.
    #[test]
    fn chrome_pairs_read_in_every_builtin() {
        let t = builtins();
        let mut bad = Vec::new();
        for id in t.registry.ids() {
            let p = t.get(&id).palette;
            let mut need = |what: &str, fg: Hsla, bg: Hsla, min: f32| {
                let c = contrast(fg, bg);
                if c < min {
                    bad.push(format!("{id}: {what} {c:.2} < {min}"));
                }
            };
            need("accent text", p.accent_text(), p.bg, TEXT);
            need("error text", p.over_text(), p.bg, TEXT);
            need("warning text", p.warn_text(), p.bg, TEXT);
            need("success text", p.green_text(), p.bg, TEXT);
            need("muted on page", p.muted, p.bg, TEXT);
            need("placeholder", p.placeholder(), p.bg, TEXT);
            need("caret", p.caret(), p.bg, MARK);
            need("ink on chosen row", p.ink, p.pick(), TEXT);
            need("muted on chosen row", p.muted, p.pick(), TEXT);
            need("ink on hover", p.ink, p.hover(), TEXT);
            need("chosen row shows", p.pick(), p.bg, 1.08);
            need("chosen row shows in a popover", p.pick(), p.raised(), 1.08);
            need("hover shows", p.hover(), p.bg, 1.05);
            need("hover shows in a popover", p.hover(), p.raised(), 1.05);
            need("edge shows", p.edge(), p.bg, 1.5);
            need("ink on popover", p.ink, p.raised(), TEXT);
            need("muted on popover", p.muted, p.raised(), TEXT);
            need("ink on panel", p.ink, p.panel(), TEXT);
            let (tip, tip_ink) = p.tip();
            need("tooltip", tip_ink, tip, TEXT);
            need("toast", p.toast_ink, p.toast, TEXT);
            let st = p.on_status();
            need("status text", st.muted, p.status, TEXT);
            need("status error", p.on_status_text(p.over), p.status, TEXT);
            need("status warning", p.on_status_text(p.warn), p.status, TEXT);
            need("status link", p.on_status_text(p.accent), p.status, TEXT);
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn readable_keeps_colours_that_already_read() {
        let p = builtins().get("light").palette;
        assert_eq!(readable(p.ink, p.bg, TEXT), p.ink);
        assert_eq!(p.accent_text(), p.accent);
        // Konkan's lantern row is dark: menus on the page don't use it.
        let k = builtins().get("konkan").palette;
        assert_ne!(k.pick(), k.sel);
    }
}
