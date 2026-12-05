//! --- ux 0.30 --- What the extension sheets say about capabilities and
//! folders, as plain text the sheets draw (tested in `words_tests.rs`).

use std::path::Path;

use blyg_ext::{Capability, ExtensionStatus, describe};

/// A folder as the sheets name it: one of the tour's sample folders (in
/// `tour_dir`, inside the data folder) as "the tour's Notes folder", since
/// its path is the data folder's and a screenshot of the step would show
/// it; anything else as written.
pub(crate) fn path_label(p: &str, tour_dir: Option<&Path>) -> String {
    let rel = tour_dir.and_then(|t| Path::new(p).strip_prefix(t).ok());
    match rel {
        Some(rel) => {
            let rel = rel.strip_prefix("vaults").unwrap_or(rel);
            format!("the tour's {} folder", rel.to_string_lossy())
        }
        None => p.to_string(),
    }
}

/// A capability in plain words ([`describe`]), its folder named by
/// [`path_label`].
pub(crate) fn cap_words(c: &Capability, tour_dir: Option<&Path>) -> String {
    match c {
        Capability::Fs(p) => describe(&Capability::Fs(path_label(p, tour_dir))),
        c => describe(c),
    }
}

/// A Manage card's capability lines: what it's allowed, then what it asks
/// for and hasn't got, saying why (it's off, or it waits for Allow…).
pub(crate) fn manage_lines(s: &ExtensionStatus, tour_dir: Option<&Path>) -> Vec<String> {
    let line = |label: &str, caps: &[Capability]| {
        (!caps.is_empty()).then(|| {
            let words: Vec<String> = caps.iter().map(|c| cap_words(c, tour_dir)).collect();
            format!("{label}: {}", words.join(" · "))
        })
    };
    let missing = if s.enabled {
        "Waiting for you to allow (Allow…)"
    } else {
        "Asks to, once you turn it on"
    };
    [line("Allowed", &s.granted), line(missing, &s.missing)]
        .into_iter()
        .flatten()
        .collect()
}
