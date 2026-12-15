//! The native window's title (HIG plan `03:M-I`; the HIG's *windows* and
//! *toolbars* pages): what the Window menu, Mission Control, the Dock and
//! VoiceOver call the main window. A document app names the document, not
//! itself, so the title is never "Burrow" alone:
//!
//! - a post open in the editor: its title (`Untitled` when it has none);
//! - Posts with nothing open: the blyg's title, else its host, or "Posts"
//!   when no blyg is connected;
//! - Reading: the post being read, else "Reading"; the other screens say
//!   their name (as Mail shows the mailbox).
//!
//! On Windows the taskbar shows the same text, so there it reads
//! "<title> - Burrow", that platform's convention.
//!
//! Display only: the in-app title bar (`chrome.rs`, the switcher) keeps
//! `MainView::title`, and no name `never_rename_tests.rs` holds changes. The
//! title is set when it changes and never announced.

use blyg_core::SyncStatus;

use super::reading::View;
use super::*;
use crate::platform_text::Platform;

#[cfg(test)]
#[path = "window_title_tests.rs"]
mod tests;

/// The longest title given to the window, in characters: a post's first
/// line can be a paragraph, and VoiceOver reads the whole title.
const MAX_CHARS: usize = 80;

/// The title for `screen`, with `post` the open post's title (the editor's
/// on Posts, the one being read on Reading) and `blyg` the connected
/// blyg's name ([`blyg_name`]).
pub fn window_title(screen: View, post: Option<&str>, blyg: Option<&str>) -> String {
    let title = match (screen, post) {
        (View::Posts | View::Reading, Some(p)) => {
            let p = p.trim();
            if p.is_empty() || p == "…" {
                "Untitled"
            } else {
                p
            }
        }
        (View::Posts, None) => blyg.unwrap_or(View::Posts.label()),
        (screen, _) => screen.label(),
    };
    crate::vm::truncate_chars(title, MAX_CHARS)
}

/// The blyg as the title names it: its site title, else its host.
pub fn blyg_name(url: Option<&str>, site_title: Option<&str>) -> Option<String> {
    let url = url?;
    match site_title.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => Some(t.to_string()),
        None => crate::vm::url_host(url).filter(|h| !h.is_empty()),
    }
}

/// `title` as `p` shows a window title: alone on macOS, followed by the
/// app's name on Windows.
pub fn spelled(title: &str, p: Platform) -> String {
    match p {
        Platform::Mac => title.to_string(),
        Platform::Windows => format!("{title} - Burrow"),
    }
}

/// The title the main window opens with (`main.rs`), before its first
/// frame knows the open post: the blyg's host, else "Posts".
pub fn opening(blyg_url: Option<&str>) -> String {
    let blyg = blyg_name(blyg_url, None);
    spelled(
        &window_title(View::Posts, None, blyg.as_deref()),
        Platform::spelling(),
    )
}

/// What's open, borrowed from the view for one frame's comparison.
#[derive(PartialEq)]
enum OpenRef<'a> {
    Nothing,
    /// ⌘N's fresh editor before its first keystroke.
    NewPost,
    Post(&'a LocalId, &'a str),
    Read(&'a reading::vm::Key, &'a str),
}

/// [`OpenRef`], kept.
#[derive(PartialEq)]
enum Open {
    Nothing,
    NewPost,
    Post(LocalId, String),
    Read(reading::vm::Key, String),
}

impl OpenRef<'_> {
    fn is(&self, o: &Open) -> bool {
        match (self, o) {
            (OpenRef::Nothing, Open::Nothing) | (OpenRef::NewPost, Open::NewPost) => true,
            (OpenRef::Post(a, m), Open::Post(b, n)) => *a == b && *m == n,
            (OpenRef::Read(a, m), Open::Read(b, n)) => *a == b && *m == n,
            _ => false,
        }
    }

    fn owned(&self) -> Open {
        match *self {
            OpenRef::Nothing => Open::Nothing,
            OpenRef::NewPost => Open::NewPost,
            OpenRef::Post(id, md) => Open::Post(id.clone(), md.to_string()),
            OpenRef::Read(k, md) => Open::Read(k.clone(), md.to_string()),
        }
    }
}

/// The native title as last set, and what it was worked out from: a frame
/// with nothing new parses no title and reads no profile.
#[derive(Default)]
pub(super) struct NativeTitle {
    from: Option<(View, Open)>,
    /// The connected blyg's URL, the sync state when its name was read
    /// (a finished sync can bring its profile), and that name.
    blyg: Option<(Option<String>, SyncStatus, Option<String>)>,
    shown: String,
}

impl MainView {
    /// Hook (`render`): give the window its title when it changes.
    pub(super) fn window_title_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let url = crate::settings::blyg_url(cx);
        let blyg_moved = !matches!(
            &self.native_title.blyg,
            Some((u, s, _)) if *u == url && *s == self.sync
        );
        if blyg_moved {
            let site = url.as_deref().and_then(|u| {
                self.backend
                    .cached_profile(u)
                    .or_else(|| self.backend.cached_profile(&format!("{u}/")))
                    .and_then(|p| p.title)
            });
            let name = blyg_name(url.as_deref(), site.as_deref());
            self.native_title.blyg = Some((url, self.sync, name));
        }
        let screen = self.reading.view;
        let open = match screen {
            View::Posts => match (&self.current, &self.new_post) {
                (Some(item), _) => OpenRef::Post(&item.local_id, &item.content_md),
                (None, Some(_)) => OpenRef::NewPost,
                (None, None) => OpenRef::Nothing,
            },
            View::Reading => match &self.reading.opened {
                Some(o) => OpenRef::Read(&o.key, &o.item.content_md),
                None => OpenRef::Nothing,
            },
            _ => OpenRef::Nothing,
        };
        let same = matches!(&self.native_title.from, Some((v, o)) if *v == screen && open.is(o));
        if same && !blyg_moved {
            return;
        }
        let post = match screen {
            View::Posts => self.current.as_ref().map(crate::vm::item_title).or(
                // A new post before its first keystroke: an empty one.
                self.new_post.as_ref().map(|_| String::new()),
            ),
            View::Reading => self
                .reading
                .opened
                .as_ref()
                .map(|o| reading::vm::row_title(&o.item)),
            _ => None,
        };
        let blyg = self.native_title.blyg.as_ref().and_then(|b| b.2.as_deref());
        let title = spelled(
            &window_title(screen, post.as_deref(), blyg),
            Platform::spelling(),
        );
        self.native_title.from = Some((screen, open.owned()));
        if title != self.native_title.shown {
            window.set_window_title(&title);
            self.native_title.shown = title;
        }
    }

    /// The title `render` last gave the window (GPUI's test window keeps
    /// none of its own).
    #[cfg(test)]
    pub(super) fn native_window_title(&self) -> &str {
        &self.native_title.shown
    }
}
