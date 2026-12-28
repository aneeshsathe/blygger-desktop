//! (macOS) The helper that reads an image's text with Vision,
//! `burrow-ocr` (`packaging/ocr/burrow-ocr.swift`), found and run. The one
//! place Scan Text starts a process: the image's path goes in, JSON comes
//! out (`super::parse`); it has no network access and writes no files.
//!
//! Where it is: `Burrow.app/Contents/Helpers/burrow-ocr` in the app
//! (`scripts/bundle.sh` puts it there, and signs it); beside the binary
//! for `cargo run` (`build.rs` compiles it for the build's own target and
//! copies it there); and, in a debug build, where `build.rs` compiled it,
//! which is how the tests (whose binaries sit a folder deeper) find it.

#![expect(
    clippy::disallowed_types,
    reason = "Scan Text runs its Vision helper, burrow-ocr, on the image chosen"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Line, Reader, Refusal, name_of, parse};

/// The helper's file name, everywhere it is put.
const NAME: &str = "burrow-ocr";

/// The helper's exit status for a file that isn't an image it can open.
const UNREADABLE: i32 = 3;

/// The helper, wherever this copy of Burrow keeps it.
pub(crate) struct Helper;

/// Where the helper is: in the app bundle, beside the binary, or (debug
/// builds) where `build.rs` compiled it. `None`: this copy has none.
pub(crate) fn find() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    // Debug builds only: a release binary holds no path of the machine
    // that built it.
    #[cfg(debug_assertions)]
    let built = option_env!("BURROW_OCR_HELPER_BUILT").map(PathBuf::from);
    #[cfg(not(debug_assertions))]
    let built: Option<PathBuf> = None;
    [dir.join("../Helpers").join(NAME), dir.join(NAME)]
        .into_iter()
        .chain(built)
        .find(|p| p.is_file())
}

impl Reader for Helper {
    fn read(&self, image: &Path) -> Result<Vec<Line>, Refusal> {
        let helper = find().ok_or(Refusal::Missing)?;
        // A path starting with "-" would read as an option.
        let arg = if image.to_string_lossy().starts_with('-') {
            Path::new(".").join(image)
        } else {
            image.to_path_buf()
        };
        let out = Command::new(&helper).arg(&arg).output().map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Refusal::Missing
            } else {
                Refusal::Failed(format!("Burrow couldn't start its text reader ({e})."))
            }
        })?;
        match out.status.code() {
            Some(0) => parse(&String::from_utf8_lossy(&out.stdout)),
            Some(UNREADABLE) => Err(Refusal::Unreadable {
                name: name_of(image),
            }),
            code => {
                let said = String::from_utf8_lossy(&out.stderr);
                let said = said.lines().next().unwrap_or("").trim();
                let said = said.strip_prefix("burrow-ocr: ").unwrap_or(said);
                Err(Refusal::Failed(if said.is_empty() {
                    match code {
                        Some(c) => format!("The text reader stopped (status {c})."),
                        None => "The text reader was stopped.".into(),
                    }
                } else {
                    let mut s: String = said.chars().take(200).collect();
                    if let Some(first) = s.get(..1) {
                        s = first.to_uppercase() + &s[1..];
                    }
                    if !s.ends_with('.') {
                        s.push('.');
                    }
                    s
                }))
            }
        }
    }
}
