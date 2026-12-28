//! `BLYGGER_DEMO=cm-*`: the composer's scripted walkthroughs, for snapshots.
//! - `cm-mention`: typing `@a` in a thread shows the mention popup.
//! - `cm-spell`: misspellings underlined (the system spell checker).
//! - `cm-spell-menu`: the spelling menu on a flagged word.
//! - `cm-link`: typing `[[gar` shows the link picker, typed in the editor,
//!   with `bracket-picker = on` (the default, `quotes`, leaves a typed `[[`
//!   as text, so the scene turns it on, as the tour's picker step says).
//! - `cm-quote`: typing `![[` on its own line in a thread: the quote picker.

use blyg_core::LocalId;
use gpui_kit::*;

use super::MainView;
use crate::scenes::Scene;

const DEMO_POST: &str = "01J9H4C";
const TYPO_LINE: &str =
    "\n\nThe tide tabels are a promiss the sea never signd, and https://tides.example.org agrees.";

impl MainView {
    pub(super) fn composer_demo(
        &mut self,
        scenario: Scene,
        n: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (scenario, n) {
            (Scene::CmMention, 0) => {
                self.composer_demo_open(window, cx);
                self.demo_type("\n\nWith thanks to ", window, cx);
            }
            // One keystroke per step: the popup reacts to each edit event.
            (Scene::CmMention, 1) => self.demo_type("@", window, cx),
            (Scene::CmMention, 2) => self.demo_type("a", window, cx),
            (Scene::CmLink | Scene::CmQuote, 0) => {
                if scenario == Scene::CmLink {
                    self.prefs.bracket_picker = crate::composer::picker::BracketPicker::On;
                }
                self.composer_demo_open(window, cx);
                let lead = if scenario == Scene::CmLink {
                    "\n\nSee also ["
                } else {
                    "\n\n!["
                };
                self.demo_type(lead, window, cx);
            }
            // The second bracket is its own keystroke: that opens the picker.
            // (A plain insert, as a keystroke: the edit event does the rest.)
            (Scene::CmLink | Scene::CmQuote, 1) => self
                .editor
                .update(cx, |s, cx| s.insert("[".to_string(), window, cx)),
            (Scene::CmLink, 2) => self
                .editor
                .update(cx, |s, cx| s.insert("gar".to_string(), window, cx)),
            (Scene::CmSpell | Scene::CmSpellMenu, 0) => {
                self.composer_demo_open(window, cx);
                self.demo_type(TYPO_LINE, window, cx);
            }
            (Scene::CmSpellMenu, 1) => {
                let text = self.editor.read(cx).value().to_string();
                if let Some(at) = text.rfind("tabels") {
                    self.assist
                        .update(cx, |a, cx| a.open_spell_menu_at(at + 2, window, cx));
                }
            }
            _ => {}
        }
        if n == 2 {
            super::reading::demo::snapshot_later(window, cx);
        }
    }

    fn composer_demo_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open(&LocalId(DEMO_POST.into()), window, cx);
    }
}
