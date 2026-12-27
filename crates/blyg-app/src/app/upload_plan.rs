//! --- upload batch --- What files handed to the editor (dropped, pasted or
//! attached) come to, decided before anything changes (the 0.39.0 user
//! test: a refused clip still put a placeholder in the draft, and Undo
//! brought it back).
//!
//! - **The plan** ([`plan`]) runs off the UI thread, a file at a time in
//!   the order they were handed in, in the studio's order
//!   (blygger-studio v0.83.0, other repo: blygger-studio:
//!   `src/ui/clip-check.ts:83-103`): the kind by its name, then for a clip
//!   whether clips are on, its size from the file's metadata (a clip over
//!   the limit is never read), then what's inside (a QuickTime file's codec,
//!   an MP4's or WebM's bytes). An image is read and made fit
//!   (`image_fit`) there too.
//! - **Refusals** are said last, after the batch's uploads, all in one
//!   notice that stays until it's dismissed (`authoring.tsx:741-747`).
//! - **A placeholder** ([`Placed`]) that has to go comes out with no trace:
//!   through the editor's own Undo when nothing changed since it went in,
//!   else its own span, the spaces it took put back.

use std::ops::Range;
use std::path::Path;

use blyg_core::video_clips::{self, ClipSettings, Refusal};
use gpui_kit::base::input::{Redo, Undo};

use super::*;
use crate::app::edit::attach;

/// What one handed file comes to.
pub(crate) enum Plan {
    /// An image, made fit to upload.
    Image { bytes: Vec<u8>, mime: String },
    /// A clip of type `mime`, with its poster.
    Clip {
        bytes: Vec<u8>,
        mime: &'static str,
        poster: Option<Vec<u8>>,
    },
    /// Why it can't go, said with the batch's other refusals.
    Refused(String),
}

/// Where Burrow's own clip settings are, said after a refusal they decide.
const LARGEST_CLIP: &str =
    "Burrow sets this blyg's limit in Settings › Video clips › Largest clip.";
const CLIPS_HELD: &str = "Burrow turns them on in Settings › Video clips › Clips this blyg holds.";

/// A file's name, without its folder (a refusal names the file alone).
pub(crate) fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "the file".into())
}

/// Whether `path` is a clip by its name (an MP4, a WebM or a QuickTime
/// file): the blyg's clip settings are read for the batch when one is.
pub(crate) fn is_clip(path: &Path) -> bool {
    attach::is_quicktime(path) || vm::mime_for_path(path).is_some_and(|m| m.starts_with("video/"))
}

fn couldnt_read(path: &Path, e: &std::io::Error) -> String {
    format!("Couldn't read {}: {e}.", name_of(path))
}

/// What `path` comes to, under the blyg's clip settings (`clips`: read
/// once for the batch; `Ok(None)` a blyg that takes none). Blocking: it
/// reads the file, so it runs off the UI thread.
pub(crate) fn plan(path: &Path, clips: &Result<Option<ClipSettings>, String>) -> Plan {
    if let Some(why) = attach::refusal(path) {
        return Plan::Refused(why);
    }
    let name = name_of(path);
    if !is_clip(path) {
        let mime = vm::mime_for_path(path).unwrap_or("application/octet-stream");
        return match std::fs::read(path) {
            Ok(bytes) => {
                let (bytes, mime) = crate::image_fit::fit(bytes, mime);
                Plan::Image { bytes, mime }
            }
            Err(e) => Plan::Refused(couldnt_read(path, &e)),
        };
    }
    let s = match clips {
        Ok(Some(s)) => s,
        Ok(None) => {
            return Plan::Refused(format!(
                "{name} can't be attached: {}.",
                Refusal::NotServed.message()
            ));
        }
        Err(e) => {
            return Plan::Refused(format!(
                "{name} can't be attached: Burrow couldn't read your blyg's clip settings ({e})."
            ));
        }
    };
    // Clips on, then the size, then what's inside (`clip-check.ts:90-102`).
    if s.max == Some(0) {
        return Plan::Refused(format!("{} {CLIPS_HELD}", video_clips::turned_off(&name)));
    }
    let poster = video_clips::poster_beside(path);
    let len = match std::fs::metadata(path) {
        Ok(m) => m.len(),
        Err(e) => return Plan::Refused(couldnt_read(path, &e)),
    };
    let poster_len = poster.as_ref().map_or(0, Vec::len);
    if video_clips::fits(usize::try_from(len).unwrap_or(usize::MAX), poster_len, s).is_err() {
        let mb = s.mb.unwrap_or(7);
        return Plan::Refused(format!(
            "{} {LARGEST_CLIP}",
            video_clips::too_big(&name, len, mb)
        ));
    }
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => return Plan::Refused(couldnt_read(path, &e)),
    };
    if attach::is_quicktime(path) {
        // H.264 goes up as an MP4 (`attach::quicktime_refusal`).
        return match attach::quicktime_refusal(path, &bytes) {
            Some(why) => Plan::Refused(why),
            None => Plan::Clip {
                bytes,
                mime: "video/mp4",
                poster,
            },
        };
    }
    match video_clips::sniff(&bytes) {
        Some(mime) => Plan::Clip {
            bytes,
            mime,
            poster,
        },
        None => Plan::Refused(format!(
            "{name} can't be attached: {}.",
            Refusal::NotAClip.message()
        )),
    }
}

