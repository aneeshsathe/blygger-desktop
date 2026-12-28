//! --- scan text --- The text in an image, read on this Mac: the rules of
//! Post › Scan Text… (`app/scan_text.rs` is the command), without GPUI.
//!
//! It is the desktop's half of blygger-studio's scan sheet (`ocr.tsx`,
//! other repo: blygger-studio; the parity audit's row 20). The studio
//! loads Tesseract from a CDN into the browser; Burrow asks macOS's own
//! text recognition (Vision) through a small helper the build compiles
//! (`packaging/ocr/burrow-ocr.swift`, run by [`helper`]), so nothing is
//! fetched and the image never leaves the Mac. Windows has no reader:
//! [`system_reader`] there refuses, and the command isn't in its menus.
//!
//! What comes back is the studio's: the lines cleaned by its rule
//! ([`clean`]), after [`paragraphs`] has put a blank line where the page
//! has one (Tesseract's output has those; Vision's lines don't).

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

#[cfg(target_os = "macos")]
pub(crate) mod helper;
#[cfg(test)]
mod tests;

/// One line Vision read, and its box as fractions of the image from its
/// top-left corner (the helper flips Vision's bottom-left origin).
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub(crate) struct Line {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Why there is no text to insert.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    not(any(target_os = "macos", test)),
    expect(
        dead_code,
        reason = "only the macOS helper refuses these; Windows has no reader"
    )
)]
pub(crate) enum Refusal {
    /// The file isn't an image by its name: the reader isn't asked.
    NotAnImage { name: String },
    /// The helper couldn't read the file as an image (its exit status 3).
    Unreadable { name: String },
    /// The image was read and holds no text.
    NoText,
    /// The helper isn't where this copy of Burrow keeps it.
    Missing,
    /// No reader on this system (Windows).
    Unsupported,
    /// The helper gave no answer within [`LIMIT`], and was stopped.
    TimedOut,
    /// Anything else, in the helper's own words or ours.
    Failed(String),
}

/// How long the helper may take to read one image before it is stopped.
/// A read takes under a second once Vision is loaded, but the first one
/// loads Vision's model, and on a busy Mac that first load has taken 89 s:
/// a minute would have stopped a read that was going to succeed. Two
/// minutes clears that with room to spare, and still ends a helper that
/// has hung.
pub(crate) const LIMIT: Duration = Duration::from_secs(120);

/// [`LIMIT`] in words ("2 minutes"), for the notice.
fn limit_in_words() -> String {
    let s = LIMIT.as_secs();
    if s.is_multiple_of(60) {
        let m = s / 60;
        format!("{m} minute{}", if m == 1 { "" } else { "s" })
    } else {
        format!("{s} seconds")
    }
}

impl Refusal {
    /// The notice's first line.
    pub(crate) fn title(&self) -> String {
        match self {
            // The studio's "No text found in that photo."
            Refusal::NoText => "No text found in that image",
            Refusal::NotAnImage { .. } | Refusal::Unreadable { .. } => "Can't scan that",
            Refusal::Missing => "Can't scan text",
            Refusal::Unsupported => "Scan Text is on the Mac only",
            Refusal::TimedOut => "Scan Text took too long",
            Refusal::Failed(_) => "Couldn't scan that",
        }
        .to_string()
    }

    /// The notice's second line, where there is more to say.
    pub(crate) fn detail(&self) -> Option<String> {
        match self {
            Refusal::NoText => None,
            Refusal::NotAnImage { name } => Some(format!(
                "{name} isn't an image: Scan Text reads PNG, JPEG, HEIC, TIFF, GIF and WebP."
            )),
            Refusal::Unreadable { name } => Some(format!("{name} couldn't be read as an image.")),
            Refusal::Missing => Some(
                "This copy of Burrow is missing its text reader (burrow-ocr). Install Burrow \
                 again from its download."
                    .into(),
            ),
            Refusal::Unsupported => {
                Some("It reads images with macOS's own text recognition.".into())
            }
            Refusal::TimedOut => Some(format!(
                "Burrow stopped its text reader after {} without an answer. Try again: the \
                 first scan is the slowest, while macOS loads its text recognition.",
                limit_in_words()
            )),
            Refusal::Failed(why) => Some(why.clone()),
        }
    }
}

