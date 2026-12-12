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

use blyg_core::tk_order::{Shift, position_shift};

use super::*;

/// "TK 1", "TK 1 and TK 3", "TK 1, TK 2 and TK 3" (1-based, as a writer
/// counts them).
fn names(scopes: &[usize]) -> String {
    let n: Vec<String> = scopes.iter().map(|i| format!("TK {}", i + 1)).collect();
    match n.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The warning's words for `shift`.
pub(crate) fn warning_text(shift: &Shift) -> String {
    let mut out = String::from(
        "⚠ Your blyg keeps each generated TK's AI label by its place among the post's TK scopes, \
         and this edit moves them. ",
    );
    let wrong = names(&shift.mislabelled);
    let lost = names(&shift.unlabelled);
    match (wrong.is_empty(), lost.is_empty()) {
        (false, false) => out.push_str(&format!(
            "As it stands, {wrong} would publish labelled as generated, and {lost} without its label. "
        )),
        (false, true) => out.push_str(&format!(
            "As it stands, {wrong} would publish labelled as generated. "
        )),
        (true, false) => {
            out.push_str(&format!("As it stands, {lost} would publish without its label. "))
        }
        (true, true) => {}
    }
    out.push_str("Add new TK scopes after the generated ones instead.");
    out
}

/// Which scopes of `text` the blyg holds a generation record for, as far
/// as Burrow knows.
fn generated_flags(
    tracked: Option<(String, Vec<Option<blyg_core::ScopeProvenance>>)>,
    text: &str,
) -> Vec<bool> {
    let from_tracking = tracked.and_then(|(keyed, scopes)| {
        let scopes = if keyed == text {
            scopes
        } else {
            blyg_core::tk::remap(&keyed, &scopes, text)?
        };
        Some(scopes.iter().map(Option::is_some).collect::<Vec<_>>())
    });
    from_tracking.unwrap_or_else(|| {
        blyg_core::tk::parse(text)
            .unwrap_or_default()
            .iter()
            .map(|s| s.output.is_some())
            .collect()
    })
}

impl MainView {
    /// The editor was given `text` (a post opened, or the blyg's copy
    /// replacing it): the scopes as the blyg keeps their records.
    pub(super) fn tk_rebase(&mut self, text: &str) {
        let base = self.current.as_ref().and_then(|item| {
            if !text.contains("[TK]") {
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
                .rounded(px(self.theme.corner(6.)))
                .border_1()
                .border_color(p.over)
                .font_family(self.chrome())
                .text_size(px(12.))
                .text_color(p.over_text())
                .child(text)
                .into_any_element(),
        )
    }
}
