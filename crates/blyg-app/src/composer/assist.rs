//! The composer's GPUI part, embedded by a host view over its textarea:
//! the @-mention popup, the `[[` / `![[` picker typed in the editor (the
//! host opens it, see `picker`), the spellcheck underlines, and the
//! spelling menu.
//!
//! The host renders the `Assist` entity as an overlay covering the
//! textarea, calls [`Assist::reset`] after replacing the text itself
//! (`set_value` sends no event), [`Assist::note_paste`] from its paste
//! handler, and routes ↑/↓/⏎/⇥/esc through [`Assist::handle_key`] first
//! while [`Assist::wants_keys`].
//!
//! Typing stays instant: an edit only slides the underlines along
//! (`spell::shift`) and restarts a timer. The check runs ~300 ms after
//! typing stops, on the lines that changed, on a background thread.

use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use blyg_core::Backend;
use gpui_kit::base::input::{InputEvent, RopeExt as _, TextareaState, Undo};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::mention::{self, Candidate};
use super::picker::{self, Filters, PickKind};
use super::spell::{self, SpellEngine};
use super::{SpellService, spellcheck_enabled};
use crate::a11y::A11y as _;
use crate::a11y::Scrolls as _;
use crate::theme::{Palette, Radii};
use crate::theme_ext::Round as _;
use crate::theme_ext::Selected;
use crate::type_scale::{TextSize, UiText as _, len};
use crate::vm;

/// How long typing must pause before a check.
pub const SPELL_DEBOUNCE: Duration = Duration::from_millis(300);
/// Suggestions the spelling menu shows.
const MAX_GUESSES: usize = 5;

/// The keys the popups take while open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssistKey {
    Up,
    Down,
    Enter,
    Tab,
    Escape,
}

struct MentionPopup {
    /// Byte offset of the typed `@`.
    at: usize,
    /// Every known blyg (`None` while they're being gathered).
    all: Option<Vec<Candidate>>,
    /// What matches the query now.
    shown: Vec<Candidate>,
    query: String,
    sel: usize,
}

/// The `[[` / `![[` picker, its query typed in the editor.
struct PickerPopup {
    kind: PickKind,
    /// Byte offset of the typed `[[` / `![[`.
    at: usize,
    /// The post being written (it can't name itself).
    exclude: Option<String>,
    query: String,
    rows: Vec<blyg_core::Pickable>,
    /// A search has answered (until then "no matches" isn't true yet).
    searched: bool,
    sel: usize,
    /// Blyg subscriptions for the "from" chip: (id, title).
    subs: Vec<(blyg_core::SubId, String)>,
    scroll: ScrollHandle,
    /// --- picker sources --- the extension tabs.
    ext: picker::TabState,
}

impl PickerPopup {
    /// The rows the open tab lists.
    fn len(&self) -> usize {
        match self.ext.on_ext() {
            Some(_) => self.ext.rows.rows().len(),
            None => self.rows.len(),
        }
    }

    /// New rows came: the highlight stays in them, and a screen reader
    /// hears what typing found (HIG 01:A7) once it pauses, or at once the
    /// row the highlight was pushed back to, when fewer came.
    fn rows_landed(&mut self, cx: &mut App) {
        let n = self.len();
        let sel = self.sel.min(n.saturating_sub(1));
        let moved = sel != self.sel;
        self.sel = sel;
        if moved {
            crate::a11y::FieldList::PICKER.cursor(self.title(sel), sel, n, cx);
        } else {
            crate::a11y::FieldList::PICKER.count(n, cx);
        }
    }

    /// Row `i`'s name, as its row is named in the tree.
    fn title(&self, i: usize) -> String {
        match self.ext.on_ext() {
            Some(_) => self
                .ext
                .rows
                .rows()
                .get(i)
                .map(|r| r.excerpt.to_string())
                .unwrap_or_default(),
            None => self
                .rows
                .get(i)
                .map(|r| picker::row_text(r, self.kind).title)
                .unwrap_or_default(),
        }
    }
}

enum MenuItem {
    Replace(String),
    Learn,
    Ignore,
}

struct SpellMenu {
    range: Range<usize>,
    word: String,
    items: Vec<MenuItem>,
    sel: usize,
    position: Point<Pixels>,
}

pub struct Assist {
    editor: Entity<TextareaState>,
    backend: Arc<dyn Backend>,
    palette: Palette,
    /// --- themes --- the interface font the popups use, and their corners.
    ui_font: &'static str,
    radii: Radii,
    /// The text as of the last event, to see what an edit changed.
    last: String,
    /// The next edit is a paste: it never opens the mention popup.
    pasting: bool,
    mention: Option<MentionPopup>,
    /// A contact pick's close-up in progress (studio 0.66, [`PickMark`]).
    pick_mark: Option<PickMark>,
    picker: Option<PickerPopup>,
    /// Bumped per picker search; a stale answer is dropped.
    pick_gen: usize,
    /// --- picker sources --- the window's extension host, for the
    /// picker's extension tabs (only the main editor has one).
    ext_host: Option<blyg_ext::Host>,
    menu: Option<SpellMenu>,
    /// Misspelled byte ranges in `last`.
    misspelled: Vec<Range<usize>>,
    debounce: Option<Task<()>>,
    checking: Option<Task<()>>,
    /// Text changed while a check was running: plan again when it lands.
    recheck: bool,
    _subs: Vec<Subscription>,
}

/// A popup is no wider than the narrowest window, with its margins.
const POPUP_MAX_W: f32 = crate::window_frame::MIN_SIZE.0 - 16.;

