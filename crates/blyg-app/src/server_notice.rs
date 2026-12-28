//! What Burrow tells you about your blyg's server.
//!
//! The "your blyg needs updating" notice: Burrow needs blygger-studio
//! `blyg_core::api::MIN_STUDIO` or later, whose private API
//! contract is 5.x. On an older blyg nothing is pushed or pulled; what's on
//! this Mac stays, and syncs once the studio is updated. A toast when sync
//! first notices (and on connecting to such a blyg), then a status-bar
//! notice for as long as it stays true. The About window says the same.
//!
//! The held-labels sheet (`HELD_*`) dates from the 0.47 floor, when only
//! posts with labelled links waited. It still shows for such a post while
//! the blyg is outdated, though now everything waits.
//!
//! A blyg on a studio newer than this Burrow knows (`NEWER_TOAST`) gets a
//! toast once a session: sync goes on, but removes nothing on this Mac
//! until Burrow is updated (`blyg_core::api::Contract::Newer`).
//!
//! There used to be a second notice here, a sheet listing what a studio
//! older than 0.40 limits. The 0.47 floor made it unreachable: every blyg
//! old enough to see it already gets this one, and nothing is sent to it.
//!
//! A child module of `app` (like the update notice) so it can use
//! `MainView`'s toast.

use crate::a11y::GrowHit as _;
use gpui_kit::*;

use super::MainView;
use crate::platform_text::{Text, ui_text_per_platform};

/// Where the notice's link goes: the server requirements, which link on to
/// upstream's upgrade guide.
pub const SERVER_HELP_URL: &str = "https://aneeshsathe.github.io/blygger-desktop/server.html";

/// The toast, once per session (and on connecting to an older blyg).
pub const OUTDATED_TOAST: &str = "Your blyg needs updating";
pub const OUTDATED_TOAST_SUB: &str = concat!(
    "Nothing syncs until it's on blygger-studio ",
    blyg_core::min_studio!(),
    " or later. Your posts stay on this Mac."
);

/// The status bar's text while the server is outdated, and its link.
pub const OUTDATED_NOTICE: &str = concat!(
    "Your blyg needs updating · nothing syncs until it's on studio ",
    blyg_core::min_studio!()
);
pub const OUTDATED_LINK: &str = "Update your blyg";

/// The About window's line, under the connection.
pub const OUTDATED_ABOUT: &str = concat!(
    "Nothing syncs until it's on blygger-studio ",
    blyg_core::min_studio!(),
    " or later. Your posts stay on this Mac and sync once it's updated."
);

/// The publish sheet on a post held for its labelled links.
pub const HELD_SHEET: &str = concat!(
    "This post has labelled links, and your blyg needs updating to studio ",
    blyg_core::min_studio!(),
    " before anything syncs."
);
pub const HELD_FIX: &str = "write them as [[id]] and publish";

/// The list row's tooltip on a post that waits for them.
pub const HELD_TIP: &str = concat!("Waiting: your blyg needs studio ", blyg_core::min_studio!());

/// The toast when the blyg runs a studio newer than this Burrow knows
/// (`CoreEvent::ServerNewer`): sync goes on, and removes nothing here.
pub const NEWER_TOAST: &str = "Your blyg runs a newer studio";

/// [`NEWER_TOAST`]'s line: what Burrow does, and where a newer Burrow
/// comes from (Windows has no updater, `update::disabled_reason`). No
/// contract number: the user can't act on it (user testing, 0.28).
const NEWER_TOAST_SUB: Text = ui_text_per_platform(
    "Your blyg's studio is newer than this Burrow. Burrow keeps syncing what it can, and \
     removes nothing on this Mac. To get the newest Burrow: Check for Updates… in the \
     Burrow menu.",
    "Your blyg's studio is newer than this Burrow. Burrow keeps syncing what it can, and \
     removes nothing on this Mac. To get the newest Burrow, download it from the Releases \
     page on GitHub.",
);

/// [`NEWER_TOAST`]'s line, as this platform says it.
pub fn newer_toast_sub() -> &'static str {
    NEWER_TOAST_SUB.get()
}

/// --- private items --- The toast when the blyg leaves text generated here
/// undisclosed (`CoreEvent::ProvenanceUnavailable`): it takes no provenance
/// from a client (contract 7.0.0) and, as a save's answer showed, doesn't
/// read the sources an `impyrt` scope names (a studio before 0.83). Not
/// said for the refusal alone: every contract 7 blyg discloses the `impyrt`
/// form Burrow writes, with its model, and from 0.83 with its sources.
pub const NO_DISCLOSURE_TOAST: &str = "This blyg doesn't record the sources of generated text";

