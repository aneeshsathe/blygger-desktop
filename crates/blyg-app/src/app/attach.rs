//! --- writing additions --- Edit › Attach Image or Video… (blygger-studio
//! 0.83's "attach image or video" button, `authoring.tsx:483-491`, other
//! repo: blygger-studio; the parity audit's WP4): a file picker for what a
//! drop or a paste takes. A picked file goes the same way as a dropped one
//! (`upload.rs`: an image made fit and uploaded, or kept on this Mac for a
//! scratch note; a clip checked against the blyg's clip settings, with the
//! JPEG beside it as its poster), into the post at the caret.
//!
//! Nothing handed to the picker, dropped or pasted is dropped silently (the
//! studio's `clip-check.ts`, session 106): a file the blyg can't take is
//! named with the reason, in the studio's words (the web app's
//! `web_clips.rs` says the same). A QuickTime `.mov` (an iPhone's clip) is
//! read whole and its boxes walked, as the studio's `planUpload` does
//! (`clip-check.ts:94-106`, `blyg_core::video_clips::quicktime`): H.264
//! goes up as an MP4 (`video/mp4`, so the blyg names it `.mp4`), and HEVC
//! or a codec the studio can't read is refused with the way out.

use std::path::{Path, PathBuf};

use super::*;

gpui_kit::actions!(blygger, [AttachMedia]);

/// Why `path` can't be attached, in the studio's words; `None` when it can
/// (an image or a clip, by its name, as a drop is judged).
pub(crate) fn refusal(path: &Path) -> Option<String> {
    if vm::mime_for_path(path).is_some() {
        return None;
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "the file".into());
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "mov" {
        return None;
    }
    let kind = if ext.is_empty() {
        "this kind of file".to_string()
    } else {
        format!(".{ext}")
    };
    Some(format!(
        "{name} can't be attached ({kind}): images (PNG, JPEG, GIF, WebP, HEIC, AVIF) and \
         MP4 or WebM clips can."
    ))
}

/// Whether `path` is a QuickTime file by its name (`.mov`, any case): its
/// bytes decide whether it goes ([`quicktime_refusal`]).
pub(crate) fn is_quicktime(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mov"))
}

/// Whether `path` can be attached by its name (an image, a clip or a
/// QuickTime file whose bytes are read next).
pub(crate) fn takes(path: &Path) -> bool {
    refusal(path).is_none()
}

/// Why the QuickTime file at `path`, whose bytes are `bytes` (all of them:
/// `moov` is often at the end), can't go up, in the studio's words; `None`
/// when it is H.264 and goes up as an MP4.
pub(crate) fn quicktime_refusal(path: &Path, bytes: &[u8]) -> Option<String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "the file".into());
    blyg_core::video_clips::quicktime(bytes).refusal(&name)
}

impl MainView {
    /// Hook (`menu_actions`): this file's action.
    pub(super) fn attach_actions(&self, d: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        d.on_action(cx.listener(|this, _: &AttachMedia, window, cx| this.attach_media(window, cx)))
    }

    /// Edit › Attach Image or Video…: the system's file picker.
    pub(crate) fn attach_media(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.current.is_none() {
            return self.show_toast("Open or create a post first", None, cx);
        }
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Attach".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let _ = this.update_in(cx, |v, window, cx| v.attach_paths(paths, window, cx));
        })
        .detach();
    }

    /// Picked files: each the blyg can take goes as a dropped one does, and
    /// each it can't is named with the reason.
    pub(crate) fn attach_paths(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut taken = Vec::new();
        let mut why = Vec::new();
        for p in paths {
            match refusal(&p) {
                Some(r) => why.push(r),
                None => taken.push(p),
            }
        }
        self.upload_paths_saying(taken, why, window, cx);
    }
}