impl Assist {
    pub fn new(
        editor: Entity<TextareaState>,
        backend: Arc<dyn Backend>,
        palette: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut subs = vec![cx.subscribe_in(&editor, window, Self::on_editor_event)];
        if cx.has_global::<SpellService>() {
            subs.push(cx.observe_global::<SpellService>(|this, cx| {
                if spellcheck_enabled(cx) {
                    this.schedule_check(Duration::ZERO, cx);
                } else {
                    this.misspelled.clear();
                    this.menu = None;
                    this.debounce = None;
                    this.checking = None;
                }
                cx.notify();
            }));
        }
        // Right-click (or ctrl-click): the editor has already put the caret
        // at the click; offer the spelling menu if it's on a flagged word.
        // The editor calls this from inside its own update, so defer once
        // more before reading it (reading it there panicked the app).
        let weak = cx.entity().downgrade();
        editor.update(cx, |s, _| {
            s.on_context_menu(std::rc::Rc::new(move |_, _, position, window, cx| {
                let weak = weak.clone();
                window.defer(cx, move |window, cx| {
                    let _ = weak.update(cx, |a, cx| a.open_spell_menu(position, window, cx));
                });
            }));
        });
        let last = editor.read(cx).value().to_string();
        let mut this = Self {
            editor,
            backend,
            palette,
            ui_font: crate::prefs::UI_FONTS[0].family,
            radii: Radii::plain(),
            last,
            pasting: false,
            mention: None,
            pick_mark: None,
            picker: None,
            pick_gen: 0,
            ext_host: None,
            menu: None,
            misspelled: Vec::new(),
            debounce: None,
            checking: None,
            recheck: false,
            _subs: subs,
        };
        this.schedule_check(Duration::ZERO, cx);
        this
    }

    /// --- picker sources --- The host whose extensions may add picker tabs.
    pub fn set_ext_host(&mut self, host: Option<blyg_ext::Host>) {
        self.ext_host = host;
    }

    pub fn set_palette(&mut self, p: Palette) {
        self.palette = p;
    }

    /// The interface font (the user's, or the theme's) and the theme's
    /// corners, for the popups.
    pub fn set_look(&mut self, family: &'static str, radii: Radii) {
        self.ui_font = family;
        self.radii = radii;
    }

