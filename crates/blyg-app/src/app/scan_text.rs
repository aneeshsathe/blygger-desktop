//! --- scan text --- Post › Scan Text… (blygger-studio's scan sheet,
//! `ocr.tsx` and `authoring.tsx:265-430`, other repo: blygger-studio; the
//! parity audit's row 20): pick an image, and the text in it lands at the
//! caret as one edit, cleaned as the studio cleans it (`crate::ocr`).
//!
//! macOS reads it, on this Mac (`ocr::helper`, Vision): the image is never
//! uploaded and nothing is fetched. The read runs off the UI thread, with
//! a notice saying so; if another post is open by the time it's done, that
//! post is left alone and the text goes on the clipboard. Windows has no
//! reader, so the command isn't in its menus or palette
//! (`menu_bar::MAC_ONLY_ACTIONS`), and if it is run anyway it says why.
//!
//! The studio's sheet also offers "insert as a quote"; Burrow inserts the
//! text as it is, as a paste would.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::*;
use crate::ocr::{self, Line, Reader, Refusal};

gpui_kit::actions!(blygger, [ScanText]);

/// The reader Scan Text asks: the system's ([`ocr::system_reader`]) unless
/// a test or a demo scene has put another here.
pub(crate) struct ScanReader(pub Arc<dyn Reader>);

impl Global for ScanReader {}

fn reader(cx: &App) -> Arc<dyn Reader> {
    cx.try_global::<ScanReader>()
        .map(|r| r.0.clone())
        .unwrap_or_else(ocr::system_reader)
}

/// The image being read now, app-wide: one helper at a time. Set when a
/// read starts, and cleared by [`Reading`] when that read ends, however it
/// ends (an answer, a refusal, the limit), even with its window gone.
#[derive(Default, Clone)]
struct UnderWay(Arc<Mutex<Option<String>>>);

impl Global for UnderWay {}

impl UnderWay {
    fn image(&self) -> Option<String> {
        self.0.lock().ok().and_then(|g| g.clone())
    }
}

/// A read under way: dropped when it ends, which frees [`UnderWay`].
struct Reading(UnderWay);

impl Drop for Reading {
    fn drop(&mut self) {
        if let Ok(mut g) = (self.0).0.lock() {
            *g = None;
        }
    }
}

fn under_way(cx: &App) -> Option<String> {
    cx.try_global::<UnderWay>().and_then(UnderWay::image)
}

/// The image the demo scenes "read" (no file: their reader is canned).
const DEMO_IMAGE: &str = "Harbour notice.png";

/// The demo's sign, as Vision would hand back its lines: a heading, a
/// paragraph whose first word breaks at a line's end, and another.
fn demo_lines() -> Vec<Line> {
    let line = |text: &str, y: f64| Line {
        text: text.into(),
        x: 0.08,
        y,
        w: 0.8,
        h: 0.07,
    };
    vec![
        line("HARBOUR NOTICE", 0.06),
        line("The east slipway is closed for re-", 0.2),
        line("pairs until the spring tide. Boats may", 0.29),
        line("use the west ramp.", 0.38),
        line("Ask at the harbour office for a key.", 0.55),
    ]
}

/// Where `text` goes over `old[start..end]` so it is a paragraph of its
/// own: the range to replace, what replaces it, and where in that the
/// text ends (the caret). At each end, text on the same line gets a blank
/// line between (the spaces and tabs beside it go); at a line's start just
/// after text (or a line's end just before it), one newline makes that
/// blank line; next to a blank line already, or the post's start or end,
/// nothing is added.
fn as_paragraph(
    old: &str,
    start: usize,
    end: usize,
    text: &str,
) -> (std::ops::Range<usize>, String, usize) {
    let blank = |line: &str| line.trim().is_empty();
    let spaces: &[char] = &[' ', '\t'];
    let before = &old[..start];
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let (from, lead) = if !blank(&before[line_start..]) {
        (before.trim_end_matches(spaces).len(), "\n\n")
    } else if line_start == 0 {
        (start, "")
    } else {
        let prev = &before[..line_start - 1];
        let prev_line = &prev[prev.rfind('\n').map_or(0, |i| i + 1)..];
        (start, if blank(prev_line) { "" } else { "\n" })
    };
    let after = &old[end..];
    let line_end = after.find('\n').unwrap_or(after.len());
    let (to, trail) = if !blank(&after[..line_end]) {
        (old.len() - after.trim_start_matches(spaces).len(), "\n\n")
    } else if line_end == after.len() {
        (end, "")
    } else {
        let next = &after[line_end + 1..];
        let next_line = &next[..next.find('\n').unwrap_or(next.len())];
        (end, if blank(next_line) { "" } else { "\n" })
    };
    (
        from..to,
        format!("{lead}{text}{trail}"),
        lead.len() + text.len(),
    )
}

