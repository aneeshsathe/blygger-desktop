//! --- writing additions --- Edit › Link from Clipboard (blygger-studio
//! 0.83's "link from clipboard", `authoring.tsx:333-341,494-502`, other
//! repo: blygger-studio; the parity audit's WP4): the clipboard's URL, its
//! trackers stripped, over the selected words as `[words](url)`, or at the
//! caret as `<url>`. The rules are `blyg_core::links::clip`, the studio's
//! `links.ts`, shared with the web app.
//!
//! Where the studio can't read the clipboard, or it holds no URL, it asks
//! for one to be typed. The desktop always reads it, so a clipboard with no
//! URL says so instead, and nothing changes.

use super::*;
use blyg_core::links::clip;

gpui_kit::actions!(blygger, [LinkFromClipboard]);

/// The studio's toast (`linkToast`), as Burrow's toasts start: capitalised.
fn toast_title(removed: usize, linked: bool) -> String {
    let t = clip::link_toast(removed, linked);
    let mut c = t.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

impl MainView {
    /// Hook (`menu_actions`): this file's action.
    pub(super) fn clip_link_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        d.on_action(cx.listener(|this, _: &LinkFromClipboard, window, cx| {
            this.link_from_clipboard(window, cx)
        }))
    }

    /// Edit › Link from Clipboard.
    pub(crate) fn link_from_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.current.is_none() {
            return self.show_toast("Open or create a post first", None, cx);
        }
        let raw = cx
            .read_from_clipboard()
            .and_then(|c| c.text())
            .unwrap_or_default();
        if !clip::is_url(&raw) {
            return self.show_toast(
                "The clipboard doesn't hold a URL",
                Some("Copy a web address first. Its trackers are stripped.".into()),
                cx,
            );
        }
        let (text, sel) = {
            let s = self.editor.read(cx);
            (s.value().to_string(), s.selected_range())
        };
        let (start, end) = (sel.start.min(sel.end), sel.start.max(sel.end));
        match clip::insert_link(&text, start, end, &raw) {
            Some(r) => {
                self.splice_editor(&text, &r.text, Some(r.caret), window, cx);
                self.show_toast(toast_title(r.removed, r.linked), None, cx);
            }
            None => self.show_toast("That isn't a URL", None, cx),
        }
    }
}
