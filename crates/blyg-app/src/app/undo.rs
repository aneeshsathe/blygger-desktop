//! --- undo --- App-level Undo and Redo (HIG *undo-and-redo*; the HIG
//! plan's `02:T11` and its Decisions: "Undo, not alerts, for common actions
//! that can be undone").
//!
//! One [`UndoStack`] global holds the commands that change what you read
//! or keep: read marks (r, u, Mark All Read), Saved (⌥⌘B), the quote tray
//! (q, its × and ⌫) and hoppers. Edit › Undo and Edit › Redo dispatch
//! gpui-base's `Undo` and `Redo`, which a text field answers first while it
//! has the keys (the editor's own text undo wins there); anywhere else they
//! reach the main window, which takes the stack's last command back or does
//! it again. The bar names the command ("Undo Mark All Read") through
//! `refresh_menus`, and says plain "Undo" while a field has the keys.
//!
//! An undo goes to what it restored: the reading list chooses the first
//! restored row and scrolls to it, and the rows are tinted (the picks' tint)
//! until a moment later, a still mark with no motion, so Reduce Motion has
//! nothing to stop. The posts list chooses the post.
//!
//! What it doesn't do: a step is the inverse of what the command changed,
//! not a snapshot, so a post marked read that had been edited since you read
//! it comes back unread, not "edited since"; a post put back on Saved or the
//! tray goes back at the end. The stack is the session's, and a switch to
//! another blyg empties it (`reading_for_new_backend`): its steps are the
//! old blyg's. Deleting a hopper and a draft still ask first: neither can be
//! put back as it was (`discard.rs`, `reading/hoppers.rs`).

use blyg_core::{LocalId, RemoteId};
use gpui_kit::base::input::{Redo, Undo};
use gpui_kit::{App, Context, Div, Global, InteractiveElement as _, Stateful, Window};

use super::MainView;
use super::reading::vm::Key;

/// How many commands the stack keeps.
const DEPTH: usize = 100;

/// The toast after an undo: the command's toast offered ⌘Z, which would
/// now redo nothing; this offers what can be done instead.
pub(crate) const UNDONE_SUB: crate::platform_text::Text =
    crate::platform_text::ui_text_per_platform("⇧⌘Z does it again", "Ctrl+Y does it again");
/// The toast after a redo.
const REDONE_SUB: crate::platform_text::Text = crate::platform_text::ui_text("⌘Z undoes it");

/// How long the restored rows stay marked.
const MARKED_FOR: std::time::Duration = std::time::Duration::from_millis(1600);

/// What an undo or redo restored, to show it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Marked {
    /// Reading rows (marks, Saved, hoppers, the tray).
    Rows(Vec<Key>),
    /// A post of yours (Saved on the posts screen).
    Post(LocalId),
}

/// One step of a command: the change it makes, and what to show after.
type Step = Box<dyn Fn(&mut MainView, &mut Window, &mut Context<MainView>) -> Option<Marked>>;

/// A command on the stack.
pub(crate) struct Entry {
    /// The menu's name for it: "Undo <name>".
    name: &'static str,
    undo: Step,
    redo: Step,
}

impl Entry {
    pub(crate) fn new(
        name: &'static str,
        undo: impl Fn(&mut MainView, &mut Window, &mut Context<MainView>) -> Option<Marked> + 'static,
        redo: impl Fn(&mut MainView, &mut Window, &mut Context<MainView>) -> Option<Marked> + 'static,
    ) -> Self {
        Entry {
            name,
            undo: Box::new(undo),
            redo: Box::new(redo),
        }
    }
}

/// The commands done and undone, newest last.
#[derive(Default)]
pub(crate) struct UndoStack {
    done: Vec<Entry>,
    undone: Vec<Entry>,
    /// A text field has the keys in the main window (as it last drew): ⌘Z
    /// is its own, and the bar says plain "Undo".
    text_has_keys: bool,
    /// The main window that has drawn a frame (whose focus can be read).
    drawn_in: Option<gpui_kit::WindowId>,
}

impl Global for UndoStack {}

/// What Edit › Undo and Edit › Redo name now: the commands they'd take back
/// and do again (`None` while a text field has the keys, or nothing's
/// there).
pub(crate) fn names(cx: &App) -> (Option<String>, Option<String>) {
    let Some(s) = cx.try_global::<UndoStack>() else {
        return (None, None);
    };
    if s.text_has_keys {
        return (None, None);
    }
    let name = |v: &Vec<Entry>| v.last().map(|e| e.name.to_string());
    (name(&s.done), name(&s.undone))
}

/// The names changed: the bar is built again.
fn names_changed(before: (Option<String>, Option<String>), cx: &mut App) {
    if names(cx) != before {
        cx.defer(crate::refresh_menus);
    }
}

