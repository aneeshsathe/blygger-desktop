//! --- web 0.78 --- Two editor guards from studio 0.78, as the desktop
//! has them.
//!
//! *Discard in plain view* (studio `discard-offer.ts`): a published post
//! with edits since shows Discard among its actions, not only in a menu.
//! It shows exactly when `vm::discard_changes` would act, being offline
//! aside (the button then says why, as ⌃⌥Z does).
//!
//! *The TK position warning* (blygger-studio#226): the blyg keeps each
//! generated TK scope's AI label by its place among the post's scopes, so
//! a scope typed in front of a generated one moves the labels onto other
//! words. The editor says so above the text, in the desktop's words
//! (`blyg_core::tk_order::warning_text`). It blocks nothing. The
//! comparison is with the text the editor was given: the post as it
//! opened, or as the blyg replaced it (`tk_given`), whose generated scopes
//! are every scope with an output (the web tracks no provenance of its
//! own: the blyg may hold a record for any of them). A blyg whose
//! capabilities list `blyg_core::tk_order::RECORDS_FOLLOW_CONTENT_OPERATION`
//! (studio 0.79.1 keeps each record with its scope as it moves) gets no
//! warning: nothing is mislabelled there.

use blyg_core::Item;
use blyg_core::tk_order::{generated_flags, position_shift, warning_text};
use wasm_bindgen::prelude::*;

use crate::{Burrow, vm};

/// The text the editor was given, for one post.
#[derive(Debug, Clone, PartialEq)]
pub struct TkBase {
    pub id: String,
    pub text: String,
    /// One per scope: the blyg may hold a generation record for it.
    pub flags: Vec<bool>,
}

/// Whether Discard shows among the open post's actions.
pub fn discard_offer(it: &Item) -> bool {
    vm::discard_changes(it, false).is_ok()
}

/// The baseline for `text`: `None` when no scope is generated (nothing to
/// move).
pub fn tk_base(id: &str, text: &str) -> TkBase {
    let flags = if text.contains("[TK]") {
        generated_flags(None, text)
    } else {
        Vec::new()
    };
    TkBase {
        id: id.to_string(),
        text: text.to_string(),
        flags,
    }
}

/// The warning for `now`, against `base`.
pub fn tk_warning_for(base: &TkBase, now: &str) -> Option<String> {
    if now == base.text || !base.flags.iter().any(|g| *g) {
        return None;
    }
    position_shift(&base.text, &base.flags, now).map(|s| warning_text(&s))
}

impl Burrow {
    /// The open post's warning: a post opened since the last baseline is
    /// its own baseline.
    pub(crate) fn tk_warning(&self, it: &Item) -> Option<String> {
        if self.can(blyg_core::tk_order::RECORDS_FOLLOW_CONTENT_OPERATION) {
            return None;
        }
        let mut slot = self.writing.tk_base.borrow_mut();
        if slot.as_ref().is_none_or(|b| b.id != it.local_id.0) {
            *slot = Some(tk_base(&it.local_id.0, &it.content_md));
        }
        tk_warning_for(slot.as_ref()?, &it.content_md)
    }
}

#[wasm_bindgen]
impl Burrow {
    /// The editor was given the open post's text from outside (the blyg's
    /// copy, a conflict choice, a restore): that is the baseline now.
    pub fn tk_given(&self) {
        let it = self.current_item();
        *self.writing.tk_base.borrow_mut() = it.map(|i| tk_base(&i.local_id.0, &i.content_md));
    }
}
