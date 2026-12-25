//! Burrow says what Blygger Studio v0.83.0 says (the parity audit's
//! nomenclature pass, WP1): where the studio names an act and Burrow named
//! the same act otherwise with no recorded reason, the label is the
//! studio's word in Burrow's case (title case in menus and buttons, the HIG
//! plan's Decisions). Only labels move: every action keeps its name
//! (`never_rename_tests.rs`), so a keybinding config that names one still
//! works.
//!
//! The recorded differences stay (`docs/SPEC.md` "Naming", "Plain
//! labels"): Reply for the studio's stub, Responses, Saved, the Burrow
//! name, "post" where the studio mixes "post" and "item", and ⌘K as Quote.
//!
//! Each row cites the studio's source as `file:line` under
//! `src/ui/` (other repo: blygger-studio, tag v0.83.0).

use crate::hig_menu_structure_tests::{actions, tree};
use crate::menu_bar::{self, MenuState};
use crate::platform_text::Platform;

/// (action, its menu path on both platforms, the studio's words).
const MENU: &[(&str, &str, &str)] = &[
    // reading.tsx:2219 `label="resync all feeds"`
    (
        "CheckFeeds",
        "Blyg › Feeds › Resync All Feeds",
        "resync all feeds",
    ),
    // authoring.tsx:2639 `label: 'add to hopper…'`; reading.tsx:615
    ("HopperPicker", "Post › Add to Hopper…", "add to hopper…"),
    // discard-offer.ts:10 `draft: 'discard draft'` (beside
    // `changes: 'discard changes'`, Burrow's Discard Changes…)
    ("DeleteDraft", "Post › Discard Draft…", "discard draft"),
    (
        "DiscardChanges",
        "Post › Discard Changes…",
        "discard changes",
    ),
    // authoring.tsx:2598 `label: 'public permalink ↗'`
    (
        "OpenPermalink",
        "Post › Open Public Permalink",
        "public permalink ↗",
    ),
    // reading.tsx:680 `label: 'copy url'`
    ("CopyLink", "Post › Copy URL", "copy url"),
    // reading.tsx:717 `label: 'add author to address book'`;
    // contacts.tsx:195 `title="Add author to address book"`
    (
        "AddAuthorToContacts",
        "Post › Add Author to Address Book…",
        "add author to address book",
    ),
    // settings.tsx:1203 `Address book` (the section's heading)
    ("ShowContacts", "Blyg › Address Book…", "Address book"),
    // more.tsx:201 `log out`: the studio forgets its sign-in on this
    // client, as Disconnect forgets the token here
    ("Disconnect", "Blyg › Log Out…", "log out"),
];

#[test]
fn menu_items_use_the_studios_words() {
    for p in [Platform::Mac, Platform::Windows] {
        let bar = actions(&tree(menu_bar::bar(p, &MenuState::default())));
        for (action, path, studio) in MENU {
            let found: Vec<&str> = bar
                .iter()
                .filter(|(_, a)| a == action)
                .map(|(path, _)| path.as_str())
                .collect();
            assert_eq!(
                found,
                vec![*path],
                "{p:?}: {action} should be at {path} (the studio says “{studio}”)"
            );
        }
    }
}

/// The Dock menu's feed item says what the bar's does.
#[test]
fn the_dock_says_resync() {
    let dock = tree(vec![gpui_kit::Menu {
        name: "Dock".into(),
        items: menu_bar::dock(Platform::Mac),
        disabled: false,
    }]);
    assert!(
        actions(&dock)
            .iter()
            .any(|(path, a)| a == "CheckFeeds" && path == "Dock › Resync All Feeds"),
        "{:?}",
        actions(&dock)
    );
}

