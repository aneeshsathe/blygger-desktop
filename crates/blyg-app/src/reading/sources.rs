//! --- reader folders --- The Reader's sources pane (NetNewsWire-style):
//! smart feeds (All unread, Today, More like this, the Feed, Background), then the
//! user's folders with their subscriptions, then the subscriptions in no
//! folder. Picking a source filters the post list beside it; the post itself
//! is on the right. Background lists withdrawn posts, which nothing else
//! shows (`sources_vm::is_background`).
//!
//! Folders are local only (`Backend::folders` and friends, the store's
//! `folders` / `folder_members` tables): they never reach the blyg, and they
//! aren't the server's hoppers. A subscription is filed by dragging it onto
//! a folder, from its context menu ("Move to folder ›"), or on the
//! Subscriptions screen.
//!
//! Keys (Reader mode, `reader_key`): ←/→ move between the panes, ↑/↓ within
//! one, j/k go to the next/previous post from anywhere, Space pages through
//! the post and then opens the next unread one, ⏎ goes right, esc goes back
//! to the list. [ / ] step through the versions (←/→ did that before the
//! panes). ⌥⌘S shows or hides the pane; its right edge drags to resize.

use blyg_core::{Backend, SubId, SubscriptionKind};
use gpui_kit::base::input::{Escape, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::sources_vm::{self, Entry, Pane, Smart, Source};
use super::stream_vm::ReadMode;
use super::{RSheet, View};
use crate::a11y::Scrolls as _;
use crate::a11y::{A11y as _, PadHitTarget as _};
use crate::app::MainView;
use crate::theme::Rule; // --- themes --- dividers
use crate::theme_ext::Round as _;
use crate::theme_ext::Selected;
use crate::type_scale::{TextSize, UiText as _, len};
use crate::under_rows::RowsEnd;

gpui_kit::actions!(blygger, [ToggleSources, NewFolder, CheckFeeds, MarkAllRead]);

pub const SOURCES_W: f32 = 210.;
const MIN_W: f32 = 150.;
const MAX_W: f32 = 380.;

// Small line icons (drawn for this pane, 24×24, stroked in currentColor).
const ICON_UNREAD: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9"><circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3" fill="currentColor"/></svg>"#;
const ICON_TODAY: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/></svg>"#;
const ICON_THUMB: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linejoin="round"><path d="M7 10.5V20H4.5v-9.5z"/><path d="M7 10.5l3.6-6.5c1.4 0 2.4 1 2.2 2.5L12.3 10H18a2 2 0 0 1 2 2.3l-1.1 5.9A2.2 2.2 0 0 1 16.7 20H7"/></svg>"#;
const ICON_ALL: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M8.5 6.5h11M8.5 12h11M8.5 17.5h11"/><circle cx="4.5" cy="6.5" r=".8" fill="currentColor"/><circle cx="4.5" cy="12" r=".8" fill="currentColor"/><circle cx="4.5" cy="17.5" r=".8" fill="currentColor"/></svg>"#;
/// --- background --- withdrawn posts: an archive box.
const ICON_BACKGROUND: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linejoin="round" stroke-linecap="round"><path d="M3.5 5h17v4h-17z"/><path d="M5 9v9.5a1.5 1.5 0 0 0 1.5 1.5h11a1.5 1.5 0 0 0 1.5-1.5V9"/><path d="M10 13h4"/></svg>"#;
/// --- contacts --- Mentions: an at sign.
const ICON_MENTIONS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><circle cx="12" cy="12" r="3.6"/><path d="M15.6 12v1.6a2.4 2.4 0 0 0 4.8 0V12a8.4 8.4 0 1 0-3.3 6.7"/></svg>"#;
/// --- private items --- the notebook: a closed padlock.
const ICON_PRIVATE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linejoin="round" stroke-linecap="round"><path d="M6 11h12v8.5a.5.5 0 0 1-.5.5h-11a.5.5 0 0 1-.5-.5z"/><path d="M8.5 11V7.5a3.5 3.5 0 0 1 7 0V11"/></svg>"#;
/// --- own posts --- "Your blyg": a house.
const ICON_OWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linejoin="round"><path d="M4 10.5L12 4l8 6.5V19a1 1 0 0 1-1 1h-4.5v-5.5h-5V20H5a1 1 0 0 1-1-1z"/></svg>"#;
// --- upkeep --- Less like this (the thumb, turned over), threads (a quote
// mark over lines), fragments (a short line).
const ICON_THUMB_DOWN: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linejoin="round"><g transform="rotate(180 12 12)"><path d="M7 10.5V20H4.5v-9.5z"/><path d="M7 10.5l3.6-6.5c1.4 0 2.4 1 2.2 2.5L12.3 10H18a2 2 0 0 1 2 2.3l-1.1 5.9A2.2 2.2 0 0 1 16.7 20H7"/></g></svg>"#;
const ICON_THREADS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><path d="M4.5 5h15M4.5 9.5h15M4.5 14h10"/><path d="M8 18.5h11.5"/><path d="M4.5 17v3"/></svg>"#;
const ICON_FRAGMENTS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M5 8.5h14v7H5z"/><path d="M8 12h6"/></svg>"#;
const ICON_FOLDER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M3 6.5A1.5 1.5 0 0 1 4.5 5H9l2 2.2h8.5A1.5 1.5 0 0 1 21 8.7v8.8a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 17.5z"/></svg>"#;

/// --- shelf sync --- three books on a shelf.
const ICON_SHELF: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 20h17"/><path d="M5.5 5h3v15h-3zM9.5 7h3v13h-3z"/><path d="M14.2 7.6l2.9-.8 3.3 12.4-2.9.8z"/></svg>"#;

/// --- reader order --- the Agentic feed: a four-point spark (studio's ✦).
const ICON_AGENTIC: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><path d="M12 3.5l2 6.5 6.5 2-6.5 2-2 6.5-2-6.5-6.5-2 6.5-2z"/></svg>"#;
/// --- reader order --- Raw: an inbox tray, as it came in.
const ICON_RAW: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linejoin="round" stroke-linecap="round"><path d="M4 13.5l2.5-8h11l2.5 8v5a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 18.5z"/><path d="M4 13.5h4.5l1 2h5l1-2H20"/></svg>"#;

fn smart_icon(s: Smart) -> &'static [u8] {
    match s {
        Smart::Unread => ICON_UNREAD,
        Smart::Today => ICON_TODAY,
        Smart::Thumbed => ICON_THUMB,
        Smart::All => ICON_ALL,
        Smart::Background => ICON_BACKGROUND,
        // --- upkeep ---
        Smart::Disliked => ICON_THUMB_DOWN,
        Smart::Threads => ICON_THREADS,
        Smart::Fragments => ICON_FRAGMENTS,
        Smart::Shelf => ICON_SHELF, // --- shelf sync ---
        // --- reader order ---
        Smart::Agentic => ICON_AGENTIC,
        Smart::Raw => ICON_RAW,
    }
}

// ---------------------------------------------------------------- state

/// What a context menu is about.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuTarget {
    /// The pane's background or a heading.
    Pane,
    Folder(String),
    Sub(SubId),
    /// --- read/unread --- a post in the list (and the picks, when it's
    /// among them).
    Posts(super::vm::Key),
    /// --- hoppers --- a hopper in the pane.
    Hopper(String),
    /// "⋯ More" under the open post: its less common actions.
    PostMore,
    /// "⋯ More" under a post in the stream.
    StreamMore(super::vm::Key),
}

/// A context menu, at a window position.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceMenu {
    pub target: MenuTarget,
    pub at: Point<Pixels>,
    /// The "Move to folder ›" list is showing (on a post: the "Hopper ›"
    /// list).
    pub folders: bool,
}

