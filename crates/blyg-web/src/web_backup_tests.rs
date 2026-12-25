//! --- parity WP10 --- The hub's "Download backup" row: the studio's
//! "download backup" (blygger-studio v0.83.0, other repo: blygger-studio:
//! `src/ui/more.tsx:179-191`), a plain download of `{mount}/studio/backup`.
//! The route takes the owner's browser session only (`src/spa.ts:272-276`),
//! which the web app runs on, so the link must stay on the page's own
//! origin and under its mount.

use crate::api::backup_url;

const HUB: &str = include_str!("../www/hub.js");

/// Built from the mount, as a path: same origin, never another host.
#[test]
fn the_backup_is_a_same_origin_path_under_the_mount() {
    assert_eq!(backup_url("/burrow/").as_deref(), Some("/studio/backup"));
    assert_eq!(
        backup_url("/notes/burrow/").as_deref(),
        Some("/notes/studio/backup")
    );
    for page in ["/burrow/", "/notes/burrow/", "/a/b/burrow/index.html"] {
        let url = backup_url(page).expect("a mount");
        assert!(url.starts_with('/') && !url.starts_with("//"), "{url}");
        assert!(!url.contains(':'), "no scheme or host: {url}");
    }
    // A page whose mount would leave the origin has no link at all.
    assert_eq!(backup_url("//evil.example/burrow/"), None);
    assert_eq!(backup_url("/../burrow/"), None);
}

/// The hub draws it, live only, in the studio's words, as a link (a plain
/// download) built from `net.js`'s `MOUNT` and nothing else.
#[test]
fn the_hub_links_the_backup_from_the_mount() {
    assert!(
        HUB.contains("import { MOUNT } from './net.js';"),
        "hub.js reads the mount"
    );
    let row = HUB
        .lines()
        .find(|l| l.contains("href=") && l.contains("studio/backup"))
        .expect("hub.js has a backup row");
    assert!(
        row.contains("href=\"${esc(`${MOUNT}/studio/backup`)}\""),
        "the href is the mount and the route only: {row}"
    );
    assert!(row.contains(" download"), "a plain download: {row}");
    assert!(HUB.contains("<b>Download backup</b>"), "the studio's words");
    assert!(
        HUB.contains("every post, version, setting and file, as one .tar"),
        "the studio's line under it"
    );
    assert!(
        HUB.contains("live && MOUNT !== null ? backupRow()"),
        "live, with a mount, only"
    );
}
