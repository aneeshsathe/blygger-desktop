//! HIG 03:M-H: the accent colour the user chose for the system.
//!
//! The HIG's *color* page: an app's own accent is for when the setting is
//! "multicolor"; any other value replaces it. So the reading is a colour,
//! or `None` for Multicolour, and a theme that follows the system
//! (`theme::Themes::pick_for`) draws with its own accent at `None`.
//!
//! - **macOS**: `NSColor.controlAccentColor` is a colour even at
//!   Multicolour (the system's blue, for an app that ships no accent
//!   asset), so it can't say which it is. `NSTintConfiguration` can: its
//!   header documents that a tint with a *preferred* colour uses that
//!   colour "when the system Accent Color is configured to "Multicolor"" and
//!   otherwise "defers to the Accent Color", and that
//!   `equivalentContentTintColor` is the tint in effect. Two tints made
//!   with different preferred colours therefore differ only at
//!   Multicolour, and otherwise both are the accent ([`from_tints`]). It is
//!   resolved in the light and the dark appearance, as some accents differ.
//! - **Windows**: `UISettings.GetColorValue(UIColorType.Accent)`. Windows
//!   has no Multicolour: there is always an accent.
//!
//! `a11y_display` calls [`read`], keeps the value, and re-reads it when the
//! system says it changed (Windows: every two seconds; a failed read keeps
//! the last value, [`after_read`]), with the dev flag
//! `BLYGGER_SYSTEM_ACCENT` over it. What this doesn't do: the highlight
//! colour (selected text takes the accent), and Windows' accent shades.

use blyg_core::config::theme::{AccentChoice, Rgba};

/// The system's accent, for a light and for a dark ground (opaque).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemAccent {
    pub light: Rgba,
    pub dark: Rgba,
}

impl SystemAccent {
    /// One colour on either ground.
    pub fn same(c: Rgba) -> SystemAccent {
        SystemAccent { light: c, dark: c }
    }

    /// The accent on a dark ground or a light one.
    pub fn on(self, dark: bool) -> Rgba {
        if dark { self.dark } else { self.light }
    }

    /// `BLYGGER_SYSTEM_ACCENT`'s value: `multicolor` (or `multicolour`)
    /// or a colour.
    pub fn parse_flag(v: &str) -> Result<Option<SystemAccent>, String> {
        let word = v.trim().to_ascii_lowercase();
        if word == "multicolor" || word == "multicolour" {
            return Ok(None);
        }
        match AccentChoice::parse(v) {
            Ok(AccentChoice::Color(c)) => Ok(Some(SystemAccent::same(c))),
            _ => Err(format!("{v}: say multicolor or a colour like #953d96")),
        }
    }
}

/// The accent, from two tints made with different preferred colours: the
/// colour they agree on, or `None` (Multicolour) when they differ.
#[cfg(any(target_os = "macos", test))]
pub fn from_tints(a: Option<Rgba>, b: Option<Rgba>) -> Option<Rgba> {
    a.filter(|_| a == b)
}

/// What the system's accent is after a [`read`], given what it was `last`:
/// a read that failed changes nothing.
pub fn after_read(
    last: Option<SystemAccent>,
    read: Option<Option<SystemAccent>>,
) -> Option<SystemAccent> {
    read.unwrap_or(last)
}

/// The system's accent now (`Some(None)`: Multicolour). `None` when it
/// couldn't be read: off the main thread, which AppKit's colours are for.
#[cfg(target_os = "macos")]
pub fn read() -> Option<Option<SystemAccent>> {
    mac::read()
}

/// The system's accent now (main thread, where GPUI has started OLE);
/// `None` when Windows couldn't say. It has no Multicolour.
#[cfg(target_os = "windows")]
pub fn read() -> Option<Option<SystemAccent>> {
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    let c = UISettings::new()
        .and_then(|s| s.GetColorValue(UIColorType::Accent))
        .ok()?;
    let rgba = u32::from_be_bytes([c.R, c.G, c.B, 0xff]);
    Some(Some(SystemAccent::same(Rgba(rgba))))
}

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::Cell;

    use blyg_core::config::theme::Rgba;
    use objc2_app_kit::{
        NSAppearance, NSAppearanceName, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSColor,
        NSColorSpace, NSTintConfiguration,
    };

    use super::{SystemAccent, from_tints};

    pub(super) fn read() -> Option<Option<SystemAccent>> {
        objc2::MainThreadMarker::new()?;
        #[expect(unsafe_code, reason = "Cocoa FFI: AppKit's appearance names")]
        // SAFETY: AppKit's own constants, set before any code of ours runs.
        let (aqua, dark_aqua) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
        let pair = accent_in(aqua).zip(accent_in(dark_aqua));
        Some(pair.map(|(light, dark)| SystemAccent { light, dark }))
    }

    /// The accent as `appearance` draws it; `None` at Multicolour.
    fn accent_in(appearance: &NSAppearanceName) -> Option<Rgba> {
        let got = Cell::new(None);
        let resolve = || got.set(from_tints(tint(1.0, 0.0), tint(0.0, 1.0)));
        NSAppearance::appearanceNamed(appearance)?
            .performAsCurrentDrawingAppearance(&block2::StackBlock::new(resolve));
        got.get()
    }

    /// The tint in effect when this red and green is the preferred colour.
    fn tint(red: f64, green: f64) -> Option<Rgba> {
        let preferred = NSColor::colorWithSRGBRed_green_blue_alpha(red, green, 0.0, 1.0);
        let c = NSTintConfiguration::tintConfigurationWithPreferredColor(&preferred)
            .equivalentContentTintColor()?
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
        let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        Some(Rgba(u32::from_be_bytes([
            byte(c.redComponent()),
            byte(c.greenComponent()),
            byte(c.blueComponent()),
            0xff,
        ])))
    }
}
