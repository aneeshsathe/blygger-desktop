//! --- parity WP10 --- File › Download Backup…: the studio's backup
//! (blygger-studio v0.83.0, other repo: blygger-studio:
//! `src/ui/more.tsx:179-191`) is served to the owner's browser session
//! only (`src/spa.ts:272-276`), so the desktop opens it in the browser and
//! says so, and what a signed-out browser will show.

use gpui_kit::TestAppContext;

use super::backup::{BACKUP_HOW, DownloadBackup, backup_url};
use crate::app::trails_tests::setup;
use crate::fake::ORIGIN;
use crate::hig_menu_structure_tests::{actions, tree};
use crate::menu_bar::{self, MenuState};
use crate::platform_text::Platform;
use crate::test_wait::settle_drawn as settle;

/// File › Download Backup…, after Export Subscriptions as OPML…, on both
/// platforms.
#[test]
fn file_has_download_backup_after_the_opml_export() {
    for p in [Platform::Mac, Platform::Windows] {
        let bar = actions(&tree(menu_bar::bar(p, &MenuState::default())));
        let at = |action: &str| bar.iter().position(|(_, a)| a == action);
        let item = at("DownloadBackup").unwrap_or_else(|| panic!("{p:?}: no Download Backup…"));
        assert_eq!(bar[item].0, "File › Download Backup…");
        assert_eq!(at("ExportOpml").map(|i| i + 1), Some(item), "{p:?}");
    }
}

/// The studio's backup, under the blyg's address and its mount.
#[test]
fn the_backup_is_the_studios_under_the_blygs_address() {
    assert_eq!(
        backup_url("https://blyg.example.com"),
        "https://blyg.example.com/studio/backup"
    );
    assert_eq!(
        backup_url("https://blyg.example.com/notes/"),
        "https://blyg.example.com/notes/studio/backup"
    );
}

/// The item opens the backup in the browser, and the message says it opens
/// there, where the owner is signed in, and what a signed-out one shows.
#[gpui_kit::test]
fn download_backup_opens_it_in_the_browser_and_says_so(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    cx.dispatch_action(DownloadBackup);
    settle(cx);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some(format!("{ORIGIN}/studio/backup").as_str())
    );
    let (text, sub) = view.read_with(cx, |v, _| {
        let t = v.toast.as_ref().expect("a message");
        (t.text.to_string(), t.sub.as_ref().map(|s| s.to_string()))
    });
    assert_eq!(text, "Opening your blyg's backup in your browser");
    let sub = sub.unwrap_or_default();
    assert!(
        sub.contains("in your browser, where you're signed in"),
        "{sub}"
    );
    assert!(sub.contains("Sign in to download a backup."), "{sub}");
    assert!(sub.starts_with(&crate::keymap::hint(BACKUP_HOW)), "{sub}");
    // I13: the studio's beta note (`more.tsx:186-190`): a large blyg's
    // backup may fail, and the deployment's own script makes it instead.
    assert!(
        sub.contains("Beta: it may not work on a large blyg"),
        "{sub}"
    );
    assert!(
        sub.contains(&format!("npm run backup -- --base {ORIGIN}")),
        "{sub}"
    );
}