/// What reads an image's lines: the helper ([`system_reader`]), or a test's
/// or a demo's stand-in. Called off the UI thread.
pub(crate) trait Reader: Send + Sync {
    fn read(&self, image: &Path) -> Result<Vec<Line>, Refusal>;
}

/// This system's reader: the helper on macOS, a refusal elsewhere.
pub(crate) fn system_reader() -> Arc<dyn Reader> {
    #[cfg(target_os = "macos")]
    {
        Arc::new(helper::Helper)
    }
    #[cfg(not(target_os = "macos"))]
    {
        Arc::new(NoReader)
    }
}

/// Windows: no text recognition to ask.
#[cfg(not(target_os = "macos"))]
struct NoReader;

#[cfg(not(target_os = "macos"))]
impl Reader for NoReader {
    fn read(&self, _image: &Path) -> Result<Vec<Line>, Refusal> {
        Err(Refusal::Unsupported)
    }
}

/// Whether this system has a reader: the command is offered only where
/// it does (`menu_bar::MAC_ONLY_ACTIONS`).
pub(crate) fn available() -> bool {
    cfg!(target_os = "macos")
}

/// A reader that answers with fixed lines: the demo scenes' stand-in for
/// the helper, so a screenshot needs no image on disk.
pub(crate) struct Canned(pub Vec<Line>);

impl Reader for Canned {
    fn read(&self, _image: &Path) -> Result<Vec<Line>, Refusal> {
        Ok(self.0.clone())
    }
}

/// The image kinds Scan Text offers to read, by name: what macOS's
/// ImageIO opens, and what a phone or a screenshot saves.
const IMAGE_KINDS: &[&str] = &[
    "png", "jpg", "jpeg", "heic", "heif", "tif", "tiff", "gif", "webp", "bmp",
];

/// The name a notice uses for `path`.
pub(crate) fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// Why `path` won't be read, judged by its name alone; `None` when it is
/// an image kind Scan Text reads.
pub(crate) fn judge(path: &Path) -> Option<Refusal> {
    let image = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| IMAGE_KINDS.contains(&e.as_str()));
    (!image).then(|| Refusal::NotAnImage {
        name: name_of(path),
    })
}

/// The whole scan: the name judged, the lines read, put in paragraphs and
/// cleaned. Text that comes back empty is [`Refusal::NoText`].
pub(crate) fn scan(reader: &dyn Reader, image: &Path) -> Result<String, Refusal> {
    if let Some(r) = judge(image) {
        return Err(r);
    }
    let text = clean(&paragraphs(&reader.read(image)?));
    if text.is_empty() {
        Err(Refusal::NoText)
    } else {
        Ok(text)
    }
}

/// The helper's stdout as lines (its `text` is for people reading it by
/// hand; the boxes are what make paragraphs).
#[cfg_attr(
    not(any(target_os = "macos", test)),
    expect(dead_code, reason = "the macOS helper's output; Windows has no reader")
)]
pub(crate) fn parse(json: &str) -> Result<Vec<Line>, Refusal> {
    #[derive(serde::Deserialize)]
    struct Out {
        lines: Vec<Line>,
    }
    serde_json::from_str::<Out>(json)
        .map(|o| o.lines)
        .map_err(|e| {
            Refusal::Failed(format!(
                "The text reader answered with something Burrow can't read ({e})."
            ))
        })
}

/// A blank line's gap, over the page's own gap between lines, as a share
/// of a line's height: a blank line adds about a line to the gap a
/// paragraph's lines leave, so half a line more tells them apart whatever
/// the leading.
const BLANK_LINE: f64 = 0.5;

