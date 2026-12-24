//! --- restore --- A relaunch reopens the main window where it was left
//! (HIG *launching* › "restore the previous state"; the HIG plan's `02:T9`
//! and its Decisions: window frame, screen, post and scroll position).
//!
//! The frame is `window_frame.rs`'s. This file keeps the rest in
//! `state.json`'s `place` when the app quits or the window closes, and
//! `relaunch` (what `open_main` runs on a new window) puts it back: the
//! screen, the post open in the editor, the reading screen's source and the
//! reading post open in it, and the row at the top of the posts and reading
//! lists. The posts, source and rows are one blyg's, so a launch on another
//! blyg reopens only the screen.
//!
//! What it doesn't do: it doesn't reopen over the first-run flow or the
//! tour (they start from Posts), nor over a sheet; a launch with nothing
//! kept opens on Reading as before (`launch_into_reading`). Burrow has no
//! launch choice of its own (config or Settings) to defer to. A source
//! that's gone (a subscription, folder, hopper or trail since removed)
//! reopens as the Feed. The reading post reopens only while it's still held
//! and read: opening one marks it read, so one you marked unread while it
//! was open is chosen in the list, not opened.

use blyg_core::LocalId;
use blyg_core::state::{AppState, Place, ReadingPost};
use gpui_kit::{App, Context, ScrollStrategy, UniformListScrollHandle, Window};

use super::MainView;
use super::reading::View;
use super::reading::sources_vm::{self, Source};
use super::reading::vm::Key;

/// A screen's name in `state.json`.
fn screen_name(v: View) -> &'static str {
    match v {
        View::Posts => "posts",
        View::Reading => "reading",
        View::Mentions => "mentions",
        View::Subscriptions => "subscriptions",
    }
}

fn screen_named(s: &str) -> Option<View> {
    View::ALL.into_iter().find(|v| screen_name(*v) == s)
}

/// The row at the top of a list of `count` rows: how far it is scrolled
/// over its rows' height (a uniform list's rows are all one height). A
/// scroll still waiting for its layout counts as done.
pub(crate) fn top_row(h: &UniformListScrollHandle, count: usize) -> usize {
    let deferred =
        h.0.borrow()
            .deferred_scroll_to_item
            .as_ref()
            .map(|d| d.item_index);
    deferred.unwrap_or_else(|| laid_top(h, count))
}

/// The row at a list's top as its last layout left it (`contents` is all
/// its rows' height).
fn laid_top(h: &UniformListScrollHandle, count: usize) -> usize {
    let s = h.0.borrow();
    let all = s
        .last_item_size
        .map_or(0., |z| f32::from(z.contents.height));
    let row = if count > 0 { all / count as f32 } else { 0. };
    let down = -f32::from(s.base_handle.offset().y);
    if row > 0. && down > 0. {
        (down / row + 0.5).floor() as usize
    } else {
        0
    }
}

/// Which list a kept scroll is for.
#[derive(Clone, Copy)]
pub(crate) enum List {
    Posts,
    Reading,
}

/// The kept top rows still being put back, each with the layouts it has
/// left: the first layouts of a relaunch aren't yet the window's (a list
/// laid out shorter holds a scroll short of its row), so the row is asked
/// for again until a layout has put it at the top.
#[derive(Default)]
struct Held {
    posts: Option<(usize, u8)>,
    reading: Option<(usize, u8)>,
}

impl gpui_kit::Global for Held {}

/// How many layouts a kept scroll is asked for.
const HELD_FOR: u8 = 4;

/// Called as `list` is drawn: put its kept row at the top, until a layout
/// has (or a few have tried).
pub(crate) fn hold_scroll(h: &UniformListScrollHandle, count: usize, list: List, cx: &mut App) {
    let Some(held) = cx.try_global::<Held>() else {
        return;
    };
    let slot = match list {
        List::Posts => held.posts,
        List::Reading => held.reading,
    };
    let Some((top, left)) = slot else {
        return;
    };
    if h.0.borrow().deferred_scroll_to_item.is_some() {
        return; // not laid out since it was asked for
    }
    let next = (laid_top(h, count) != top && left > 0).then(|| {
        h.scroll_to_item_strict(top, ScrollStrategy::Top);
        (top, left - 1)
    });
    let held = cx.global_mut::<Held>();
    match list {
        List::Posts => held.posts = next,
        List::Reading => held.reading = next,
    }
}

