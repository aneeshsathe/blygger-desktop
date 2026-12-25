//! Pasting into the editor: a web address over selected text becomes a
//! link, and images (pasted or dropped) upload to the blyg's media, shrunk
//! first when they're big (`image_fit`, studio 0.78). --- video clips ---
//! An MP4 or WebM file goes up as it is, with the JPEG of the same name
//! beside it as its poster, checked against the blyg's clip settings first
//! (`Backend::upload_clip`; studio 0.81-0.82).

use super::*;

impl MainView {
    /// A web address pasted over selected text links the text: `[text](url)`.
    pub(super) fn paste_link(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.current.is_none() {
            return false;
        }
        let Some(clip) = cx.read_from_clipboard().and_then(|c| c.text()) else {
            return false;
        };
        let (text, sel) = {
            let s = self.editor.read(cx);
            (s.value().to_string(), s.selected_range())
        };
        let Some((new, caret)) = vm::link_paste(&text, sel, &clip) else {
            return false;
        };
        self.splice_editor(&text, &new, Some(caret), window, cx);
        true
    }

    pub(super) fn paste_image(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(item) = cx.read_from_clipboard() else {
            return false;
        };
        let image = item.entries().iter().find_map(|e| match e {
            ClipboardEntry::Image(img) => Some(img.clone()),
            _ => None,
        });
        if let Some(img) = image {
            let mime = img.format.mime_type();
            self.start_upload(img.bytes, mime.to_string(), window, cx);
            return true;
        }
        // Copied image files arrive as paths.
        let paths: Vec<std::path::PathBuf> = item
            .entries()
            .iter()
            .filter_map(|e| match e {
                ClipboardEntry::ExternalPaths(p) => Some(p.paths().to_vec()),
                _ => None,
            })
            .flatten()
            .filter(|p| super::edit::attach::takes(p))
            .collect();
        if paths.is_empty() {
            return false;
        }
        self.upload_paths(paths, window, cx);
        true
    }

    pub(super) fn upload_paths(
        &mut self,
        paths: Vec<std::path::PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.upload_paths_saying(paths, Vec::new(), window, cx);
    }

    /// Upload `paths`, then say in one toast why each file that can't go
    /// didn't: `refused` (already judged by name) and the QuickTime files
    /// whose video can't be sent.
    pub(super) fn upload_paths_saying(
        &mut self,
        paths: Vec<std::path::PathBuf>,
        mut refused: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for p in paths {
            // A QuickTime file goes up as an MP4 when its video is H.264
            // (`attach::quicktime_refusal`, the studio's `planUpload`).
            let mime = match vm::mime_for_path(&p) {
                Some(m) => m,
                None if super::edit::attach::is_quicktime(&p) => "video/quicktime",
                None => continue,
            };
            match std::fs::read(&p) {
                Ok(bytes) if mime == "video/quicktime" => {
                    match super::edit::attach::quicktime_refusal(&p, &bytes) {
                        Some(why) => refused.push(why),
                        None => {
                            let poster = blyg_core::video_clips::poster_beside(&p);
                            self.upload_ready(bytes, "video/mp4".into(), Some(poster), window, cx)
                        }
                    }
                }
                Ok(bytes) if mime.starts_with("video/") => {
                    let poster = blyg_core::video_clips::poster_beside(&p);
                    self.upload_ready(bytes, mime.to_string(), Some(poster), window, cx)
                }
                Ok(bytes) => self.start_upload(bytes, mime.to_string(), window, cx),
                Err(e) => self.show_toast(format!("Couldn't read {}: {e}", p.display()), None, cx),
            }
        }
        if !refused.is_empty() {
            self.show_toast("Can't attach that", Some(refused.join(" ").into()), cx);
        }
    }

    /// --- image resize --- An image is made fit to upload first, off the UI
    /// thread (`image_fit`: 2400 px on its longest side, 5 MB), then
    /// uploaded, or kept on this Mac for a scratch note.
    pub(super) fn start_upload(
        &mut self,
        bytes: Vec<u8>,
        mime: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.current.is_none() {
            self.show_toast("Open or create a post first", None, cx);
            return;
        }
        let fitted = cx.background_spawn(async move { crate::image_fit::fit(bytes, &mime) });
        cx.spawn_in(window, async move |this, cx| {
            let (bytes, mime) = fitted.await;
            let _ = this.update_in(cx, |v, window, cx| {
                v.upload_ready(bytes, mime, None, window, cx)
            });
        })
        .detach();
    }