/// [`NO_DISCLOSURE_TOAST`]'s line. Said while the author is still writing,
/// not at publish time: a mark that only surfaces on publish lets someone
/// write a whole post believing it is disclosed. It says which text loses
/// what (text drawn from other posts or pages loses its model and its
/// sources, so the post credits none of the blygs the text read and no
/// `source` mention reaches them; text from its instruction alone keeps
/// its model) and what to do instead (generate on the blyg, where the
/// studio records it, or update its studio). No contract number: the
/// author can't act on one. And no word from the TK grammar: it said "a
/// blyg a scope drew on", which asked a writer mid-draft to know that a
/// gap's instruction is called a scope (user testing, 0.29.2).
pub const NO_DISCLOSURE_TOAST_SUB: &str = "Text generated here from other posts or pages will publish with no model and \
     no sources, so the blygs it read get no credit and no mention; text generated from its \
     instruction alone is disclosed with its model. Generate on the blyg instead, where its \
     studio records the disclosure, or update its studio.";

/// --- private items --- The toast when this sign-in can't see the blyg's
/// private posts (`CoreEvent::PrivateItemsHidden`; studio 0.73 moved them
/// behind a permission of their own). Sync goes on, and Burrow stops
/// removing anything on a list's word, because a hidden post reads exactly
/// like a deleted one.
pub const PRIVATE_HIDDEN_TOAST: &str = "This sign-in can't see your private posts";

/// [`PRIVATE_HIDDEN_TOAST`]'s line. It names the one thing that helps —
/// being given the permission — for both ways in, a browser sign-in and a
/// token. Deliberately not "until Burrow is updated", which is what the
/// newer-studio notice says and what Saved used to say here by mistake: a
/// newer Burrow changes nothing about a permission this blyg never gave.
/// No scope names and no contract numbers, as with the notices above: the
/// permission is named with `blyg_core::private_permission!()`, the one
/// word the refusal and the Client access page also use.
pub const PRIVATE_HIDDEN_TOAST_SUB: &str = concat!(
    "Your blyg keeps private posts behind a permission this sign-in wasn't given, so Burrow \
     leaves your lists alone rather than read a hidden post as a deleted one. To give it: \
     Connect… in the Burrow menu, allowing every permission — or, for a token, a new one in \
     Blyg › Client Access… with the ",
    blyg_core::private_permission!(),
    " permission."
);

impl MainView {
    /// Sync found a blyg on a newer studio: said once a session, and kept
    /// up until clicked.
    pub(super) fn server_newer(&mut self, contract: &str, cx: &mut Context<Self>) {
        eprintln!("blygger: the blyg serves contract {contract}, newer than this Burrow knows");
        let sub = Some(newer_toast_sub().into());
        self.show_toast_with(NEWER_TOAST, sub, true, crate::a11y::Priority::Polite, cx);
    }

    /// --- private items --- The blyg takes no AI provenance from Burrow and
    /// didn't read the sources a save named: generated text drawn from
    /// other posts publishes undisclosed there. Said once per local
    /// database, and kept up until clicked — publishing undisclosed
    /// generated text is a decision-#37 failure, so it is not a notice to
    /// let scroll past.
    pub(super) fn provenance_unavailable(&mut self, cx: &mut Context<Self>) {
        self.show_toast_with(
            NO_DISCLOSURE_TOAST,
            Some(NO_DISCLOSURE_TOAST_SUB.into()),
            true,
            crate::a11y::Priority::Polite,
            cx,
        );
    }

    /// --- private items --- This sign-in hasn't got the permission the
    /// blyg keeps private posts behind. Said once a session, and kept up
    /// until clicked: until it is given, every list Burrow holds stops
    /// converging with the blyg's, which is worth more than a glance.
    pub(super) fn private_items_hidden(&mut self, cx: &mut Context<Self>) {
        self.show_toast_with(
            PRIVATE_HIDDEN_TOAST,
            Some(PRIVATE_HIDDEN_TOAST_SUB.into()),
            true,
            crate::a11y::Priority::Polite,
            cx,
        );
    }

    /// Sync just found an outdated server (or a connect did).
    pub(super) fn server_outdated(&mut self, cx: &mut Context<Self>) {
        self.show_toast(
            OUTDATED_TOAST,
            Some(crate::keymap::hint(OUTDATED_TOAST_SUB).into()),
            cx,
        );
    }