impl MainView {
    /// Hook (`menu_actions`): this file's action.
    pub(super) fn scan_text_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        d.on_action(cx.listener(|this, _: &ScanText, window, cx| this.scan_text(window, cx)))
    }

    /// Post › Scan Text…: the system's file picker, then [`Self::scan_image`].
    pub(crate) fn scan_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.current.is_none() {
            return self.show_toast("Open or create a post first", None, cx);
        }
        if !ocr::available() {
            return self.say_scan_refusal(&Refusal::Unsupported, cx);
        }
        if let Some(image) = under_way(cx) {
            return self.say_scan_under_way(&image, cx);
        }
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Scan Text".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update_in(cx, |v, window, cx| v.scan_image(path, window, cx));
        })
        .detach();
    }

    /// Read `image`'s text off the UI thread and put it at the caret of the
    /// post open now. A file that isn't an image is refused at once, and so
    /// is any image while another is being read.
    pub(crate) fn scan_image(
        &mut self,
        image: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.current.as_ref().map(|c| c.local_id.clone()) else {
            return self.show_toast("Open or create a post first", None, cx);
        };
        if let Some(r) = ocr::judge(&image) {
            return self.say_scan_refusal(&r, cx);
        }
        if let Some(other) = under_way(cx) {
            return self.say_scan_under_way(&other, cx);
        }
        let reading = {
            let slot = cx.default_global::<UnderWay>().clone();
            if let Ok(mut g) = slot.0.lock() {
                *g = Some(ocr::name_of(&image));
            }
            Reading(slot)
        };
        self.scan_begun(&image, cx);
        let reader = reader(cx);
        let task = cx.background_spawn(async move {
            let _reading = reading;
            ocr::scan(&*reader, &image)
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |v, window, cx| v.scan_done(&id, result, window, cx));
        })
        .detach();
    }

    /// The notice while it reads (the studio's "reading…"): it stays until
    /// the result replaces it, however long Vision takes.
    fn scan_begun(&mut self, image: &Path, cx: &mut Context<Self>) {
        let name = image
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.show_toast_with(
            format!("Reading the text in {name}…"),
            Some(crate::keymap::hint("On this Mac: the image isn't uploaded.").into()),
            true,
            crate::a11y::Priority::Polite,
            cx,
        );
    }

    /// The read is back: the text at the caret (over a selection, as a
    /// paste) as a paragraph of its own ([`as_paragraph`]), or on the
    /// clipboard when another post is open now.
    fn scan_done(
        &mut self,
        id: &LocalId,
        result: Result<String, Refusal>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = match result {
            Ok(t) => t,
            Err(r) => return self.say_scan_refusal(&r, cx),
        };
        let title = ocr::scanned(ocr::word_count(&text));
        if self.current.as_ref().map(|c| &c.local_id) != Some(id) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            return self.show_toast(
                format!("{title}: copied"),
                Some("Another post is open now, so the text is on the clipboard.".into()),
                cx,
            );
        }
        let (old, sel) = {
            let s = self.editor.read(cx);
            (s.value().to_string(), s.selected_range())
        };
        let start = sel.start.min(sel.end).min(old.len());
        let end = sel.start.max(sel.end).min(old.len());
        let (range, insert, caret) = as_paragraph(&old, start, end, &text);
        let new = format!("{}{insert}{}", &old[..range.start], &old[range.end..]);
        self.splice_editor(&old, &new, Some(range.start + caret), window, cx);
        self.show_toast(title, None, cx);
    }

    fn say_scan_under_way(&mut self, image: &str, cx: &mut Context<Self>) {
        self.show_toast(
            "A scan is under way",
            Some(
                format!("Burrow is still reading the text in {image}: one image at a time.").into(),
            ),
            cx,
        );
    }

    fn say_scan_refusal(&mut self, r: &Refusal, cx: &mut Context<Self>) {
        self.show_toast(r.title(), r.detail().map(Into::into), cx);
    }

    /// `BLYGGER_DEMO=scan-text` (fake mode): the sample draft open and
    /// [`DEMO_IMAGE`] being read, the notice up. `scan-text-done`: the same
    /// image read by a canned reader (the sign's lines, no file), its text
    /// at the end of the draft.
    pub(crate) fn scan_text_demo(
        &mut self,
        done: bool,
        n: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.fake.is_none() {
            return;
        }
        match n {
            0 => {
                self.open(&LocalId("01J9QK3".into()), window, cx);
                self.editor.update(cx, |s, cx| {
                    let end = s.value().len();
                    s.set_selected_range(end..end, cx);
                });
            }
            1 if done => {
                cx.set_global(ScanReader(Arc::new(ocr::Canned(demo_lines()))));
                self.scan_image(PathBuf::from(DEMO_IMAGE), window, cx);
            }
            1 => self.scan_begun(Path::new(DEMO_IMAGE), cx),
            _ => {}
        }
    }
}
