//! The reading list (⌘R): one row per post, and the post on the right with
//! its version pill, "edited since you read it", thumbs and actions.

use crate::a11y::GrowHit as _;
use crate::a11y::{Scroller, Scrolls as _};
use crate::theme_ext::Round as _;
use crate::type_scale::{TextSize, UiText as _, len};
use blyg_core::{RemoteRef, SubscriptionKind};
use gpui_kit::base::input::{Escape, InputEvent, InputState, MoveDown, MoveUp};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::vm::{self, Key};
use super::{Load, Opened};
use crate::a11y::A11y as _;
use crate::app::MainView;
use crate::theme::Rule;
use crate::theme_ext::Selected;
use crate::vm::DiffOp; // --- themes --- dividers

/// What the detail pane shows under the post (for tests and render alike).
#[derive(Debug, Clone, PartialEq)]
pub enum EditedBlock {
    /// Read at a pinned version: a real diff pinned → now.
    Diff {
        heading: String,
        runs: Vec<(DiffOp, String)>,
    },
    /// Read at an unpinned version: the author's notes only.
    Notes { heading: String, notes: Vec<String> },
}

/// The reading header's line: the picks, else a search's matches, else
/// how many posts are to read (reader-local, private state: allowed, never
/// social) and the keys. `found` is the shown count while a search is typed.
pub fn reading_hint(stream: bool, picked: usize, unread: usize, found: Option<usize>) -> String {
    let keys = crate::keymap::hint(if stream {
        "j/k move · ⏎ read more · ⇧R all read · / search · esc back"
    } else {
        // --- reader folders ---
        "←→ panes · j/k posts · space next unread · r/u read/unread · ⌘A picks all · \
         ⇧R all read · / search"
    });
    if picked > 0 {
        // --- read/unread ---
        format!("{picked} picked · r marks read · u unread · esc lets go")
    } else if let Some(n) = found {
        format!("{n} found · esc clears")
    } else if unread > 0 {
        format!("{unread} to read · {keys}")
    } else {
        keys.into()
    }
}

/// Scrolls down, its clip reaching over the pane's room for the focus ring
/// as its row's did: in a narrow pane a button can need it.
fn scrolls_with_ring(d: Stateful<Div>) -> Scroller {
    d.scrolls_y()
        .mr(px(-crate::a11y::RING_W))
        .pr(px(crate::a11y::RING_W))
}

/// What stands over or under an open post: where the post would have no
/// room (`post_room`), it gives way, and scrolls.
fn beside_post(id: &'static str) -> Scroller {
    scrolls_with_ring(div().id(id).flex().flex_col().flex_shrink(1.))
}

/// The reading search's placeholder. Larger text has no room for its keys,
/// which would be cut.
fn search_words(scale: crate::type_scale::UiScale) -> &'static str {
    match scale.get() > 1.25 {
        true => "Search your reading…",
        false => crate::keymap::hint("Search your reading…  (⌘F or /)"),
    }
}

impl MainView {
    /// Every reading row, in display order (a search doesn't change these).
    #[cfg(test)]
    pub(crate) fn reading_rows(&self) -> &[blyg_core::ReadingItem] {
        &self.reading.rows
    }

    /// Remote ids of the rows the list shows now (after any search).
    #[cfg(test)]
    pub(crate) fn reading_shown_ids(&self) -> Vec<String> {
        self.reading
            .shown_rows()
            .map(|r| r.remote_id.to_string())
            .collect()
    }

    /// The "edited since you read it" block for the open post, if any.
    pub(crate) fn edited_block(&self) -> Option<EditedBlock> {
        let o = self.reading.opened.as_ref()?;
        let read = o.item.read_version?;
        if read >= o.item.version || o.item.state == "tombstone" {
            return None;
        }
        // A diff only from a pinned read version: both sides are public.
        if let Some(base) = o.diff_base.as_ref().filter(|b| b.version == read) {
            let (_, runs) = crate::vm::word_diff(&base.content_md, &o.item.content_md);
            return Some(EditedBlock::Diff {
                heading: vm::edited_heading(read, o.item.version, true),
                runs,
            });
        }
        let notes = o
            .changelog
            .ready()
            .map(|log| vm::notes_between(log, read, o.item.version))
            .unwrap_or_default();
        Some(EditedBlock::Notes {
            heading: vm::edited_heading(read, o.item.version, false),
            notes,
        })
    }

    // ------------------------------------------------------------ search

    /// The interface's text is another size.
    pub(crate) fn reading_search_scaled(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let words = search_words(self.prefs.ui_scale);
        if let Some(search) = &self.reading.search {
            search.update(cx, |s, cx| s.set_placeholder(words, window, cx));
        }
    }

