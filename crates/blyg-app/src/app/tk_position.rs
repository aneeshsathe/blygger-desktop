//! A plain warning above the text when an edit would move a generated TK
//! scope's AI label onto other words (blygger-studio#226).
//!
//! The blyg keeps each generated scope's record by its place among the
//! post's scopes, and doesn't move it when the text changes
//! (`blyg_core::tk_order`). So a scope typed in front of a generated one
//! makes hand-written words publish labelled as generated, and the
//! model's words publish without a label. The editor says so as soon as
//! the text would do it, names the scopes, and says what to do instead. It
//! never stops the edit or the save: it's a warning, not a dialog.
//!
//! The comparison is with the text the editor was given (opening the
//! post, or the blyg replacing it), whose generated scopes are the ones
//! Burrow tracks for it (`Backend::tracked_tk_provenance`), or, with
//! nothing tracked, every scope with an output: the blyg may hold a
//! record for any of them.
//!
//! Studio 0.79.1 keeps each record with its scope as it moves, so on such
//! a blyg nothing is mislabelled and the editor says nothing
//! (`Backend::tk_records_follow_content`, gated on an operation that came
//! with it: `blyg_core::tk_order::RECORDS_FOLLOW_CONTENT_OPERATION`).

use crate::theme_ext::Round as _;
use crate::type_scale::{TextSize, UiText as _};
use blyg_core::tk_order::{Shift, position_shift};

use super::*;

/// The warning's words for `shift` (`blyg_core::tk_order`, shared with
/// the web).
pub(crate) fn warning_text(shift: &Shift) -> String {
    blyg_core::tk_order::warning_text(shift)
}

use blyg_core::tk_order::generated_flags;

impl MainView {
    /// The editor was given `text` (a post opened, or the blyg's copy
    /// replacing it): the scopes as the blyg keeps their records.
    pub(super) fn tk_rebase(&mut self, text: &str) {
        let base = self.current.as_ref().and_then(|item| {
            // A blyg that moves records with their scopes mislabels nothing.
            if !text.contains("[TK]") || self.backend.tk_records_follow_content() {
                return None;
            }
            let flags = generated_flags(self.backend.tracked_tk_provenance(&item.local_id), text);
            flags.iter().any(|g| *g).then(|| (text.to_string(), flags))
        });
        self.studio.guards.tk_baseline = base;
    }

    /// The warning for the text in the editor now, if it moves a label.
    pub(crate) fn tk_position_warning(&self, cx: &App) -> Option<String> {
        let (old, flags) = self.studio.guards.tk_baseline.as_ref()?;
        self.current.as_ref()?;
        let editor = self.editor.read(cx);
        let now = editor.value();
        if now.as_ref() == old.as_str() {
            return None;
        }
        position_shift(old, flags, &now).map(|s| warning_text(&s))
    }

    /// The warning, drawn above the text while it applies.
    pub(super) fn render_tk_position_warning(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let text = self.tk_position_warning(cx)?;
        let p = self.palette.on_page();
        Some(
            div()
                .id("tk-position-warning")
                .debug_selector(|| "tk-position-warning".into())
                .flex_none()
                .mx(px(20.))
                .mt(px(6.))
                .px(px(10.))
                .py(px(6.))
                .corner(self.theme.radii().control)
                .border_1()
                .border_color(p.over)
                .font_family(self.chrome())
                .ui_text(TextSize::Callout)
                .text_color(p.over_text())
                .child(text)
                .into_any_element(),
        )
    }
}
