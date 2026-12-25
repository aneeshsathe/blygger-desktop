//! --- writing additions --- Post › Mark Selection as Generated
//! (blygger-studio 0.83 `authoring.tsx:2818-2849`, other repo:
//! blygger-studio; the parity audit's WP4): text another tool generated
//! and you pasted in, disclosed as generated. The selection becomes
//! `[TK]impyrt=…[/TK]` (decision #37, `blyg_render::mark_imported`): no
//! model filled in, no sources declared, which the author may add as
//! `[TK]impyrt <model> ![[id]]=…`. The blyg reads the form itself (contract
//! 7: it records the disclosure from the text, and takes none from a
//! client), so nothing else is recorded here; no AI runs, and the
//! `hig_ai_disclosure` law has nothing to ask of it. The editor draws the
//! markers quietly, as it does for Burrow's own generated text.
//!
//! Done, it says "Marked as generated" (a toast, polite). A selection of
//! only spaces is refused with a reason, where the studio would mark it:
//! a disclosure around nothing says nothing.
//!
//! Scopes don't nest (studio#184): a selection that holds one asks first,
//! in the studio's words, and only a yes marks the text around it
//! (`blyg_render::mark_imported_around`), and only if the text is as it was
//! when asked.

use super::*;

gpui_kit::actions!(blygger, [MarkSelectionGenerated]);

/// The studio's toast with nothing selected.
pub(crate) const SELECT_FIRST: &str = "Select the pasted generated text first, then mark it.";

/// Burrow's refusal of a selection of only spaces and line breaks (the
/// studio marks it; an empty disclosure says nothing).
pub(crate) const ONLY_SPACES: &str = "The selection is only spaces: select the generated text itself";

/// What a mark says when done, politely (a toast, which a screen reader
/// hears without the focus moving).
pub(crate) const MARKED: &str = "Marked as generated";

/// The studio's button, in a menu item's case.
pub(crate) const AROUND: &str = "Mark the Text Around It";

/// The question for a selection holding `n` scopes: its title and body, as
/// the studio asks it.
pub(crate) fn question(n: usize) -> (String, String) {
    if n == 1 {
        (
            "The selection holds a TK scope, and scopes don't nest".into(),
            "Mark the text around it as generated instead? The scope stays as it is.".into(),
        )
    } else {
        (
            format!("The selection holds {n} TK scopes, and scopes don't nest"),
            "Mark the text around them as generated instead? The scopes stay as they are.".into(),
        )
    }
}

impl MainView {
    /// Hook (`menu_actions`): this file's action.
    pub(super) fn mark_generated_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        d.on_action(cx.listener(|this, _: &MarkSelectionGenerated, window, cx| {
            this.mark_selection_generated(window, cx)
        }))
    }

    /// Post › Mark Selection as Generated.
    pub(crate) fn mark_selection_generated(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.current.is_none() {
            return self.show_toast("Open or create a post first", None, cx);
        }
        let (text, sel) = {
            let s = self.editor.read(cx);
            (s.value().to_string(), s.selected_range())
        };
        let (start, end) = (sel.start.min(sel.end), sel.start.max(sel.end));
        if start == end {
            return self.show_toast(SELECT_FIRST, None, cx);
        }
        if text
            .get(start..end)
            .is_some_and(|t| t.trim().is_empty())
        {
            return self.show_toast(ONLY_SPACES, None, cx);
        }
        let inner = blyg_render::scopes_within(&text, start, end);
        if inner.is_empty() {
            let marked = blyg_render::mark_imported(&text, start, end);
            self.splice_editor(&text, &marked, None, window, cx);
            return self.show_toast(MARKED, None, cx);
        }
        let (title, body) = question(inner.len());
        let answer = window.prompt(
            PromptLevel::Warning,
            &title,
            Some(&body),
            &[AROUND, "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await != Ok(0) {
                return;
            }
            let _ = this.update_in(cx, |v, window, cx| {
                // Only the text that was asked about.
                if v.editor.read(cx).value() != text {
                    return;
                }
                let marked = blyg_render::mark_imported_around(&text, start, end);
                v.splice_editor(&text, &marked, None, window, cx);
                v.show_toast(MARKED, None, cx);
            });
        })
        .detach();
    }
}
