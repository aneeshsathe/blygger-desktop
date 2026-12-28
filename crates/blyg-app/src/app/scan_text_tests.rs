//! Post › Scan Text… (blygger-studio's scan sheet, `ocr.tsx` and
//! `authoring.tsx:265-430`, other repo: blygger-studio; the parity audit's
//! row 20): an image's text, read on this Mac, at the caret as one edit.
//! Here in a headless main window on the fake backend, with a fake reader
//! standing in for the helper (`ocr/vision_tests.rs` runs the real one).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use blyg_core::{Backend, LocalId};
use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use super::scan_text::{ScanReader, ScanText};
use crate::app::MainView;
use crate::app::trails_tests::setup;
use crate::hig_menu_structure_tests::{actions, tree};
use crate::menu_bar::{self, MenuState};
use crate::ocr::{Line, Reader, Refusal};
use crate::platform_text::Platform;

/// The sample draft, and a published post.
const DRAFT: &str = "01J9QK3";
const PUBLISHED: &str = "01J9M2A";

/// A reader that answers with what it was given, and counts its calls.
struct Fake {
    answer: Result<Vec<Line>, Refusal>,
    asked: Mutex<Vec<PathBuf>>,
}

impl Reader for Fake {
    fn read(&self, image: &Path) -> Result<Vec<Line>, Refusal> {
        self.asked.lock().unwrap().push(image.to_path_buf());
        self.answer.clone()
    }
}

fn line(text: &str, y: f64) -> Line {
    Line {
        text: text.into(),
        x: 0.1,
        y,
        w: 0.7,
        h: 0.08,
    }
}

/// A sign's two paragraphs, the first word broken at a line's end.
fn notice() -> Vec<Line> {
    vec![
        line("The east slipway is closed for re-", 0.1),
        line("pairs until the spring tide.", 0.195),
        line("Ask at the office.", 0.4),
    ]
}
const NOTICE: &str =
    "The east slipway is closed for repairs until the spring tide.\n\nAsk at the office.";

fn use_reader(answer: Result<Vec<Line>, Refusal>, cx: &mut VisualTestContext) -> Arc<Fake> {
    let fake = Arc::new(Fake {
        answer,
        asked: Mutex::new(Vec::new()),
    });
    let reader: Arc<dyn Reader> = fake.clone();
    cx.update(|_, cx| cx.set_global(ScanReader(reader)));
    fake
}

fn open(view: &Entity<MainView>, id: &str, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| v.open(&LocalId(id.into()), window, cx));
    cx.run_until_parked();
}

/// The draft open, holding `text`, the caret at `caret`, the editor focused.
fn write(view: &Entity<MainView>, cx: &mut VisualTestContext, text: &str, caret: usize) {
    open(view, DRAFT, cx);
    view.update_in(cx, |v, window, cx| {
        v.editor.update(cx, |s, cx| {
            s.focus(window, cx);
            s.set_value(text.to_string(), window, cx);
            s.set_selected_range(caret..caret, cx);
        });
    });
    cx.run_until_parked();
}

fn editor_text(view: &Entity<MainView>, cx: &mut VisualTestContext) -> String {
    view.read_with(cx, |v, cx| v.editor.read(cx).value().to_string())
}

fn toast(view: &Entity<MainView>, cx: &mut VisualTestContext) -> (String, String) {
    view.read_with(cx, |v, _| {
        v.toast
            .as_ref()
            .map(|t| {
                (
                    t.text.to_string(),
                    t.sub.as_ref().map(|s| s.to_string()).unwrap_or_default(),
                )
            })
            .unwrap_or_default()
    })
}

fn toast_of(v: &MainView) -> (String, String) {
    v.toast
        .as_ref()
        .map(|t| {
            (
                t.text.to_string(),
                t.sub.as_ref().map(|s| s.to_string()).unwrap_or_default(),
            )
        })
        .unwrap_or_default()
}

fn scan(view: &Entity<MainView>, path: &str, cx: &mut VisualTestContext) {
    view.update_in(cx, |v, window, cx| {
        v.scan_image(PathBuf::from(path), window, cx)
    });
}

// ------------------------------------------------------------ the menus