/// What a menu item does (tests run these directly).
#[derive(Debug, Clone, PartialEq)]
pub enum MenuCmd {
    NewFolder,
    Rename(String),
    Delete(String),
    MoveUp(String),
    MoveDown(String),
    /// Show the folder list of a subscription's menu.
    MoveToFolder,
    /// File a subscription (`None` = no folder).
    File(SubId, Option<String>),
    /// A new folder, then file the subscription in it.
    NewFolderFor(SubId),
    Profile(String),
    // --- subscription names & checks --- (studio 0.30)
    /// Rename… a subscription (a name of your own).
    RenameSub(SubId),
    /// "Use the blyg's own name": the name follows the source again.
    FollowSource(SubId),
    /// Check one subscription now.
    CheckNow(SubId),
    /// Resync all feeds (⇧⌘R).
    CheckAll,
    // --- read/unread ---
    /// Mark these posts read (`true`) or unread.
    Mark(Vec<super::vm::Key>, bool),
    /// --- share --- The system's share sheet for this post's page.
    Share(super::vm::Key),
    // --- hoppers ---
    /// New Hopper… (the pane's menu, Blyg › New Hopper…).
    NewHopper,
    /// Show a post's "Hopper ›" list.
    HopperMenu,
    /// Put the posts in the hopper, or take them out when all are there.
    ToggleHopper(Vec<super::vm::Key>, String),
    /// A new hopper, then put the posts in it.
    NewHopperFor(Vec<super::vm::Key>),
    RenameHopper(String),
    DescribeHopper(String),
    /// Make Public… (asks first: it publishes a page) or Make Private.
    SetHopperPublic(String, bool),
    /// Delete Hopper… (asks first; the posts stay).
    DeleteHopper(String),
    /// --- reader view --- A subscription's posts open on the author's
    /// site always (`Some(true)`), never, or as Settings says (`None`).
    SiteFor(SubId, Option<bool>),
    /// "⋯ More": one of the open post's actions (`reading_action`'s id).
    PostAction(&'static str),
    /// "⋯ More": the open post onto the current trail (`t`).
    AddToTrail,
    /// --- 0.38 user test --- "⋯ More": the studio's entry menu's Copy
    /// [[id]], Copy URL and Add Author to Address Book… (`reading.tsx:674,
    /// 680, 717`), as their Post menu items do on the post in front.
    CopyIdLink,
    CopyUrl,
    AddAuthor,
    /// A stream post's "⋯ More": one of its actions (`stream_action`).
    StreamAction(super::vm::Key, &'static str),
    /// A stream post's "⋯ More": select it, then onto the trail (`t`).
    StreamTrail(super::vm::Key),
    /// --- mark all read --- Mark All Read for this source (`None`: the
    /// one on screen), asked first with the count (`reading/marks.rs`).
    MarkAllRead(Option<Source>),
}

/// What a resync answered: one subscription's changed posts (when the
/// blyg counts them), or how many feeds the blyg is polling.
enum Checked {
    One(Option<u32>),
    All(u32),
}

/// --- mark all read --- a source menu's "Mark All Read" row.
fn mark_all_item(source: Source) -> (String, Option<MenuCmd>, bool) {
    (
        "Mark All Read".into(),
        Some(MenuCmd::MarkAllRead(Some(source))),
        false,
    )
}

/// A subscription being dragged onto a folder.
#[derive(Debug, Clone)]
pub struct DraggedSub {
    pub id: SubId,
    pub name: String,
}

/// A folder being dragged to a new place in the order.
#[derive(Debug, Clone)]
pub struct DraggedFolder {
    pub id: String,
    pub name: String,
}

/// The sources pane's right edge, being dragged.
#[derive(Debug, Clone)]
struct DraggedEdge;

/// What follows the pointer while dragging a subscription or a folder.
struct DragChip(String);

impl Render for DragChip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.))
            .py(px(3.))
            .corner(crate::theme::Radius::DRAG_CHIP)
            .bg(crate::theme_ext::drag_chip_ground())
            .text_color(gpui_kit::white())
            .font_family("Inter")
            .ui_text(TextSize::Label)
            .child(self.0.clone())
    }
}

impl Render for DraggedEdge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Whether the pane was left hidden (`state.json`).
pub fn load_open(data_dir: Option<&std::path::Path>) -> bool {
    !data_dir
        .map(blyg_core::state::AppState::load)
        .is_some_and(|s| s.reader_sources_hidden)
}

pub fn load_width(data_dir: Option<&std::path::Path>) -> f32 {
    data_dir
        .map(blyg_core::state::AppState::load)
        .and_then(|s| s.reader_sources_width)
        .map(|w| (w as f32).clamp(MIN_W, MAX_W))
        .unwrap_or(SOURCES_W)
}

/// (origin, avatar URL) for every cached profile that has an avatar.
pub fn avatars(backend: &dyn Backend) -> Vec<(String, String)> {
    backend
        .cached_profiles()
        .into_iter()
        .filter_map(|p| p.avatar.map(|a| (p.origin, a)))
        .collect()
}

impl MainView {
    fn sources_data_dir(&self, cx: &App) -> Option<std::path::PathBuf> {
        cx.try_global::<crate::connection::Connection>()
            .map(|c| c.data_dir.clone())
    }