    /// "Your blyg needs updating · posts with labelled links wait … ·
    /// Update your blyg", while true.
    pub(super) fn render_server_notice(&self) -> Option<AnyElement> {
        if !self.backend.server_outdated() {
            return self.render_studio_update_notice(); // --- site ---
        }
        // --- themes --- on the status bar's own ground, warning-coloured.
        let warn = self.palette.on_status_text(self.palette.warn);
        let link = self.palette.on_status_text(self.palette.accent);
        Some(
            div()
                .id("server-notice")
                .debug_selector(|| "server-notice".into())
                .flex()
                .items_center()
                .gap(px(6.))
                .min_w_0()
                .hit_tall(18.5) // it clips its link
                .overflow_hidden()
                .child(
                    div()
                        .truncate()
                        .text_color(warn)
                        .child(crate::keymap::hint(OUTDATED_NOTICE)),
                )
                .child("·")
                .child(
                    crate::a11y::link("status.server-help", OUTDATED_LINK)
                        .cursor_pointer()
                        .hit_tall(18.5)
                        .text_color(link)
                        .hover(|s| s.underline())
                        .child(OUTDATED_LINK)
                        .on_click(|_, _, cx| cx.open_url(SERVER_HELP_URL)),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
#[path = "newer_notice_tests.rs"]
mod newer_tests;

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    /// `"0.49.12 or later"` → `([0, 49, 12], 7)`: the version and its
    /// length; `None` unless it starts with `N.N`.
    fn version(s: &str) -> Option<(Vec<u64>, usize)> {
        let end = s
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(s.len());
        let digits = s[..end].trim_end_matches('.');
        let v: Vec<u64> = digits
            .split('.')
            .map(|p| p.parse().ok())
            .collect::<Option<_>>()?;
        (v.len() >= 2).then_some((v, digits.len()))
    }

    /// Every "studio X or later" / "studio X and later" / "studio X+" /
    /// "older than X" in `text` whose X is below `floor`.
    fn stale_floors(text: &str, floor: &[u64]) -> Vec<String> {
        let mut out = Vec::new();
        for (needle, needs_after) in [("studio ", true), ("older than ", false)] {
            let mut from = 0;
            while let Some(i) = text[from..].find(needle) {
                let at = from + i + needle.len();
                from = at;
                let rest = text[at..].trim_start_matches('v');
                let Some((v, len)) = version(rest) else {
                    continue;
                };
                let after = &rest[len..];
                let states_floor = !needs_after
                    || after.starts_with(" or later")
                    || after.starts_with(" and later")
                    || after.starts_with('+');
                if states_floor && v.as_slice() < floor {
                    out.push(format!("{needle}{}", &rest[..len]));
                }
            }
        }
        out
    }

    fn walk(dir: &Path, ext: &str, files: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, ext, files);
            } else if p.extension().is_some_and(|x| x == ext) {
                files.push(p);
            }
        }
    }

    #[test]
    fn the_floor_messages_use_min_studio() {
        let min = blyg_core::api::MIN_STUDIO;
        assert_eq!(min, blyg_core::min_studio!());
        for s in [
            super::OUTDATED_TOAST_SUB,
            super::OUTDATED_NOTICE,
            super::OUTDATED_ABOUT,
            super::HELD_SHEET,
            super::HELD_TIP,
            crate::app::CONNECT_INTRO,
            crate::app::onboarding::SETUP_CONNECT,
        ] {
            assert!(s.contains(min), "{s:?} doesn't say {min}");
        }
    }

    /// No UI string, and no current statement in the site docs, names a
    /// server floor older than `MIN_STUDIO` ("Needs blygger-studio 0.28 or
    /// later" outlived three floor raises). Comments are history and are
    /// skipped, as is the release notes page.
    #[test]
    fn no_text_states_an_older_floor() {
        let (floor, _) = version(blyg_core::api::MIN_STUDIO).unwrap();
        assert_eq!(
            stale_floors("Needs blygger-studio 0.28 or later.", &floor),
            ["studio 0.28"]
        );
        assert_eq!(
            stale_floors("(its studio is older than 0.40)", &floor),
            ["older than 0.40"]
        );
        assert!(stale_floors("studio 0.56 or later; studio 0.39's", &floor).is_empty());

        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut bad = Vec::new();
        let mut rs = Vec::new();
        walk(&root.join("src"), "rs", &mut rs);
        // This file's own strings are `concat!`ed from MIN_STUDIO (checked
        // above), and its tests hold stale examples on purpose.
        for f in rs.into_iter().filter(|f| !f.ends_with("server_notice.rs")) {
            let text = std::fs::read_to_string(&f).unwrap();
            for (n, line) in text.lines().enumerate() {
                if line.trim_start().starts_with("//") {
                    continue;
                }
                for hit in stale_floors(line, &floor) {
                    bad.push(format!("{}:{}: {hit}", f.display(), n + 1));
                }
            }
        }
        let mut md = Vec::new();
        walk(&root.join("../../site/src"), "md", &mut md);
        for f in md {
            if f.file_name().is_some_and(|n| n == "releases.md") {
                continue;
            }
            let text = std::fs::read_to_string(&f).unwrap().replace('\n', " ");
            for hit in stale_floors(&text, &floor) {
                bad.push(format!("{}: {hit}", f.display()));
            }
        }
        assert!(bad.is_empty(), "stale server floors:\n{}", bad.join("\n"));
    }
}