/// The gap a paragraph's lines are taken to leave, as a share of a line's
/// height, when the page has only one gap to go by.
const USUAL_LEADING: f64 = 0.4;

/// The lines as text, one per line, with a blank line where the page has
/// one. Vision's boxes are tight round the letters, so a gap is judged
/// against the page's own: more than its smallest gap between lines plus
/// [`BLANK_LINE`] of the usual (median) line height is a blank line. A line
/// that starts above the last by more than half a line (the next column)
/// starts a paragraph too; one beside the last (an overlapping box) doesn't.
pub(crate) fn paragraphs(lines: &[Line]) -> String {
    let mut heights: Vec<f64> = lines.iter().map(|l| l.h).collect();
    heights.sort_by(f64::total_cmp);
    let usual = heights.get(heights.len() / 2).copied().unwrap_or(0.0);
    let gap = |prev: &Line, l: &Line| l.y - (prev.y + prev.h);
    let gaps: Vec<f64> = lines
        .windows(2)
        .map(|w| gap(&w[0], &w[1]))
        .filter(|g| *g >= 0.0)
        .collect();
    let least = if gaps.len() >= 2 {
        gaps.iter().copied().fold(f64::INFINITY, f64::min)
    } else {
        USUAL_LEADING * usual
    };
    let blank = least + BLANK_LINE * usual;
    let mut out = String::new();
    for (i, l) in lines.iter().enumerate() {
        if let Some(prev) = i.checked_sub(1).map(|p| &lines[p]) {
            let new_column = l.y < prev.y - usual / 2.0;
            out.push_str(if new_column || gap(prev, l) > blank {
                "\n\n"
            } else {
                "\n"
            });
        }
        out.push_str(&l.text);
    }
    out
}

/// The studio's clean-up of read text (`ocr.tsx:recognize`), rule for rule:
///
/// 1. `-\n(?=\w)` → nothing: a word broken at a line's end is joined
///    (`\w` is JavaScript's: ASCII letters, digits and `_`).
/// 2. split at `\n\s*\n`, a blank line: the paragraphs;
/// 3. in each, `\s*\n\s*` → one space, then trimmed;
/// 4. empty ones dropped, the rest joined by one blank line.
pub(crate) fn clean(raw: &str) -> String {
    let joined = join_hyphens(raw);
    let mut paragraphs: Vec<String> = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    // A line of only whitespace is the `\s*` between two newlines.
    for line in joined.split('\n') {
        if line.trim().is_empty() {
            paragraphs.push(fold(&current));
            current.clear();
        } else {
            current.push(line);
        }
    }
    paragraphs.push(fold(&current));
    paragraphs.retain(|p| !p.is_empty());
    paragraphs.join("\n\n")
}

/// Rule 1: drop each `-\n` that an ASCII word character follows.
fn join_hyphens(raw: &str) -> String {
    let b = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut last = 0;
    for (i, _) in raw.match_indices("-\n") {
        let next = b.get(i + 2).copied();
        if next.is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_') {
            out.push_str(&raw[last..i]);
            last = i + 2;
        }
    }
    out.push_str(&raw[last..]);
    out
}

/// Rule 3: one paragraph's lines, the whitespace around each break folded
/// into one space, the whole trimmed.
fn fold(lines: &[&str]) -> String {
    let n = lines.len();
    let mut out = String::new();
    for (i, l) in lines.iter().enumerate() {
        let mut part = *l;
        if i > 0 {
            out.push(' ');
            part = part.trim_start();
        }
        if i + 1 < n {
            part = part.trim_end();
        }
        out.push_str(part);
    }
    out.trim().to_string()
}

/// Words as the studio counts them for its notice (`split(/\s+/)`).
pub(crate) fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

/// The studio's "scanned N words", as Burrow's notices start.
pub(crate) fn scanned(words: usize) -> String {
    format!("Scanned {words} word{}", if words == 1 { "" } else { "s" })
}
