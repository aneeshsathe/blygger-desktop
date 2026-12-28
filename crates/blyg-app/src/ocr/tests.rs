//! Scan Text's words and rules, without a window: the studio's clean-up
//! of read text (`ocr.tsx:recognize`, other repo: blygger-studio), the
//! paragraphs a page's lines make, the helper's JSON, and what each
//! refusal says.

use std::path::Path;
use std::sync::Mutex;

use super::{Line, Reader, Refusal, clean, judge, paragraphs, parse, scan, scanned, word_count};

// (macOS) the real helper on a generated image.
#[cfg(target_os = "macos")]
#[path = "vision_tests.rs"]
mod vision;

fn line(text: &str, y: f64, h: f64) -> Line {
    Line {
        text: text.into(),
        x: 0.1,
        y,
        w: 0.6,
        h,
    }
}

// ------------------------------------------------------------ the clean-up

/// `-\n(?=\w)` goes: a word broken at a line's end is one word again.
#[test]
fn a_hyphen_at_a_lines_end_joins_the_word() {
    assert_eq!(
        clean("closed for re-\npairs until"),
        "closed for repairs until"
    );
}

/// The lookahead is `\w`: a hyphen before a space or a symbol stays, and
/// so does a dash ending a sentence's line before a new one.
#[test]
fn a_hyphen_before_no_word_stays() {
    assert_eq!(clean("well-\n- a list"), "well- - a list");
    assert_eq!(clean("pre-\n(see)"), "pre- (see)");
}

/// Lines within a paragraph join with one space, their own spaces at
/// the join folded in (`\s*\n\s*` → ' ').
#[test]
fn lines_within_a_paragraph_join() {
    assert_eq!(
        clean("The east slipway  \n   is closed\nfor now."),
        "The east slipway is closed for now."
    );
}

/// A blank line (spaces allowed) between lines keeps its paragraphs
/// apart, as one blank line; empty paragraphs go.
#[test]
fn blank_lines_keep_paragraphs() {
    assert_eq!(
        clean("HARBOUR NOTICE\n\nThe slipway\nis shut.\n  \t\n\n\nAsk at the office.\n"),
        "HARBOUR NOTICE\n\nThe slipway is shut.\n\nAsk at the office."
    );
    assert_eq!(clean("\n\n  \n"), "");
    assert_eq!(clean("  one  "), "one");
}

/// The hyphen join comes first, so a hyphen before a blank line stays.
#[test]
fn a_hyphen_before_a_blank_line_stays() {
    assert_eq!(clean("pre-\n\nfix"), "pre-\n\nfix");
}

#[test]
fn words_are_counted_as_the_studio_counts_them() {
    assert_eq!(word_count("  The east\n\nslipway "), 3);
    assert_eq!(word_count(""), 0);
    assert_eq!(scanned(1), "Scanned 1 word");
    assert_eq!(scanned(12), "Scanned 12 words");
}

// ------------------------------------------------------------ paragraphs

/// Vision reads lines, not paragraphs: a gap half a line wider than the
/// page's own gap between lines is a blank line, as a page shows one; a
/// line that starts above the last one (a new column) starts a paragraph
/// too.
#[test]
fn a_gap_between_lines_is_a_paragraph_break() {
    let lines = [
        line("HARBOUR NOTICE", 0.05, 0.08),
        line("The east slipway is closed for re-", 0.25, 0.08),
        line("pairs until the spring tide.", 0.345, 0.08),
        line("Ask at the office for a key.", 0.55, 0.08),
        line("Second column", 0.25, 0.08),
    ];
    assert_eq!(
        paragraphs(&lines),
        "HARBOUR NOTICE\n\nThe east slipway is closed for re-\npairs until the spring \
         tide.\n\nAsk at the office for a key.\n\nSecond column"
    );
    assert_eq!(paragraphs(&[]), "");
}

/// Vision's boxes are tight round the letters, so the gap is judged by the
/// page's leading: wide leading in a paragraph stays one paragraph.
#[test]
fn wide_leading_is_still_one_paragraph() {
    let lines = [
        line("one", 0.10, 0.05),
        line("two", 0.19, 0.05),
        line("three", 0.28, 0.05),
        line("four", 0.46, 0.05),
    ];
    assert_eq!(paragraphs(&lines), "one\ntwo\nthree\n\nfour");
}

/// With one gap there's no leading to go by: a gap of most of a line is a
/// blank line, a small one isn't. Two boxes on one row (overlapping) are
/// one line's parts, not a new column.
#[test]
fn one_gap_and_boxes_side_by_side() {
    let title = [line("Title", 0.1, 0.1), line("Body", 0.35, 0.1)];
    assert_eq!(paragraphs(&title), "Title\n\nBody");
    let close = [line("one", 0.1, 0.1), line("two", 0.22, 0.1)];
    assert_eq!(paragraphs(&close), "one\ntwo");
    let row = [
        line("Name", 0.1, 0.1),
        line("Price", 0.098, 0.1),
        line("Tea", 0.22, 0.1),
    ];
    assert_eq!(paragraphs(&row), "Name\nPrice\nTea");
}

// ------------------------------------------------------------ the helper's JSON

const HELPER_OUT: &str = r#"{"lines":[{"confidence":1,"h":0.1,"text":"The east slipway is closed for re-","w":0.5,"x":0.03,"y":0.13},{"confidence":0.9,"h":0.1,"text":"pairs until the spring tide.","w":0.39,"x":0.03,"y":0.25}],"text":"The east slipway is closed for re-\npairs until the spring tide."}"#;

