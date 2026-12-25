//! Small bits of app state that aren't configuration (things the app
//! remembers, not things the user sets): `state.json` in the data dir.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const STATE_FILE: &str = "state.json";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    /// The app has been launched (and shown its first-run flow) before.
    pub launched_before: bool,
    /// The "Sign in with ChatGPT is unofficial" notice has been shown.
    pub chatgpt_notice_shown: bool,
    /// The first-run onboarding was finished or skipped (Settings › Help
    /// can show it again).
    pub onboarded: bool,
    /// The app version last launched, once onboarded: a newer one opens the
    /// tutorial on what changed (`onboarding::whats_new`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seen_version: Option<String>,
    /// The main window's last view mode (`write`, `split`, `studio`,
    /// `focus`): the full editor's ⌘1/⌘2/⌘3/⌘E, remembered per viewer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// When an update check last found nothing newer (Unix seconds), so a
    /// relaunch doesn't ask GitHub again within a day (`auto-update`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_update_check: Option<u64>,
    /// --- browser --- Hosts where the browser pane's shield is off
    /// (content blocking skipped), sorted.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub browser_unblocked_hosts: Vec<String>,
    /// The reading screen's last mode (`stream` or `reader`, ⌥⌘1 / ⌥⌘2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reading_mode: Option<String>,
    // --- reader folders ---
    /// The Reader's sources pane was hidden (⌥⌘S).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reader_sources_hidden: bool,
    /// The sources pane's width in points, when the user dragged it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reader_sources_width: Option<u32>,
    /// --- notes --- The scratch note the notes drawer writes to (a local id).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes_note: Option<String>,
    /// --- notes --- The notes pane was open when the app last closed (it
    /// opens again on the next launch).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub notes_open: bool,
    /// --- notes --- The notes pane's width in points, when the user
    /// dragged its edge.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes_width: Option<u32>,
    /// --- extensions --- The notes drawer's chosen markdown-notes vault
    /// (a library id: `notes`, `notes.<label>`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes_vault: Option<String>,
    /// --- reading compose --- What's typed in the reading screen's compose
    /// box and not yet posted or saved (kept across views and restarts).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compose_draft: Option<String>,
    /// --- nearby --- The Nearby thoughts rail was hidden (⌥⌘U), up to
    /// 0.19: no longer read (the rail is a drawer, closed until opened).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub nearby_hidden: bool,
    /// --- side --- The Nearby thoughts drawer was open when the app last
    /// closed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub nearby_open: bool,
    /// --- side --- The Nearby drawer's width in points, when dragged.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nearby_width: Option<u32>,
    /// --- side --- The editor's share of the editor | preview row, in
    /// thousandths, when the divider was dragged.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview_left: Option<u32>,
    /// --- list width --- The posts list's width in points, when its
    /// divider was dragged (none: a share of the window).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list_width: Option<u32>,
    /// --- blyg switcher --- What each signed-in blyg looked like when it
    /// was last active (its name and avatar), by host, so the switcher can
    /// show blygs whose database isn't open.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub blyg_cards: std::collections::BTreeMap<String, BlygCard>,
    // --- flow ---
    /// The command palette's (⌃⌘P) last commands, newest first (ids such
    /// as `action:Publish`, `theme:cutaway`), shown when its field is empty.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub palette_recent: Vec<String>,
    /// Serendipity: the posts ⌘N's empty editor has shown, with when (Unix
    /// seconds), so one isn't shown again within a month.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub serendipity_seen: std::collections::BTreeMap<String, u64>,
    // --- end flow ---
    // --- tangles ---
    /// --- tray --- Posts picked up to quote and not placed yet, per blyg
    /// (by host), in the order they were picked up.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub quote_tray: std::collections::BTreeMap<String, Vec<TrayEntry>>,
    /// --- split --- The left post's share of the editor column in split
    /// view, in thousandths, when the user dragged the divider.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub split_left: Option<u32>,
    /// --- reader view --- Subscriptions whose posts always (`true`) or
    /// never (`false`) open on the author's site, whatever
    /// `open-posts-on-site` says, by subscription id.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub author_site_subs: std::collections::BTreeMap<crate::model::SubId, bool>,
    /// --- tours --- The feature tours walked to their end card (tour ids,
    /// `onboarding::steps::TOURS`): the chooser ticks them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tours_done: Vec<String>,
    /// --- format --- Windows: the "Bold is Alt+B; Ctrl+B opens the Shelf"
    /// hint was shown (once, the first Ctrl+B while writing).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bold_key_hint_shown: bool,
    /// --- auto cross-post --- Per post, the cross-post macros to start when
    /// it's published (`<extension>/<macro>`), by `"<blyg host> <local id>"`.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub auto_cross_post: std::collections::BTreeMap<String, Vec<String>>,
    /// --- picker sort --- The `[[` picker's order, newest or oldest first,
    /// as last chosen (unset: newest).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pick_sort: Option<crate::pick::PickSort>,
    /// --- window frame --- The main window's frame when it last moved or
    /// resized, or when the app quit: the next launch opens it there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_frame: Option<WindowFrame>,
    /// --- restore --- Where the main window was when the app last quit
    /// (or its window closed): the screen, the open post, the lists'
    /// scroll, and the reading source and post. The next launch reopens
    /// there (HIG *launching*).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    /// --- settings window --- How far down the Settings page was scrolled
    /// (points) when it was last closed: it reopens there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings_scroll: Option<f32>,
}