/// Post › Scan Text… on the Mac, where the studio's scan sheet is a
/// post's tool; nowhere on Windows, which has no reader (the helper is
/// Vision's).
#[test]
fn scan_text_is_in_the_post_menu_on_the_mac_only() {
    let mac = actions(&tree(menu_bar::bar(Platform::Mac, &MenuState::default())));
    let found: Vec<&str> = mac
        .iter()
        .filter(|(_, a)| a == "ScanText")
        .map(|(path, _)| path.as_str())
        .collect();
    assert_eq!(found, vec!["Post › Scan Text…"]);
    let win = actions(&tree(menu_bar::bar(
        Platform::Windows,
        &MenuState::default(),
    )));
    assert!(
        !win.iter().any(|(_, a)| a == "ScanText"),
        "Windows has no Scan Text"
    );
}

/// No key (the studio has none), and in the ⌃⌘P palette on the Mac, found
/// by the words someone would try; not in Windows' table at all.
#[test]
fn scan_text_has_no_key_and_is_in_the_palette() {
    let table = crate::keymap::table_for(Platform::Mac);
    let rows: Vec<_> = table.iter().filter(|k| k.action == "ScanText").collect();
    assert_eq!(rows.len(), 1, "one row");
    assert_eq!(rows[0].key, "");
    assert_eq!(rows[0].menu, Some("Post › Scan Text…"));
    let entries = crate::app::command_palette::action_entries(&table, false, &|_| None);
    let entry = entries
        .iter()
        .find(|e| matches!(e.cmd, crate::app::command_palette::Cmd::Action("ScanText")))
        .expect("Scan Text is in the palette");
    assert_eq!(entry.label, "Scan Text…");
    for word in ["ocr", "photo"] {
        assert!(
            crate::app::command_palette::aliases("ScanText").contains(&word),
            "“{word}” finds it"
        );
    }
    assert!(
        !crate::keymap::table_for(Platform::Windows)
            .iter()
            .any(|k| k.action == "ScanText")
    );
}

// ------------------------------------------------------------ the scan

/// The text lands at the caret, cleaned as the studio cleans it, as a
/// paragraph of its own and as one edit: one undo takes it all back. The
/// image is never sent.
#[gpui_kit::test]
fn the_text_lands_at_the_caret_as_one_edit(cx: &mut TestAppContext) {
    let (view, fake, cx) = setup(cx);
    let reader = use_reader(Ok(notice()), cx);
    write(&view, cx, "Seen today: \n\nThat's all.", 12);
    let uploads = fake.upload_count();
    scan(&view, "/tmp/Harbour notice.png", cx);
    cx.run_until_parked();
    assert_eq!(
        editor_text(&view, cx),
        format!("Seen today:\n\n{NOTICE}\n\nThat's all.")
    );
    assert_eq!(toast(&view, cx).0, "Scanned 15 words");
    assert_eq!(
        *reader.asked.lock().unwrap(),
        vec![PathBuf::from("/tmp/Harbour notice.png")]
    );
    assert_eq!(fake.upload_count(), uploads, "nothing was uploaded");
    assert!(
        Backend::item(&*fake, &LocalId(DRAFT.into()))
            .unwrap()
            .content_md
            .contains("spring tide"),
        "saved"
    );
    cx.simulate_keystrokes(&crate::keymap::keys("cmd-z"));
    cx.run_until_parked();
    assert_eq!(editor_text(&view, cx), "Seen today: \n\nThat's all.");
}

/// A selection is replaced, as a paste replaces it, and the text is a
/// paragraph of its own by the same rules at the selection's two ends.
#[gpui_kit::test]
fn the_text_replaces_a_selection(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    use_reader(Ok(vec![line("Ask at the office.", 0.1)]), cx);
    write(&view, cx, "Before XXX after", 0);
    view.update_in(cx, |v, _, cx| {
        v.editor.update(cx, |s, cx| s.set_selected_range(7..10, cx))
    });
    scan(&view, "/tmp/sign.jpg", cx);
    cx.run_until_parked();
    assert_eq!(
        editor_text(&view, cx),
        "Before\n\nAsk at the office.\n\nafter"
    );
}