    pub(super) fn sources_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        d.on_action(
            cx.listener(|this, _: &ToggleSources, window, cx| this.toggle_sources(window, cx)),
        )
        .on_action(cx.listener(|this, _: &NewFolder, window, cx| {
            this.open_folder_sheet(None, None, window, cx)
        }))
        .on_action(
            cx.listener(|this, _: &CheckFeeds, window, cx| this.check_feeds(None, window, cx)),
        )
        // Blyg › Mark All Read (⇧R on the reading screen).
        .on_action(
            cx.listener(|this, _: &MarkAllRead, window, cx| this.mark_all_read(None, window, cx)),
        )
    }

    /// ⌥⌘S: show or hide the sources pane (and go to the Reader).
    pub(crate) fn toggle_sources(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on_reader = self.reading.view == View::Reading && self.reading.mode == ReadMode::Reader;
        if !on_reader {
            self.reading.sources_open = true;
            self.set_read_mode(ReadMode::Reader, window, cx);
        } else {
            self.reading.sources_open = !self.reading.sources_open;
            if !self.reading.sources_open && self.reading.pane == Pane::Sources {
                self.reading.pane = Pane::List;
            }
        }
        let hidden = !self.reading.sources_open;
        if let Some(d) = self.sources_data_dir(cx) {
            let _ = blyg_core::state::AppState::update(&d, |s| s.reader_sources_hidden = hidden);
        }
        cx.notify();
    }

    // ------------------------------------------------------------ sources

    /// Everything the pane lists now.
    pub(crate) fn source_entries(&self) -> Vec<Entry> {
        let mut e = sources_vm::entries_skipping(
            &self.reading.hoppers,
            &self.reading.folders,
            &self.reading.filed,
            &self.reading.subs,
            &self.reading.rows,
            &self.reading.collapsed,
            &self.reading.hopper_only, // --- unread counts --- one rule
            self.now,
        );
        // --- contacts --- Mentions, right under All unread.
        let r = &self.reading;
        let unread = r.mentioned.has_unread(&r.rows, r.own_origin.as_deref());
        let at = e
            .iter()
            .position(|x| {
                matches!(
                    x,
                    Entry::Smart {
                        smart: Smart::Unread,
                        ..
                    }
                )
            })
            .map_or(e.len(), |i| i + 1);
        e.insert(at, Entry::Mentions { unread });
        // --- private items --- "Private", under Your blyg (the studio lists
        // it beside `all` and `own`), when this blyg has a notebook.
        if self.lists_private_source() {
            let count = self.private_count();
            // After Your blyg, else after the last smart feed: never after
            // the hoppers or the subscriptions, which have their own heading.
            let at = e
                .iter()
                .rposition(|x| matches!(x, Entry::Own | Entry::Smart { .. }))
                .map_or(e.len(), |i| i + 1);
            e.insert(at, Entry::Private { count });
        }
        // --- agentic driver --- off, and the owner chose to hide it.
        if !self.reading.agentic.tab_shown() {
            e.retain(|x| {
                !matches!(
                    x,
                    Entry::Smart {
                        smart: Smart::Agentic,
                        ..
                    }
                )
            });
        }
        crate::app::trails::with_trails(e, &self.reading.trails.list) // --- trails ---
    }

    /// Show `source`'s posts in the list. The open post stays when it's
    /// among them; otherwise nothing is open (nothing is marked read just by
    /// picking a source).
    pub(crate) fn select_source(&mut self, source: Source, cx: &mut Context<Self>) {
        if self.reading.source != source {
            self.reading.source = source;
            self.load_reading_mentions(cx); // --- contacts ---
            self.agentic_refresh(false, cx); // --- agentic feed ---
            self.reading.sticky.clear();
            self.reading.refilter();
            let keep = self
                .reading
                .sel
                .as_ref()
                .and_then(|k| self.reading.shown_pos(k));
            match keep {
                Some(ix) => self
                    .reading
                    .list_scroll
                    .scroll_to_item(ix, ScrollStrategy::Nearest),
                None => {
                    self.reading.sel = None;
                    self.reading.opened = None;
                    self.reading.sticky.clear();
                    self.reading
                        .list_scroll
                        .scroll_to_item(0, ScrollStrategy::Top);
                }
            }
        }
        cx.notify();
    }

    /// Re-read folders after a change and refilter the list.
    fn reload_folders(&mut self, cx: &mut Context<Self>) {
        self.reading.folders = self.backend.folders();
        self.reading.filed = self.backend.subscription_folders();
        if let Source::Folder(id) = &self.reading.source
            && !self.reading.folders.iter().any(|f| &f.id == id)
        {
            self.reading.source = Source::default();
        }
        self.reading.refilter();
        cx.notify();
    }

    /// File a subscription in a folder (`None`: no folder).
    pub(crate) fn file_subscription(
        &mut self,
        sub_id: &SubId,
        folder: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        if self.reading.filed.get(sub_id).map(String::as_str) == folder {
            return;
        }
        match self.backend.set_subscription_folder(sub_id, folder) {
            Ok(()) => {
                let name = self
                    .reading
                    .subs
                    .iter()
                    .find(|s| s.id == *sub_id)
                    .map(sources_vm::sub_name)
                    .unwrap_or_default();
                let msg = match folder.and_then(|f| self.reading.folders.iter().find(|x| x.id == f))
                {
                    Some(f) => format!("Moved {name} to {}", f.name),
                    None => format!("{name} is in no folder now"),
                };
                self.reload_folders(cx);
                self.show_toast(msg, None, cx);
            }
            Err(e) => self.show_toast(format!("Couldn't move it: {e}"), None, cx),
        }
    }

    /// Move a folder to `index` (drag and drop, Move Up / Move Down).
    pub(crate) fn reorder_folder(&mut self, id: &str, index: usize, cx: &mut Context<Self>) {
        match self.backend.move_folder(id, index) {
            Ok(()) => self.reload_folders(cx),
            Err(e) => self.show_toast(format!("Couldn't move the folder: {e}"), None, cx),
        }
    }

    pub(crate) fn delete_folder(&mut self, id: &str, cx: &mut Context<Self>) {
        let name = self
            .reading
            .folders
            .iter()
            .find(|f| f.id == id)
            .map(|f| f.name.clone())
            .unwrap_or_default();
        match self.backend.delete_folder(id) {
            Ok(()) => {
                self.reading.collapsed.remove(id);
                self.reload_folders(cx);
                self.show_toast(
                    format!("Deleted the folder “{name}”"),
                    Some("Its subscriptions are in no folder now".into()),
                    cx,
                );
            }
            Err(e) => self.show_toast(format!("Couldn't delete the folder: {e}"), None, cx),
        }
    }

    /// Run a context-menu command (the menu closes, except for the
    /// "Move to folder ›" step).
    pub(crate) fn run_menu_cmd(
        &mut self,
        cmd: MenuCmd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if cmd == MenuCmd::MoveToFolder || cmd == MenuCmd::HopperMenu {
            if let Some(m) = self.reading.src_menu.as_mut() {
                m.folders = true;
            }
            cx.notify();
            return;
        }
        self.reading.src_menu = None;
        let up = matches!(cmd, MenuCmd::MoveUp(_));
        match cmd {
            MenuCmd::NewFolder => self.open_folder_sheet(None, None, window, cx),
            MenuCmd::Rename(id) => self.open_folder_sheet(Some(id), None, window, cx),
            MenuCmd::Delete(id) => self.delete_folder(&id, cx),
            MenuCmd::MoveUp(id) | MenuCmd::MoveDown(id) => {
                if let Some(i) = self.reading.folders.iter().position(|f| f.id == id) {
                    let to = if up { i.saturating_sub(1) } else { i + 1 };
                    self.reorder_folder(&id, to, cx);
                }
            }
            MenuCmd::File(sub, folder) => self.file_subscription(&sub, folder.as_deref(), cx),
            MenuCmd::NewFolderFor(sub) => self.open_folder_sheet(None, Some(sub), window, cx),
            MenuCmd::Profile(origin) => self.open_profile(origin, window, cx),
            MenuCmd::MoveToFolder => {}
            MenuCmd::RenameSub(id) => self.open_sub_name_sheet(id, window, cx),
            MenuCmd::FollowSource(id) => self.follow_source_name(id, window, cx),
            MenuCmd::CheckNow(id) => self.check_feeds(Some(id), window, cx),
            MenuCmd::CheckAll => self.check_feeds(None, window, cx),
            MenuCmd::SiteFor(sub, on) => self.set_site_for_sub(sub, on, cx), // --- reader view ---
            MenuCmd::Mark(keys, read) => self.mark_posts(keys, read, cx),
            MenuCmd::Share(key) => {
                let items = self
                    .reading
                    .rows
                    .iter()
                    .find(|r| super::vm::key(r) == key)
                    .and_then(|r| self.share_reading_row(r));
                self.share_now(items, window, cx)
            }
            MenuCmd::MarkAllRead(source) => return self.mark_all_read(source, window, cx),
            // Fork is greyed in the row's sense: it says where forking lives,
            // unless the current version is itself a pin (then it forks).
            MenuCmd::PostAction("Fork") => {
                let chip = self
                    .reading_action_chips()
                    .into_iter()
                    .find(|c| c.id == "Fork");
                match chip {
                    Some(c) if c.enabled => self.reading_action("Fork", window, cx),
                    c => self.show_toast(c.map(|c| c.tip).unwrap_or_default(), None, cx),
                }
            }
            MenuCmd::PostAction(id) => self.reading_action(id, window, cx),
            MenuCmd::AddToTrail => self.add_to_trail(window, cx), // --- trails ---
            MenuCmd::CopyIdLink => self.copy_id_link(cx),
            MenuCmd::CopyUrl => self.copy_link(cx),
            MenuCmd::AddAuthor => self.add_author_to_contacts(window, cx),
            MenuCmd::StreamAction(key, id) => self.stream_action(key, id, window, cx),
            MenuCmd::StreamTrail(key) => {
                self.reading.sel = Some(key);
                self.add_to_trail(window, cx)
            }
            // --- hoppers ---
            MenuCmd::HopperMenu => {}
            MenuCmd::NewHopper => self.open_hopper_name_sheet(
                super::hoppers::NameFor::New { then_add: vec![] },
                window,
                cx,
            ),
            MenuCmd::NewHopperFor(keys) => self.open_hopper_name_sheet(
                super::hoppers::NameFor::New { then_add: keys },
                window,
                cx,
            ),
            MenuCmd::ToggleHopper(keys, id) => self.toggle_hopper(&keys, &id, cx),
            MenuCmd::RenameHopper(id) => {
                self.open_hopper_name_sheet(super::hoppers::NameFor::Rename(id), window, cx)
            }
            MenuCmd::DescribeHopper(id) => {
                self.open_hopper_name_sheet(super::hoppers::NameFor::Describe(id), window, cx)
            }
            MenuCmd::SetHopperPublic(id, true) => {
                self.open_hopper_confirm(id, super::hoppers::Confirm::Public, window, cx)
            }
            MenuCmd::SetHopperPublic(id, false) => self.set_hopper_public(id, false, window, cx),
            MenuCmd::DeleteHopper(id) => {
                self.open_hopper_confirm(id, super::hoppers::Confirm::Delete, window, cx)
            }
        }
        cx.notify();
    }

    /// The items of the open menu: (label, command, checked, enabled).
    pub(crate) fn menu_items(&self) -> Vec<(String, Option<MenuCmd>, bool)> {
        let Some(m) = self.reading.src_menu.as_ref() else {
            return vec![];
        };
        let sep = || ("".to_string(), None, false);
        match &m.target {
            MenuTarget::Pane => vec![
                ("New Folder…".into(), Some(MenuCmd::NewFolder), false),
                ("New Hopper…".into(), Some(MenuCmd::NewHopper), false),
                sep(),
                ("Resync All Feeds".into(), Some(MenuCmd::CheckAll), false),
                // --- mark all read --- the source on screen.
                (
                    format!("Mark All Read in {}", self.mark_all_name(None)),
                    Some(MenuCmd::MarkAllRead(None)),
                    false,
                ),
            ],
            // --- hoppers --- a post's "Hopper ›" list.
            MenuTarget::Posts(key) if m.folders => self.hopper_menu_items(key),
            MenuTarget::Hopper(id) => {
                let mut v = self.hopper_items_for(id);
                v.push(sep()); // --- mark all read ---
                v.push(mark_all_item(Source::Hopper(id.clone())));
                v
            }
            MenuTarget::PostMore => self.post_more_items(),
            MenuTarget::StreamMore(key) => self.stream_more_items(key),
            MenuTarget::Posts(key) => {
                let mut v: Vec<_> = self
                    .post_menu_items(key)
                    .into_iter()
                    .map(|(label, cmd)| (label, Some(cmd), false))
                    .collect();
                if super::hoppers::can_hopper(self, key) {
                    v.push(sep());
                    v.push(("Add to Hopper…".into(), Some(MenuCmd::HopperMenu), false));
                }
                v
            }
            MenuTarget::Folder(id) => {
                let i = self.reading.folders.iter().position(|f| &f.id == id);
                let last = self.reading.folders.len().saturating_sub(1);
                let mut v = vec![("Rename…".into(), Some(MenuCmd::Rename(id.clone())), false)];
                if i.is_some_and(|i| i > 0) {
                    v.push(("Move Up".into(), Some(MenuCmd::MoveUp(id.clone())), false));
                }
                if i.is_some_and(|i| i < last) {
                    v.push((
                        "Move Down".into(),
                        Some(MenuCmd::MoveDown(id.clone())),
                        false,
                    ));
                }
                v.push((
                    "Delete Folder".into(),
                    Some(MenuCmd::Delete(id.clone())),
                    false,
                ));
                v.push(sep());
                v.push(mark_all_item(Source::Folder(id.clone()))); // --- mark all read ---
                v.push(("New Folder…".into(), Some(MenuCmd::NewFolder), false));
                v
            }
            MenuTarget::Sub(sub) if m.folders => {
                let cur = self.reading.filed.get(sub);
                let mut v: Vec<_> = self
                    .reading
                    .folders
                    .iter()
                    .map(|f| {
                        (
                            f.name.clone(),
                            Some(MenuCmd::File(sub.clone(), Some(f.id.clone()))),
                            cur == Some(&f.id),
                        )
                    })
                    .collect();
                v.push((
                    "No folder".into(),
                    Some(MenuCmd::File(sub.clone(), None)),
                    cur.is_none_or(|c| !self.reading.folders.iter().any(|f| &f.id == c)),
                ));
                v.push(sep());
                v.push((
                    "New Folder…".into(),
                    Some(MenuCmd::NewFolderFor(sub.clone())),
                    false,
                ));
                v
            }
            MenuTarget::Sub(sub) => {
                let held = self.reading.subs.iter().find(|s| &s.id == sub);
                let origin = held.map(|s| s.origin.clone());
                let mut v = vec![(
                    "Move to folder ›".into(),
                    Some(MenuCmd::MoveToFolder),
                    false,
                )];
                if let Some(o) = origin {
                    v.push(("Profile".into(), Some(MenuCmd::Profile(o)), false));
                }
                // --- subscription names & checks --- (studio 0.30)
                v.push(sep());
                v.push((
                    "Rename…".into(),
                    Some(MenuCmd::RenameSub(sub.clone())),
                    false,
                ));
                if held.is_some_and(|s| !s.title_follows_source) {
                    v.push((
                        own_name_label(held.map(|s| s.kind)).into(),
                        Some(MenuCmd::FollowSource(sub.clone())),
                        false,
                    ));
                }
                // A blyg's index resyncs; a feed has none (the studio offers
                // resync on a blyg only, `reading.tsx:1645`).
                if held.is_some_and(|s| s.kind == SubscriptionKind::Blyg) {
                    v.push(("Resync".into(), Some(MenuCmd::CheckNow(sub.clone())), false));
                }
                v.push(mark_all_item(Source::Sub(sub.clone()))); // --- mark all read ---
                // --- reader view --- where this subscription's posts open.
                let site = self.reading.site.subs.get(sub).copied();
                v.push(sep());
                for (label, on) in [
                    ("Open Posts on the Author's Site", Some(true)),
                    ("Open Posts in Burrow's Reader", Some(false)),
                    ("Open Posts as Settings Says", None),
                ] {
                    v.push((
                        label.into(),
                        Some(MenuCmd::SiteFor(sub.clone(), on)),
                        site == on,
                    ));
                }
                // --- end reader view ---
                v.push(sep());
                v.push(("New Folder…".into(), Some(MenuCmd::NewFolder), false));
                v
            }
        }
    }

    pub(crate) fn open_source_menu(
        &mut self,
        target: MenuTarget,
        at: Point<Pixels>,
        folders: bool,
        cx: &mut Context<Self>,
    ) {
        self.reading.src_menu = Some(SourceMenu {
            target,
            at,
            folders,
        });
        cx.notify();
    }

    // ------------------------------------------------------------ names & checks

    /// Check feeds now: one blyg subscription (`Resync`, on a blyg's menu
    /// only, as the studio offers it: its index is reconciled at once, and
    /// the toast says how many posts changed), or all of them
    /// (⇧⌘R, `Resync All Feeds`: the blyg polls every subscription in
    /// the background). A pull follows, and another a few seconds later for
    /// what the background poll brings.
    pub(crate) fn check_feeds(
        &mut self,
        sub: Option<SubId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let backend = self.backend.clone();
        let one = sub.clone();
        let name = sub
            .as_ref()
            .and_then(|id| self.reading.subs.iter().find(|s| &s.id == id))
            .map(sources_vm::sub_name);
        self.show_toast(
            match &name {
                Some(n) => format!("Resyncing {n}…"),
                None => "Resyncing all feeds…".into(),
            },
            None,
            cx,
        );
        let task = cx.background_spawn(async move {
            let r = match &one {
                Some(id) => backend.check_subscription(id).map(Checked::One),
                None => backend.poll_subscriptions().map(Checked::All),
            };
            if r.is_ok() {
                let _ = backend.sync_now();
            }
            r
        });
        cx.spawn_in(window, async move |this, cx| {
            let r = task.await;
            let again = r.is_ok();
            let _ = this.update_in(cx, |v, _, cx| match r {
                Ok(Checked::All(n)) => v.show_toast(
                    format!("Resyncing {n} feed{}", if n == 1 { "" } else { "s" }),
                    Some("New posts arrive as the blyg finds them".into()),
                    cx,
                ),
                // The studio's `resynced · N changed`, where the blyg counts.
                Ok(Checked::One(changed)) => v.show_toast(
                    match changed {
                        Some(n) => {
                            format!("Resynced {} · {n} changed", name.as_deref().unwrap_or("it"))
                        }
                        None => format!("Resynced {}", name.as_deref().unwrap_or("it")),
                    },
                    None,
                    cx,
                ),
                Err(e) => v.show_toast(format!("Couldn't resync the feeds: {e}"), None, cx),
            });
            if again {
                let backend = this.update(cx, |v, _| v.backend.clone()).ok();
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(5))
                    .await;
                if let Some(b) = backend {
                    let _ = cx.background_spawn(async move { b.sync_now() }).await;
                }
            }
        })
        .detach();
    }

    /// "Use the blyg's own name": the name follows the source again
    /// (`title: null`), and a check brings it now rather than at the next
    /// poll.
    pub(crate) fn follow_source_name(
        &mut self,
        sub: SubId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let backend = self.backend.clone();
        let id = sub.clone();
        let task = cx.background_spawn(async move {
            backend.rename_subscription(&id, None)?;
            let _ = backend.poll_subscriptions();
            let _ = backend.sync_now();
            Ok::<(), blyg_core::CoreError>(())
        });
        cx.spawn_in(window, async move |this, cx| {
            let r = task.await;
            let _ = this.update_in(cx, |v, _, cx| {
                v.reading.subs = v.backend.subscriptions();
                match r {
                    Ok(()) => v.show_toast(
                        "It takes the blyg's own name again",
                        Some("Renamed there, it's renamed here".into()),
                        cx,
                    ),
                    Err(e) => v.show_toast(format!("Couldn't change the name: {e}"), None, cx),
                }
            });
        })
        .detach();
    }

    /// Rename… a subscription: a sheet like the folders' (⏎ renames).
    pub(crate) fn open_sub_name_sheet(
        &mut self,
        sub: SubId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = self
            .reading
            .subs
            .iter()
            .find(|s| s.id == sub)
            .map(|s| s.title.clone())
            .unwrap_or_default();
        let input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("A name of your own");
            crate::a11y::text_field(&mut s, "sources.sub-name", "Subscription name");
            s.set_value(current, window, cx);
            s
        });
        let ev = cx.subscribe_in(&input, window, |this, _, ev, window, cx| match ev {
            InputEvent::PressEnter { .. } => this.commit_sub_name_sheet(window, cx),
            InputEvent::Change => {
                if let Some(RSheet::SubName { error, .. }) = this.reading.sheet.as_mut()
                    && error.take().is_some()
                {
                    cx.notify();
                }
            }
            _ => {}
        });
        self._subs.push(ev);
        input.update(cx, |s, cx| {
            s.focus(window, cx);
            s.select_all(window, cx);
        });
        self.open_reading_sheet(
            RSheet::SubName {
                input,
                sub,
                error: None,
                busy: false,
            },
            cx,
        );
    }

    /// ⏎ in the rename sheet.
    pub(crate) fn commit_sub_name_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(RSheet::SubName {
            input, sub, busy, ..
        }) = self.reading.sheet.as_mut()
        else {
            return;
        };
        if *busy {
            return;
        }
        let name = input.read(cx).value().trim().to_string();
        if name.is_empty() {
            if let Some(RSheet::SubName { error, .. }) = self.reading.sheet.as_mut() {
                *error = Some("A name can't be empty".into());
            }
            return cx.notify();
        }
        *busy = true;
        let (backend, id) = (self.backend.clone(), sub.clone());
        let task =
            cx.background_spawn(async move { backend.rename_subscription(&id, Some(&name)) });
        cx.spawn_in(window, async move |this, cx| {
            let r = task.await;
            let _ = this.update_in(cx, |v, window, cx| match r {
                Ok(()) => {
                    v.close_reading_sheet(window, cx);
                    v.reading.subs = v.backend.subscriptions();
                    v.reading.refilter();
                    v.show_toast(
                        "Renamed",
                        Some("Your name stays when the blyg renames itself".into()),
                        cx,
                    );
                }
                Err(e) => {
                    if let Some(RSheet::SubName { error, busy, .. }) = v.reading.sheet.as_mut() {
                        *busy = false;
                        *error = Some(match e {
                            blyg_core::CoreError::Rejected { message, .. } => message,
                            e => e.to_string(),
                        });
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn render_sub_name_sheet(
        &self,
        sheet: &RSheet,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette.on_page();
        let RSheet::SubName {
            input,
            sub,
            error,
            busy,
        } = sheet
        else {
            return div().into_any_element();
        };
        let follows = self
            .reading
            .subs
            .iter()
            .find(|s| &s.id == sub)
            .is_some_and(|s| s.title_follows_source);
        let id = sub.clone();
        div()
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                cx.stop_propagation();
                this.close_reading_sheet(window, cx);
            }))
            .child(self.sheet_heading("Rename Subscription"))
            .child(div().mb(px(8.)).text_color(p.muted).child(if follows {
                "It goes by the blyg's own name now. A name of your own stays when the blyg renames itself."
            } else {
                "It goes by a name of your own."
            }))
            .child(self.input_box(
                crate::theme_ext::input(input, &p).into_any_element(),
                error.is_some(),
            ))
            .when_some(error.clone(), |d, e| {
                d.child(div().mt(px(6.)).text_color(p.over_text()).child(e))
            })
            .when(*busy, |d| {
                d.child(div().mt(px(6.)).text_color(p.muted).child("Renaming…"))
            })
            .when(!follows, |d| {
                d.child(
                    crate::a11y::button("sources.own-name", "Use the blyg's own name")
                        .mt(px(8.))
                        .cursor_pointer()
                        .text_color(p.accent_text())
                        .hover(|s| s.underline())
                        .child("Use the blyg's own name")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.close_reading_sheet(window, cx);
                            this.follow_source_name(id.clone(), window, cx);
                        })),
                )
            })
            .child(self.keys_row(vec![
                self.key_hint("⏎", "rename"),
                self.key_hint("esc", "cancel"),
            ]))
            .into_any_element()
    }

    // ------------------------------------------------------------ folder sheet

    /// New Folder… (or Rename… when `rename` is a folder id).
    pub(crate) fn open_folder_sheet(
        &mut self,
        rename: Option<String>,
        then_file: Option<SubId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = rename
            .as_ref()
            .and_then(|id| self.reading.folders.iter().find(|f| &f.id == id))
            .map(|f| f.name.clone())
            .unwrap_or_default();
        let input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("Folder name");
            crate::a11y::text_field(&mut s, "sources.folder-name", "Folder name");
            s.set_value(current, window, cx);
            s
        });
        let sub = cx.subscribe_in(&input, window, |this, _, ev, window, cx| match ev {
            InputEvent::PressEnter { .. } => this.commit_folder_sheet(window, cx),
            // Editing the name clears the error (⏎ also reports a change
            // with the text as it was: that keeps it).
            InputEvent::Change => {
                if let Some(RSheet::Folder {
                    input,
                    error,
                    tried,
                    ..
                }) = this.reading.sheet.as_mut()
                    && input.read(cx).value() != tried.as_str()
                {
                    *error = None;
                    cx.notify();
                }
            }
            _ => {}
        });
        self._subs.push(sub);
        input.update(cx, |s, cx| {
            s.focus(window, cx);
            s.select_all(window, cx);
        });
        self.open_reading_sheet(
            RSheet::Folder {
                input,
                rename,
                then_file,
                error: None,
                tried: String::new(),
            },
            cx,
        );
    }

    /// ⏎ in the folder sheet: make (or rename) the folder.
    pub(crate) fn commit_folder_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(RSheet::Folder {
            input,
            rename,
            then_file,
            ..
        }) = self.reading.sheet.as_ref()
        else {
            return;
        };
        let name = input.read(cx).value().to_string();
        let (rename, then_file) = (rename.clone(), then_file.clone());
        let r = match &rename {
            Some(id) => self.backend.rename_folder(id, &name).map(|()| None),
            None => self.backend.create_folder(&name).map(Some),
        };
        match r {
            Ok(made) => {
                self.close_reading_sheet(window, cx);
                self.reload_folders(cx);
                if let (Some(f), Some(sub)) = (made.as_ref(), then_file) {
                    self.file_subscription(&sub, Some(&f.id), cx);
                } else if let Some(f) = made {
                    self.show_toast(
                        format!("New folder “{}”", f.name),
                        Some("Drag subscriptions onto it to file them".into()),
                        cx,
                    );
                }
            }
            Err(e) => {
                let msg = match e {
                    blyg_core::CoreError::Rejected { message, .. } => message,
                    e => e.to_string(),
                };
                if let Some(RSheet::Folder { error, tried, .. }) = self.reading.sheet.as_mut() {
                    *error = Some(msg);
                    *tried = name;
                }
                cx.notify();
            }
        }
    }

    pub(super) fn render_folder_sheet(&self, sheet: &RSheet, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.on_page();
        let RSheet::Folder {
            input,
            rename,
            error,
            ..
        } = sheet
        else {
            return div().into_any_element();
        };
        div()
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                cx.stop_propagation();
                this.close_reading_sheet(window, cx);
            }))
            .child(self.sheet_heading(if rename.is_some() {
                "Rename Folder"
            } else {
                "New Folder"
            }))
            .child(div().mb(px(8.)).text_color(p.muted).child(
                crate::keymap::hint(
                    "Folders are on this Mac only: they group your subscriptions in the Reader.",
                ),
            ))
            .child(self.input_box(
                crate::theme_ext::input(input, &p).into_any_element(),
                error.is_some(),
            ))
            .when_some(error.clone(), |d, e| {
                d.child(div().mt(px(6.)).text_color(p.over_text()).child(e))
            })
            .child(self.keys_row(vec![
                self.key_hint("⏎", if rename.is_some() { "rename" } else { "create" }),
                self.key_hint("esc", "cancel"),
            ]))
            .into_any_element()
    }

    // ------------------------------------------------------------ keys

    /// Reader-mode keys; `true` when handled. The list's own ↑/↓ and esc
    /// fall through to `reading_key_down`.
    pub(super) fn reader_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let pane = self.reading.pane;
        match key {
            "left" | "right" => {
                let right = key == "right";
                if right && pane != Pane::Post && self.reading.opened.is_none() {
                    // → into a list with nothing open opens the first post,
                    // as NetNewsWire does.
                    self.move_reading(1, window, cx);
                }
                let next = sources_vm::pane_step(
                    pane,
                    right,
                    self.reading.sources_open,
                    self.reading.opened.is_some(),
                );
                self.set_pane(next, cx);
                true
            }
            // --- agentic driver --- ⏎ opens the selected outside card.
            "enter" if pane != Pane::Sources && self.agentic_enter(window, cx) => true,
            "enter" if pane == Pane::Sources => {
                if self.reading.opened.is_none() {
                    self.move_reading(1, window, cx);
                }
                self.set_pane(Pane::List, cx);
                true
            }
            "enter" if pane == Pane::List && self.reading.opened.is_some() => {
                self.set_pane(Pane::Post, cx);
                true
            }
            "up" | "down" if pane == Pane::Sources => {
                let delta = if key == "down" { 1 } else { -1 };
                if let Some(s) =
                    sources_vm::step_source(&self.source_entries(), &self.reading.source, delta)
                {
                    self.select_source(s, cx);
                }
                true
            }
            "up" | "down" if pane == Pane::Post => {
                // --- reader view --- the author's page scrolls too.
                if !self.reader_eval(&crate::app::studio::webview::nudge_js(key == "down"))
                    && !self.site_nudge(key == "down")
                {
                    self.move_reading(if key == "down" { 1 } else { -1 }, window, cx);
                }
                true
            }
            // j/k: the next / previous post, whichever pane has the keys.
            "j" | "k" if pane != Pane::List => {
                self.move_reading(if key == "j" { 1 } else { -1 }, window, cx);
                true
            }
            "space" => {
                self.reader_space(window, cx);
                true
            }
            "escape" if pane != Pane::List => {
                self.set_pane(Pane::List, cx);
                true
            }
            _ => false,
        }
    }

    pub(crate) fn set_pane(&mut self, pane: Pane, cx: &mut Context<Self>) {
        if self.reading.pane != pane {
            self.reading.pane = pane;
            cx.notify();
        }
    }

    /// Space: page down through the open post; at its end (or with nothing
    /// open), the next post to read.
    fn reader_space(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reading.opened.is_some()
            && (self.reader_eval(crate::app::studio::webview::PAGE_DOWN_JS)
                || self.site_page_down(window, cx))
        {
            // The page answers `end` (`SurfaceEvent::PageEnd`) when it was
            // already at the bottom.
            return;
        }
        self.open_next_unread(window, cx);
    }

    /// The next post that needs reading after the open one, in the list.
    pub(crate) fn open_next_unread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reading.view != View::Reading {
            return;
        }
        let cur = self
            .reading
            .sel
            .as_ref()
            .and_then(|k| self.reading.shown_pos(k));
        match sources_vm::next_unread(&self.reading.rows, &self.reading.shown, cur) {
            Some(pos) => {
                let Some(key) = self.reading.shown_rows().nth(pos).map(super::vm::key) else {
                    return;
                };
                self.reading
                    .list_scroll
                    .scroll_to_item(pos, ScrollStrategy::Nearest);
                if self.reading.mode == ReadMode::Stream {
                    self.reading.stream.list.scroll_to_reveal_item(pos);
                }
                self.open_reading(key, window, cx);
            }
            None => self.show_toast("Nothing else to read here", None, cx),
        }
    }

    // ------------------------------------------------------------ render

    /// How wide the list column is.
    pub(super) fn reading_list_w(&self) -> f32 {
        let room = f32::from(self.nearby.window.width) - f32::from(self.side_room());
        room * super::pane_fit::list_share(self.reading.sources_open)
    }

    /// --- ux 0.29 --- Which of the sources pane and the list column fit
    /// beside the open post (`pane_fit`), in the room the drawers leave.
    /// What is drawn, and where the ring goes (`app/tab_order.rs`), so the
    /// Agentic feed's page, which has no list column, says so here.
    pub(crate) fn reader_fit(&self) -> super::pane_fit::Fit {
        use super::pane_fit::{POST_MIN, SITE_MIN, fit};
        let room = f32::from(self.nearby.window.width) - f32::from(self.side_room());
        let opened = self.reading.opened.is_some();
        let side = if opened && self.reading.browse.history_open {
            super::browse::HISTORY_W
        } else {
            0.
        };
        let min = if opened && self.site_view_shown() {
            SITE_MIN
        } else {
            POST_MIN
        };
        let sources = self.reading.sources_open.then_some(self.reading.sources_w);
        let mut fit = fit(room, sources, side, min, opened);
        // Larger text fills a sliver of a post with a word a line: the
        // sources make way for it too.
        let left = room - self.reading.sources_w - side;
        fit.sources &= !(opened && self.prefs.ui_scale.is_large() && !fit.list && left < min);
        fit.list &= !self.agentic_page();
        fit
    }

    /// --- agentic feed --- The Agentic feed with no post open: its edition
    /// takes the reading pane, with no list column (as the studio's page).
    pub(super) fn agentic_page(&self) -> bool {
        self.reading.source == Source::Smart(Smart::Agentic) && self.reading.opened.is_none()
    }

    /// The three panes' row: sources | list | post.
    pub(super) fn render_three_panes(
        &self,
        list: AnyElement,
        detail: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette.on_page();
        let post_focus = self.reading.pane == Pane::Post;
        // --- ux 0.29 --- in a narrow window the list column (then the
        // sources) makes way for the open post and its side panel.
        let fit = self.reader_fit();
        let open = fit.sources;
        div()
            .id("reader-panes")
            .flex_1()
            .min_h_0()
            .flex()
            .on_drag_move::<DraggedEdge>(cx.listener(
                |this, e: &DragMoveEvent<DraggedEdge>, _, cx| {
                    let w = (e.event.position.x - e.bounds.left()).as_f32();
                    this.reading.sources_w = w.clamp(MIN_W, MAX_W);
                    cx.notify();
                },
            ))
            .on_drop(cx.listener(|this, _: &DraggedEdge, _, cx| {
                let w = this.reading.sources_w.round() as u32;
                if let Some(d) = this.sources_data_dir(cx) {
                    let _ = blyg_core::state::AppState::update(&d, |s| {
                        s.reader_sources_width = Some(w)
                    });
                }
            }))
            .when(open, |d| d.child(self.render_sources_pane(cx)))
            .when(open, |d| {
                d.child(
                    div()
                        .id("sources-edge")
                        .w(px(5.))
                        .ml(px(-3.))
                        .mr(px(-2.))
                        .h_full()
                        .flex_none()
                        .cursor_col_resize()
                        .on_drag(DraggedEdge, |_, _, _, cx| cx.new(|_| DraggedEdge)),
                )
            })
            .when(fit.list, |d| d.child(list))
            .child(
                crate::a11y::group("reading.post-pane", "Post")
                    // --- tab order --- a stop while a post is open.
                    .track_focus(
                        &self
                            .tab
                            .reading_post
                            .clone()
                            .tab_stop(self.reading.opened.is_some()),
                    )
                    // The post's WebView draws over the ring: room for it.
                    .p(px(crate::a11y::RING_W))
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .relative()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            if this.reading.opened.is_some() {
                                this.set_pane(Pane::Post, cx)
                            }
                        }),
                    )
                    .child(detail)
                    // A thin accent line: this pane has the keys.
                    .when(post_focus, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .right_0()
                                .h(px(2.))
                                .bg(p.accent.opacity(0.6)),
                        )
                    })
                    // (Last, so over the accent line too.)
                    .map(|d| {
                        let shown = self.ring_shown(&self.tab.reading_post);
                        let ring = crate::a11y::ring_colour(&p);
                        crate::a11y::focus_ring(d, shown, "focus-ring reading.post-pane", ring)
                    }),
            )
            .children(self.render_source_menu(cx))
            .into_any_element()
    }

    /// The header's sources-pane button (⌥⌘S).
    pub(super) fn render_sources_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.on_page();
        let on = self.reading.sources_open;
        crate::a11y::toggle("sources.toggle", "Sources pane", on)
            .shortcut_of("ToggleSources")
            .debug_selector(|| "sources-toggle".into())
            .p(px(4.))
            .corner(self.theme.radii().button)
            .cursor_pointer()
            .when(on, |d| d.bg(p.well()))
            .hover(|s| s.bg(p.well()))
            .when_some(crate::app::toolbar::icon_svg("panel-left"), |d, bytes| {
                d.child(svg().data(bytes).size(len(14.)).text_color(if on {
                    p.ink
                } else {
                    p.muted
                }))
            })
            .tooltip(move |_, cx| {
                cx.new(|_| {
                    super::Tip(crate::keymap::hint_owned(format!(
                        "{} the sources pane · ⌥⌘S",
                        if on { "Hide" } else { "Show" }
                    )))
                })
                .into()
            })
            .on_click(cx.listener(|this, _, window, cx| this.toggle_sources(window, cx)))
            .into_any_element()
    }

    /// The header line above the list: the selected source's name, and for
    /// Saved the line saying whether it reached the blyg (the same one its
    /// ⌃⌘B sheet shows: `shelf_lens::source_note`).
    pub(super) fn render_source_title(&self) -> AnyElement {
        let p = self.palette.on_page();
        let label = match &self.reading.source {
            // --- trails --- the trail's name.
            Source::Trail(id) => self
                .reading
                .trails
                .list
                .iter()
                .find(|t| &t.id == id)
                .map_or_else(
                    || "Trail".into(),
                    |t| format!("{} {}", crate::app::trails::GLYPH, t.name),
                ),
            // --- agentic feed --- as the blyg names it.
            Source::Smart(Smart::Agentic) => super::agentic::tab_label(&self.reading.agentic),
            s => sources_vm::source_label(
                s,
                &self.reading.folders,
                &self.reading.subs,
                &self.reading.hoppers,
            ),
        };
        // --- shelf sync --- Saved says here whether it reached the blyg.
        // The state is read lazily: this header is rebuilt on every
        // reading render, and `shelf_state` reads the store
        // (`shelf_lens::source_note`).
        let sync =
            super::shelf_lens::source_note(&self.reading.source, || self.backend.shelf_state());
        div()
            .id("list-source")
            .flex_none()
            .px(px(14.))
            .pt(px(8.))
            .pb(px(2.))
            .flex()
            .flex_col()
            .font_family(self.chrome())
            .child(
                div()
                    .ui_text(TextSize::Callout)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .truncate()
                    .child(label),
            )
            .children(sync.map(|note| {
                div()
                    .id("list-source-sync")
                    .debug_selector(|| "list-source-sync".into())
                    .ui_text(TextSize::Small)
                    .text_color(p.muted)
                    .line_height(relative(1.35))
                    .child(note)
            }))
            .into_any_element()
    }

    fn render_sources_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        // --- themes --- a sidebar: its own ground and ink.
        let p = self.palette.on_side();
        let focused = self.reading.pane == Pane::Sources;
        let rows: Vec<AnyElement> = self
            .source_entries()
            .into_iter()
            .map(|e| self.render_source_entry(e, focused, cx))
            .collect();
        let rows_end = RowsEnd::children(&self.reading.sources_scroll, rows.len());
        // --- a11y --- the sources are a tree (HIG 01:A3).
        crate::a11y::tree("sources.tree", "Sources")
            .debug_selector(|| "sources-pane".into())
            .track_focus(&self.tab.sources) // --- tab order ---
            .w(px(self.reading.sources_w))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .relative()
            .overflow_hidden()
            .bg(p.bg)
            .text_color(p.ink)
            .rule_r(&p)
            .font_family(self.prefs.ui().family)
            .ui_text(TextSize::CalloutLarge)
            // --- themes --- the sidebar's ground (strata, moss, waves…)
            // behind the rows, as on the posts list.
            .pt(crate::ornament::sidebar_inset(&self.theme))
            .children(crate::ornament::sidebar_ground(
                &self.theme,
                rows_end.clone(),
            ))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, e: &MouseDownEvent, _, cx| {
                    this.open_source_menu(MenuTarget::Pane, e.position, false, cx)
                }),
            )
            .child(
                div()
                    .id("sources-scroll")
                    .debug_selector(|| "sources-rows".into())
                    .flex_1()
                    .min_h_0()
                    .scrolls_y()
                    .track_scroll(&self.reading.sources_scroll)
                    .pb(px(12.))
                    .children(rows),
            )
            .children(crate::ornament::scroll_edge(&self.theme, rows_end))
            .map(|d| {
                let shown = self.ring_shown(&self.tab.sources);
                let ring = crate::a11y::sidebar_ring(&self.theme);
                crate::a11y::focus_ring(d, shown, "focus-ring sources.tree", ring)
            })
    }

    fn render_source_entry(&self, e: Entry, focused: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.on_side();
        let selected = e.source().is_some_and(|s| s == self.reading.source);
        // Focused, the row is the theme's `row.selected` (the plain look:
        // an accent wash on the sidebar, with sidebar ink); otherwise it's
        // the selected-row surface, with that row's ink.
        let shaped = crate::ornament::row_shaped(&self.theme);
        let wash = focused && !shaped;
        let ps = if wash { p } else { self.palette.on_sel() };
        let sel_bg = if wash { p.focus_wash() } else { ps.bg };
        let theme = self.theme.clone();
        // The count, the triangle and the Mentions dot: on the selected row
        // of a user's theme, that row's colours (its ground may be nothing
        // like the sidebar's). The built-ins are tuned to the sidebar's.
        let on_row = if selected && p.user { ps } else { p };
        let count = |n: usize| {
            // A private, reader-local number, muted (never social).
            div()
                .flex_none()
                .ui_text(TextSize::Small)
                .text_color(on_row.muted)
                .when(n > 0, |d| d.child(n.to_string()))
        };
        // --- a11y --- each row is a tree item, named, at its level, a
        // folder with its state, the selected one the cursor while the
        // pane has the keys (HIG 01:A3).
        let row = |id: ElementId, name: SharedString, level: usize, expanded: Option<bool>| {
            crate::a11y::tree_item(id, name, selected, level, expanded)
                .keyboard_cursor(selected && focused)
                .mx(px(6.))
                .px(px(8.))
                .h(len(24.))
                .flex()
                .items_center()
                .gap(px(6.))
                .corner(theme.radii().control)
                .cursor_pointer()
                .when(selected, |d| d.selected_on(&p, sel_bg).text_color(ps.ink))
                .when(selected && focused && shaped, |d| {
                    crate::ornament::selected_surface(&theme, d, p.bg, sel_bg)
                })
                .when(!selected, |d| d.hover(|s| s.bg(p.hover())))
        };
        let icon = |bytes: &'static [u8]| {
            svg()
                .data(bytes)
                .size(len(14.))
                .flex_none()
                .text_color(if selected { ps.accent } else { p.muted })
        };
        match e {
            Entry::Heading(h) => {
                let unfile = h == "Subscriptions";
                crate::a11y::heading(crate::a11y::keyed("sources.heading", h), h, 2)
                    .px(px(14.))
                    .pt(px(12.))
                    .pb(px(3.))
                    .ui_text(TextSize::CaptionLarge)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .child(h.to_uppercase())
                    // Dropping a subscription on "Subscriptions" unfiles it.
                    .when(unfile, |d| {
                        d.drag_over::<DraggedSub>(move |s, _, _, _| s.text_color(p.accent_text()))
                            .on_drop(cx.listener(|this, d: &DraggedSub, _, cx| {
                                this.file_subscription(&d.id, None, cx)
                            }))
                    })
                    .into_any_element()
            }
            Entry::Smart { smart, unread } => {
                let src = Source::Smart(smart);
                row(
                    crate::a11y::keyed("sources.smart", smart.label()),
                    self.smart_label(smart).into(),
                    1,
                    None,
                )
                .debug_selector(move || format!("src-smart-{}", smart.label()))
                .child(icon(smart_icon(smart)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(self.smart_label(smart)),
                )
                .child(count(if smart == Smart::All { 0 } else { unread }))
                .on_click(cx.listener(move |this, _, window, cx| {
                    window.focus(&this.reading.focus, cx);
                    this.set_pane(Pane::Sources, cx);
                    this.select_source(src.clone(), cx);
                }))
                .into_any_element()
            }
            // --- contacts --- Mentions: a dot, never a count.
            Entry::Mentions { unread } => row(
                "sources.mentions".into(),
                sources_vm::MENTIONS_LABEL.into(),
                1,
                None,
            )
            .when(unread, |d| d.aria_description("new"))
            .debug_selector(|| "src-mentions".into())
            .child(icon(ICON_MENTIONS))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(sources_vm::MENTIONS_LABEL),
            )
            .when(unread, |d| {
                d.child(div().flex_none().size(len(6.)).capsule().bg(on_row.accent))
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.reading.focus, cx);
                this.set_pane(Pane::Sources, cx);
                this.select_source(Source::Mentions, cx);
            }))
            .into_any_element(),
            // --- own posts --- your published posts: no count, no dot.
            Entry::Own => row("sources.own".into(), super::own::OWN_LABEL.into(), 1, None)
                .debug_selector(|| "src-own".into())
                .child(icon(ICON_OWN))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(super::own::OWN_LABEL),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    window.focus(&this.reading.focus, cx);
                    this.set_pane(Pane::Sources, cx);
                    this.select_source(Source::Own, cx);
                }))
                .into_any_element(),
            // --- private items --- the notebook: how many it holds.
            Entry::Private { count: n } => row(
                "sources.private".into(),
                super::private::SOURCE_LABEL.into(),
                1,
                None,
            )
            .debug_selector(|| "src-private".into())
            .child(icon(ICON_PRIVATE))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(super::private::SOURCE_LABEL),
            )
            .child(count(n))
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.reading.focus, cx);
                this.set_pane(Pane::Sources, cx);
                this.select_source(Source::Private, cx);
            }))
            .into_any_element(),
            // --- hoppers --- a hopper: its count, and whether it's public.
            // --- trails --- a trail: its stops in its order.
            Entry::Trail(t) => {
                let id = t.id.clone();
                row(
                    crate::a11y::keyed("sources.trail", &t.id),
                    t.name.clone().into(),
                    1,
                    None,
                )
                .child(
                    crate::a11y::decorative()
                        .flex_none()
                        .w(len(14.))
                        .child(crate::app::trails::GLYPH),
                )
                .child(div().flex_1().min_w_0().truncate().child(t.name.clone()))
                .child(count(t.stops))
                .on_click(cx.listener(move |this, _, window, cx| {
                    window.focus(&this.reading.focus, cx);
                    this.set_pane(Pane::Sources, cx);
                    this.select_trail(&id, cx);
                }))
                .into_any_element()
            }
            Entry::Hopper(h) => {
                let (id1, id2) = (h.id.clone(), h.id.clone());
                row(
                    crate::a11y::keyed("sources.hopper", &h.id),
                    h.name.clone().into(),
                    1,
                    None,
                )
                .when(h.public, |d| d.aria_description("public"))
                .debug_selector({
                    let id = h.id.clone();
                    move || format!("src-hopper-{id}")
                })
                .child(icon(super::hoppers::ICON_HOPPER))
                .child(div().flex_1().min_w_0().truncate().child(h.name.clone()))
                .when(h.public, |d| {
                    d.child(
                        div()
                            .id(SharedString::from(format!("src-hopper-pub-{}", h.id)))
                            .flex_none()
                            .child(icon(super::hoppers::ICON_PUBLIC))
                            .tooltip(|_, cx| {
                                cx.new(|_| {
                                    super::Tip("Public: it has a page on your blyg".to_string())
                                })
                                .into()
                            }),
                    )
                })
                .child(count(h.count as usize))
                .on_click(cx.listener(move |this, _, window, cx| {
                    window.focus(&this.reading.focus, cx);
                    this.set_pane(Pane::Sources, cx);
                    this.select_source(Source::Hopper(id1.clone()), cx);
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.open_source_menu(
                            MenuTarget::Hopper(id2.clone()),
                            e.position,
                            false,
                            cx,
                        )
                    }),
                )
                .into_any_element()
            }
            Entry::Folder {
                folder,
                unread,
                expanded,
                ..
            } => {
                let (id1, id2, id3, id4) = (
                    folder.id.clone(),
                    folder.id.clone(),
                    folder.id.clone(),
                    folder.id.clone(),
                );
                let id5 = folder.id.clone();
                let drag = DraggedFolder {
                    id: folder.id.clone(),
                    name: folder.name.clone(),
                };
                let index = folder.position as usize;
                let hl = p.accent.opacity(0.22);
                let id6 = folder.id.clone();
                row(
                    crate::a11y::keyed("sources.folder", &folder.id),
                    folder.name.clone().into(),
                    1,
                    Some(expanded),
                )
                // --- a11y --- its state in words too, and the press that
                // changes it (HIG 01:A3).
                .aria_description(if expanded { "expanded" } else { "collapsed" })
                .map(|d| {
                    use gpui_kit::accesskit::Action;
                    let action = if expanded {
                        Action::Collapse
                    } else {
                        Action::Expand
                    };
                    let id = id6;
                    super::on_ax(d, action, cx, move |this, _, cx| {
                        if !this.reading.collapsed.remove(&id) {
                            this.reading.collapsed.insert(id.clone());
                        }
                        cx.notify();
                    })
                })
                .child(
                    // --- a11y --- the folder's triangle: a disclosure,
                    // with a 20-point target (HIG 01:A3, A13).
                    crate::a11y::disclosure(
                        crate::a11y::keyed("sources.disclose", &folder.id),
                        folder.name.clone(),
                        expanded,
                    )
                    .debug_selector({
                        let id = folder.id.clone();
                        move || format!("src-disclose-{id}")
                    })
                    .child(crate::app::toolbar::chevron(expanded, 10., on_row.muted))
                    // Padded, not blocking: the row keeps its right-click,
                    // drag, drops and hover over the padding.
                    .pad_hit_target(10., 16.)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        if !this.reading.collapsed.remove(&id4) {
                            this.reading.collapsed.insert(id4.clone());
                        }
                        cx.notify();
                    })),
                )
                .child(icon(ICON_FOLDER))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(folder.name.clone()),
                )
                .child(count(unread))
                .on_click(cx.listener(move |this, _, window, cx| {
                    window.focus(&this.reading.focus, cx);
                    this.set_pane(Pane::Sources, cx);
                    this.select_source(Source::Folder(id1.clone()), cx);
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.open_source_menu(
                            MenuTarget::Folder(id2.clone()),
                            e.position,
                            false,
                            cx,
                        )
                    }),
                )
                .on_drag(drag, |d, _, _, cx| {
                    let name = d.name.clone();
                    cx.new(|_| DragChip(name))
                })
                .drag_over::<DraggedSub>(move |s, _, _, _| s.bg(hl))
                .drag_over::<DraggedFolder>(move |s, _, _, _| s.border_t_2().border_color(p.accent))
                .on_drop(cx.listener(move |this, d: &DraggedSub, _, cx| {
                    this.file_subscription(&d.id, Some(&id3), cx)
                }))
                .on_drop(cx.listener(move |this, d: &DraggedFolder, _, cx| {
                    if d.id != id5 {
                        this.reorder_folder(&d.id, index, cx)
                    }
                }))
                .into_any_element()
            }
            Entry::Sub { sub, filed, unread } => {
                let (id1, id2) = (sub.id.clone(), sub.id.clone());
                let name = sources_vm::sub_name(&sub);
                let drag = DraggedSub {
                    id: sub.id.clone(),
                    name: name.clone(),
                };
                // Dropping another subscription here files it beside this one.
                let here = self.reading.filed.get(&sub.id).cloned();
                let hl = p.accent.opacity(0.22);
                row(
                    crate::a11y::keyed("sources.sub", &sub.id),
                    name.clone().into(),
                    if filed { 2 } else { 1 },
                    None,
                )
                .when(unread, |d| d.aria_description("new"))
                .when(filed, |d| d.pl(px(26.)))
                .child(self.source_avatar(&sub))
                .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                .when(unread, |d| {
                    d.child(div().flex_none().child(self.unread_marker(&p)))
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    window.focus(&this.reading.focus, cx);
                    this.set_pane(Pane::Sources, cx);
                    this.select_source(Source::Sub(id1.clone()), cx);
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.open_source_menu(MenuTarget::Sub(id2.clone()), e.position, false, cx)
                    }),
                )
                .on_drag(drag, |d, _, _, cx| {
                    let name = d.name.clone();
                    cx.new(|_| DragChip(name))
                })
                .drag_over::<DraggedSub>(move |s, _, _, _| s.bg(hl))
                .on_drop(cx.listener(move |this, d: &DraggedSub, _, cx| {
                    this.file_subscription(&d.id, here.as_deref(), cx)
                }))
                .into_any_element()
            }
        }
    }

    /// A subscription's avatar when its profile's image is already cached,
    /// else a letter badge.
    fn source_avatar(&self, sub: &blyg_core::Subscription) -> AnyElement {
        let circle = div()
            .debug_selector(|| "src-avatar".into())
            .size(len(16.))
            .flex_none()
            .capsule()
            .overflow_hidden();
        let cached = self
            .reading
            .avatars
            .iter()
            .find(|(o, _)| blyg_core::profile::same_origin(o, &sub.origin))
            .and_then(|(_, url)| crate::images::cached(url));
        if let Some(path) = cached {
            return circle
                .child(
                    img(ImageSource::Resource(Resource::Path(path.into())))
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                )
                .into_any_element();
        }
        // --- themes --- a letter disc in the sidebar's own ink.
        let p = self.palette.on_side();
        circle
            .bg(crate::theme::mix(p.bg, p.ink, 0.08))
            .border_1()
            .border_color(p.muted.opacity(0.5))
            .flex()
            .items_center()
            .justify_center()
            .ui_text(TextSize::Caption)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.muted)
            .child(sources_vm::letter(&sub.title, &sub.origin))
            .into_any_element()
    }

    /// --- a11y --- What the open menu is called: what it acts on.
    fn menu_name(&self) -> &'static str {
        match self.reading.src_menu.as_ref().map(|m| &m.target) {
            Some(MenuTarget::Folder(_)) => "Folder actions",
            Some(MenuTarget::Sub(_)) => "Subscription actions",
            Some(MenuTarget::Hopper(_)) => "Hopper actions",
            Some(MenuTarget::Posts(_)) => "Post actions",
            Some(MenuTarget::PostMore | MenuTarget::StreamMore(_)) => "More for this post",
            Some(MenuTarget::Pane) | None => "Sources actions",
        }
    }

    /// The context menu, when one is open (drawn above everything).
    pub(crate) fn render_source_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let m = self.reading.src_menu.as_ref()?;
        let p = self.palette.on_page();
        let items = self
            .menu_items()
            .into_iter()
            .enumerate()
            .map(|(i, (label, cmd, checked))| {
                let Some(cmd) = cmd else {
                    return crate::a11y::decorative()
                        .my(px(4.))
                        .h(px(1.))
                        .bg(p.line)
                        .into_any_element();
                };
                let key = menu_key(&cmd);
                // --- a11y --- a menu item, named by its label, checked
                // when it is (HIG 01:A4).
                crate::a11y::menu_item(
                    crate::a11y::keyed("sources.menu-item", &label),
                    label.clone(),
                )
                .when(checked, |d| {
                    d.aria_toggled(gpui_kit::accesskit::Toggled::True)
                })
                .when_some(key.clone(), |d, k| d.aria_keyshortcuts(k))
                .debug_selector(move || format!("src-menu-{i}"))
                .px(px(10.))
                .py(px(4.))
                .corner(self.theme.radii().button)
                .flex()
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                // A ground the row's own words read on: under a pointer that
                // hasn't moved since the menu opened, GPUI gives a row its
                // hover's ground and not its text colour.
                .hover(|s| s.bg(p.hover()))
                .child(
                    div()
                        .w(px(10.))
                        .flex_none()
                        .child(if checked { "✓" } else { "" }),
                )
                .child(div().flex_1().child(label))
                // The key that does the same, right-aligned, as a menu
                // bar shows it.
                .when_some(key, |d, key| {
                    d.child(
                        div()
                            .flex_none()
                            .pl(px(16.))
                            .ui_text(TextSize::Label)
                            .text_color(p.muted)
                            .child(key),
                    )
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.run_menu_cmd(cmd.clone(), window, cx)
                }))
                .into_any_element()
            });
        let menu = crate::a11y::menu("sources.menu", self.menu_name())
            .occlude()
            .min_w(px(170.))
            .p(px(4.))
            .corner(self.theme.radii().row)
            .border_1()
            .border_color(p.line)
            .bg(p.bg)
            .shadow(vec![BoxShadow {
                color: p.shadow,
                offset: point(px(0.), px(8.)),
                blur_radius: px(24.),
                spread_radius: px(-6.),
                inset: false,
            }])
            .font_family(self.prefs.ui().family)
            .ui_text(TextSize::CalloutLarge)
            .text_color(p.ink)
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.reading.src_menu = None;
                cx.notify();
            }))
            .children(items);
        Some(self.drop_menu(Some(m.at), menu).into_any_element())
    }
}