/// Text outside the menus that names one of these acts: (source, the
/// studio's word as Burrow writes it, the word it replaced).
const TEXT: &[(&str, &str, &str, &str)] = &[
    // authorizations.tsx:28 `<h2>Authorizations</h2>`
    (
        "access.rs",
        include_str!("access.rs"),
        "\"Authorizations\"",
        "\"Apps and tokens\"",
    ),
    // authorizations.tsx:35 `Create a manual token`
    (
        "access.rs",
        include_str!("access.rs"),
        "\"Create a Manual Token…\"",
        "\"New token…\"",
    ),
    // authorizations.tsx:46 `'Revoke all client access?'`
    (
        "access.rs",
        include_str!("access.rs"),
        "\"Revoke all client access?\"",
        "\"Revoke every client's access?\"",
    ),
    // catalog.tsx:704 `(['inbound', 'outbound'] as const)`
    (
        "contacts/sent.rs",
        include_str!("contacts/sent.rs"),
        "\"Inbound\"",
        "\"Received\"",
    ),
    (
        "contacts/sent.rs",
        include_str!("contacts/sent.rs"),
        "\"Outbound\"",
        "\"Sent\"",
    ),
    // authoring.tsx:2958 `placeholder="what changed? (optional edit note)"`
    (
        "app/publish.rs",
        include_str!("app/publish.rs"),
        "Edit note (optional)",
        "Version note (optional)",
    ),
    // settings.tsx:1203 `Address book`
    (
        "contacts/mod.rs",
        include_str!("contacts/mod.rs"),
        "\"Address book\"",
        "(None, None) => \"Contacts\"",
    ),
    // contacts.tsx:195 `title="Add author to address book"`
    (
        "contacts/mod.rs",
        include_str!("contacts/mod.rs"),
        "\"Add author to address book\"",
        "\"Add author to contacts\"",
    ),
    // authoring.tsx:1731 `title: 'Discard this unpublished draft?'`
    (
        "discard.rs",
        include_str!("discard.rs"),
        "Discard this {",
        "Delete this {",
    ),
    // more.tsx:201 `log out`
    (
        "sheet/connect.rs",
        include_str!("sheet/connect.rs"),
        "Log out of {",
        "Disconnect from {",
    ),
    (
        "switcher.rs",
        include_str!("switcher.rs"),
        "\"Log Out…\"",
        "\"Sign out…\"",
    ),
];

#[test]
fn sheets_use_the_studios_words() {
    for (file, src, new, old) in TEXT {
        assert!(src.contains(new), "{file} should say {new}");
        assert!(!src.contains(old), "{file} still says {old}");
    }
}

// ---------------------------------------------------------------- 0.38 user test

/// The rest of the wording the 0.38 user test found: (source, what it
/// says now, what it said).
const MORE_TEXT: &[(&str, &str, &str, &str)] = &[
    // W2: authorizations.tsx:35 `Create a manual token`
    (
        "onboarding/steps.rs",
        include_str!("onboarding/steps.rs"),
        "Create a Manual Token…",
        "Make a token",
    ),
    (
        "sheet/connect.rs",
        include_str!("sheet/connect.rs"),
        "Create a Manual Token…",
        "Make a token",
    ),
    // W4: a draft is discarded (authoring.tsx:2407 `Draft discarded`).
    (
        "app/posts_index.rs",
        include_str!("app/posts_index.rs"),
        "Couldn't discard the {noun}",
        "Couldn't delete the {noun}",
    ),
    (
        "app/posts_index.rs",
        include_str!("app/posts_index.rs"),
        "Discard the {noun} again",
        "Delete the {noun} again",
    ),
    (
        "toolbar.rs",
        include_str!("toolbar.rs"),
        "a draft is discarded instead",
        "a draft is deleted instead",
    ),
    // W8: the address book's own name.
    (
        "contacts/mod.rs",
        include_str!("contacts/mod.rs"),
        "\"Search the address book\"",
        "\"Search by handle, name or address\"",
    ),
];

#[test]
fn the_rest_uses_the_studios_words() {
    for (file, src, new, old) in MORE_TEXT {
        assert!(src.contains(new), "{file} should say {new}");
        assert!(!src.contains(old), "{file} still says {old}");
    }
}