    /// The host replaced the text without an event (`set_value`).
    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.last = self.editor.read(cx).value().to_string();
        self.close_mention(cx);
        self.pick_mark = None;
        self.close_picker(cx);
        self.menu = None;
        self.misspelled.clear();
        self.schedule_check(Duration::ZERO, cx);
        cx.notify();
    }

    /// A paste is about to land: it must not open the mention popup.
    pub fn note_paste(&mut self) {
        self.pasting = true;
    }

    fn on_editor_event(
        &mut self,
        _: &Entity<TextareaState>,
        ev: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ev {
            InputEvent::Change => self.edited(window, cx),
            InputEvent::Blur
                if self.mention.is_some() || self.menu.is_some() || self.picker.is_some() =>
            {
                self.close_mention(cx);
                self.close_picker(cx);
                self.menu = None;
                cx.notify();
            }
            _ => {}
        }
    }

    /// The text changed (typing, a paste, undo, a splice).
    fn edited(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (text, cursor) = {
            let s = self.editor.read(cx);
            (s.value().to_string(), s.cursor())
        };
        let pasting = std::mem::take(&mut self.pasting);
        let (edit, inserted) = vm::splice(&self.last, &text);
        spell::shift(&mut self.misspelled, &edit, inserted.len());
        self.menu = None;
        let old = std::mem::replace(&mut self.last, text);
        // A copy: closing a popup below needs `self` (HIG 01:A7).
        let text = &self.last.clone();
        // A contact pick's close-up (`PickMark`): the pick's own change keeps
        // the mark; the edit after it reads it once, and punctuation typed
        // there is undone and written again over the pick's space, so the
        // two are one undo step. A `Closing` mark lives for one change only:
        // anything but the undo landing drops it.
        let mut undo_key = None;
        let mut close_up = None;
        match self.pick_mark.take() {
            Some(PickMark::Picked { at, after }) if *text == after => {
                self.pick_mark = Some(PickMark::Picked { at, after });
            }
            Some(PickMark::Picked { at, after }) if old == after && !pasting => {
                if let Some((fixed, caret)) = typed_at(&old, text, at, cursor)
                    .and_then(|typed| mention::punctuation_after_pick(&old, at, typed))
                {
                    // A dead key or IME (`'` and `"` on US-International)
                    // leaves the key as marked text: undoing under an open
                    // composition commits it into a stale range. Leave it.
                    let composing = self
                        .editor
                        .update(cx, |s, cx| s.marked_text_range(window, cx).is_some());
                    let focus = self.editor.read(cx).focus_handle(cx);
                    if composing {
                        // Typed as written: `@lin '` (cosmetic).
                    } else if focus.is_focused(window) {
                        self.pick_mark = Some(PickMark::Closing {
                            after,
                            fixed,
                            caret,
                        });
                        undo_key = Some(focus);
                    } else {
                        // Not the editor's own key: close up as a second
                        // undo step rather than undo what we can't see.
                        close_up = Some((fixed, caret));
                    }
                }
            }
            Some(PickMark::Closing {
                after,
                fixed,
                caret,
            }) if *text == after => close_up = Some((fixed, caret)),
            _ => {}
        }

        let mut search = false;
        let mut picker_gone = false;
        if let Some(pk) = self.picker.as_mut() {
            match picker::query(text, pk.at, pk.kind, cursor) {
                Some(q) if q != pk.query => {
                    pk.query = q.to_string();
                    pk.sel = 0;
                    search = true;
                }
                Some(_) => {}
                None => picker_gone = true,
            }
        }
        if picker_gone {
            self.close_picker(cx);
        }
        let mut mention_gone = false;
        if let Some(m) = self.mention.as_mut() {
            match mention::query(text, m.at, cursor) {
                Some(q) => {
                    m.query = q.to_string();
                    m.sel = 0;
                    if let Some(all) = &m.all {
                        m.shown = mention::filter(all, q);
                        if m.shown.is_empty() && q.contains(char::is_whitespace) {
                            mention_gone = true;
                        } else {
                            // What the typing found, once it pauses (HIG 01:A7).
                            crate::a11y::FieldList::MENTIONS.count(m.shown.len(), cx);
                        }
                    }
                }
                None => mention_gone = true,
            }
            if mention_gone {
                self.close_mention(cx);
            }
        } else if !pasting && let Some(at) = mention::trigger(&old, text, cursor) {
            self.open_mentions(at, cx);
        }
        if search {
            self.search_picker(cx);
        }
        if let Some(focus) = undo_key {
            // The editor's own undo, on the editor, so the key leaves its
            // history too; its change lands as `Closing`'s.
            focus.dispatch_action(&Undo, window, cx);
        }
        if let Some((new, caret)) = close_up {
            let current = self.last.clone();
            self.splice(&current, &new, caret, window, cx);
        }
        self.schedule_check(SPELL_DEBOUNCE, cx);
        cx.notify();
    }

    // ------------------------------------------------------------ closing

    /// Close the mention popup: a count it waited to say isn't said.
    fn close_mention(&mut self, cx: &mut App) {
        self.take_mention(cx);
    }

    fn take_mention(&mut self, cx: &mut App) -> Option<MentionPopup> {
        let m = self.mention.take();
        if m.is_some() {
            crate::a11y::FieldList::MENTIONS.closed(cx);
        }
        m
    }

    /// Close the link picker: a count it waited to say isn't said.
    fn close_picker(&mut self, cx: &mut App) {
        self.take_picker(cx);
    }

    fn take_picker(&mut self, cx: &mut App) -> Option<PickerPopup> {
        let p = self.picker.take();
        if p.is_some() {
            crate::a11y::FieldList::PICKER.closed(cx);
        }
        p
    }

    /// The link picker's rows as they're named (tests).
    #[cfg(test)]
    pub fn picker_titles(&self) -> Option<Vec<String>> {
        self.picker
            .as_ref()
            .map(|pk| (0..pk.len()).map(|i| pk.title(i)).collect())
    }

    // ------------------------------------------------------------ keys

    /// Whether a popup is up and wants ↑/↓/⏎/⇥/esc.
    pub fn wants_keys(&self) -> bool {
        self.mention.is_some() || self.menu.is_some() || self.picker.is_some()
    }

    /// Handle a key while a popup is up. `false` lets it through to the editor.
    pub fn handle_key(
        &mut self,
        key: AssistKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(menu) = self.menu.as_mut() {
            let n = menu.items.len();
            match key {
                AssistKey::Up => menu.sel = menu.sel.saturating_sub(1),
                AssistKey::Down => menu.sel = (menu.sel + 1).min(n.saturating_sub(1)),
                AssistKey::Enter | AssistKey::Tab => {
                    let sel = menu.sel;
                    self.pick_menu(sel, window, cx);
                }
                AssistKey::Escape => self.menu = None,
            }
            cx.notify();
            return true;
        }
        if let Some(pk) = self.picker.as_mut() {
            let n = pk.len();
            match key {
                // The typed brackets and query stay as plain text.
                AssistKey::Escape => self.close_picker(cx),
                _ if n == 0 => {
                    if key != AssistKey::Tab {
                        self.close_picker(cx);
                        cx.notify();
                        return false;
                    }
                }
                AssistKey::Up | AssistKey::Down => {
                    pk.sel = match key {
                        AssistKey::Up => pk.sel.saturating_sub(1),
                        _ => (pk.sel + 1).min(n - 1),
                    };
                    // The keyboard stays in the editor: say the row (HIG 01:A7).
                    let title = pk.title(pk.sel);
                    crate::a11y::FieldList::PICKER.cursor(title, pk.sel, n, cx);
                }
                AssistKey::Enter | AssistKey::Tab => {
                    let sel = pk.sel;
                    self.pick_row(sel, window, cx);
                }
            }
            if let Some(pk) = self.picker.as_ref() {
                pk.scroll.scroll_to_item(pk.sel);
            }
            cx.notify();
            return true;
        }
        let Some(m) = self.mention.as_mut() else {
            return false;
        };
        let n = m.shown.len();
        match key {
            AssistKey::Escape => {
                // The typed `@query` stays as plain text.
                self.close_mention(cx);
            }
            _ if n == 0 => {
                // Nothing to choose: the key does what it always does.
                if key != AssistKey::Tab {
                    self.close_mention(cx);
                    cx.notify();
                    return false;
                }
            }
            AssistKey::Up | AssistKey::Down => {
                m.sel = match key {
                    AssistKey::Up => m.sel.saturating_sub(1),
                    _ => (m.sel + 1).min(n - 1),
                };
                // The keyboard stays in the editor: say the row (HIG 01:A7).
                let title = m.shown[m.sel].label().to_string();
                crate::a11y::FieldList::MENTIONS.cursor(title, m.sel, n, cx);
            }
            AssistKey::Enter | AssistKey::Tab => {
                let sel = m.sel;
                self.pick_mention(sel, window, cx);
            }
        }
        cx.notify();
        true
    }

    // ------------------------------------------------------------ picker

    /// Open the picker for brackets typed at `at` (the host decided that
    /// the query is typed in the editor, see `picker_typing`).
    pub fn open_picker(
        &mut self,
        kind: PickKind,
        at: usize,
        exclude: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.close_mention(cx);
        self.menu = None;
        crate::a11y::FieldList::PICKER.closed(cx); // a new picker's count is news
        let subs = picker::blyg_subs(&self.backend.subscriptions());
        let ext = picker::TabState::open(self.ext_host.as_ref(), kind, cx);
        self.picker = Some(PickerPopup {
            kind,
            at,
            exclude,
            query: String::new(),
            rows: Vec::new(),
            searched: false,
            sel: 0,
            subs,
            scroll: ScrollHandle::new(),
            ext,
        });
        self.search_picker(cx);
        cx.notify();
    }

    /// Search again for the query and the current filters, off the typing
    /// path (it's a local index lookup, but typing must never wait).
    fn search_picker(&mut self, cx: &mut Context<Self>) {
        let Some(pk) = self.picker.as_ref() else {
            return;
        };
        self.pick_gen += 1;
        let gen_ = self.pick_gen;
        // --- picker sources --- an extension's tab asks the extension.
        if let (Some(t), Some(host)) = (pk.ext.on_ext().cloned(), self.ext_host.clone()) {
            let (query, form) = (pk.query.clone(), picker::form_of(pk.kind));
            if let Some(pk) = self.picker.as_mut() {
                pk.ext.rows = picker::TabRows::Searching;
            }
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(picker::TAB_PAUSE).await;
                if this.update(cx, |a, _| a.pick_gen != gen_).unwrap_or(true) {
                    return; // a newer query, or another tab
                }
                let ext = t.ext.clone();
                let found = cx
                    .background_spawn(async move {
                        host.picker_search(&t.ext, &t.source.id, &query, form)
                    })
                    .await;
                let _ = this.update(cx, |a, cx| {
                    if a.pick_gen != gen_ {
                        return;
                    }
                    if let Some(pk) = a.picker.as_mut() {
                        pk.ext.rows = picker::TabRows::of(found, &ext);
                        pk.rows_landed(cx);
                        cx.notify();
                    }
                });
            })
            .detach();
            return;
        }
        let q = Filters::get(cx).query(&pk.query, pk.exclude.clone());
        let backend = self.backend.clone();
        let found = cx.background_spawn(async move { backend.pick_search(&q) });
        cx.spawn(async move |this, cx| {
            let rows = found.await;
            let _ = this.update(cx, |a, cx| {
                if a.pick_gen != gen_ {
                    return;
                }
                if let Some(pk) = a.picker.as_mut() {
                    pk.rows = rows;
                    pk.searched = true;
                    pk.rows_landed(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn pick_row(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pk) = self.take_picker(cx) else {
            return;
        };
        // An extension tab's result is an id and the label it gives (or
        // none); Burrow's own, the text the link would show anyway.
        let (id, label) = match pk.ext.on_ext() {
            Some(_) => match pk.ext.rows.rows().get(i) {
                Some(r) => (r.id.clone(), r.label.clone()),
                None => return,
            },
            None => match pk.rows.get(i) {
                Some(row) => (row.id.clone(), Some(row.label.clone())),
                None => return,
            },
        };
        let (text, cursor) = {
            let s = self.editor.read(cx);
            (s.value().to_string(), s.cursor())
        };
        if picker::query(&text, pk.at, pk.kind, cursor).is_none() {
            return;
        }
        // Below studio 0.47 the bare form, so the post doesn't wait (`blyg_core::floor`).
        let label = label
            .as_deref()
            .and_then(|l| blyg_core::floor::picker_label(self.backend.server_outdated(), l));
        let (new, caret) = picker::insert(&text, pk.at, cursor, pk.kind, &id, label);
        self.splice(&text, &new, caret, window, cx);
    }

    /// --- picker sources --- Open tab `tab` (`None`: Burrow's own search),
    /// remember it, and search it.
    fn choose_tab(&mut self, tab: Option<usize>, cx: &mut Context<Self>) {
        let Some(pk) = self.picker.as_mut() else {
            return;
        };
        pk.ext.choose(tab, cx);
        pk.sel = 0;
        self.search_picker(cx);
        cx.notify();
    }

    /// --- picker sources --- The tab row's names, the open one marked
    /// (tests read it).
    #[cfg(test)]
    pub fn picker_tabs(&self) -> Option<(Vec<String>, Option<usize>)> {
        self.picker.as_ref().map(|pk| {
            (
                pk.ext.tabs.iter().map(|t| t.source.label.clone()).collect(),
                pk.ext.tab,
            )
        })
    }

    /// --- picker sources --- What the open extension tab shows (tests).
    #[cfg(test)]
    pub fn picker_tab_rows(&self) -> Option<picker::TabRows> {
        self.picker.as_ref().map(|pk| pk.ext.rows.clone())
    }

    // ------------------------------------------------------------ mentions

    fn open_mentions(&mut self, at: usize, cx: &mut Context<Self>) {
        crate::a11y::FieldList::MENTIONS.closed(cx); // a new popup's count is news
        self.mention = Some(MentionPopup {
            at,
            all: None,
            shown: Vec::new(),
            query: String::new(),
            sel: 0,
        });
        // --- contacts --- the address book, fetched again in the
        // background at most every ten minutes (this popup uses the copy
        // kept here; the next one has the fresh one).
        {
            static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
            let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
            if last.is_none_or(|t| t.elapsed() > std::time::Duration::from_secs(600)) {
                *last = Some(std::time::Instant::now());
                let backend = self.backend.clone();
                cx.background_spawn(async move {
                    let _ = backend.refresh_contacts();
                })
                .detach();
            }
        }
        // Reading the store can take a few ms: off the typing path.
        let backend = self.backend.clone();
        let gathered = cx.background_spawn(async move {
            let subs = backend.subscriptions();
            let reading = backend.reading();
            let profiles = backend.cached_profiles();
            let items = backend.items();
            let own = backend.base_url();
            let contacts = backend.contacts(); // --- contacts ---
            let src = mention::Sources {
                subscriptions: &subs,
                reading: &reading,
                profiles: &profiles,
                items: &items,
                own_origin: own.as_deref(),
                contacts: &contacts,
                rewrites_handles: backend.rewrites_handles(),
            };
            mention::gather(&src, chrono::Utc::now())
        });
        cx.spawn(async move |this, cx| {
            let all = gathered.await;
            let _ = this.update(cx, |a, cx| {
                if let Some(m) = a.mention.as_mut().filter(|m| m.at == at) {
                    m.shown = mention::filter(&all, &m.query);
                    m.all = Some(all);
                    crate::a11y::FieldList::MENTIONS.count(m.shown.len(), cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The mention popup is up (the tutorial watches for it).
    pub fn mention_open(&self) -> bool {
        self.mention.is_some()
    }

    /// The link or quote picker popup is up (the tutorial watches for it).
    pub fn picker_open(&self) -> bool {
        self.picker.is_some()
    }

    /// The spelling menu is up (the tutorial watches for it).
    pub fn menu_open(&self) -> bool {
        self.menu.is_some()
    }

    /// What the mention popup shows now (tests read it).
    #[cfg(test)]
    pub fn mention_labels(&self) -> Option<Vec<String>> {
        self.mention
            .as_ref()
            .map(|m| m.shown.iter().map(|c| c.label().to_string()).collect())
    }

    fn pick_mention(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = self.take_mention(cx) else {
            return;
        };
        let Some(c) = m.shown.get(i) else { return };
        let (text, cursor) = {
            let s = self.editor.read(cx);
            (s.value().to_string(), s.cursor())
        };
        if mention::query(&text, m.at, cursor).is_none() {
            return;
        }
        // Studio 0.66 reads `@lin-driven`; an older one would publish it as text.
        let natural = blyg_core::contacts::natural_grammar_at(&*self.backend);
        let (new, caret) = mention::insert(&text, m.at, cursor, c, natural);
        let close_up = natural && c.handle.is_some();
        self.splice(&text, &new, caret, window, cx);
        if close_up {
            self.pick_mark = Some(PickMark::Picked {
                at: caret,
                after: new,
            });
        }
    }

    /// Apply `old -> new` as one undoable replacement, caret at `caret`.
    fn splice(
        &mut self,
        old: &str,
        new: &str,
        caret: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (range, insert) = vm::splice(old, new);
        let insert = insert.to_string();
        self.editor.update(cx, |s, cx| {
            s.set_selected_range(range, cx);
            s.replace(insert, window, cx);
            let c = caret.min(s.text().len());
            s.set_selected_range(c..c, cx);
        });
    }

    // ------------------------------------------------------------ spelling

    /// The underlined ranges (Check Document Now goes to the next).
    pub fn misspelled(&self) -> &[Range<usize>] {
        &self.misspelled
    }

    fn engine(cx: &App) -> Option<Arc<dyn SpellEngine>> {
        let s = cx.try_global::<SpellService>()?;
        s.enabled.then(|| s.engine.clone()).flatten()
    }

    fn schedule_check(&mut self, delay: Duration, cx: &mut Context<Self>) {
        if Self::engine(cx).is_none() {
            self.misspelled.clear();
            return;
        }
        if delay.is_zero() {
            self.debounce = None;
            self.run_check(cx);
            return;
        }
        self.debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update(cx, |a, cx| a.run_check(cx));
        }));
    }

    /// Underline what the cache knows; send the lines it doesn't to the
    /// checker in the background, then come back.
    fn run_check(&mut self, cx: &mut Context<Self>) {
        let Some(engine) = Self::engine(cx) else {
            self.misspelled.clear();
            return;
        };
        if self.checking.is_some() {
            self.recheck = true;
            return;
        }
        let (text, cursor) = {
            let s = self.editor.read(cx);
            (s.value().to_string(), s.cursor())
        };
        let masked = spell::mask(&text);
        let plan = cx.global::<SpellService>().cache.plan(&masked);
        if plan.missing.is_empty() {
            // --- dictionary --- the blyg's words aren't misspellings.
            let known =
                spell::drop_accepted(&text, plan.known, &cx.global::<SpellService>().accepted);
            self.last = text;
            self.misspelled = spell::settle(known, cursor);
            cx.notify();
            return;
        }
        let missing = plan.missing;
        let checked = cx.background_spawn(async move {
            missing
                .into_iter()
                .map(|line| {
                    let r = engine.check(&line);
                    (line, r)
                })
                .collect::<Vec<_>>()
        });
        self.checking = Some(cx.spawn(async move |this, cx| {
            let results = checked.await;
            let _ = this.update(cx, |a, cx| {
                let cache = &mut cx.global_mut::<SpellService>().cache;
                for (line, r) in results {
                    cache.insert(line, r);
                }
                a.checking = None;
                a.recheck = false;
                a.run_check(cx);
            });
        }));
    }

    fn open_spell_menu(
        &mut self,
        position: Point<Pixels>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_mention(cx);
        let Some(engine) = Self::engine(cx) else {
            return;
        };
        let (text, cursor, sel) = {
            let s = self.editor.read(cx);
            (s.value().to_string(), s.cursor(), s.selected_range())
        };
        if text != self.last {
            return;
        }
        let offset = if sel.is_empty() { cursor } else { sel.start };
        let Some(range) = spell::at(&self.misspelled, offset) else {
            return;
        };
        let Some(word) = text.get(range.clone()).map(str::to_string) else {
            return;
        };
        let mut items: Vec<MenuItem> = engine
            .guesses(&word)
            .into_iter()
            .take(MAX_GUESSES)
            .map(MenuItem::Replace)
            .collect();
        items.push(MenuItem::Learn);
        items.push(MenuItem::Ignore);
        self.menu = Some(SpellMenu {
            range,
            word,
            items,
            sel: 0,
            position,
        });
        cx.notify();
    }

    /// The spelling menu's items as shown (tests read them).
    #[cfg(test)]
    pub fn menu_labels(&self) -> Option<Vec<String>> {
        self.menu
            .as_ref()
            .map(|m| m.items.iter().map(|i| item_label(i).to_string()).collect())
    }

    /// Open the spelling menu for the flagged word at `offset` (tests and
    /// the demo; a right-click goes through the editor).
    pub fn open_spell_menu_at(
        &mut self,
        offset: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let position = self
            .editor
            .read(cx)
            .range_to_bounds(&(offset..offset))
            .map_or(point(px(200.), px(200.)), |b| b.bottom_left());
        self.editor
            .update(cx, |s, cx| s.set_selected_range(offset..offset, cx));
        self.open_spell_menu(position, window, cx);
    }

    pub fn pick_menu(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.take() else { return };
        let Some(item) = menu.items.get(i) else {
            return;
        };
        let Some(engine) = cx
            .try_global::<SpellService>()
            .and_then(|s| s.engine.clone())
        else {
            return;
        };
        match item {
            MenuItem::Replace(w) => {
                let text = self.editor.read(cx).value().to_string();
                if text.get(menu.range.clone()) != Some(menu.word.as_str()) {
                    return;
                }
                let mut new = text.clone();
                new.replace_range(menu.range.clone(), w);
                let caret = menu.range.start + w.len();
                self.splice(&text, &new, caret, window, cx);
            }
            MenuItem::Learn | MenuItem::Ignore => {
                if matches!(item, MenuItem::Learn) {
                    engine.learn(&menu.word);
                    // --- dictionary --- and the blyg's, as Studio's "add
                    // to dictionary" does.
                    super::learned(&menu.word, cx);
                } else {
                    engine.ignore(&menu.word);
                }
                cx.global_mut::<SpellService>()
                    .cache
                    .forget_word(&menu.word);
                let text = &self.last;
                self.misspelled
                    .retain(|r| text.get(r.clone()) != Some(menu.word.as_str()));
                self.schedule_check(Duration::ZERO, cx);
            }
        }
        cx.notify();
    }

    // ------------------------------------------------------------ render

    fn paint_underlines(
        editor: &Entity<TextareaState>,
        ranges: &[Range<usize>],
        text_len: usize,
        color: Hsla,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let s = editor.read(cx);
        if s.text().len() != text_len || ranges.is_empty() {
            return; // stale until the next event
        }
        let (Some(rows), Some(lh)) = (s.visible_row_range(), s.line_height()) else {
            return;
        };
        let rope = s.text();
        let lines = rope.lines_len();
        let first = rope.line_start_offset(rows.start.min(lines.saturating_sub(1)));
        let last = if rows.end >= lines {
            rope.len()
        } else {
            rope.line_start_offset(rows.end)
        };
        let font = window.text_style().font_size.to_pixels(window.rem_size());
        let style = UnderlineStyle {
            thickness: px(1.),
            color: Some(color),
            wavy: true,
        };
        let rows_of = |r: Range<usize>| -> Vec<Bounds<Pixels>> {
            let Some(b) = s.range_to_bounds(&r) else {
                return vec![];
            };
            if b.size.height <= lh * 1.5 {
                return vec![b];
            }
            // Soft-wrapped mid-word: underline each row's part.
            let text = rope.slice(r.clone()).to_string();
            let mut out = Vec::new();
            let mut seg = r.start;
            let mut prev = r.start;
            for (i, ch) in text.char_indices().skip(1).chain([(text.len(), ' ')]) {
                let k = r.start + i;
                let fits = s
                    .range_to_bounds(&(seg..k))
                    .is_some_and(|b| b.size.height <= lh * 1.5);
                if !fits {
                    out.extend(s.range_to_bounds(&(seg..prev)));
                    seg = prev;
                }
                prev = k;
                let _ = ch;
            }
            out.extend(s.range_to_bounds(&(seg..r.end)));
            out
        };
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for r in ranges.iter().filter(|r| r.start >= first && r.end <= last) {
                for b in rows_of(r.clone()) {
                    let y = b.top() + (lh + font) / 2. + px(1.);
                    window.paint_underline(point(b.left(), y), b.size.width, &style);
                }
            }
        });
    }

    /// A popup's look on the container the caller made (`a11y::list`,
    /// `menu`, `group`), so it's in the tree with its role and name.
    fn popup_card<E: Styled>(&self, e: E) -> E {
        let p = self.palette;
        // --- themes --- raised on dark themes, with an edge and a shadow
        // that show there; the chosen row is `pick()`, never a dark `sel`.
        e.bg(p.popover_ground())
            .border_1()
            .border_color(p.edge())
            .corner(self.radii.row)
            // A shadow that falls below, never over the line above (where
            // the flagged word's underline is).
            .shadow(vec![BoxShadow {
                color: p.drop().opacity(0.6),
                offset: point(px(0.), px(8.)),
                blur_radius: px(16.),
                spread_radius: px(-8.),
                inset: false,
            }])
            .p(px(4.))
            .ui_text(TextSize::Body)
            .line_height(relative(1.35))
            .font_family(SharedString::from(self.ui_font))
            .text_color(p.ink)
    }

    fn anchor_below(&self, offset: usize, cx: &App) -> Option<Point<Pixels>> {
        let s = self.editor.read(cx);
        let b = s.range_to_bounds(&(offset..offset))?;
        Some(point(b.left() - px(8.), b.bottom() + px(2.)))
    }

    fn render_mentions(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let m = self.mention.as_ref()?;
        let pos = self.anchor_below(m.at, cx)?;
        let p = self.palette;
        let n = m.shown.len();
        // The keyboard is in the editor, no ancestor of the rows: the
        // chosen row is only selected (`a11y.rs`, core wave).
        let rows = m.shown.iter().enumerate().map(|(i, c)| {
            crate::a11y::row(
                crate::a11y::keyed("mention.row", c.url.clone()),
                c.label().to_string(),
                i == m.sel,
            )
            .in_set(i, n)
            .px(px(8.))
            .py(px(4.))
            .corner(self.radii.button)
            .cursor_pointer()
            .when(i == m.sel, |d| {
                d.selected_over(&p, p.popover_ground(), p.pick())
            })
            .when(i != m.sel, |d| d.hover(|s| s.bg(p.hover())))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.pick_mention(i, window, cx);
                cx.notify();
            }))
            .child(div().truncate().child(c.label().to_string()))
            .child(
                div()
                    .ui_text(TextSize::Small)
                    .text_color(p.muted)
                    .truncate()
                    .child(match &c.handle {
                        // --- contacts --- what the blyg will publish.
                        Some(h) => format!("@{h} → {} · {}", c.host, c.why),
                        None => format!("{} · {}", c.host, c.why),
                    }),
            )
        });
        let empty = m.all.is_some() && m.shown.is_empty();
        let card = crate::a11y::list("mention.popup", "Blygs to mention")
            .map(|d| self.popup_card(d))
            .w(len(300.))
            .max_w(px(POPUP_MAX_W))
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                // Keep the editor focused (and the popup open) on a click.
                window.prevent_default();
                cx.stop_propagation();
            })
            .children(rows)
            .when(empty, |d| {
                d.child(
                    div()
                        .px(px(8.))
                        .py(px(4.))
                        .italic()
                        .text_color(p.muted)
                        .child(format!("No blyg you know matches “{}”", m.query)),
                )
            })
            .when(!m.shown.is_empty(), |d| {
                d.child(
                    div()
                        .px(px(8.))
                        .pt(px(4.))
                        .pb(px(2.))
                        .ui_text(TextSize::Small)
                        .text_color(p.muted)
                        .child(crate::keymap::hint(
                            "⏎ links the blyg · esc keeps your text",
                        )),
                )
            });
        Some(
            deferred(
                anchored()
                    .position(pos)
                    .snap_to_window_with_margin(px(8.))
                    .child(card),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }

    fn render_picker(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pk = self.picker.as_ref()?;
        let pos = self.anchor_below(pk.at, cx)?;
        let p = self.palette;
        let weak = cx.entity().downgrade();
        let set: picker::OnFilters = std::rc::Rc::new(move |f: Filters, _, cx: &mut App| {
            f.set(cx);
            let _ = weak.update(cx, |a, cx| {
                if let Some(pk) = a.picker.as_mut() {
                    pk.sel = 0;
                }
                a.search_picker(cx);
                cx.notify();
            });
        });
        let weak = cx.entity().downgrade();
        let pick: picker::OnPick = std::rc::Rc::new(move |i, window, cx: &mut App| {
            let _ = weak.update(cx, |a, cx| {
                a.pick_row(i, window, cx);
                cx.notify();
            });
        });
        let weak = cx.entity().downgrade();
        let on_tab: picker::OnTab = std::rc::Rc::new(move |tab, _, cx: &mut App| {
            let _ = weak.update(cx, |a, cx| a.choose_tab(tab, cx));
        });
        let filters = Filters::get(cx);
        let empty = pk.ext.tab.is_none() && pk.searched && pk.rows.is_empty();
        let tab_row = pk.ext.row(p, self.radii, on_tab);
        let card = crate::a11y::group("picker.popup", pk.kind.heading())
            .map(|d| self.popup_card(d))
            .w(len(440.))
            .max_w(px(POPUP_MAX_W))
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                // Keep the editor focused (and the picker open) on a click.
                window.prevent_default();
                cx.stop_propagation();
            })
            .child(
                div()
                    .px(px(8.))
                    .pt(px(3.))
                    .pb(px(5.))
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(
                        div()
                            .ui_text(TextSize::Small)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.muted)
                            .child(pk.kind.heading()),
                    )
                    .children(tab_row)
                    .map(|d| match pk.ext.on_ext() {
                        // An extension's tab: its count or its error.
                        Some(_) => d.child(
                            div()
                                .ui_text(TextSize::Small)
                                .text_color(p.muted)
                                .child(pk.ext.rows.status()),
                        ),
                        None => d.child(picker::filter_row(p, self.radii, &filters, &pk.subs, set)),
                    }),
            )
            .child(
                crate::a11y::list("picker.rows", pk.kind.heading())
                    .max_h(px(300.))
                    .scrolls_y()
                    .track_scroll(&pk.scroll)
                    .map(|d| match pk.ext.on_ext() {
                        Some(_) => d.children(picker::tab_rows(
                            p,
                            self.radii,
                            p.popover_ground(),
                            pk.ext.rows.rows(),
                            pk.sel,
                            pick,
                        )),
                        None => d.children(picker::rows(p, self.radii, p.popover_ground(), pk.kind, &pk.rows, pk.sel, pick)),
                    }),
            )
            .when(empty, |d| {
                d.child(
                    div()
                        .px(px(8.))
                        .py(px(4.))
                        .italic()
                        .text_color(p.muted)
                        .child(if pk.query.trim().is_empty() {
                            "Nothing to offer here. Links and quotes come from your published posts and your blyg subscriptions.".to_string()
                        } else {
                            format!("Nothing held matches “{}”", pk.query.trim())
                        }),
                )
            })
            .child(
                div()
                    .px(px(8.))
                    .pt(px(4.))
                    .pb(px(2.))
                    .ui_text(TextSize::Small)
                    .text_color(p.muted)
                    .child(crate::keymap::hint_owned(format!(
                        "type to search · ↑↓ choose · ⏎ {} · esc keeps your text",
                        pk.kind.enter_hint()
                    ))),
            );
        Some(
            deferred(
                anchored()
                    .position(pos)
                    .snap_to_window_with_margin(px(8.))
                    .child(card),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }

    fn render_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let p = self.palette;
        let guesses = menu
            .items
            .iter()
            .filter(|i| matches!(i, MenuItem::Replace(_)))
            .count();
        let mut card = crate::a11y::menu("spell.menu", "Spelling")
            .map(|d| self.popup_card(d))
            .min_w(px(180.))
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.menu = None;
                cx.notify();
            }));
        if guesses == 0 {
            card = card.child(
                div()
                    .px(px(8.))
                    .py(px(4.))
                    .italic()
                    .text_color(p.muted)
                    .child("No guesses"),
            );
        }
        for (i, item) in menu.items.iter().enumerate() {
            if i == guesses {
                card = card.child(div().my(px(3.)).h(px(1.)).bg(p.edge()));
            }
            card = card.child(
                crate::a11y::menu_item(("spell.item", i), item_label(item).to_string())
                    .px(px(8.))
                    .py(px(3.))
                    .corner(self.radii.button)
                    .cursor_pointer()
                    .when(i == menu.sel, |d| {
                        d.selected_over(&p, p.popover_ground(), p.pick())
                    })
                    .when(i != menu.sel, |d| d.hover(|s| s.bg(p.hover())))
                    .when(matches!(item, MenuItem::Replace(_)), |d| {
                        d.font_weight(FontWeight::SEMIBOLD)
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.pick_menu(i, window, cx);
                    }))
                    .child(item_label(item).to_string()),
            );
        }
        Some(
            deferred(
                anchored()
                    .position(menu.position)
                    .snap_to_window_with_margin(px(8.))
                    .child(card),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }
}

