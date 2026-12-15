//! Every font Burrow offers is drawn in itself (macOS).
//!
//! GPUI draws a family it can't find in a fallback and says so only in a log:
//! "New York" was offered and drawn in Helvetica, as macOS doesn't find its own
//! New York by that name. GPUI's test text system knows no fonts, so
//! these ask the one the app runs on (`AppleTextSystem`), below the fallback:
//! `font_id` fails on a family that isn't there.
//!
//! Windows' fonts aren't checked: its text system needs a D3D device.

#[cfg(target_os = "macos")]
pub(crate) use mac::system_width;

#[cfg(target_os = "macos")]
mod mac {
    use gpui_apple::AppleTextSystem;
    use gpui_kit::{Font, FontRun, PlatformTextSystem, font, px};

    use crate::fonts::Bundle;
    use crate::prefs::{FontChoice, UI_FONTS, WRITING_FONTS, find};

    /// The app's text system, with `bundles` registered as `fonts::ensure` does.
    fn text_system(bundles: &[Bundle]) -> AppleTextSystem {
        let ts = AppleTextSystem::new();
        for b in bundles {
            let files = b.files().iter().map(|f| (*f).into()).collect();
            ts.add_fonts(files).expect("a bundled font");
        }
        ts
    }

    const BUNDLES: [Bundle; 5] = [
        Bundle::Literata,
        Bundle::Inter,
        Bundle::SourceSerif,
        Bundle::Quattro,
        Bundle::EtBook,
    ];

    fn line_width(ts: &AppleTextSystem, font: &Font, text: &str, pt: f32) -> Option<f32> {
        let run = FontRun {
            len: text.len(),
            font_id: ts.font_id(font).ok()?,
        };
        Some(ts.layout_line(text, px(pt), &[run]).width.into())
    }

    /// `text`'s width as the app draws it in a font macOS has (its tracking and
    /// optical size included).
    pub(crate) fn system_width(choice: FontChoice, text: &str, pt: f32) -> f32 {
        line_width(&text_system(&[]), &font(choice.family), text, pt)
            .unwrap_or_else(|| panic!("{} isn't on this Mac", choice.family))
    }

    const SAMPLE: &str = "Hamburgefonstiv, quickly 0123";

    /// What is wrong with `family` as a font to offer: it isn't there, or it is
    /// GPUI's fallback under another name.
    fn fault(ts: &AppleTextSystem, family: &'static str) -> Option<&'static str> {
        let Some(own) = line_width(ts, &font(family), SAMPLE, 19.) else {
            return Some("not found, so drawn in a fallback");
        };
        let fallback = line_width(ts, &font("Helvetica"), SAMPLE, 19.).expect("Helvetica");
        (own == fallback).then_some("as wide as Helvetica")
    }

    #[test]
    fn every_font_offered_is_drawn_in_itself() {
        let ts = text_system(&BUNDLES);
        let bad: Vec<_> = WRITING_FONTS
            .iter()
            .chain(UI_FONTS)
            .filter_map(|f| Some((f.label, f.family, fault(&ts, f.family)?)))
            .collect();
        assert!(bad.is_empty(), "{bad:#?}");
        // The faces the Site page previews a blyg's typefaces in.
        for f in blyg_core::site::FONTS {
            assert_eq!(fault(&ts, f.mac), None, "{} ({})", f.mac, f.label);
        }
        // The check itself: a family that isn't there is caught.
        assert!(fault(&ts, "No Such Family").is_some());
    }

    /// Bold and italic are New York's own, not the upright regular again.
    #[test]
    fn new_york_has_its_bold_and_italic() {
        let ts = text_system(&[]);
        let ny = font(find(WRITING_FONTS, "New York").expect("offered").family);
        let id = |f: Font| ts.font_id(&f).expect("New York");
        let ids = [id(ny.clone()), id(ny.clone().bold()), id(ny.italic())];
        assert!(
            ids[0] != ids[1] && ids[0] != ids[2] && ids[1] != ids[2],
            "{ids:?}"
        );
    }

    /// A config or theme that says `New York` still means it, in Settings under
    /// that name.
    #[test]
    fn new_york_keeps_its_name() {
        for list in [WRITING_FONTS, UI_FONTS] {
            assert_eq!(find(list, "new york").expect("offered").label, "New York");
        }
    }
}