impl MainView {
    /// Hook (`open_main`, on a new main window): keep where the window is
    /// when the app quits or it closes, and reopen where the last one was
    /// left (else on Reading, as a first launch does).
    pub(crate) fn relaunch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.on_app_quit(|v, cx| {
            v.keep_place(cx);
            async {}
        })
        .detach();
        cx.on_release(|v, cx| v.keep_place(cx)).detach();
        if !self.restore_place(window, cx) {
            self.launch_into_reading(window, cx);
        }
    }

    /// Where the window is now, as `state.json` keeps it.
    fn place_now(&self, cx: &App) -> Place {
        let post = (self.mode == super::Mode::Edit)
            .then(|| self.current.as_ref().map(|c| c.local_id.0.clone()))
            .flatten();
        Place {
            blyg: crate::settings::blyg_url(cx),
            screen: Some(screen_name(self.reading.view).into()),
            post,
            posts_top: top_row(&self.list_scroll, self.list.results().len()),
            reading_top: top_row(&self.reading.list_scroll, self.reading.shown.len()),
            reading_source: Some(self.reading.source.kept_name()),
            reading_post: self.reading.opened.as_ref().map(|o| ReadingPost {
                sub: o.key.0.to_string(),
                id: o.key.1.to_string(),
            }),
        }
    }

    /// Whether `source` still names something this blyg has.
    fn source_still_here(&self, source: &Source) -> bool {
        let r = &self.reading;
        match source {
            Source::Sub(id) => r.subs.iter().any(|s| &s.id == id),
            Source::Folder(id) => r.folders.iter().any(|f| &f.id == id),
            Source::Hopper(id) => r.hoppers.iter().any(|h| &h.id == id),
            Source::Trail(id) => r.trails.list.iter().any(|t| &t.id == id),
            _ => true,
        }
    }

    /// Reopen the kept reading source, and the post that was open while
    /// it's still held and read (opening marks it read: one marked unread
    /// is only chosen).
    fn restore_reading(&mut self, place: &Place, window: &mut Window, cx: &mut Context<Self>) {
        let Some(source) = place
            .reading_source
            .as_deref()
            .and_then(Source::from_kept_name)
            .filter(|s| self.source_still_here(s))
        else {
            return;
        };
        self.select_source(source, cx);
        let Some(post) = &place.reading_post else {
            return;
        };
        let key: Key = (post.sub.as_str().into(), post.id.as_str().into());
        let Some(row) = self
            .reading
            .rows
            .iter()
            .find(|r| super::reading::vm::key(r) == key)
        else {
            return;
        };
        if sources_vm::needs_reading(row) {
            self.reading.sel = Some(key);
        } else {
            self.open_reading(key, window, cx);
        }
    }

    /// Write where the window is to `state.json` (skipped while the tour
    /// runs on its sample data: that place isn't the user's).
    fn keep_place(&self, cx: &App) {
        if self.onboarding.tutorial.is_some() {
            return;
        }
        let Some(dir) = crate::window_frame::data_dir(cx) else {
            return;
        };
        let place = self.place_now(cx);
        if AppState::load(&dir).place.as_ref() == Some(&place) {
            return;
        }
        if let Err(e) = AppState::update(&dir, |s| s.place = Some(place)) {
            eprintln!("blygger: couldn't keep where the window was: {e}");
        }
    }

    /// Reopen the kept place. False when there's none to reopen (nothing
    /// kept, or the first run, the tour or a sheet is up), and the launch
    /// goes on as a first one.
    fn restore_place(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.onboarding.flow.is_some() || self.onboarding.tutorial.is_some() {
            return false;
        }
        if self.sheet.is_open() || self.reading.sheet.is_some() {
            return false;
        }
        let Some(place) = crate::window_frame::data_dir(cx).and_then(|d| AppState::load(&d).place)
        else {
            return false;
        };
        let Some(screen) = place.screen.as_deref().and_then(screen_named) else {
            return false;
        };
        let same_blyg = place.blyg == crate::settings::blyg_url(cx);
        if same_blyg
            && let Some(id) = place.post.clone().map(LocalId)
            && self.backend.item(&id).is_some()
        {
            self.open(&id, window, cx);
        }
        if screen != View::Posts && self.reading.view != screen && self.can_read_at_launch(cx) {
            self.show_view(screen, window, cx);
        }
        if same_blyg {
            self.restore_reading(&place, window, cx);
        }
        if same_blyg {
            cx.set_global(Held {
                posts: (place.posts_top > 0).then_some((place.posts_top, HELD_FOR)),
                reading: (place.reading_top > 0).then_some((place.reading_top, HELD_FOR)),
            });
        }
        cx.notify();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{View, screen_name, screen_named};

    #[test]
    fn every_screen_reads_back_by_its_name() {
        for v in View::ALL {
            assert_eq!(screen_named(screen_name(v)), Some(v));
        }
        assert_eq!(screen_named("nowhere"), None);
    }
}
