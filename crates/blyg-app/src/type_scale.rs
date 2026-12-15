//! The interface's type scale (HIG `01:A17`): the sizes its text comes in,
//! and the one number they all grow by.
//!
//! A size is a [`TextSize`], drawn with [`UiText::ui_text`]. It is given to
//! GPUI in rems, and [`apply`] sets the window's rem, so a label needs
//! neither `cx` nor the scale to follow the setting. At 100% a rem is 16 px
//! and every size draws exactly as `px(N)` did: 16 is a power of two, so
//! `N / 16 * 16` is `N` to the bit.
//!
//! This is text size, not zoom: text and what holds one line of it grow
//! ([`len`], [`grown`]); padding, gaps, radii and pane widths stay.
//!
//! Every view sizes its text here: clippy refuses GPUI's `.text_size(…)`
//! anywhere else (`clippy.toml`), so no text goes below [`FLOOR_PT`].
//! [`apply`] gives each window the prefs' scale as it opens and when they
//! change: `ui-text-size`, Settings › INTERFACE SIZE.

use gpui_kit::{AbsoluteLength, Pixels, Rems, Styled, Window, phi, px, rems};

/// GPUI's rem, in pixels, at 100%.
const BASE_REM: f32 = 16.;

/// The smallest interface text: the HIG's macOS minimum.
pub(crate) const FLOOR_PT: f32 = 10.;

/// Declares the sizes once: the enum, the list of them all, and each one's
/// points. `scripts/type-scale-codemod.py` reads the rows too.
macro_rules! text_sizes {
    ($($(#[$doc:meta])* $name:ident = $pt:literal,)*) => {
        /// The sizes interface text comes in, smallest first.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum TextSize { $($(#[$doc])* $name,)* }

        impl TextSize {
            /// Smallest first.
            pub(crate) const ALL: &[TextSize] = &[$(TextSize::$name,)*];

            /// The size at 100%, in points.
            pub(crate) const fn pt(self) -> f32 {
                match self { $(TextSize::$name => $pt,)* }
            }
        }
    };
}

text_sizes! {
    /// Counts, the side tabs' labels.
    Caption = 10.0,
    /// Hints and meta lines.
    CaptionLarge = 10.5,
    /// Secondary labels, menu headings.
    Small = 11.0,
    /// The usual chrome size: toolbar labels, chips.
    Label = 11.5,
    /// Rows and buttons.
    Callout = 12.0,
    CalloutLarge = 12.5,
    /// The body of a sheet or a list.
    Body = 13.0,
    BodyLarge = 13.5,
    /// Glyphs and emphasised rows.
    Emphasis = 14.0,
    Title3 = 15.0,
    Lead = 16.0,
    Title2 = 17.0,
    Display20 = 20.0,
    Display21 = 21.0,
    Title1 = 22.0,
    LargeTitle = 26.0,
    Display28 = 28.0,
    Display40 = 40.0,
}

impl TextSize {
    /// The size GPUI draws, which follows the window's scale.
    pub(crate) fn rems(self) -> Rems {
        len(self.pt())
    }

    /// The size at `scale`, for `shape_line` and arithmetic.
    pub(crate) fn px(self, scale: UiScale) -> Pixels {
        px(self.pt() * scale.0)
    }
}

/// How much larger than designed the interface's text is: 1.0 to 2.0. Made
/// by [`UiScale::from_percent`], so a bare number is never trusted past it.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct UiScale(f32);

impl UiScale {
    pub(crate) const DEFAULT: Self = Self(1.);

    /// The sizes Settings offers, in percent.
    pub(crate) const STEPS: &[u16] = &[100, 110, 125, 150, 175, 200];

    /// `p` percent, to a whole one, held between 100 and 200 (a NaN is 100).
    pub(crate) fn from_percent(p: f32) -> Self {
        if p.is_nan() {
            return Self::DEFAULT;
        }
        Self(p.round().clamp(100., 200.) / 100.)
    }

    /// The percentage to show, rounded.
    pub(crate) fn percent(self) -> u16 {
        (self.0 * 100.).round() as u16
    }

    /// The one `window` draws at ([`apply`]), for what has no view's prefs.
    pub(crate) fn of(window: &Window) -> Self {
        Self(f32::from(window.rem_size()) / BASE_REM)
    }

    pub(crate) fn get(self) -> f32 {
        self.0
    }

    /// Larger than designed: where a row may wrap, which at 100% it doesn't.
    pub(crate) fn is_large(self) -> bool {
        self > Self::DEFAULT
    }

    /// The sizes Settings offers, smallest first: [`Self::STEPS`], and the
    /// `kept` one where the config file has another.
    pub(crate) fn offered(kept: Self) -> Vec<Self> {
        let steps = Self::STEPS.iter();
        let mut all: Vec<_> = steps.map(|s| Self::from_percent(f32::from(*s))).collect();
        if !all.contains(&kept) {
            let at = all.iter().filter(|s| **s < kept).count();
            all.insert(at, kept);
        }
        all
    }
}

/// How Burrow sizes text. GPUI's own `.text_size(…)` is for this trait only.
#[expect(
    clippy::disallowed_methods,
    reason = "the one place a size reaches GPUI"
)]
pub(crate) trait UiText: Styled + Sized {
    /// Interface text: on the scale, follows the setting.
    fn ui_text(self, size: TextSize) -> Self {
        self.text_size(size.rems())
    }

    /// Interface text whose size is computed (the Agentic page's larger
    /// type, the posts list's, which follows the writing size too). At least
    /// 10 pt, then follows the setting.
    fn ui_text_pt(self, pt: f32) -> Self {
        self.text_size(len(pt.max(FLOOR_PT)))
    }

    /// Text whose size is set elsewhere (the writing size and what derives
    /// from it) or is part of a fixed drawing (an avatar's initial). At
    /// least 10 pt; doesn't follow the setting.
    fn content_text(self, pt: f32) -> Self {
        self.text_size(px(pt.max(FLOOR_PT)))
    }
}

impl<T: Styled> UiText for T {}

/// A length that grows in proportion to the text: an icon beside a label,
/// a box around a count.
pub(crate) fn len(pt: f32) -> Rems {
    rems(pt / BASE_REM)
}

/// A box `base_pt` high at 100% around one line of `text` at GPUI's own line
/// height (a box that sets another isn't this): it grows by what the line
/// grows, so its padding stays.
pub(crate) fn grown(base_pt: f32, text: TextSize, scale: UiScale) -> Pixels {
    px(base_pt) + line(text.pt(), scale) - line(text.pt(), UiScale::DEFAULT)
}

/// The height of a line of `pt` text at GPUI's own line height.
pub(crate) fn line(pt: f32, scale: UiScale) -> Pixels {
    let size = AbsoluteLength::Pixels(px(pt * scale.0));
    // As `TextStyle::line_height_in_pixels` rounds it.
    phi().to_pixels(size, px(BASE_REM)).round()
}

/// The one place a window learns the scale. Whether it was another one.
pub(crate) fn apply(scale: UiScale, window: &mut Window) -> bool {
    let rem = px(BASE_REM * scale.0);
    if window.rem_size() == rem {
        return false;
    }
    window.set_rem_size(rem);
    window.refresh();
    true
}