    /// Upload `bytes` loose and put it at the caret. `clip` is a video
    /// clip's poster (`Some(None)`: a clip without one), `None` an image.
    fn upload_ready(
        &mut self,
        bytes: Vec<u8>,
        mime: String,
        clip: Option<Option<Vec<u8>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.current.as_ref().map(|c| c.local_id.clone()) else {
            self.show_toast("Open or create a post first", None, cx);
            return;
        };
        // --- follow-ups --- a scratch note keeps its images on this Mac.
        if clip.is_none() && self.scratch_keep_image(&bytes, &mime, window, cx) {
            return;
        }
        // A scratch note lives on this Mac only; a clip goes to the blyg.
        if clip.is_some()
            && self
                .current
                .as_ref()
                .is_some_and(|c| c.status == blyg_core::Status::Scratch)
        {
            self.show_toast(
                "A scratch note keeps no clips",
                Some("Make it a draft first, then add the clip".into()),
                cx,
            );
            return;
        }
        // Insert the placeholder at the caret, as an undoable edit.
        let (text, cursor) = {
            let s = self.editor.read(cx);
            (s.value().to_string(), s.cursor())
        };
        let (new_text, range) = vm::insert_placeholder(&text, cursor);
        self.splice_editor(&text, &new_text, Some(range.end), window, cx);
        let size_kb = bytes.len().div_ceil(1024);
        let backend = self.backend.clone();
        // Uploaded *unattached*: the Worker appends every attachment to the
        // public page, so an attached image that's also inline would show
        // twice. Inline, it shows once, where it was pasted.
        let is_clip = clip.is_some();
        let task = cx.background_spawn(async move {
            let r = match clip {
                Some(poster) => backend.upload_clip(bytes, poster),
                None => backend.upload_media(bytes, &mime, None, None),
            };
            // The text gets the absolute URL: the Worker renders a relative
            // `media/…` page-relative, which breaks under /f/<id>/.
            r.map(|m| {
                let inline = crate::vm::absolute_url(&m.url, backend.base_url().as_deref())
                    .unwrap_or_else(|| m.url.clone());
                (m, inline)
            })
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |v, window, cx| {
                let editing_same = v.current.as_ref().is_some_and(|c| c.local_id == id);
                let text = if editing_same {
                    v.editor.read(cx).value().to_string()
                } else {
                    v.backend
                        .item(&id)
                        .map(|i| i.content_md)
                        .unwrap_or_default()
                };
                let replaced = match &result {
                    Ok((_, inline)) => vm::replace_placeholder(&text, inline),
                    Err(_) => vm::remove_placeholder(&text),
                };
                // --- upkeep --- once the image is in place, ask for its alt text.
                let alt_for = result
                    .as_ref()
                    .ok()
                    .filter(|_| replaced.is_some() && editing_same && !is_clip)
                    .map(|(_, inline)| inline.clone());
                // The placeholder was deleted before the upload finished:
                // nothing refers to the file, so remove it again.
                if replaced.is_none()
                    && let Ok((m, _)) = &result
                {
                    let (b, url) = (v.backend.clone(), m.url.clone());
                    cx.background_spawn(async move {
                        let _ = b.delete_media(&url);
                    })
                    .detach();
                }
                if let Some(new_text) = replaced {
                    if editing_same {
                        v.splice_editor(&text, &new_text, None, window, cx);
                    } else if v.restoring.as_ref() != Some(&id) {
                        let _ = v.backend.save(&id, &new_text);
                    }
                }
                match result {
                    Ok((m, _)) => {
                        let ext = m.url.rsplit('.').next().unwrap_or("");
                        let what = if is_clip { "Clip" } else { "Image" };
                        v.show_toast(format!("{what} uploaded ({size_kb} KB {ext})"), None, cx)
                    }
                    Err(e) => v.show_toast(format!("Upload failed: {e}"), None, cx),
                }
                if let Some(url) = alt_for {
                    v.upkeep_ask_alt(id.clone(), url, window, cx); // --- upkeep ---
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
#[path = "clip_upload_tests.rs"]
mod clip_upload_tests;
#[cfg(test)]
#[path = "upload_batch_tests.rs"]
mod upload_batch_tests;