/// `text` with every run of whitespace one space, so a phrase broken over
/// lines is found.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// I15: the guide names the menus as they are now.
const DOCS: &[(&str, &str, &str)] = &[
    (
        "links-and-sharing.md",
        include_str!("../../../site/src/links-and-sharing.md"),
        "Post › Copy Link",
    ),
    (
        "keys.md",
        include_str!("../../../site/src/keys.md"),
        "Open on the Web",
    ),
    (
        "writing.md",
        include_str!("../../../site/src/writing.md"),
        "A draft has **Delete** in that place",
    ),
    (
        "getting-started.md",
        include_str!("../../../site/src/getting-started.md"),
        "Discard, Delete or Withdraw",
    ),
    // W3: the reading screen's chips.
    (
        "reading.md",
        include_str!("../../../site/src/reading.md"),
        "Hopper ›",
    ),
    (
        "reading.md",
        include_str!("../../../site/src/reading.md"),
        "Open on web",
    ),
];

#[test]
fn the_guide_uses_the_new_names() {
    for (file, text, old) in DOCS {
        assert!(!flat(text).contains(old), "{file} still says {old}");
    }
}

/// W10, I11: 0.38.0's notes list the walk's steps with Others, name the
/// words still under review, and don't claim the palette finds every old
/// name (a subscription's Check Now was never a palette command).
#[test]
fn the_release_notes_say_what_0_38_did() {
    let notes = include_str!("../../../site/src/releases.md");
    let at = notes.find("## Burrow 0.38.0").expect("0.38.0's notes");
    let end = notes[at + 1..]
        .find("\n## Burrow ")
        .map_or(notes.len(), |e| at + 1 + e);
    let notes = flat(&notes[at..end]);
    assert!(
        !notes.contains("still finds it by its old name"),
        "the palette doesn't find every old name"
    );
    assert!(
        notes.contains("writing and AI, and others"),
        "the walk's steps end with Others"
    );
    for name in ["Tangle", "Focus", "AI on Your Blyg…", "Site Settings…"] {
        assert!(
            notes.contains(name) && notes.contains("still under review"),
            "{name} is listed as under review"
        );
    }
}

/// I11: the palette finds a command by the names the user test tried.
#[test]
fn the_palette_finds_the_old_and_the_studios_names() {
    use crate::app::command_palette::{Cmd, action_entries, filter};
    let table = crate::keymap::table();
    let es = action_entries(&table, false, &|_| None);
    for (query, action) in [
        ("mentions", "ShowMentions"),
        ("received", "ShowMentions"),
        ("inbound", "ShowMentions"),
        ("new token", "ShowClientAccess"),
        ("what's new", "ShowReleaseNotes"),
        ("mode", "SiteSettings"),
        ("notebook", "SiteSettings"),
        ("picker typing", "SiteSettings"),
    ] {
        let top: Vec<_> = filter(&es, query, &[])
            .into_iter()
            .take(5)
            .map(|i| es[i].cmd.clone())
            .collect();
        assert!(
            top.contains(&Cmd::Action(action)),
            "{query:?} should find {action} in its first five: {top:?}"
        );
    }
}

/// Regenerating an edition isn't opening it: "open as a thread" finds no
/// Regenerate Now. Open as a Thread is the Agentic masthead's link, not a
/// command (`reading/agentic.rs`), so nothing in the palette answers it. Red:
/// the 0.38 user-test fixes aliased it to `RegenerateAgentic`.
#[test]
fn open_as_a_thread_is_not_regenerate() {
    use crate::app::command_palette::{Cmd, action_entries, filter};
    let table = crate::keymap::table();
    let es = action_entries(&table, false, &|_| None);
    let found: Vec<_> = filter(&es, "open as a thread", &[])
        .into_iter()
        .map(|i| es[i].cmd.clone())
        .collect();
    assert!(
        !found.contains(&Cmd::Action("RegenerateAgentic")),
        "\"open as a thread\" finds Regenerate Now: {found:?}"
    );
}
