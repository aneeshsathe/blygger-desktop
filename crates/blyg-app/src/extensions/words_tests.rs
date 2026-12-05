//! --- ux 0.30 --- What the Manage extensions sheet and the consent sheet
//! say: a capability not granted yet says why (the extension is off, or it
//! waits for Allow…), and a folder the tour wrote in the data folder is
//! named as the tour's, never by its path (a screenshot of a tour step
//! showed the run's data folder, home directory and all).

use std::path::{Path, PathBuf};

use blyg_ext::{Capability, ExtState, ExtensionStatus};

use super::words::{cap_words, manage_lines, path_label};

fn status(enabled: bool, granted: Vec<Capability>, missing: Vec<Capability>) -> ExtensionStatus {
    ExtensionStatus {
        name: "sample".into(),
        version: "0.1.0".into(),
        description: String::new(),
        bundled: true,
        enabled,
        state: if enabled {
            ExtState::Running
        } else {
            ExtState::Disabled
        },
        requested: granted.iter().chain(&missing).cloned().collect(),
        granted,
        missing,
        commands: vec![],
        sources: vec![],
        libraries: vec![],
        sites: vec![],
        macros: vec![],
    }
}

/// The data folder of a run, as the verify script's throwaway one.
fn data_dir() -> PathBuf {
    Path::new("/private/tmp/run-0001/data").to_path_buf()
}

/// Where the tour writes its sample folders (`tour.rs`: `<data
/// dir>/tour-sample/vaults/<folder>`).
fn tour_dir() -> PathBuf {
    data_dir().join("tour-sample")
}

fn sample(folder: &str) -> String {
    tour_dir()
        .join("vaults")
        .join(folder)
        .to_string_lossy()
        .into_owned()
}

#[test]
fn a_capability_not_granted_says_why_in_plain_words() {
    // Off: what it asks for once it's on, not a refusal.
    let off = manage_lines(&status(false, vec![], vec![Capability::ItemsRead]), None);
    assert_eq!(
        off,
        ["Asks to, once you turn it on: read your posts, drafts and scratch notes"]
    );
    // On, with something not allowed yet: it waits for Allow….
    let on = manage_lines(
        &status(true, vec![Capability::Ui], vec![Capability::ItemsRead]),
        None,
    );
    assert_eq!(
        on,
        [
            "Allowed: show messages and select posts in the list",
            "Waiting for you to allow (Allow…): read your posts, drafts and scratch notes",
        ]
    );
    for line in off.iter().chain(&on) {
        assert!(!line.contains("Not allowed"), "{line}");
    }
    // Everything granted: one line.
    assert_eq!(
        manage_lines(&status(true, vec![Capability::Ui], vec![]), None),
        ["Allowed: show messages and select posts in the list"]
    );
}

#[test]
fn the_tours_sample_folders_are_named_not_printed() {
    let tour = tour_dir();
    for folder in ["Notes", "Garden", "Shelf"] {
        let label = path_label(&sample(folder), Some(&tour));
        assert_eq!(label, format!("the tour's {folder} folder"));
        let words = cap_words(&Capability::Fs(sample(folder)), Some(&tour));
        assert!(
            words.starts_with(&format!(
                "read and write files in the tour's {folder} folder"
            )),
            "{words}"
        );
        assert!(!words.contains("tour-sample"), "{words}");
        assert!(!words.contains("/private/tmp"), "{words}");
    }
    // The manage sheet, in the tour: no path at all.
    let lines = manage_lines(
        &status(
            true,
            vec![Capability::Fs(sample("Notes"))],
            vec![Capability::Fs(sample("Shelf"))],
        ),
        Some(&tour),
    );
    for line in &lines {
        assert!(!line.contains(&*data_dir().to_string_lossy()), "{line}");
    }
    assert!(lines[0].contains("the tour's Notes folder"), "{lines:?}");
    assert!(lines[1].contains("the tour's Shelf folder"), "{lines:?}");
    // The owner's own folders read as they wrote them; outside a tour, so
    // does a path that happens to sit in the data folder.
    assert_eq!(path_label("~/Notes", Some(&tour)), "~/Notes");
    assert_eq!(path_label("/Volumes/Notes", None), "/Volumes/Notes");
    assert_eq!(path_label(&sample("Notes"), None), sample("Notes"));
}