/// Did a command: it goes on the stack, and what was undone is gone.
pub(crate) fn push(entry: Entry, cx: &mut App) {
    let before = names(cx);
    let s = cx.default_global::<UndoStack>();
    s.undone.clear();
    s.done.push(entry);
    if s.done.len() > DEPTH {
        s.done.remove(0);
    }
    names_changed(before, cx);
}

/// Forget every command (another blyg's backend came in).
pub(crate) fn clear(cx: &mut App) {
    let before = names(cx);
    if let Some(s) = cx.try_global::<UndoStack>()
        && (s.done.is_empty() && s.undone.is_empty())
    {
        return;
    }
    let s = cx.default_global::<UndoStack>();
    s.done.clear();
    s.undone.clear();
    names_changed(before, cx);
}

impl MainView {
    /// Hook (`menu_actions`): Undo and Redo where no field takes them, and
    /// whether a field has the keys now, for the bar's names.
    pub(super) fn undo_actions(
        &self,
        d: Stateful<Div>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        // The focused element's contexts are the drawn frame's: read them
        // from this window's second frame on (its first has none yet).
        let id = window.window_handle().window_id();
        let drawn = cx.try_global::<UndoStack>().and_then(|s| s.drawn_in) == Some(id);
        if drawn {
            let typing = window.context_stack().iter().any(|c| c.contains("Input"));
            let shown = cx.try_global::<UndoStack>().map(|s| s.text_has_keys);
            if shown != Some(typing) {
                let before = names(cx);
                cx.default_global::<UndoStack>().text_has_keys = typing;
                names_changed(before, cx);
            }
        } else {
            cx.default_global::<UndoStack>().drawn_in = Some(id);
        }
        d.on_action(cx.listener(|this, _: &Undo, window, cx| this.undo_last(true, window, cx)))
            .on_action(cx.listener(|this, _: &Redo, window, cx| this.undo_last(false, window, cx)))
    }

    /// Take the last command back (`back`), or do the last one undone again.
    fn undo_last(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        // An undo sent to the editor alone (`upload_plan::settle_placeholder`).
        if cx.has_global::<super::upload::upload_plan::EditorUndoOnly>() {
            return;
        }
        let before = names(cx);
        let s = cx.default_global::<UndoStack>();
        let Some(entry) = (if back { s.done.pop() } else { s.undone.pop() }) else {
            return;
        };
        let toasts = self.toast_seq;
        let shown = if back {
            (entry.undo)(self, window, cx)
        } else {
            (entry.redo)(self, window, cx)
        };
        let name = entry.name;
        let s = cx.default_global::<UndoStack>();
        if back {
            s.undone.push(entry);
        } else {
            s.done.push(entry);
        }
        names_changed(before, cx);
        // Replace the command's own toast ("… · ⌘Z undoes it"), which would
        // otherwise go on offering an undo that's been done; a step that
        // said something itself (it failed) keeps its toast.
        if self.toast_seq == toasts {
            let (said, sub) = if back {
                ("Undone", UNDONE_SUB)
            } else {
                ("Redone", REDONE_SUB)
            };
            self.show_toast(format!("{said}: {name}"), Some(sub.get().into()), cx);
        }
        if let Some(m) = shown {
            self.show_restored(m, window, cx);
        }
        cx.notify();
    }

