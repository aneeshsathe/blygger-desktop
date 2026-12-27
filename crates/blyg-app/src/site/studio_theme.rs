//! --- studio theme --- Blyg › Site… › Appearance's "Studio theme": the
//! palette the blyg's own web studio wears, its reader included
//! (`studioTheme`, studio 0.72; blygger-studio v0.83.0, other repo:
//! blygger-studio: `src/ui/settings.tsx:1925-1965`, `StudioThemeField`).
//! The studio's choices in its order and words (`site::studio_theme_choices`):
//! "Same as public" (empty, the default) wears the public theme, then Auto,
//! each preset, and the custom palette once there is one.
//!
//! It changes neither the public pages nor Burrow's own look (Settings ›
//! Appearance). Shown where the blyg reports it; Save sends it only when it
//! changed (`SiteConfig::patch`).

use blyg_core::site::{self, CustomTheme, SiteConfig};
use gpui_kit::*;

use super::Sheet;
use crate::app::MainView;
use crate::theme::Palette;

/// The palettes a theme id shows (the dark companion's too, where it
/// follows the reader's light or dark preference): `auto` both defaults, a
/// preset its own, `custom` the blyg's custom palette.
fn palettes(id: &str, form: &SiteConfig) -> (CustomTheme, Option<CustomTheme>) {
    match id {
        "auto" => (site::auto_palette(false), Some(site::auto_palette(true))),
        site::CUSTOM_THEME_ID => match (
            form.custom_theme.clone().flatten(),
            form.custom_theme_dark.clone().flatten(),
        ) {
            (Some(l), d) => (l, d),
            (None, _) => (site::auto_palette(false), None),
        },
        preset => (site::custom_from_preset(preset), None),
    }
}

/// What the studio theme is, under its heading: the blyg's web studio
/// (not Burrow, whose look is in Settings), and how to give it colours of
/// your own (0.39 user test: "This studio" read as Burrow).
pub(super) fn hint() -> &'static str {
    "The colours of your blyg's web studio and its reader (in a browser). “Same as public” \
     wears your public theme. For colours of your own, make a custom palette under Public \
     theme (choose Custom there), and choose it here. Your public pages and Burrow's own look \
     stay as they are."
}

impl MainView {
    /// The studio theme's heading, its words, and a swatch per choice
    /// ("Same as public" drawn in the public theme's colours).
    pub(super) fn site_studio_theme(&self, s: &Sheet, p: Palette, cx: &mut Context<Self>) -> Div {
        let f = &s.form;
        let chosen = f.studio_theme.clone().unwrap_or_default();
        let public = f.theme.clone().unwrap_or_else(|| "auto".into());
        // The studio's "Studio theme — this studio and its reader".
        let heading = site::STUDIO_THEME_LABEL
            .split(" — ")
            .next()
            .unwrap_or(site::STUDIO_THEME_LABEL);
        let swatches = site::studio_theme_choices(f)
            .into_iter()
            .map(|(id, label)| {
                let shown = if id.is_empty() {
                    public.as_str()
                } else {
                    id.as_str()
                };
                let name = if id.is_empty() { "same" } else { id.as_str() };
                let selector = format!("site-studio-theme-{name}");
                let on = chosen == id;
                self.site_swatch_for(
                    SharedString::from(format!("site.studio-theme-{name}")),
                    &label,
                    palettes(shown, f),
                    on,
                    move |this, _, cx| {
                        let id = id.clone();
                        this.site_edit(cx, |s| s.form.studio_theme = Some(id));
                    },
                    cx,
                )
                .debug_selector(move || selector.clone())
            });
        // Where it is, for the `site-studio-theme` scene's scroll.
        let at = s.studio_at.clone();
        div()
            .relative()
            .child(
                canvas(move |b, _, _| at.set(Some(b)), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(self.site_heading(heading, p))
            .child(self.site_hint(hint(), p))
            .child(
                crate::a11y::radio_group("site.studio-themes", "Studio theme")
                    .mt(px(6.))
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .children(swatches),
            )
    }
}
