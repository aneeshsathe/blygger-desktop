//! --- parity WP10 --- File › Download Backup…: the studio's "download
//! backup" (blygger-studio v0.83.0, other repo: blygger-studio:
//! `src/ui/more.tsx:179-191`), every post, version, setting and file as one
//! .tar.
//!
//! The studio serves it at `{blyg}/studio/backup` to the owner's browser
//! session only, never a token (`src/spa.ts:272-276`), since it carries
//! every draft, contact and signal. Burrow signs in with a token, so it
//! can't fetch it: the item opens that address in the system browser, where
//! the owner is signed in to the studio, and the browser downloads it.
//! Signed out there, the studio answers "Sign in to download a backup.",
//! and the message says so before it happens.

use super::*;

gpui_kit::actions!(
    blygger,
    [
        /// File › Download Backup…
        DownloadBackup
    ]
);

/// Where the studio serves the backup, under the blyg's address (its mount
/// included), as `…/studio/login` is.
pub(crate) fn backup_url(base: &str) -> String {
    format!("{}/studio/backup", base.trim_end_matches('/'))
}

/// What the message under "Opening…" says: where it opens, and what a
/// signed-out browser shows.
pub(crate) const BACKUP_HOW: &str = "Opens your blyg's backup in your browser, where you're \
     signed in to your studio. Not signed in there? Your blyg says \u{201c}Sign in to download a \
     backup.\u{201d}: sign in, then choose File › Download Backup… again.";

/// The studio's beta note (`more.tsx:186-190`, other repo:
/// blygger-studio), for the blyg at `base`: a large blyg's backup may
/// fail, and the deployment's own script makes the same archive.
pub(crate) fn backup_beta(base: &str) -> String {
    format!(
        "Beta: it may not work on a large blyg, because of read limits. From your \
         deployment's checkout, npm run backup -- --base {} makes the same archive \
         one file at a time.",
        base.trim_end_matches('/')
    )
}

impl MainView {
    /// Hook (`menu_actions`): this file's action.
    pub(super) fn backup_actions(&self, d: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        d.on_action(cx.listener(|this, _: &DownloadBackup, _, cx| this.download_backup(cx)))
    }

    /// File › Download Backup…: open the studio's backup in the browser.
    pub(crate) fn download_backup(&mut self, cx: &mut Context<Self>) {
        let Some(base) = self.backend.base_url() else {
            return self.show_toast(
                "Not connected to a blyg",
                Some("Connect one first: Blyg › Connect…".into()),
                cx,
            );
        };
        cx.open_url(&backup_url(&base));
        self.show_toast_with(
            "Opening your blyg's backup in your browser",
            Some(format!("{} {}", crate::keymap::hint(BACKUP_HOW), backup_beta(&base)).into()),
            true,
            crate::a11y::Priority::Polite,
            cx,
        );
    }
}