/// --- restore --- Where the main window was: what a relaunch reopens.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    /// The blyg it was on (its address, as the config names it): the post
    /// and the rows are that blyg's, so another blyg's launch skips them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blyg: Option<String>,
    /// The screen (`posts`, `reading`, `mentions`, `subscriptions`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen: Option<String>,
    /// The post open in the editor (a local id), if one was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub post: Option<String>,
    /// The row at the posts list's top (its index in the list's order).
    #[serde(skip_serializing_if = "is_zero")]
    pub posts_top: usize,
    /// The row at the reading list's top.
    #[serde(skip_serializing_if = "is_zero")]
    pub reading_top: usize,
    /// The reading screen's source, by its kept name (`smart:all`,
    /// `sub:<id>`, …; the app's `Source::kept_name`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reading_source: Option<String>,
    /// The reading post open in it: its subscription and remote id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reading_post: Option<ReadingPost>,
}

/// --- restore --- A reading post, as `Place` keeps it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReadingPost {
    pub sub: String,
    pub id: String,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// --- window frame --- Where the main window was: its frame in points as
/// GPUI measures it, which is per platform: on macOS from the top left of
/// the window's own display, on Windows in logical points of the virtual
/// desktop all monitors share. The restore frame when it was maximized or
/// full screen.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowFrame {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// The display it was on (the platform's stable display id), so the
    /// frame reopens there while that display is connected.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    /// It was maximized (Windows; GPUI never reports a zoomed macOS window
    /// as maximized): it reopens maximized, over this frame.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub maximized: bool,
}

/// --- tray --- A post waiting in the quote tray: what the picker writes
/// for it (`![[id | label]]`), its title, and where it's from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrayEntry {
    pub id: String,
    pub label: String,
    pub title: String,
    /// The reading row's subscription (`~own` for yours).
    pub subscription_id: crate::model::SubId,
}

/// --- blyg switcher --- A blyg as the switcher shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BlygCard {
    /// The author's name, or the site title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The avatar's absolute URL (drawn from the image cache when it's there).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
}

impl AppState {
    pub fn path(data_dir: &Path) -> PathBuf {
        data_dir.join(STATE_FILE)
    }

    /// Missing or unreadable → defaults (state is never worth a crash).
    pub fn load(data_dir: &Path) -> AppState {
        std::fs::read_to_string(Self::path(data_dir))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, data_dir: &Path) -> std::io::Result<()> {
        let s = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::config::edit::atomic_write(&Self::path(data_dir), &s)
    }

    /// Load, change, save.
    pub fn update(data_dir: &Path, f: impl FnOnce(&mut AppState)) -> std::io::Result<AppState> {
        let mut s = Self::load(data_dir);
        f(&mut s);
        s.save(data_dir)?;
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(AppState::load(dir.path()), AppState::default());
        AppState::update(dir.path(), |s| s.launched_before = true).unwrap();
        assert!(AppState::load(dir.path()).launched_before);
        // --- blyg switcher ---
        AppState::update(dir.path(), |s| {
            s.blyg_cards.insert(
                "notes.example.org".into(),
                BlygCard {
                    name: Some("Field notes".into()),
                    avatar: None,
                },
            );
        })
        .unwrap();
        let back = AppState::load(dir.path());
        assert_eq!(
            back.blyg_cards["notes.example.org"].name.as_deref(),
            Some("Field notes")
        );
        std::fs::write(AppState::path(dir.path()), "{not json").unwrap();
        assert_eq!(AppState::load(dir.path()), AppState::default());
    }

    /// Fields this version doesn't know (say, of a removed feature such as
    /// the chat tab or the terminal pane) don't lose the rest of the state.
    #[test]
    fn unknown_fields_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            AppState::path(dir.path()),
            r#"{"launched_before": true, "view": "split", "terminal_open": true,
                "terminal_height": 240, "chat_last_read": "2026-11-01T00:00:00Z"}"#,
        )
        .unwrap();
        let s = AppState::load(dir.path());
        assert!(s.launched_before);
        assert_eq!(s.view.as_deref(), Some("split"));
    }
}
