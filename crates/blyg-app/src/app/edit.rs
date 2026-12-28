//! --- edit --- The menu bar's commands the main window answers that aren't
//! another feature's (the HIG plan's `02:T4`, `T5`, `T8`): ⌘. Cancel,
//! Paste and Match Style, Check Document Now, and the toggles' state the
//! bar shows (`menu_bar::Toggles`). Find is `find.rs`.

use super::*;

gpui_kit::actions!(blygger, [Cancel, PasteAndMatchStyle, CheckDocumentNow]);

// --- system entry --- Share…, Print…, `blygger://` routes, notifications.
#[path = "system_entry.rs"]
pub(crate) mod system_entry;
#[cfg(test)]
#[path = "system_entry_tests.rs"]
mod system_entry_tests;
// --- writing additions --- the studio's writing commands (parity WP4),
// each in its own file
#[path = "attach.rs"]
pub(crate) mod attach;
#[cfg(test)]
#[path = "attach_mov_tests.rs"]
mod attach_mov_tests;
#[path = "clip_link.rs"]
pub(crate) mod clip_link;
#[path = "copy_text.rs"]
pub(crate) mod copy_text;
#[path = "mark_generated.rs"]
pub(crate) mod mark_generated;
#[path = "stub_clear.rs"]
pub(crate) mod stub_clear;
#[cfg(test)]
#[path = "writing_additions_tests.rs"]
mod writing_additions_tests;
// --- scan text --- Post › Scan Text… (an image's text, read on this Mac)
#[path = "scan_text.rs"]
pub(crate) mod scan_text;
#[cfg(test)]
#[path = "scan_text_tests.rs"]
mod scan_text_tests;
// --- parity WP12 --- Help › Error Log…
#[path = "error_log.rs"]
pub(crate) mod error_log;
#[path = "error_log_file.rs"]
pub(crate) mod error_log_file;
#[cfg(test)]
#[path = "error_log_file_tests.rs"]
mod error_log_file_tests;
#[cfg(test)]
#[path = "error_log_tests.rs"]
mod error_log_tests;
// --- parity WP10 --- File › Download Backup…
#[path = "backup.rs"]
pub(crate) mod backup;
#[cfg(test)]
#[path = "backup_tests.rs"]
mod backup_tests;

impl MainView {
    /// The menu bar's actions, and (as the window draws) the state its
    /// toggles show. With the fake backend's two test switches.
    pub(super) fn menu_actions(
        &self,
        d: Stateful<Div>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        crate::menu_bar::heard_toggles(self.menu_toggles(cx), cx);
        let d = self.undo_actions(d, window, cx); // --- undo ---
        d.on_action(cx.listener(Self::fake_offline))
            .on_action(cx.listener(Self::fake_conflict))
            .on_action(cx.listener(|_, _: &Cancel, window, cx| Self::dispatch_escape(window, cx)))
            .on_action(cx.listener(Self::paste_and_match_style))
            .on_action(cx.listener(Self::check_document_now))
            .map(|d| self.find_actions(d, cx)) // --- find ---
            .map(|d| self.system_entry_actions(d, cx)) // --- system entry ---
            .map(|d| self.list_width_actions(d, cx)) // --- list width ---
            .map(|d| self.writing_additions_actions(d, cx)) // --- writing additions ---
            .map(|d| self.error_log_actions(d, cx)) // --- parity WP12 --- error log
            .map(|d| self.blyg_setup_actions(d, cx)) // --- parity WP11 --- setup walk
            .map(|d| self.backup_actions(d, cx)) // --- parity WP10 --- backup
    }

    /// --- writing additions --- The studio's writing commands' actions.
    fn writing_additions_actions(&self, d: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let d = self.copy_text_actions(d, cx);
        let d = self.clip_link_actions(d, cx);
        let d = self.stub_clear_actions(d, cx);
        let d = self.mark_generated_actions(d, cx);
        let d = self.scan_text_actions(d, cx); // --- scan text ---
        self.attach_actions(d, cx)
    }

    /// The main window's toggles, as it draws them now.
    pub(crate) fn menu_toggles(&self, cx: &App) -> crate::menu_bar::Toggles {
        let saved = if self.reading.view == reading::View::Reading {
            self.reading_post_in_front()
                .is_some_and(|k| self.reading.shelved.contains(&k))
        } else {
            self.current
                .as_ref()
                .is_some_and(|c| self.list.is_on_shelf(&c.local_id))
        };
        crate::menu_bar::Toggles {
            format_row: self.format_row_open(),
            thread: self
                .current
                .as_ref()
                .is_some_and(|c| c.kind == Kind::Thread),
            saved,
            sources: self.reading.sources_open,
            browse_history: self.reading.browse.history_open,
            preview: self.studio.view.preview_visible(),
            focus: self.focus_on(),
            quiet: quiet::on(cx),
            nearby: self.nearby_open_now(cx),
            browser: self.browser.open,
            notes: self.notes.open,
        }
    }

    /// Paste and Match Style: the clipboard's text as it is, in place of
    /// the selection; no link or image is made of it (`upload.rs` makes
    /// them from a plain paste).
    fn paste_and_match_style(
        &mut self,
        _: &PasteAndMatchStyle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) else {
            return;
        };
        self.editor.update(cx, |s, cx| s.replace(text, window, cx));
    }

    /// Check Document Now (⌘;): the next word the spell checker flags,
    /// after the caret (from the top after the last), with its suggestions.
    fn check_document_now(
        &mut self,
        _: &CheckDocumentNow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !crate::composer::spellcheck_enabled(cx) {
            return self.show_toast(
                "Spelling is off: Edit › Spelling and Grammar › Check Spelling While Typing",
                None,
                cx,
            );
        }
        let caret = self.editor.read(cx).cursor();
        let next = {
            let flagged = self.assist.read(cx).misspelled();
            flagged
                .iter()
                .find(|r| r.start > caret)
                .or(flagged.first())
                .cloned()
        };
        match next {
            Some(r) => self
                .assist
                .update(cx, |a, cx| a.open_spell_menu_at(r.start, window, cx)),
            None => self.show_toast("No misspelled words", None, cx),
        }
    }
}

#[cfg(test)]
#[path = "undo_tests.rs"]
mod undo_tests;