/// The text read is a paragraph of its own wherever the caret is: after
/// text on its line, a blank line comes first (the spaces before the caret
/// go); at the start of a line just after text, one newline makes that
/// blank line; at a line with a blank line before it already, or the
/// start of the post, nothing is added. The end is the same: text after
/// the caret on its line, or on the next line, gets a blank line before
/// it. The caret lands at the end of what was read.
#[gpui_kit::test]
fn the_text_is_a_paragraph_of_its_own(cx: &mut TestAppContext) {
    const READ: &str = "Ask at the office.";
    let (view, _, cx) = setup(cx);
    use_reader(Ok(vec![line(READ, 0.1)]), cx);
    let point = "Tides are slow, and that is the point.";
    let cases: [(&str, &str, usize, String); 7] = [
        (
            "after the last sentence",
            point,
            point.len(),
            format!("{point}\n\n{READ}"),
        ),
        (
            "in the middle of a line",
            "Before after",
            7,
            format!("Before\n\n{READ}\n\nafter"),
        ),
        (
            "at a line's start, just after text",
            "First line.\nSecond line.",
            12,
            format!("First line.\n\n{READ}\n\nSecond line."),
        ),
        (
            "at an empty line between two paragraphs",
            "First.\n\n\n\nLast.",
            8,
            format!("First.\n\n{READ}\n\nLast."),
        ),
        (
            "at the empty line of a blank line",
            "First.\n\nLast.",
            7,
            format!("First.\n\n{READ}\n\nLast."),
        ),
        (
            "at the end of a line, the next one text",
            "First.\nLast.",
            6,
            format!("First.\n\n{READ}\n\nLast."),
        ),
        ("in an empty post", "", 0, READ.to_string()),
    ];
    for (what, text, caret, want) in cases {
        write(&view, cx, text, caret);
        scan(&view, "/tmp/sign.png", cx);
        cx.run_until_parked();
        assert_eq!(editor_text(&view, cx), want, "{what}");
        let at = view.read_with(cx, |v, cx| v.editor.read(cx).cursor());
        let end = want.find(READ).unwrap() + READ.len();
        assert_eq!(at, end, "{what}: the caret after what was read");
    }
}

/// While it reads, a notice says so, naming the image, and that it stays
/// on this Mac.
#[gpui_kit::test]
fn a_notice_says_it_is_reading(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    use_reader(Ok(notice()), cx);
    write(&view, cx, "", 0);
    scan(&view, "/tmp/Harbour notice.png", cx);
    assert_eq!(
        toast(&view, cx),
        (
            "Reading the text in Harbour notice.png…".into(),
            crate::keymap::hint("On this Mac: the image isn't uploaded.").into()
        )
    );
    cx.run_until_parked();
    assert_eq!(toast(&view, cx).0, "Scanned 15 words");
}

/// Another post opened while it read: that post is left alone, and the
/// text waits on the clipboard.
#[gpui_kit::test]
fn a_post_changed_meanwhile_gets_the_clipboard_instead(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    use_reader(Ok(notice()), cx);
    write(&view, cx, "Draft words.", 0);
    scan(&view, "/tmp/Harbour notice.png", cx);
    open(&view, PUBLISHED, cx);
    let before = editor_text(&view, cx);
    cx.run_until_parked();
    assert_eq!(
        editor_text(&view, cx),
        before,
        "the other post is untouched"
    );
    assert_eq!(
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
        Some(NOTICE)
    );
    assert_eq!(
        toast(&view, cx),
        (
            "Scanned 15 words: copied".into(),
            "Another post is open now, so the text is on the clipboard.".into()
        )
    );
}

// ------------------------------------------------------------ one at a time

/// A second scan while one is under way starts no second helper: it says a
/// scan is under way, and the first one's text lands once. When it's done,
/// the next scan runs.
#[gpui_kit::test]
fn a_second_scan_waits_for_the_first(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    let reader = use_reader(Ok(notice()), cx);
    write(&view, cx, "", 0);
    let under_way = (
        "A scan is under way".to_string(),
        "Burrow is still reading the text in Harbour notice.png: one image at a time.".to_string(),
    );
    // In one turn of the UI, so the first read can't have finished: the
    // second image, then Post › Scan Text…, which says so before it asks
    // for an image.
    let said = view.update_in(cx, |v, window, cx| {
        v.scan_image(PathBuf::from("/tmp/Harbour notice.png"), window, cx);
        v.scan_image(PathBuf::from("/tmp/Second sign.png"), window, cx);
        let second = toast_of(v);
        v.scan_text(window, cx);
        (second, toast_of(v))
    });
    // Windows has no reader, so its menu command says that before anything
    // else; a scan under way there can only have come from a test's reader.
    let menu = if cfg!(target_os = "macos") {
        under_way.clone()
    } else {
        (
            "Scan Text is on the Mac only".to_string(),
            "It reads images with macOS's own text recognition.".to_string(),
        )
    };
    assert_eq!(said, (under_way, menu));
    cx.run_until_parked();
    assert_eq!(
        *reader.asked.lock().unwrap(),
        vec![PathBuf::from("/tmp/Harbour notice.png")],
        "one helper"
    );
    assert_eq!(editor_text(&view, cx), NOTICE);
    assert_eq!(toast(&view, cx).0, "Scanned 15 words");
    scan(&view, "/tmp/Second sign.png", cx);
    cx.run_until_parked();
    assert_eq!(reader.asked.lock().unwrap().len(), 2, "the next scan runs");
}