    /// Make the search field once there's a window (the first ⌘R).
    pub(super) fn ensure_reading_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reading.search.is_some() {
            return;
        }
        let input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder(search_words(self.prefs.ui_scale));
            crate::a11y::text_field(&mut s, "reading.search", "Search reading");
            s
        });
        let sub = cx.subscribe_in(&input, window, |this, input, ev, window, cx| match ev {
            InputEvent::Change => {
                let q = input.read(cx).value().to_string();
                this.apply_reading_query(q, cx);
            }
            // ⏎: to the list, opening the first match if nothing is open.
            InputEvent::PressEnter { .. } => {
                if this.reading.sel.is_none() {
                    this.move_reading(1, window, cx);
                }
                window.focus(&this.reading.focus, cx);
                cx.notify();
            }
            _ => {}
        });
        self._subs.push(sub);
        self.reading.search = Some(input);
    }

    pub(in crate::app) fn focus_reading_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ensure_reading_search(window, cx);
        if let Some(s) = &self.reading.search {
            s.update(cx, |s, cx| {
                s.focus(window, cx);
                s.select_all(window, cx);
            });
        }
        cx.notify();
    }

    pub(super) fn reading_search_focused(&self, window: &Window, cx: &App) -> bool {
        self.reading
            .search
            .as_ref()
            .is_some_and(|s| s.read(cx).focus_handle(cx).is_focused(window))
    }

    /// Set the search text (the field and the filter together).
    pub(crate) fn set_reading_query(
        &mut self,
        q: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(s) = &self.reading.search {
            s.update(cx, |s, cx| s.set_value(q.to_string(), window, cx));
        }
        self.apply_reading_query(q.to_string(), cx);
    }

    /// Filter the list. The open post stays open while it still matches;
    /// otherwise the selection and the reader clear (nothing is opened, so
    /// nothing is marked read, just by typing). ↓ or ⏎ opens the first match.
    fn apply_reading_query(&mut self, q: String, cx: &mut Context<Self>) {
        if self.reading.query == q {
            return;
        }
        self.reading.query = q;
        self.reading.narrow_next();
        self.reading.refilter();
        let keep = self
            .reading
            .sel
            .as_ref()
            .and_then(|k| self.reading.shown_pos(k));
        match keep {
            Some(ix) => {
                self.reading.stream.list.scroll_to_reveal_item(ix);
                self.reading
                    .list_scroll
                    .scroll_to_item(ix, ScrollStrategy::Nearest)
            }
            None => {
                self.reading.sel = None;
                self.reading.opened = None;
                self.reading
                    .list_scroll
                    .scroll_to_item(0, ScrollStrategy::Top);
            }
        }
        cx.notify();
    }

    /// The search field above the reading list.
    pub(super) fn render_reading_search(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.on_page();
        let Some(search) = self.reading.search.as_ref() else {
            return div().into_any_element();
        };
        div()
            .id("reading-search")
            .flex_none()
            .h(len(34.))
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(14.))
            .rule_b(&p)
            .child(
                div()
                    .ui_text(TextSize::Emphasis)
                    .text_color(p.muted)
                    .child("⌕"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_family(self.prefs.ui().family)
                    .ui_text(TextSize::CalloutLarge)
                    .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                        cx.stop_propagation();
                        this.move_reading(-1, window, cx);
                    }))
                    .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                        cx.stop_propagation();
                        this.move_reading(1, window, cx);
                    }))
                    // esc clears the search; on an empty one it hands the
                    // keys back to the list.
                    .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                        cx.stop_propagation();
                        if this.reading.query.is_empty() {
                            window.focus(&this.reading.focus, cx);
                            cx.notify();
                        } else {
                            this.set_reading_query("", window, cx);
                        }
                    }))
                    .child(crate::theme_ext::input(search, &p)),
            )
            .into_any_element()
    }

    pub(super) fn move_reading(
        &mut self,
        delta: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // --- stream --- the stream selects; the pane follows when open.
        if self.reading.mode == super::stream_vm::ReadMode::Stream {
            self.stream_move(delta, window, cx);
            return;
        }
        // --- agentic driver --- the edition's cards, outside ones too.
        if self.agentic_move(delta, window, cx) {
            return;
        }
        // ↑/↓ move through what the list shows (the search's matches).
        let n = self.reading.shown.len();
        if n == 0 {
            return;
        }
        let cur = self
            .reading
            .sel
            .as_ref()
            .and_then(|k| self.reading.shown_pos(k));
        let next = match cur {
            None => 0,
            Some(i) => (i as isize + delta).clamp(0, n as isize - 1) as usize,
        };
        if Some(next) == cur {
            return;
        }
        let Some(key) = self.reading.shown_rows().nth(next).map(vm::key) else {
            return;
        };
        self.reading
            .list_scroll
            .scroll_to_item(next, ScrollStrategy::Nearest);
        // --- reader view --- moving with the keys doesn't hand pages to
        // the default browser (elsewhere than macOS).
        self.reading.site.moving = true;
        self.open_reading(key, window, cx);
        self.reading.site.moving = false;
    }

    /// Open a post: show it, fetch its versions (and the pinned diff base
    /// while the old read version still stands), then mark it read.
    pub(crate) fn open_reading(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self
            .reading
            .rows
            .iter()
            .find(|r| vm::key(r) == key)
            .cloned()
        else {
            return;
        };
        // --- quote targets --- opened from a quote: show its version.
        let want = self.reading.want_version.take();
        self.reading.sel = Some(key.clone());
        // --- reader folders --- stays listed in its source once read.
        self.reading.sticky.insert(key.clone());
        let tombstone = item.state == "tombstone";
        let responses = self.backend.responses(&item.origin, &item.remote_id);
        if self.is_own_origin(&item.origin) && matches!(self.reading.mentions, Load::Idle) {
            self.load_mentions(cx);
        }
        self.browse_pane_opening(); // --- browse ---
        self.reading.opened = Some(Opened {
            responses,
            key: key.clone(),
            item,
            changelog: if tombstone { Load::Idle } else { Load::Loading },
            shown: if tombstone { Load::Idle } else { Load::Loading },
            diff_base: None,
            ix: None,
            dropdown: false,
            pins: Default::default(),
            diff_vs_now: false,
        });
        self.browse_visited(cx); // --- browse --- the walk, and its links
        // --- reader view / changelog ---
        self.site_opened(cx);
        self.ensure_changelog_settings(cx);
        // --- end reader view / changelog ---
        cx.notify();
        // --- own posts --- your history, never a read mark.
        if super::own::is_own(&key) {
            self.reading.want_version = want;
            self.load_own_opened(key, window, cx);
            return;
        }
        let backend = self.backend.clone();
        let (sub, rid) = key.clone();
        // --- studio 0.71 --- opening counts as reading it, unless the
        // blyg's "Count an entry as read" is "only when I mark it".
        let mark = self.reading.count_read.on_open();
        let task = cx.background_spawn(async move {
            let fetched = (!tombstone).then(|| {
                let base = backend.pinned_diff_base(&sub, &rid);
                let log = backend.remote_versions(&sub, &rid);
                let shown = backend.remote_shown_versions(&sub, &rid);
                (base, log, shown)
            });
            if mark {
                let _ = backend.mark_read(&sub, &rid);
            }
            fetched
        });
        cx.spawn_in(window, async move |this, cx| {
            let fetched = task.await;
            let _ = this.update_in(cx, |v, _, cx| {
                let Some(o) = v.reading.opened.as_mut().filter(|o| o.key == key) else {
                    return;
                };
                let mut pick = None;
                if let Some((base, log, shown)) = fetched {
                    o.diff_base = base;
                    o.changelog = Load::from_result(log);
                    o.shown = Load::from_result(shown.map(|s| vm::shown(&s)));
                    o.ix = o.shown.ready().and_then(|s| vm::current_ix(s));
                    pick = want
                        .and_then(|w| o.shown.ready()?.iter().position(|s| s.version == w))
                        .filter(|&i| Some(i) != o.ix);
                }
                if let Some(i) = pick {
                    v.select_version(i, cx);
                }
                v.changelog_maybe_summarize(cx); // --- changelog display ---
                cx.notify();
            });
        })
        .detach();
    }

    /// ‹ / › on the version pill: step through current + pinned only.
    pub(super) fn step_version(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(o) = self.reading.opened.as_ref() else {
            return;
        };
        let (Some(shown), Some(ix)) = (o.shown.ready(), o.ix) else {
            return;
        };
        let next = ix as isize + delta;
        if next < 0 || next as usize >= shown.len() {
            return;
        }
        self.select_version(next as usize, cx);
    }

    pub(crate) fn select_version(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(o) = self.reading.opened.as_mut() else {
            return;
        };
        let Some(v) = o.shown.ready().and_then(|s| s.get(ix)).cloned() else {
            return;
        };
        o.ix = Some(ix);
        o.dropdown = false;
        o.diff_vs_now = false;
        if !v.current && !o.pins.contains_key(&v.version) {
            // Pinned: fetch its public document (cached forever by core).
            o.pins.insert(v.version, Load::Loading);
            let (sub, rid) = o.key.clone();
            let key = o.key.clone();
            let backend = self.backend.clone();
            let version = v.version;
            // --- quote targets --- a post fetched without a subscription
            // reads its pins straight from its origin.
            // --- own posts --- yours from your public pin files.
            let origin = (super::original::is_external(&key) || super::own::is_own(&key))
                .then(|| o.item.origin.clone());
            let task = cx.background_spawn(async move {
                match origin {
                    Some(origin) => backend.public_pinned(&origin, &rid, version),
                    None => backend.remote_pinned(&sub, &rid, version),
                }
            });
            cx.spawn(async move |this, cx| {
                let r = task.await;
                let _ = this.update(cx, |v, cx| {
                    if let Some(o) = v.reading.opened.as_mut().filter(|o| o.key == key) {
                        o.pins.insert(version, Load::from_result(r));
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        cx.notify();
    }

    fn toggle_thumb(&mut self, up: bool, cx: &mut Context<Self>) {
        let Some(o) = self.reading.opened.as_ref() else {
            return;
        };
        self.toggle_thumb_for(o.key.clone(), o.item.thumb, up, cx);
    }

    /// 👍 / 👎 on a post whose thumb is `current` (again clears it).
    pub(super) fn toggle_thumb_for(
        &mut self,
        key: Key,
        current: Option<i8>,
        up: bool,
        cx: &mut Context<Self>,
    ) {
        // --- own posts --- no signals about your own posts.
        if super::own::is_own(&key) {
            return;
        }
        let want = if up { 1 } else { -1 };
        let thumb = if current == Some(want) {
            None
        } else {
            Some(want)
        };
        let (sub, rid) = key;
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move { backend.signal(&sub, &rid, thumb) });
        cx.spawn(async move |this, cx| {
            if let Err(e) = task.await {
                let _ = this.update(cx, |v, cx| {
                    v.show_toast(format!("Couldn't send the signal: {e}"), None, cx)
                });
            }
        })
        .detach();
    }

    #[cfg(test)]
    pub(crate) fn reading_action_for_test(
        &mut self,
        action: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reading_action(action, window, cx)
    }

    pub(crate) fn reading_action(
        &mut self,
        action: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(o) = self.reading.opened.as_ref() else {
            return;
        };
        let item = o.item.clone();
        let pinned = o.pinned_on_screen().cloned();
        match action {
            // The current version's actions work on any post (the stream's
            // selected one too); "AI reply" never on a pinned view. Reply
            // quotes the whole post; a passage is chosen in the stub editor
            // (studio 0.31).
            "Quote" | "Reply" | "Link post" | "Open on web" | "Catch up" => {
                self.item_action(item, action, window, cx)
            }
            // --- own posts --- no AI reply to yourself.
            "AI reply" if pinned.is_none() && !super::own::is_own_row(&item) => {
                self.item_action(item, action, window, cx)
            }
            "Notes" => self.notes_add_post(item, true, window, cx), // --- notes ---
            // --- private items --- raise this one to public, asked first.
            super::private::RAISE => {
                let Some(id) = self.own_local_id(&item.remote_id) else {
                    return;
                };
                self.raise_private(id, vm::row_title(&item), window, cx)
            }
            // --- background ---
            super::background::PLACE | super::background::CLEAR | super::background::BLYG => {
                self.background_action(action, cx)
            }
            "Shelf" => self.toggle_reading_shelf(vm::key(&item), cx), // --- shelf sync ---
            "Hopper" => {
                // --- hoppers ---
                let title = vm::title(&item.content_md);
                self.open_hopper_picker_for(vm::key(&item), title, window, cx)
            }
            "Quote this version" => {
                let Some(v) = pinned else { return };
                let text = o
                    .pins
                    .get(&v.version)
                    .and_then(|l| l.ready())
                    .map(|p| p.content_md.clone());
                let Some(text) = text else {
                    self.show_toast("The pinned version is still loading", None, cx);
                    return;
                };
                let url = blyg_core::pin_doc_url(&item.origin, &item.remote_id, v.version);
                let snippet =
                    vm::quote_pinned(&text, &vm::host(&item.origin), v.version, url.as_deref());
                self.quote_into_thread(snippet, window, cx);
            }
            "Fork this pin" | "Fork" => {
                // Forking descends from pins only: the pin on screen, or a
                // current version that is itself pinned.
                let version = match pinned {
                    Some(v) => v.version,
                    None if o.current_is_pinned() => item.version,
                    None => return,
                };
                // --- own fork --- yours forks from ⌘Y only.
                if super::own::is_own_row(&item) {
                    return;
                }
                let of = RemoteRef {
                    origin: item.origin.clone(),
                    id: item.remote_id.to_string(),
                    version,
                    cited: None,
                };
                self.fork_pin(of, window, cx);
            }
            "Subscribe" => self.follow_url(item.origin.clone(), cx),
            "Diff vs now" => {
                if let Some(o) = self.reading.opened.as_mut() {
                    o.diff_vs_now = !o.diff_vs_now;
                }
                cx.notify();
            }
            "Back to current" => {
                let ix = o.shown.ready().and_then(|s| vm::current_ix(s));
                if let Some(ix) = ix {
                    self.select_version(ix, cx);
                }
            }
            _ => {}
        }
    }

    /// The current version's actions on any post (the open one, or the
    /// stream's selected one): Quote, Reply, AI reply, Open on web.
    pub(crate) fn item_action(
        &mut self,
        item: blyg_core::ReadingItem,
        action: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let blyg = self
            .reading
            .subs
            .iter()
            .find(|s| s.id == item.subscription_id)
            .is_none_or(|s| s.kind == SubscriptionKind::Blyg);
        // --- private items --- the one gate for every menu, chip and key
        // that can reach these: no public route serves a private version, so
        // there is no page to open, and a publish naming it is refused
        // (`CoreError::NamesPrivate`). The chips leave them out; this is what
        // holds when another surface doesn't.
        if self.is_private_row(&vm::key(&item))
            && matches!(action, "Quote" | "Reply" | "Link post" | "Open on web")
        {
            self.show_toast(super::private::NO_PUBLIC_PAGE, None, cx);
            return;
        }
        match action {
            "Quote" => {
                let snippet = if blyg {
                    // --- quote labels --- `![[id | label]]`, as the picker writes.
                    vm::quote_directive(&item, self.backend.server_outdated())
                } else {
                    // RSS items aren't transcludable: quote with a link.
                    vm::feed_quote(
                        &vm::title(&item.content_md),
                        &vm::host(&item.origin),
                        vm::web_url(&item).as_deref(),
                    )
                };
                self.quote_into_thread(snippet, window, cx);
            }
            "Reply" => self.start_stub(&item, window, cx),
            // A plain `[[id]]` link in a new fragment: no stub_of, no mention.
            "Link post" if blyg => match self.backend.create_draft(
                blyg_core::Kind::Fragment,
                &vm::link_post_body(&item.remote_id),
            ) {
                Ok(id) => {
                    self.open_new_draft(&id, window, cx);
                    self.show_toast(
                        format!("New fragment linking {}", vm::host(&item.origin)),
                        None,
                        cx,
                    );
                }
                Err(e) => self.show_toast(format!("Couldn't start a post: {e}"), None, cx),
            },
            "Link post" => self.show_toast("Feed posts can't be linked with [[…]]", None, cx),
            // --- catch up --- the conversation leading to it.
            "Catch up" => {
                self.open_catch_up(item.origin.clone(), item.remote_id.to_string(), window, cx)
            }
            // --- follow-ups --- a stub with a generated reply, for review.
            "AI reply" if !super::own::is_own_row(&item) => self.ai_reply_to(item, window, cx),
            "Notes" => self.notes_add_post(item, false, window, cx), // --- notes ---
            "Shelf" => self.toggle_reading_shelf(vm::key(&item), cx), // --- shelf sync ---
            "Hopper" => {
                // --- hoppers ---
                let title = vm::title(&item.content_md);
                self.open_hopper_picker_for(vm::key(&item), title, window, cx)
            }
            "Open on web" => match vm::web_url(&item) {
                Some(u) => {
                    cx.open_url(&u);
                    self.show_toast("Opening in your browser…", None, cx);
                }
                None => self.show_toast("No web address for this post", None, cx),
            },
            _ => {}
        }
    }

    /// Reply: a stub of `item` quoting the whole post (studio 0.31, the
    /// server's own `![[id]]\n\n` prefill), the caret below the quote. The
    /// stub editor's hint line then offers a passage instead
    /// (`MainView::render_stub_bar`).
    fn start_stub(
        &mut self,
        item: &blyg_core::ReadingItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let body = vm::stub_body(&item.remote_id);
        let of = RemoteRef {
            origin: item.origin.clone(),
            id: item.remote_id.to_string(),
            version: item.version,
            cited: None,
        };
        match self.backend.create_stub(&of, &body) {
            Ok(id) => {
                self.open_new_draft(&id, window, cx);
                // --- own posts --- a stub of your own post (stub_of names
                // your origin: a citation is absolute).
                let whom = if super::own::is_own_row(item) {
                    "your post".to_string()
                } else {
                    vm::host(&item.origin)
                };
                self.show_toast(
                    format!("Replying to {whom}"),
                    Some("Quoting the whole post · choose a passage above the editor".into()),
                    cx,
                );
            }
            Err(e) => self.show_toast(format!("Couldn't start a reply: {e}"), None, cx),
        }
    }

    /// The action row under the open post: each chip names what it
    /// creates (a stub, a quote in a thread, a fork of a pin), with a
    /// one-sentence tooltip; Fork shows greyed on the current version.
    pub(crate) fn reading_action_chips(&self) -> Vec<vm::ActionChip> {
        let Some(o) = self.reading.opened.as_ref() else {
            return vec![];
        };
        let item = &o.item;
        // --- quote targets --- not followed: Subscribe, Reply, Open on web.
        if super::original::is_external(&o.key) {
            let ctx = vm::ActionCtx {
                blyg: true,
                version: item.version,
                current: item.version,
                pins: vec![],
                current_pinned: false,
                shelved: false,
            };
            return ["Subscribe", "Reply", "Open on web"]
                .into_iter()
                .map(|id| vm::action_chip(id, &ctx))
                .collect();
        }
        let ids = match self.pill_model() {
            Some(pm) => pm.actions,
            None if item.state == "tombstone" => vec![],
            None => vm::CURRENT_ACTIONS.to_vec(),
        };
        let shown = o.shown.ready().map(Vec::as_slice).unwrap_or_default();
        let ctx = vm::ActionCtx {
            blyg: self
                .reading
                .subs
                .iter()
                .find(|s| s.id == item.subscription_id)
                .is_none_or(|s| s.kind == SubscriptionKind::Blyg),
            version: o
                .pinned_on_screen()
                .map(|v| v.version)
                .unwrap_or(item.version),
            current: item.version,
            pins: shown
                .iter()
                .filter(|v| !v.current && v.pinned)
                .map(|v| v.version)
                .collect(),
            current_pinned: o.current_is_pinned(),
            shelved: self.on_reading_shelf(item), // --- shelf sync ---
        };
        // --- own posts --- your row: no AI reply (and Fork per FORK_OWN).
        let mut ids = if super::own::is_own(&o.key) {
            super::own::own_action_ids(ids)
        } else {
            ids
        };
        // --- private items --- a private card can't offer a public link or
        // a directive naming it; it offers "Make public" instead.
        if self.is_private_row(&o.key) {
            ids = super::private::action_ids(ids);
        }
        // --- catch up --- only when it draws on something known here.
        if !ids.is_empty() && self.has_ancestors(&item.origin, &item.remote_id) {
            ids.push("Catch up");
        }
        let mut chips: Vec<vm::ActionChip> = ids
            .into_iter()
            // A feed post has no id to link.
            .filter(|id| *id != "Link post" || ctx.blyg)
            .map(|id| vm::action_chip(id, &ctx))
            .collect();
        // --- background --- Background / Foreground, the blyg (studio 0.61).
        chips.extend(self.background_chips(item));
        chips
    }

    /// The chips in the row under the open post, and those behind "⋯ More"
    /// (`vm::split_chips`).
    pub(crate) fn reading_chip_rows(&self) -> (Vec<vm::ActionChip>, Vec<vm::ActionChip>) {
        vm::split_chips(self.reading_action_chips())
    }

    /// "⋯ More"'s menu: the less common actions on the open post, then
    /// ⤳ Add to trail for a blyg post (`t`). Fork, greyed in the row before,
    /// says where forking lives when chosen.
    pub(crate) fn post_more_items(&self) -> Vec<(String, Option<super::sources::MenuCmd>, bool)> {
        use super::sources::MenuCmd;
        let (_, more) = self.reading_chip_rows();
        let mut v: Vec<_> = more
            .into_iter()
            .map(|c| {
                let label = if c.enabled {
                    c.label
                } else {
                    format!("{} · needs a pinned version", c.label)
                };
                (label, Some(MenuCmd::PostAction(c.id)), false)
            })
            .collect();
        // --- trails --- blyg posts only (a trail publishes as quotes).
        let trail = self.reading.opened.as_ref().is_some_and(|o| {
            !super::original::is_external(&o.key)
                && self
                    .reading
                    .subs
                    .iter()
                    .find(|s| s.id == o.item.subscription_id)
                    .is_none_or(|s| s.kind == SubscriptionKind::Blyg)
        });
        // The studio's entry menu (`reading.tsx:674, 680, 717`): a link
        // to it (a feed's entry has no id), its address, its author.
        // Only a post listed here (one opened from elsewhere has no row
        // for the Post menu's commands to act on).
        if let Some(o) = self
            .reading
            .opened
            .as_ref()
            .filter(|o| !super::original::is_external(&o.key))
        {
            if !super::feed_vm::is_l0(&o.item, &self.reading.subs) {
                v.push(("Copy [[id]]".into(), Some(MenuCmd::CopyIdLink), false));
            }
            v.push(("Copy URL".into(), Some(MenuCmd::CopyUrl), false));
            v.push((
                "Add Author to Address Book…".into(),
                Some(MenuCmd::AddAuthor),
                false,
            ));
        }
        if trail {
            v.push((
                format!("{} Add to trail", crate::app::trails::GLYPH),
                Some(MenuCmd::AddToTrail),
                false,
            ));
        }
        v
    }

    // ------------------------------------------------------------ render

    pub(super) fn render_reading_screen(
        &self,
        body_font: &SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette.on_page();
        // --- unread counts --- the one rule (`sources_vm::counts_as_unread`):
        // the same number as All unread and the status bar.
        let unread = super::sources_vm::unread_total(&self.reading.rows, &self.reading.hopper_only);
        let stream = self.reading.mode == super::stream_vm::ReadMode::Stream;
        let picked = self.reading.picked.set.len();
        // --- stream search --- "N found · esc clears" while searching.
        let found = (!self.reading.query.trim().is_empty()).then_some(self.reading.shown.len());
        let hint = if !self.reading.available {
            String::new()
        } else {
            crate::keymap::hint_owned(reading_hint(stream, picked, unread, found))
        };
        // --- stream --- the Stream | Reader toggle (⌥⌘1 / ⌥⌘2).
        let mut actions = vec![self.render_mode_toggle(cx)];
        // --- reader order --- the Feed's own controls (kinds, order).
        if let Some(c) = self.render_feed_controls(cx) {
            actions.insert(0, c);
        }
        if !stream {
            // --- reader folders --- the sources pane's button (⌥⌘S).
            actions.insert(0, self.render_sources_button(cx));
        }
        let header = self.screen_header("Reading", hint, actions);
        // Larger text beside docked notes in a small window: the header's
        // lines scroll before the compose bar leaves the window.
        let header = match self.prefs.ui_scale.is_large() {
            true => div()
                .id("reading-header")
                .min_h(px(self.omni_h()))
                .scrolls_y()
                .child(header)
                .into_any_element(),
            false => header.into_any_element(),
        };
        if !self.reading.available {
            return div()
                .flex_1()
                .flex()
                .flex_col()
                .child(header)
                .child(self.unavailable())
                .children(self.render_compose_bar(cx)) // --- reading compose ---
                .into_any_element();
        }
        if stream {
            return div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(header)
                .child(self.render_stream_body(body_font, cx))
                .children(self.render_compose_bar(cx)) // --- reading compose ---
                // ⋯ More's menu (the Reader draws it with its sources pane).
                .children(self.render_source_menu(cx))
                .into_any_element();
        }
        // --- agentic feed --- the edition draws itself in the list's place.
        let agentic = self.reading.source
            == super::sources_vm::Source::Smart(super::sources_vm::Smart::Agentic);
        let held = self.reading.rows.len();
        let count = if agentic { 0 } else { self.reading.shown.len() };
        let (rows, list) = (
            &self.reading.list_scroll,
            crate::app::restore::List::Reading,
        );
        crate::app::restore::hold_scroll(rows, count, list, cx);
        // --- reader folders --- a source with nothing in it (no search).
        let empty_source = !agentic
            && held > 0
            && count == 0
            && self.reading.query.trim().is_empty()
            && !self.reading.feed_waiting(); // --- reader order ---
        let list = crate::a11y::group("reading.list-pane", "Posts to read")
            .debug_selector(|| "reader-list-pane".into())
            .track_focus(&self.tab.reading_list) // --- tab order ---
            .w(relative(if self.reading.sources_open { 0.3 } else { 0.38 }))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .rule_r(&p)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.set_pane(super::sources_vm::Pane::List, cx)),
            )
            .when(held > 0, |d| d.child(self.render_source_title()))
            .when(held > 0, |d| d.child(self.render_reading_search(cx)))
            .when(agentic && self.reading.opened.is_some(), |d| {
                d.child(self.render_agentic_page(false, cx))
            })
            .when(held == 0 && !agentic, |d| {
                d.child(self.empty_note(crate::keymap::hint(
                    "Nothing to read yet. Subscribe to a blyg or a feed (⌃⇧⌘S).",
                )))
            })
            .when(empty_source, |d| {
                d.child(self.empty_note(super::sources_vm::empty_label(&self.reading.source)))
            })
            .when(
                held > 0 && count == 0 && !empty_source && !agentic && !self.reading.feed_waiting(),
                |d| {
                    d.child(
                        div()
                            .id("reading-no-match")
                            .p(px(16.))
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .ui_text(TextSize::Body)
                                    .text_color(p.ink)
                                    .child(vm::no_match(&self.reading.query)),
                            )
                            .child(
                                div()
                                    .font_family(self.chrome())
                                    .ui_text(TextSize::Label)
                                    .text_color(p.muted)
                                    .child(crate::keymap::hint(
                                        "Searches titles, authors and text of the posts held \
                                     on this Mac · esc clears",
                                    )),
                            ),
                    )
                },
            )
            .when(count > 0, |d| {
                // --- a11y --- a list box of the rows (HIG 01:A3).
                d.child(
                    crate::a11y::list("reading.list", "Reading list")
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .flex()
                        .flex_col()
                        .child(crate::a11y::in_uniform_list(
                            &self.reading.list_scroll,
                            uniform_list(
                                "reading-rows",
                                count,
                                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                    range
                                        .map(|ix| this.render_reading_row(ix, count, cx))
                                        .collect::<Vec<_>>()
                                }),
                            )
                            .track_scroll(&self.reading.list_scroll)
                            .flex_1()
                            .min_h_0()
                            .w_full(),
                        )),
                )
            })
            .map(|d| {
                let shown = self.ring_shown(&self.tab.reading_list);
                let ring = crate::a11y::ring_colour(&p);
                crate::a11y::focus_ring(d, shown, "focus-ring reading.list-pane", ring)
            });
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(header)
            // --- reader folders --- sources | list | post. --- ux 0.28 ---
            // The Agentic feed's edition is a page, as the studio's: with no
            // post open it takes the reading pane, and no list column.
            .child(if self.agentic_page() {
                self.render_three_panes(
                    div().into_any_element(),
                    self.render_agentic_page(true, cx),
                    cx,
                )
            } else {
                self.render_three_panes(list, self.render_reading_detail(body_font, cx), cx)
            })
            .children(self.render_compose_bar(cx)) // --- reading compose ---
            .into_any_element()
    }

    /// --- a11y --- A screen reader asked for row `ix` (`ax_reveal`).
    pub(crate) fn reveal_reading_row(&mut self, ix: usize, cx: &mut Context<Self>) {
        let count = self.reading.shown.len();
        crate::ax_reveal::in_uniform(&self.reading.list_scroll, ix, count);
        cx.notify();
    }

    fn render_reading_row(&self, ix: usize, count: usize, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.on_page();
        // `ix` is a position in the shown (searched) rows.
        let Some(r) = self
            .reading
            .shown
            .get(ix)
            .and_then(|&i| self.reading.rows.get(i))
        else {
            return div().into_any_element();
        };
        let key = vm::key(r);
        let selected = self.reading.sel.as_ref() == Some(&key);
        // --- reader folders --- the selection is stronger in the pane with
        // the keys: the theme's `row.selected` (the plain look: an accent
        // wash), else the selected-row ground.
        let focused = self.reading.pane == super::sources_vm::Pane::List
            && self.reading.mode == super::stream_vm::ReadMode::Reader;
        let shaped = crate::ornament::row_shaped(&self.theme);
        let sel_bg = if focused && !shaped {
            p.focus_sel()
        } else {
            p.sel
        };
        let badge = vm::badge(r);
        let why = self.mention_tags(&key);
        let edited = r.edited_since_read() && r.state != "tombstone";
        let withdrawn = r.state == "tombstone" && r.pinned_version_retained.is_none();
        let title = if withdrawn {
            "(withdrawn)".to_string()
        } else {
            vm::row_title(r)
        };
        // --- title marks --- struck, raised and highlighted words drawn,
        // with the search's matches over them, as the posts list shows them.
        let drawn = crate::excerpt::styled(
            &if withdrawn {
                crate::title_marks::plain(title.clone())
            } else {
                crate::title_marks::row(r)
            },
            &crate::excerpt::Look {
                marks: Some((
                    self.reading.query.clone(),
                    HighlightStyle {
                        color: Some(p.accent),
                        font_weight: Some(FontWeight::SEMIBOLD),
                        ..Default::default()
                    },
                )),
                ..crate::excerpt::look(p, self.prefs.list_size(), 1., p.ink)
            },
        );
        let when = vm::when_label(r, self.now);
        // --- read/unread --- picked rows (⌘-click, ⇧-click, ⌘A).
        // --- undo --- rows an undo just restored wear the same tint.
        let picked = self.reading.picked.contains(&key) || self.undo_marks_row(&key);
        let large = self.prefs.ui_scale.is_large();
        // --- background --- why it's in Background, and "+N parts"; ---
        // lineage --- which kinds of relation, and how many.
        let why_here = self.render_background_why(r);
        // Larger text, in Background: every row has a reason, and it takes a
        // line of its own (the list's rows are all one height), or it would
        // leave the title a letter or two.
        let in_background = self.reading.source
            == super::sources_vm::Source::Smart(super::sources_vm::Smart::Background);
        let (reason, why_here) = match large && in_background {
            true => (Some(div().children(why_here)), None),
            false => (None, why_here),
        };
        let marks: Vec<AnyElement> = [
            why_here,
            self.render_parts_count(&key),
            self.render_lineage_glyph_in_list(r, cx),
        ]
        .into_iter()
        .flatten()
        .collect();
        // Larger text: the source's line has no room for them.
        let (beside_source, beside_title) = match large {
            true => (vec![], marks),
            false => (marks, vec![]),
        };
        // --- private items --- built before the row's closures take `key`.
        let private = self.render_private_badge(&key);
        let menu_key = key.clone();
        // --- a11y --- a row named by its post, where it is, and the
        // cursor while the list holds the keys (HIG 01:A3).
        // --- a11y images --- the unread bar's meaning starts the name
        // (A8); a withdrawn post whose title says so isn't told twice.
        let state = crate::ax_marks::read_state(
            r.is_unread(),
            edited,
            r.state == "tombstone" && !withdrawn,
        );
        let reveal = super::on_view(cx, move |this, _, cx| this.reveal_reading_row(ix, cx));
        crate::a11y::row_answering(
            super::ax_post("reading.row", &key),
            title.clone(),
            state,
            selected,
            crate::a11y::Answers::default().show(reveal),
        )
        .in_set(ix, count)
        .keyboard_cursor(selected && focused)
        .debug_selector(move || format!("reading-row-{ix}"))
        .px(px(14.))
        .py(px(7.))
        .relative()
        .rule_b(&p)
        .cursor_pointer()
        .when(selected, |d| d.selected_on(&p, sel_bg))
        .when(picked, |d| d.bg(p.accent.opacity(0.22)))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                this.open_post_menu(menu_key.clone(), e.position, cx)
            }),
        )
        // --- themes --- the theme's selected-row shape (lit cell,
        // outline, lantern…) on the page's selected ground.
        .map(|d| crate::ornament::page_row(&self.theme, d, selected && focused && shaped))
        // --- tray --- picked up, it's a quote to drop in a post.
        .when_some(self.row_quote_drag(r, title.clone()), |d, q| {
            crate::app::tray::draggable(d, q)
        })
        .when(r.is_unread() || edited, |d| {
            // Unread / edited: an accent bar on the left, as in the mock.
            d.child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(3.))
                    .bg(p.accent),
            )
        })
        .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
            window.focus(&this.reading.focus, cx);
            this.set_pane(super::sources_vm::Pane::List, cx);
            // --- read/unread --- ⌘ / ⇧ pick instead of opening.
            if this.pick_click(&key, e.modifiers(), cx) {
                return;
            }
            this.open_reading(key.clone(), window, cx)
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(if large { 4. } else { 6. }))
                .font_family(self.chrome())
                .ui_text(TextSize::Small)
                .text_color(p.muted)
                // The source gives way first in a narrow list.
                .child(div().min_w_0().truncate().child(if r.version > 1 {
                    format!(
                        "{} · v{}",
                        vm::source_line(r, &self.reading.subs),
                        r.version
                    )
                } else {
                    vm::source_line(r, &self.reading.subs)
                }))
                .when_some(badge, |d, b| {
                    // --- themes --- badges that read on the row and
                    // on the selected ground alike.
                    let (fg, bg): (Hsla, Hsla) = if edited {
                        (p.edited, p.edited_bg)
                    } else if b == "new" {
                        p.badge()
                    } else {
                        p.quiet_badge()
                    };
                    d.child(
                        div()
                            .when(large, |d| d.min_w_0().truncate())
                            .px(px(6.))
                            .corner(self.theme.radii().chip)
                            .ui_text(TextSize::CaptionLarge)
                            .text_color(fg)
                            .bg(bg)
                            .child(b),
                    )
                })
                // --- private items --- only you can see this one.
                .children(private.map(|b| {
                    match large {
                        true => div()
                            .min_w_0()
                            .overflow_hidden()
                            .child(b)
                            .into_any_element(),
                        false => b,
                    }
                }))
                // --- contacts --- in the Mentions feed: why it's
                // there ("named you", "quoted you"…).
                // One tag, the strongest reason, kept whole: in a narrow
                // list the source line gives way, never the tag or the time
                // (larger text cuts the tag too, so the time is whole).
                .children(why.into_iter().take(1).map(|t| {
                    let (fg, bg) = p.quiet_badge();
                    div()
                        .map(|d| match large {
                            true => d.min_w_0().truncate(),
                            false => d.flex_none(),
                        })
                        .whitespace_nowrap()
                        .px(px(6.))
                        .corner(self.theme.radii().chip)
                        .ui_text(TextSize::CaptionLarge)
                        .text_color(fg)
                        .bg(bg)
                        .child(t)
                }))
                // --- background --- why it's in Background, and a
                // thread's "+N parts" (listed when it's open).
                .children(beside_source)
                .child(div().flex_1())
                // --- studio 0.71 --- the date opens the post (the row
                // does): it looks it, as in the Stream.
                .child(
                    div()
                        .id("reading-row-date")
                        .debug_selector(move || format!("reading-row-date-{ix}"))
                        .flex_none()
                        .whitespace_nowrap()
                        .hover(|s| s.text_color(p.accent_text()).underline())
                        .tooltip(|_, cx| {
                            cx.new(|_| super::Tip(super::stream::OPEN_ENTRY.into()))
                                .into()
                        })
                        .child(when),
                ),
        )
        .children(reason.map(|d| {
            d.flex()
                .mt(px(2.))
                .min_h(len(17.))
                .font_family(self.chrome())
        }))
        .child(
            div()
                .mt(px(2.))
                .ui_text_pt(self.prefs.list_size())
                .line_height(relative(1.35))
                .map(|d| match large {
                    // The title has half the line at the least.
                    true => d
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .debug_selector(move || format!("reading-row-title-{ix}"))
                                .flex_1()
                                .min_w(relative(0.5))
                                .truncate()
                                .child(drawn),
                        )
                        .children(beside_title),
                    false => d
                        .debug_selector(move || format!("reading-row-title-{ix}"))
                        .truncate()
                        .child(drawn),
                }),
        )
        .into_any_element()
    }

    /// The open post, with the browsing history pane beside it when shown.
    pub(super) fn render_reading_detail(
        &self,
        body_font: &SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let detail = self.render_opened_post(body_font, cx);
        self.with_history_pane(detail, cx) // --- browse ---
    }

    fn render_opened_post(&self, body_font: &SharedString, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.on_page();
        let Some(o) = self.reading.opened.as_ref() else {
            return div()
                .flex_1()
                .when(self.prefs.ui_scale.is_large(), |d| d.min_w_0())
                .flex()
                .items_center()
                .justify_center()
                .text_color(p.muted)
                .italic()
                .ui_text(TextSize::Body)
                .child(crate::app::bars::pane_words(
                    if self.reading.shown.is_empty() {
                        ""
                    } else {
                        "Pick a post · ↓ starts at the top"
                    },
                    self.prefs.ui_scale,
                ))
                .into_any_element();
        };
        // The pane's scrollers are this post's: the next starts at its top.
        let post = format!("{}/{}", o.key.0, o.key.1);
        // --- reader view --- the author's own page takes the reading pane:
        // the browser pane's chrome (with Burrow reader | Author's site), the
        // page to the foot of the pane, and the action row.
        if self.site_view_shown() {
            return div()
                .id(crate::a11y::keyed("reading-detail", post.clone()))
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .scrolls_y()
                .child(self.render_site_pane(o, cx))
                .child(
                    beside_post("reading-below")
                        .min_h(len(40.))
                        .child(self.render_post_actions(o, cx)),
                )
                .into_any_element();
        }
        let item = &o.item;
        let kind = crate::vm::kind_label(item.kind);
        let tombstone = item.state == "tombstone";
        let pinned_on_screen = o.pinned_on_screen().cloned();

        // The text on screen: current, or the pinned version selected.
        let (text, banner): (Option<String>, Option<String>) = match &pinned_on_screen {
            Some(v) => match o.pins.get(&v.version) {
                Some(Load::Ready(pin)) => (
                    Some(pin.content_md.clone()),
                    Some(format!(
                        "📌 Pinned v{} · {} · public forever{}",
                        v.version,
                        crate::vm::relative_time(&v.at, self.now),
                        if pin.hash_mismatch {
                            " · content hash doesn't match"
                        } else {
                            ""
                        }
                    )),
                ),
                Some(Load::Failed(e)) => {
                    (None, Some(format!("Couldn't load 📌 v{}: {e}", v.version)))
                }
                _ => (None, Some(format!("Loading 📌 v{}…", v.version))),
            },
            None if tombstone => match item.pinned_version_retained {
                Some(v) => (
                    Some(item.content_md.clone()),
                    Some(format!("Withdrawn by the author · kept: their 📌 v{v}")),
                ),
                None => (None, Some("Withdrawn by the author".into())),
            },
            // --- quote targets --- fetched on demand, not from a
            // subscription: the peek note says so (`render_peek_note`).
            None if super::original::is_external(&o.key) => (Some(item.content_md.clone()), None),
            None => (Some(item.content_md.clone()), None),
        };

        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .mb(px(12.))
            .font_family(self.chrome())
            .ui_text(TextSize::Callout)
            .text_color(p.muted)
            // --- profiles --- the author's address opens their profile
            .child(self.profile_origin_link("pf-origin-link", &item.origin, cx))
            .child(format!("· {kind}"))
            // --- end profiles ---
            .children(self.render_pill(o, cx))
            .children(self.render_lineage_glyph(item, cx)) // --- lineage ---
            .children(self.slots_byline(item, cx)) // --- reading slots ---
            .children(self.render_background_why(item)) // --- background ---
            .child(div().flex_1())
            .children(self.render_site_toggle(o, cx)) // --- reader view ---
            .when(
                !super::original::is_external(&o.key) && !super::own::is_own(&o.key),
                |d| d.child(self.render_thumbs(item.thumb, cx)),
            )
            // --- profiles --- "↳ stub of …" / "⑂ forked from …" on its own line
            .children(
                self.render_lineage(
                    item,
                    o.changelog
                        .ready()
                        .and_then(|c| blyg_core::Lineage::of_changelog(c)),
                    cx,
                ),
            );

        // Native, above the body: the banner, the retained-pin link, the
        // "edited since you read it" notes or diff, and "Diff vs now".
        let diffing = o.diff_vs_now && pinned_on_screen.is_some();
        let edited = pinned_on_screen
            .is_none()
            .then(|| self.edited_block())
            .flatten()
            .map(|b| match b {
                EditedBlock::Diff { heading, runs } => self.render_diff(heading, &runs, body_font),
                EditedBlock::Notes { heading, notes } => div()
                    .id("edited-notes")
                    .mt(px(4.))
                    .pl(px(10.))
                    .border_l_2()
                    .border_color(p.edited_rule)
                    .font_family(self.chrome())
                    .ui_text(TextSize::CalloutLarge)
                    .text_color(p.muted)
                    .child(div().text_color(p.ink).child(heading))
                    .child(if notes.is_empty() {
                        "Loading the author's notes…".to_string()
                    } else {
                        notes.join(" · ")
                    })
                    .into_any_element(),
            });
        let notes_max = self.studio.reader.notes_max();
        let notes = div()
            .id("reading-notes")
            .px(px(32.))
            .flex_none()
            .scrolls_y()
            .when(diffing, |d| d.flex_1().min_h(len(60.)))
            // Room for the body: a long diff scrolls here instead.
            .when_some(notes_max.filter(|_| !diffing), |d, h| d.max_h(h))
            .children(self.render_peek_note(o, cx)) // --- browse ---
            .children(self.render_in_response(item, true, cx)) // --- in response to ---
            .children(self.render_reading_copies(item)) // --- syndication ---
            .when_some(banner, |d, b| {
                d.child(
                    div()
                        .mb(px(10.))
                        .px(px(10.))
                        .py(px(6.))
                        .corner(self.theme.radii().control)
                        .font_family(self.chrome())
                        .ui_text(TextSize::CalloutLarge)
                        .bg(p.notice_bg)
                        .text_color(p.notice)
                        .child(b),
                )
            })
            .when_some(tombstone.then(|| item.pin_url()).flatten(), |d, url| {
                d.child(
                    crate::a11y::link("reading.retained-pin", "The pinned version, attributed")
                        .hit_tall(18.5)
                        .mb(px(9.)) // 10, less the growth
                        .font_family(self.chrome())
                        .ui_text(TextSize::Label)
                        .text_color(p.muted)
                        .cursor_pointer()
                        .hover(|s| s.text_color(p.accent_text()))
                        .on_click(move |_, _, cx| cx.open_url(&url))
                        .child("the pinned version, attributed ↗"),
                )
            })
            .children(edited)
            .children(self.render_changelog_block(o)) // --- changelog display ---
            .when(diffing, |d| {
                let now_text = item.content_md.clone();
                let base = text.clone().unwrap_or_default();
                let (_, runs) = crate::vm::word_diff(&base, &now_text);
                d.child(self.render_diff(
                    format!(
                        "📌 v{} → now (v{})",
                        pinned_on_screen.as_ref().map(|v| v.version).unwrap_or(0),
                        item.version
                    ),
                    &runs,
                    body_font,
                ))
            });

        // --- background --- a thread's parts, listed (studio 0.64).
        let parts = self.render_burst_parts(item, true, cx);
        let parts = parts.map(|e| div().px(px(32.)).pt(px(8.)).flex_none().child(e));
        // --- responses --- a list, never a count.
        let responses = self.render_responses(&item.origin, &item.remote_id, &o.responses, cx);
        let beside: Vec<AnyElement> = (parts.map(IntoElement::into_any_element).into_iter())
            .chain(responses)
            .collect();
        // The actions stay in reach under them, where there is room.
        let stands = self.actions_have_room(!beside.is_empty());
        let actions = self.render_post_actions(o, cx);
        let (outside, inside) = match stands {
            true => (Some(actions), None),
            false => (None, Some(actions)),
        };

        // The body: the post as its blyg published it, in the WebView.
        let body = if self.studio.reader.active() {
            self.reader_pane(&p, cx)
        } else {
            div()
                .flex_1()
                .when(diffing, |d| d.flex_none())
                .into_any_element()
        };

        div()
            .id(crate::a11y::keyed("reading-detail", post))
            .debug_selector(|| "reading-post-pane".into())
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            // What is over and under the post can be taller than a low
            // window's pane, or one of larger text: each scrolls, so the
            // post keeps its room between them (`post_room`). In the lowest
            // windows the pane scrolls too, and stays off the bar below.
            .map(scrolls_with_ring)
            .child(self.reader_pane_probe(cx))
            .child(
                beside_post("reading-above")
                    .when(diffing, |d| d.flex_1())
                    .min_h(len(48.))
                    .pt(px(super::ABOVE_POST))
                    // --- browse --- ‹ back, the breadcrumb, history.
                    .child(
                        div()
                            .px(px(32.))
                            .flex_none()
                            .child(self.render_trail_bar(cx)),
                    )
                    .child(div().px(px(32.)).flex_none().child(header))
                    .child(notes),
            )
            .child(body)
            .when(!beside.is_empty() || !stands, |d| {
                d.child(
                    beside_post("reading-below")
                        .min_h(len(40.))
                        .children(beside)
                        .children(inside),
                )
            })
            .children(outside)
            .into_any_element()
    }

    /// The action row under the open post: the common chips, then ⋯ More.
    fn render_post_actions(&self, o: &super::Opened, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.on_page();
        let item = &o.item;
        // The common chips in the row; the rest behind "⋯ More".
        let (actions, _) = self.reading_chip_rows();
        // (Nothing more for a withdrawn post.)
        let more_chip = (!self.post_more_items().is_empty()).then(|| {
            crate::a11y::button("reading.act-more", "More")
                .map(|d| self.chip_on(d, "⋯ More"))
                .debug_selector(|| "act-more".into())
                .tooltip(|_, cx| {
                    cx.new(|_| {
                        super::Tip(
                            "More for this post: AI reply, Link post, → Notes, Add to Hopper…, \
                             + Save, Copy [[id]], Copy URL, ⤳ Add to trail…"
                                .into(),
                        )
                    })
                    .into()
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, e: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.open_source_menu(
                            super::sources::MenuTarget::PostMore,
                            e.position,
                            false,
                            cx,
                        )
                    }),
                )
                // A press (a screen reader's lands at the centre) opens it
                // as the mouse-down does.
                .on_click(|_, _, cx| cx.stop_propagation())
                .into_any_element()
        });
        div()
            .debug_selector(|| "reading-actions".into())
            .relative()
            .child(self.post_actions_probe(cx))
            .flex_none()
            .px(px(32.))
            .pt(px(10.))
            .pb(px(16.))
            .rule_t(&p)
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(actions.into_iter().map(|chip| {
                let a = chip.id;
                let tip = chip.tip;
                let id = format!("reading.act-{a}");
                let name = chip.label.clone();
                let el = if chip.enabled {
                    crate::a11y::button(id, name)
                        .map(|d| self.chip_on(d, chip.label))
                        .when(a == "Diff vs now" && o.diff_vs_now, |d| {
                            d.border_color(p.accent).text_color(p.accent_text())
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.reading_action(a, window, cx)
                        }))
                } else {
                    // Greyed, not hidden: it says where the action lives.
                    crate::a11y::button(id, name)
                        .ax_disabled(true)
                        .when(!tip.is_empty(), |d| d.aria_description(tip.clone()))
                        .map(|d| self.chip_disabled_on(d, chip.label))
                };
                el.when(!tip.is_empty(), |d| {
                    d.tooltip(move |_, cx| cx.new(|_| super::Tip(tip.clone())).into())
                })
                .into_any_element()
            }))
            .children(more_chip.map(|c| self.tour_marked_more(c))) // --- 0.26.0 --- the tour's ring
            .children(self.slots_more_chip(item, cx)) // --- reading slots ---
            .into_any_element()
    }

    /// A word diff with a heading (ins green, del struck red).
    fn render_diff(
        &self,
        heading: String,
        runs: &[(DiffOp, String)],
        body_font: &SharedString,
    ) -> AnyElement {
        let p = self.palette.on_page();
        let text: String = runs.iter().map(|(_, s)| s.as_str()).collect();
        let mut hl = Vec::new();
        let mut at = 0;
        for (op, s) in runs {
            let r = at..at + s.len();
            at += s.len();
            match op {
                DiffOp::Insert => hl.push((
                    r,
                    HighlightStyle {
                        background_color: Some(p.ins_bg),
                        ..Default::default()
                    },
                )),
                DiffOp::Delete => hl.push((
                    r,
                    HighlightStyle {
                        background_color: Some(p.del_bg),
                        strikethrough: Some(StrikethroughStyle {
                            thickness: px(1.),
                            color: Some(p.over),
                        }),
                        ..Default::default()
                    },
                )),
                DiffOp::Same => {}
            }
        }
        div()
            .id("edited-diff")
            .mt(px(14.))
            .pl(px(10.))
            .border_l_2()
            .border_color(p.edited_rule)
            .child(
                div()
                    .mb(px(4.))
                    .font_family(self.chrome())
                    .ui_text(TextSize::Callout)
                    .text_color(p.muted)
                    .child(heading),
            )
            .child(
                div()
                    .font_family(body_font.clone())
                    .ui_text(TextSize::Emphasis)
                    .line_height(relative(1.5))
                    .child(StyledText::new(text).with_highlights(hl)),
            )
            .into_any_element()
    }

    fn render_thumbs(&self, thumb: Option<i8>, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.on_page();
        let t = |id: &'static str, glyph: &'static str, on: bool, up: bool| {
            // Studio 0.81's words: a private reading signal, not a like.
            let name = blyg_core::upkeep::signal_label(if up { 1 } else { -1 });
            crate::a11y::toggle(id, name, on)
                .tooltip(move |_, cx| cx.new(|_| super::Tip(name.into())).into())
                .px(px(6.))
                .py(px(1.))
                .corner(self.theme.radii().chip)
                .border_1()
                .cursor_pointer()
                .border_color(if on { p.accent } else { p.line })
                .when(!on, |d| d.opacity(0.6))
                .hover(|s| s.opacity(1.0))
                .child(glyph)
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_thumb(up, cx)))
        };
        div()
            .flex()
            .gap(px(4.))
            .child(t("reading.thumb-up", "👍", thumb == Some(1), true))
            .child(t("reading.thumb-down", "👎", thumb == Some(-1), false))
            .into_any_element()
    }
}
