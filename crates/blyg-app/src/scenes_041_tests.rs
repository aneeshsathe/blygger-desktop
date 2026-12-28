//! --- 0.41 scenes --- Post › Scan Text…'s demo scenes (`scenes.rs`), on
//! the fake blyg with the demo's own reader standing in for the helper
//! (a sign's words; no image is read):
//!
//! - `scan-text`: the sample draft open and an image being read: the
//!   notice saying so.
//! - `scan-text-done`: the same image read: its text at the caret, cleaned
//!   (the broken word joined, the paragraphs kept), a paragraph of its
//!   own after the draft's last sentence, and "Scanned … words".
//!
//! And `cm-link` (`composer/demo.rs`), which `scripts/docs-screenshots.sh`
//! found showing no picker: `See also [[gar` typed, the `[[` picker open.

use gpui_kit::{Entity, TestAppContext, VisualTestContext};

use crate::app::MainView;
use crate::hig_visual_tests::hit_walk_tests::{CONNECTED, init, window};
use crate::scenes::Scene;
use crate::test_wait::settle_drawn;

fn play<'a>(
    name: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<MainView>, &'a mut VisualTestContext) {
    let scene = Scene::parse(name).unwrap_or_else(|e| panic!("{e}"));
    let (fake, prefs) = init(CONNECTED, cx);
    let (view, cx) = window(fake.clone(), Some(fake), prefs, cx);
    for n in 0..3 {
        view.update_in(cx, |v, window, cx| v.demo_step(scene, n, window, cx));
        settle_drawn(cx);
    }
    (view, cx)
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

#[gpui_kit::test]
fn scan_text_shows_the_image_being_read(cx: &mut TestAppContext) {
    let (view, cx) = play("scan-text", cx);
    assert_eq!(
        toast(&view, cx),
        (
            "Reading the text in Harbour notice.png…".into(),
            crate::keymap::hint("On this Mac: the image isn't uploaded.").into()
        )
    );
}

#[gpui_kit::test]
fn scan_text_done_puts_the_signs_words_in_the_draft(cx: &mut TestAppContext) {
    let (view, cx) = play("scan-text-done", cx);
    let text = view.read_with(cx, |v, cx| v.editor.read(cx).value().to_string());
    assert!(
        text.contains(
            "The east slipway is closed for repairs until the spring tide. Boats may use \
             the west ramp.\n\nAsk at the harbour office for a key."
        ),
        "{text}"
    );
    // Its own paragraph, not glued to the sentence the caret was after.
    assert!(!text.contains(".HARBOUR"), "{text}");
    assert!(text.contains(".\n\nHARBOUR NOTICE\n\n"), "{text}");
    let (title, _) = toast(&view, cx);
    assert!(
        title.starts_with("Scanned ") && title.ends_with(" words"),
        "{title}"
    );
}

/// `cm-link`: `See also [[gar` in the editor, and the link picker open on
/// it. A typed `[[` opens it only with `bracket-picker = on` (the default,
/// `quotes`, leaves it as text since 0.21.0, #53), so the scene plays with
/// that setting, as the tour's picker step says.
#[gpui_kit::test]
fn cm_link_shows_the_link_picker(cx: &mut TestAppContext) {
    let (view, cx) = play("cm-link", cx);
    let text = view.read_with(cx, |v, cx| v.editor.read(cx).value().to_string());
    assert!(text.ends_with("\n\nSee also [[gar"), "{text:?}");
    let open = view.read_with(cx, |v, cx| v.assist.read(cx).picker_open());
    assert!(open, "the [[ picker is open");
}

/// `cm-quote`: `![[` on a line of its own, and the quote picker open.
#[gpui_kit::test]
fn cm_quote_shows_the_quote_picker(cx: &mut TestAppContext) {
    let (view, cx) = play("cm-quote", cx);
    let text = view.read_with(cx, |v, cx| v.editor.read(cx).value().to_string());
    assert!(text.ends_with("\n\n![["), "{text:?}");
    let open = view.read_with(cx, |v, cx| v.assist.read(cx).picker_open());
    assert!(open, "the ![[ picker is open");
}