/// An upload's placeholder as it went in: the text before and after, its
/// range in the after, and what it took of the text around the caret (the
/// spaces `was`, given way to `lead` and `trail`).
pub(crate) struct Placed {
    before: String,
    after: String,
    at: Range<usize>,
    lead: String,
    trail: String,
    was: String,
}

impl Placed {
    /// The placeholder at `at` in `after`, put into `before`.
    pub(crate) fn new(before: &str, after: &str, at: Range<usize>) -> Self {
        let mut p = before
            .bytes()
            .zip(after.bytes())
            .take_while(|(a, b)| a == b)
            .count()
            .min(at.start);
        while !before.is_char_boundary(p) || !after.is_char_boundary(p) {
            p -= 1;
        }
        let mut q = before
            .bytes()
            .rev()
            .zip(after.bytes().rev())
            .take_while(|(a, b)| a == b)
            .count()
            .min(after.len() - at.end)
            .min(before.len() - p);
        while !before.is_char_boundary(before.len() - q) || !after.is_char_boundary(after.len() - q)
        {
            q -= 1;
        }
        Placed {
            before: before.to_string(),
            after: after.to_string(),
            lead: after[p..at.start].to_string(),
            trail: after[at.end..after.len() - q].to_string(),
            was: before[p..before.len() - q].to_string(),
            at,
        }
    }

    /// `text` with the placeholder out, the spaces it took put back (or,
    /// when the text round it changed, the placeholder and the blank line
    /// after it); `None` when it's gone already.
    pub(crate) fn taken_out_of(&self, text: &str) -> Option<String> {
        let r = vm::find_placeholder(text)?;
        if text[..r.start].ends_with(&self.lead) && text[r.end..].starts_with(&self.trail) {
            let from = r.start - self.lead.len();
            let to = r.end + self.trail.len();
            return Some(format!("{}{}{}", &text[..from], self.was, &text[to..]));
        }
        vm::remove_placeholder(text)
    }

    /// Where a caret at `c` in the text right after it went in is once
    /// `markdown` is in its place: after it, when it was in or after it.
    fn caret_with(&self, c: usize, markdown: &str) -> usize {
        if c <= self.at.start {
            c
        } else if c >= self.at.end {
            c - self.at.len() + markdown.len()
        } else {
            self.at.start + markdown.len()
        }
    }

    /// Where a caret at `c` in the text right after it went in is once
    /// it's out again: after the spaces it took, when it was in its span.
    fn caret_without(&self, c: usize) -> usize {
        let from = self.at.start - self.lead.len();
        let to = self.at.end + self.trail.len();
        if c <= from {
            c
        } else if c >= to {
            c - (to - from) + self.was.len()
        } else {
            from + self.was.len()
        }
    }

    /// The text right after it went in, with `markdown` in its place.
    fn after_with(&self, markdown: &str) -> String {
        format!(
            "{}{markdown}{}",
            &self.after[..self.at.start],
            &self.after[self.at.end..]
        )
    }
}

/// While set, the app's own Undo and Redo (`app/undo.rs`) stand aside: an
/// undo sent to the editor that it has nothing for mustn't take back one
/// of the app's commands.
pub(crate) struct EditorUndoOnly;

impl Global for EditorUndoOnly {}