/// A refusal ends the scan too: the next one isn't held up.
#[gpui_kit::test]
fn a_refused_scan_holds_up_no_other(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    let reader = use_reader(Err(Refusal::NoText), cx);
    write(&view, cx, "Kept.", 5);
    scan(&view, "/tmp/sky.png", cx);
    cx.run_until_parked();
    scan(&view, "/tmp/sky.png", cx);
    cx.run_until_parked();
    assert_eq!(reader.asked.lock().unwrap().len(), 2);
    assert_eq!(toast(&view, cx).0, "No text found in that image");
}

// ------------------------------------------------------------ the refusals

/// The helper ran out of time (`ocr::LIMIT`): it was stopped, and the
/// notice says so plainly; the post is left as it was.
#[gpui_kit::test]
fn a_scan_that_runs_out_of_time_says_so(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    use_reader(Err(Refusal::TimedOut), cx);
    write(&view, cx, "Kept.", 5);
    scan(&view, "/tmp/sign.png", cx);
    cx.run_until_parked();
    assert_eq!(editor_text(&view, cx), "Kept.");
    assert_eq!(
        toast(&view, cx),
        (
            "Scan Text took too long".into(),
            "Burrow stopped its text reader after 2 minutes without an answer. Try again: \
             the first scan is the slowest, while macOS loads its text recognition."
                .into()
        )
    );
}

#[gpui_kit::test]
fn no_text_found_changes_nothing(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    use_reader(Ok(vec![]), cx);
    write(&view, cx, "Kept.", 5);
    scan(&view, "/tmp/sky.png", cx);
    cx.run_until_parked();
    assert_eq!(editor_text(&view, cx), "Kept.");
    assert_eq!(toast(&view, cx).0, "No text found in that image");
}

#[gpui_kit::test]
fn a_missing_helper_says_so(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    use_reader(Err(Refusal::Missing), cx);
    write(&view, cx, "Kept.", 5);
    scan(&view, "/tmp/sign.png", cx);
    cx.run_until_parked();
    assert_eq!(editor_text(&view, cx), "Kept.");
    let (title, sub) = toast(&view, cx);
    assert_eq!(title, "Can't scan text");
    assert!(sub.contains("burrow-ocr"), "{sub}");
}

#[gpui_kit::test]
fn an_unreadable_image_is_named(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    use_reader(
        Err(Refusal::Unreadable {
            name: "torn.png".into(),
        }),
        cx,
    );
    write(&view, cx, "Kept.", 5);
    scan(&view, "/tmp/torn.png", cx);
    cx.run_until_parked();
    assert_eq!(editor_text(&view, cx), "Kept.");
    assert_eq!(
        toast(&view, cx),
        (
            "Can't scan that".into(),
            "torn.png couldn't be read as an image.".into()
        )
    );
}

/// A file that isn't an image is refused at once: no notice of reading,
/// and the reader isn't asked.
#[gpui_kit::test]
fn a_file_that_isnt_an_image_is_refused_at_once(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    let reader = use_reader(Ok(notice()), cx);
    write(&view, cx, "Kept.", 5);
    scan(&view, "/tmp/notes.txt", cx);
    assert_eq!(toast(&view, cx).0, "Can't scan that");
    cx.run_until_parked();
    assert!(reader.asked.lock().unwrap().is_empty());
    assert_eq!(editor_text(&view, cx), "Kept.");
}

/// With no post open there's nowhere to put the text: it says so before
/// asking for an image.
#[gpui_kit::test]
fn with_no_post_open_it_asks_for_one(cx: &mut TestAppContext) {
    let (view, _, cx) = setup(cx);
    use_reader(Ok(notice()), cx);
    view.update(cx, |v, _| v.current = None);
    cx.dispatch_action(ScanText);
    cx.run_until_parked();
    assert_eq!(toast(&view, cx).0, "Open or create a post first");
}