#[test]
fn the_helpers_json_is_its_lines_and_their_boxes() {
    let lines = parse(HELPER_OUT).expect("parses");
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].text, "The east slipway is closed for re-");
    assert_eq!(
        (lines[1].x, lines[1].y, lines[1].w, lines[1].h),
        (0.03, 0.25, 0.39, 0.1)
    );
}

#[test]
fn an_image_with_no_text_is_no_lines() {
    assert!(parse(r#"{"lines":[],"text":""}"#).unwrap().is_empty());
}

/// Output that isn't the helper's is a failure that says so, never text.
#[test]
fn output_that_isnt_the_helpers_is_refused() {
    for junk in [
        "",
        "not json",
        r#"{"text":"no lines"}"#,
        r#"{"lines":[{"y":1}]}"#,
    ] {
        match parse(junk) {
            Err(Refusal::Failed(why)) => assert!(why.contains("reader"), "{junk}: {why}"),
            other => panic!("{junk}: {other:?}"),
        }
    }
}

// ------------------------------------------------------------ the whole scan

/// A reader that answers with what it was given, and counts its calls.
struct Fake {
    answer: Result<Vec<Line>, Refusal>,
    asked: Mutex<usize>,
}

impl Reader for Fake {
    fn read(&self, _image: &Path) -> Result<Vec<Line>, Refusal> {
        *self.asked.lock().unwrap() += 1;
        self.answer.clone()
    }
}

fn fake(answer: Result<Vec<Line>, Refusal>) -> Fake {
    Fake {
        answer,
        asked: Mutex::new(0),
    }
}

#[test]
fn a_scan_is_the_lines_in_paragraphs_cleaned() {
    let r = fake(Ok(vec![
        line("The east slipway is closed for re-", 0.25, 0.08),
        line("pairs until the spring tide.", 0.345, 0.08),
        line("Ask at the office.", 0.55, 0.08),
    ]));
    assert_eq!(
        scan(&r, Path::new("/tmp/notice.png")),
        Ok(
            "The east slipway is closed for repairs until the spring tide.\n\nAsk at the \
            office."
                .into()
        )
    );
}

/// No lines, or lines of only spaces: "No text found", as the studio says.
#[test]
fn no_text_is_a_refusal() {
    let none = fake(Ok(vec![]));
    assert_eq!(scan(&none, Path::new("/tmp/a.png")), Err(Refusal::NoText));
    let blank = fake(Ok(vec![line("   ", 0.1, 0.1)]));
    assert_eq!(scan(&blank, Path::new("/tmp/a.png")), Err(Refusal::NoText));
}

/// A file that isn't an image by its name is refused before the reader is
/// asked; an image of any kind the system reads goes on to it.
#[test]
fn a_file_that_isnt_an_image_never_reaches_the_reader() {
    let r = fake(Ok(vec![line("x", 0.1, 0.1)]));
    assert_eq!(
        scan(&r, Path::new("/tmp/notes.txt")),
        Err(Refusal::NotAnImage {
            name: "notes.txt".into()
        })
    );
    assert_eq!(*r.asked.lock().unwrap(), 0);
    for ok in [
        "a.png", "b.JPG", "c.jpeg", "d.heic", "e.HEIF", "f.tiff", "g.tif", "h.gif", "i.webp",
        "j.bmp",
    ] {
        assert_eq!(judge(Path::new(ok)), None, "{ok}");
    }
    assert!(judge(Path::new("/tmp/noextension")).is_some());
}

/// The reader's own refusals come through as they are.
#[test]
fn the_readers_refusals_come_through() {
    for refusal in [
        Refusal::Missing,
        Refusal::Unreadable {
            name: "torn.png".into(),
        },
        Refusal::Failed("Vision fell over".into()),
    ] {
        let r = fake(Err(refusal.clone()));
        assert_eq!(scan(&r, Path::new("/tmp/torn.png")), Err(refusal));
    }
}

// ------------------------------------------------------------ the refusals' words

/// Each refusal: a short title and, where it helps, what to do. Plain
/// words, the studio's where it has them ("No text found in that photo.").
#[test]
fn each_refusal_says_what_happened() {
    let cases = [
        (Refusal::NoText, "No text found in that image", None),
        (
            Refusal::NotAnImage {
                name: "notes.txt".into(),
            },
            "Can't scan that",
            Some("notes.txt isn't an image: Scan Text reads PNG, JPEG, HEIC, TIFF, GIF and WebP."),
        ),
        (
            Refusal::Unreadable {
                name: "torn.png".into(),
            },
            "Can't scan that",
            Some("torn.png couldn't be read as an image."),
        ),
        (
            Refusal::Missing,
            "Can't scan text",
            Some(
                "This copy of Burrow is missing its text reader (burrow-ocr). Install \
                 Burrow again from its download.",
            ),
        ),
        (
            Refusal::Unsupported,
            "Scan Text is on the Mac only",
            Some("It reads images with macOS's own text recognition."),
        ),
        (
            Refusal::Failed("Vision fell over".into()),
            "Couldn't scan that",
            Some("Vision fell over"),
        ),
        (
            Refusal::TimedOut,
            "Scan Text took too long",
            Some(
                "Burrow stopped its text reader after 2 minutes without an answer. Try \
                 again: the first scan is the slowest, while macOS loads its text recognition.",
            ),
        ),
    ];
    for (r, title, detail) in cases {
        assert_eq!(r.title(), title, "{r:?}");
        assert_eq!(r.detail().as_deref(), detail, "{r:?}");
    }
}