/// The key that does what a "⋯ More" item does, for the menu's key column:
/// the reading screen's own single keys (h, b, t, ⇧C) and the Post menu's
/// bound keys, spelled for this platform. `None` for an item with no key.
pub(crate) fn menu_key(cmd: &MenuCmd) -> Option<String> {
    let id = match cmd {
        MenuCmd::PostAction(id) | MenuCmd::StreamAction(_, id) => *id,
        MenuCmd::AddToTrail | MenuCmd::StreamTrail(_) => return Some("t".into()),
        _ => return None,
    };
    let bound = |action: &str| crate::keymap::action_glyphs(action);
    match id {
        "Reply" => bound("ReplyToPost"),
        "Quote" => bound("QuotePost"),
        "Link post" => bound("LinkToPost"),
        "Shelf" => bound("ToggleShelf"),
        "Hopper" => Some("h".into()),
        "Catch up" => Some(crate::keymap::glyphs("shift-c")),
        super::background::PLACE => Some("b".into()),
        _ => None,
    }
}

/// --- subscription names --- The menu item that hands a renamed
/// subscription's name back to its source.
fn own_name_label(kind: Option<blyg_core::SubscriptionKind>) -> &'static str {
    match kind {
        Some(blyg_core::SubscriptionKind::Rss) => "Use the Feed's Own Name",
        _ => "Use the Blyg's Own Name",
    }
}