impl MainView {
    /// Settle `placed` in the open editor: put `markdown` in its place, or
    /// (`None`) take it out, then call `then` with whether there was a
    /// placeholder to settle. When the text is as the placeholder left it,
    /// the editor's own Undo takes the placeholder back first, so it never
    /// returns on an Undo: a failed upload leaves no undo step and no
    /// change in the spaces, and an image that lands is one step. Else (the
    /// writer typed meanwhile) the placeholder's own span is replaced. The
    /// Undo is sent once this update is over (it passes through the main
    /// view's own actions).
    pub(super) fn settle_placeholder(
        &mut self,
        placed: Placed,
        markdown: Option<String>,
        then: impl FnOnce(&mut Self, bool, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if *self.editor.read(cx).value() != placed.after {
            let settled = self.settle_in_span(&placed, markdown.as_deref(), window, cx);
            return then(self, settled, window, cx);
        }
        let focus = self.editor.read(cx).focus_handle(cx);
        let editor = self.editor.clone();
        // Undo puts the caret back where it was before the placeholder; it
        // goes where it is now, moved by what changes.
        let caret = self.editor.read(cx).cursor();
        let view = cx.entity();
        window.defer(cx, move |window, cx| {
            cx.set_global(EditorUndoOnly);
            focus.dispatch_action(&Undo, window, cx);
            let undone = editor.read(cx).value().to_string();
            if undone != placed.before && undone != placed.after {
                // Undo took back something else: put it back.
                focus.dispatch_action(&Redo, window, cx);
            }
            cx.remove_global::<EditorUndoOnly>();
            view.update(cx, |v, cx| {
                let settled = if undone == placed.before {
                    match &markdown {
                        Some(md) => {
                            let with = placed.after_with(md);
                            let at = placed.caret_with(caret, md);
                            v.splice_editor(&placed.before, &with, Some(at), window, cx);
                        }
                        None => {
                            let at = placed.caret_without(caret).min(placed.before.len());
                            v.editor
                                .update(cx, |s, cx| s.set_selected_range(at..at, cx));
                            v.after_edit(cx);
                        }
                    }
                    true
                } else {
                    v.settle_in_span(&placed, markdown.as_deref(), window, cx)
                };
                then(v, settled, window, cx);
            });
        });
    }

    /// [`settle_placeholder`](Self::settle_placeholder) in the
    /// placeholder's own span, as an edit of its own.
    fn settle_in_span(
        &mut self,
        placed: &Placed,
        markdown: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let now = self.editor.read(cx).value().to_string();
        let new = match markdown {
            Some(md) => vm::find_placeholder(&now)
                .map(|r| format!("{}{md}{}", &now[..r.start], &now[r.end..])),
            None => placed.taken_out_of(&now),
        };
        match new {
            Some(new) => {
                self.splice_editor(&now, &new, None, window, cx);
                true
            }
            None => false,
        }
    }

    /// The batch's refusals, said last and kept until dismissed: a
    /// sentence of the studio's runs to some 200 characters.
    pub(super) fn say_refusals(&mut self, said: Vec<String>, cx: &mut Context<Self>) {
        self.show_toast_with(
            "Can't attach that",
            Some(said.join(" ").into()),
            true,
            crate::a11y::Priority::Polite,
            cx,
        );
    }

    /// `BLYGGER_DEMO=clip-refused` (fake mode): clips on (7 MB), a draft
    /// open, then two iPhone clips handed to the editor as Edit › Attach
    /// Image or Video… hands them ([`demo_clips`]): one HEVC, one H.264
    /// over the limit. Nothing goes, and "Can't attach that" names both.
    pub(crate) fn clip_refused_demo(
        &mut self,
        n: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(fake) = self.fake.clone() else {
            return;
        };
        match n {
            0 => {
                fake.set_clip_settings(Some(ClipSettings {
                    mb: Some(7),
                    max: Some(100),
                    ceiling: Some(49),
                }));
                self.open(&blyg_core::LocalId("01J9QK3".into()), window, cx);
            }
            1 => match demo_clips() {
                Ok(paths) => self.attach_paths(paths, window, cx),
                Err(e) => self.show_toast(format!("Couldn't make the sample clips: {e}"), None, cx),
            },
            _ => {}
        }
    }
}

/// The sample clips of `clip-refused`, made in a folder of the system's
/// temporary one (never a real file): "Lin at the lake.mov", HEVC, and
/// "Harbour walk.mov", H.264 at 12 MB (the size a sparse file's metadata
/// says: a clip over the limit is never read, `plan`).
fn demo_clips() -> std::io::Result<Vec<std::path::PathBuf>> {
    let dir = std::env::temp_dir().join(format!("burrow-demo-clips-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let hevc = dir.join("Lin at the lake.mov");
    std::fs::write(&hevc, demo_mov(b"hvc1"))?;
    let big = dir.join("Harbour walk.mov");
    std::fs::write(&big, demo_mov(b"avc1"))?;
    std::fs::OpenOptions::new()
        .write(true)
        .open(&big)?
        .set_len(12 * 1024 * 1024)?;
    Ok(vec![hevc, big])
}

/// A QuickTime file as an iPhone writes one, as the tests make it
/// (`attach_mov_tests.rs`): `ftyp qt  `, the media data, then `moov` with
/// one video track whose first sample entry is `codec`.
fn demo_mov(codec: &[u8; 4]) -> Vec<u8> {
    fn qt_box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut b = u32::try_from(body.len() + 8)
            .unwrap_or(u32::MAX)
            .to_be_bytes()
            .to_vec();
        b.extend_from_slice(kind);
        b.extend_from_slice(body);
        b
    }
    let mut hdlr = vec![0u8; 8];
    hdlr.extend_from_slice(b"vide");
    hdlr.extend_from_slice(&[0u8; 12]);
    let mut stsd = vec![0, 0, 0, 0, 0, 0, 0, 1];
    stsd.extend_from_slice(&qt_box(codec, &[0u8; 8]));
    let minf = qt_box(b"minf", &qt_box(b"stbl", &qt_box(b"stsd", &stsd)));
    let mdia = qt_box(b"mdia", &[qt_box(b"hdlr", &hdlr), minf].concat());
    let moov = qt_box(b"moov", &qt_box(b"trak", &mdia));
    [
        qt_box(b"ftyp", b"qt  \0\0\0\0qt  "),
        qt_box(b"mdat", &[0u8; 64]),
        moov,
    ]
    .concat()
}