/// A contact pick's close-up (studio 0.66, #158, `punctuationAfterPick`):
/// a pick writes `@handle `, and punctuation typed straight after takes the
/// space's place. GPUI's textarea has no `beforeinput` and no public undo
/// grouping, so the key lands, is undone through the editor's own `Undo`,
/// and the closed-up text is written over the pick in one replacement: one
/// undo step, back to the pick. Under an open IME composition nothing is
/// closed up; when the editor isn't focused the close-up is a plain second
/// replacement (two undo steps).
enum PickMark {
    /// A pick left the caret at `at` and the text `after`.
    Picked { at: usize, after: String },
    /// Punctuation landed after the pick and its undo is on the way: when
    /// the text is `after` again, it becomes `fixed`, caret at `caret`.
    Closing {
        after: String,
        fixed: String,
        caret: usize,
    },
}

/// The one character `old -> new` typed at `at`, the caret now after it, if
/// that is all the edit did (not a paste, a deletion or a replacement).
fn typed_at<'a>(old: &str, new: &'a str, at: usize, cursor: usize) -> Option<&'a str> {
    let n = new.len().checked_sub(old.len()).filter(|&n| n > 0)?;
    let typed = new.get(at..at + n)?;
    let same = new.get(..at)? == old.get(..at)? && new.get(at + n..)? == old.get(at..)?;
    (cursor == at + n && same && typed.chars().count() == 1).then_some(typed)
}

fn item_label(i: &MenuItem) -> &str {
    match i {
        MenuItem::Replace(w) => w,
        MenuItem::Learn => "Learn Spelling",
        MenuItem::Ignore => "Ignore",
    }
}

impl Render for Assist {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.editor.read(cx).focus_handle(cx).is_focused(window);
        let editor = self.editor.clone();
        let ranges = self.misspelled.clone();
        let text_len = self.last.len();
        let color = self.palette.over;
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        Self::paint_underlines(
                            &editor, &ranges, text_len, color, bounds, window, cx,
                        )
                    },
                )
                .size_full(),
            )
            .when(focused, |d| {
                d.children(self.render_mentions(cx))
                    .children(self.render_picker(cx))
                    .children(self.render_menu(cx))
            })
    }
}