    /// Go to what an undo or redo restored, and mark it for a moment.
    fn show_restored(&mut self, m: Marked, window: &mut Window, cx: &mut Context<Self>) {
        match &m {
            Marked::Rows(keys) => {
                let shown = self.shown_keys();
                if let Some(ix) = shown.iter().position(|k| keys.contains(k)) {
                    self.reading.sel = Some(shown[ix].clone());
                    self.reading
                        .list_scroll
                        .scroll_to_item(ix, gpui_kit::ScrollStrategy::Center);
                }
            }
            Marked::Post(id) => {
                if self.reading.view == super::reading::View::Posts {
                    self.list.select(id);
                    if let Some(ix) = self.list.selected_index() {
                        self.list_scroll
                            .scroll_to_item(ix, gpui_kit::ScrollStrategy::Center);
                    }
                }
            }
        }
        self.reading.undo_marked = Some(m);
        self.reading.undo_marked_gen += 1;
        let made = self.reading.undo_marked_gen;
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(MARKED_FOR).await;
            let _ = this.update(cx, |v, cx| {
                if v.reading.undo_marked_gen == made {
                    v.reading.undo_marked = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// What the last undo or redo restored, while it's marked.
    #[cfg(test)]
    pub(crate) fn undo_marked(&self) -> Option<Marked> {
        self.reading.undo_marked.clone()
    }

    /// The reading row `key` is one an undo just restored.
    pub(crate) fn undo_marks_row(&self, key: &Key) -> bool {
        matches!(&self.reading.undo_marked, Some(Marked::Rows(keys)) if keys.contains(key))
    }

    // ------------------------------------------------------------ commands

    /// Read marks: `keys` changed to `read` (the ones whose state moved), as
    /// `name` ("Mark Read", "Mark All Read").
    pub(crate) fn undo_read_marks(
        &self,
        name: &'static str,
        keys: Vec<Key>,
        read: bool,
        cx: &mut App,
    ) {
        if keys.is_empty() {
            return;
        }
        let back = keys.clone();
        push(
            Entry::new(
                name,
                move |v, _, cx| v.redo_read_marks(&back, !read, cx),
                move |v, _, cx| v.redo_read_marks(&keys, read, cx),
            ),
            cx,
        );
    }

    /// An undo's or redo's read marks: `keys` to `read`, or why not.
    fn redo_read_marks(
        &mut self,
        keys: &[Key],
        read: bool,
        cx: &mut Context<Self>,
    ) -> Option<Marked> {
        match self.set_read_marks(keys, read, cx) {
            Ok(()) => Some(Marked::Rows(keys.to_vec())),
            Err(e) => {
                self.show_toast(format!("Couldn't mark them: {e}"), None, cx);
                None
            }
        }
    }

    /// Saved, for a reading post (`on`: it went on).
    pub(crate) fn undo_reading_saved(&self, key: Key, on: bool, cx: &mut App) {
        let k2 = key.clone();
        push(
            Entry::new(
                saved_name(on),
                move |v, _, cx| {
                    v.set_reading_saved(&key, !on, cx);
                    Some(Marked::Rows(vec![key.clone()]))
                },
                move |v, _, cx| {
                    v.set_reading_saved(&k2, on, cx);
                    Some(Marked::Rows(vec![k2.clone()]))
                },
            ),
            cx,
        );
    }

    /// Saved, for a post of yours (`on`: it went on).
    pub(crate) fn undo_post_saved(&self, id: LocalId, on: bool, cx: &mut App) {
        let id2 = id.clone();
        push(
            Entry::new(
                saved_name(on),
                move |v, window, cx| {
                    v.set_post_saved(&id, !on, window, cx);
                    Some(Marked::Post(id.clone()))
                },
                move |v, window, cx| {
                    v.set_post_saved(&id2, on, window, cx);
                    Some(Marked::Post(id2.clone()))
                },
            ),
            cx,
        );
    }

    /// The posts `keys` went into the hopper `id` (`on`) or out of it.
    pub(crate) fn undo_hopper(&self, id: String, keys: Vec<Key>, on: bool, cx: &mut App) {
        if keys.is_empty() {
            return;
        }
        let (id2, k2) = (id.clone(), keys.clone());
        push(
            Entry::new(
                if on {
                    "Add to Hopper"
                } else {
                    "Take out of Hopper"
                },
                move |v, _, cx| {
                    v.set_in_hopper(&id, &keys, !on, cx);
                    Some(Marked::Rows(keys.clone()))
                },
                move |v, _, cx| {
                    v.set_in_hopper(&id2, &k2, on, cx);
                    Some(Marked::Rows(k2.clone()))
                },
            ),
            cx,
        );
    }

    /// A post went on the quote tray (`on`) or came off it, at `at`.
    pub(crate) fn undo_tray(
        &self,
        entry: blyg_core::state::TrayEntry,
        at: usize,
        on: bool,
        cx: &mut App,
    ) {
        let e2 = entry.clone();
        let row = |e: &blyg_core::state::TrayEntry| {
            Marked::Rows(vec![(
                e.subscription_id.clone(),
                RemoteId::from(e.id.as_str()),
            )])
        };
        push(
            Entry::new(
                if on {
                    "Add to Tray"
                } else {
                    "Remove from Tray"
                },
                move |v, _, cx| {
                    match on {
                        true => v.tray.remove(&entry.id),
                        false => v.tray.put_back(at, entry.clone()),
                    }
                    cx.notify();
                    Some(row(&entry))
                },
                move |v, _, cx| {
                    match on {
                        true => v.tray.put_back(at, e2.clone()),
                        false => v.tray.remove(&e2.id),
                    }
                    cx.notify();
                    Some(row(&e2))
                },
            ),
            cx,
        );
    }
}

/// Saved's command names, as the Post menu says them.
fn saved_name(on: bool) -> &'static str {
    if on {
        "Save to Saved"
    } else {
        "Remove from Saved"
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn saved_is_named_as_the_menu_names_it() {
        assert_eq!(super::saved_name(true), "Save to Saved");
        assert_eq!(super::saved_name(false), "Remove from Saved");
    }
}
