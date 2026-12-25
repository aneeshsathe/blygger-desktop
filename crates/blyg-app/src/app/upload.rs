//! Pasting into the editor: a web address over selected text becomes a
//! link, and images (pasted or dropped) upload to the blyg's media, shrunk
//! first when they're big (`image_fit`, studio 0.78). --- video clips ---
//! An MP4 or WebM file goes up as it is, with the JPEG of the same name
//! beside it as its poster, checked against the blyg's clip settings first
//! (`Backend::upload_clip`; studio 0.81-0.82). --- upload batch --- Files
//! are judged before anything changes, go up in the order handed in, and
//! what can't go is said last (`upload_plan.rs`).

use super::*;
#[path = "upload_plan.rs"]
pub(crate) mod upload_plan;
use upload_plan::{Placed, Plan};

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
            .filter(|p| super::edit::attach::is_media_name(p))
            .collect();
        if paths.is_empty() {
            return false;
        }
        // A HEIC copied in Finder is named with the reason, as a drop is.
        self.attach_paths(paths, window, cx);
        true
    }

    /// Upload `paths`, a file at a time in their order, then say in one
    /// notice why each that can't go didn't ([`upload_plan::plan`] judges
    /// each). The plan reads the files and the blyg's clip settings off the
    /// UI thread, before anything changes.
    pub(super) fn upload_paths(
        &mut self,
        paths: Vec<std::path::PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.current.is_none() {
            self.show_toast("Open or create a post first", None, cx);
            return;
        }
        let backend = self.backend.clone();
        let planned = cx.background_spawn(async move {
            let clips = if paths.iter().any(|p| upload_plan::is_clip(p)) {
                backend.video_clip_settings().map_err(|e| e.to_string())
            } else {
                Ok(None)
            };
            paths
                .iter()
                .map(|p| upload_plan::plan(p, &clips))
                .collect::<Vec<_>>()
        });
        cx.spawn_in(window, async move |this, cx| {
            let mut said = Vec::new();
            let mut failed = Vec::new();
            for plan in planned.await {
                let upload = this.update_in(cx, |v, window, cx| match plan {
                    Plan::Refused(why) => {
                        said.push(why);
                        None
                    }
                    Plan::Image { bytes, mime } => v.upload_ready(bytes, mime, None, window, cx),
                    Plan::Clip {
                        bytes,
                        mime,
                        poster,
                    } => v.upload_ready(bytes, mime.into(), Some(poster), window, cx),
                });
                match upload {
                    Ok(Some(task)) => failed.extend(task.await),
                    Ok(None) => {}
                    Err(_) => return,
                }
            }
            if said.is_empty() {
                return;
            }
            // Last, so no "Image uploaded" covers it (`authoring.tsx:741-747`).
            said.extend(failed);
            let _ = this.update(cx, |v, cx| v.say_refusals(said, cx));
        })
        .detach();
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
                if let Some(t) = v.upload_ready(bytes, mime, None, window, cx) {
                    t.detach();
                }
            });
        })
        .detach();
    }

    /// Upload `bytes` loose and put it at the caret. `clip` is a video
    /// clip's poster (`Some(None)`: a clip without one), `None` an image.
    /// The upload, which ends with what failed (`None` when it went), or
    /// `None` when nothing was sent.
    fn upload_ready(
        &mut self,
        bytes: Vec<u8>,
        mime: String,
        clip: Option<Option<Vec<u8>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Task<Option<String>>> {
        let Some(id) = self.current.as_ref().map(|c| c.local_id.clone()) else {
            self.show_toast("Open or create a post first", None, cx);
            return None;
        };
        // --- follow-ups --- a scratch note keeps its images on this Mac.
        if clip.is_none() && self.scratch_keep_image(&bytes, &mime, window, cx) {
            return None;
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
            return None;
        }
        // Insert the placeholder at the caret, as an undoable edit (which
        // `settle_placeholder` takes back when the upload ends).
        let (text, cursor) = {
            let s = self.editor.read(cx);
            (s.value().to_string(), s.cursor())
        };
        let (new_text, range) = vm::insert_placeholder(&text, cursor);
        let placed = Placed::new(&text, &new_text, range.clone());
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
        Some(cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |v, window, cx| {
                let editing_same = v.current.as_ref().is_some_and(|c| c.local_id == id);
                let uploaded = result
                    .as_ref()
                    .ok()
                    .map(|(m, inline)| (m.url.clone(), inline.clone()));
                let alt_id = id.clone();
                // Once the placeholder is settled: ask for an image's alt
                // text (--- upkeep ---), or, when the placeholder was
                // deleted before the upload finished, remove the file
                // again (nothing refers to it).
                let then = move |v: &mut MainView,
                                 settled: bool,
                                 window: &mut Window,
                                 cx: &mut Context<MainView>| {
                    let Some((url, inline)) = uploaded else {
                        return;
                    };
                    if !settled {
                        let b = v.backend.clone();
                        cx.background_spawn(async move {
                            let _ = b.delete_media(&url);
                        })
                        .detach();
                    } else if editing_same && !is_clip {
                        v.upkeep_ask_alt(alt_id, inline, window, cx); // --- upkeep ---
                    }
                };
                let markdown = result
                    .as_ref()
                    .ok()
                    .map(|(_, inline)| vm::image_markdown(inline));
                if editing_same {
                    v.settle_placeholder(placed, markdown, then, window, cx);
                } else {
                    let text = v
                        .backend
                        .item(&id)
                        .map(|i| i.content_md)
                        .unwrap_or_default();
                    let new_text = match &result {
                        Ok((_, inline)) => vm::replace_placeholder(&text, inline),
                        Err(_) => placed.taken_out_of(&text),
                    };
                    if let Some(new_text) = &new_text
                        && v.restoring.as_ref() != Some(&id)
                    {
                        let _ = v.backend.save(&id, new_text);
                    }
                    then(v, new_text.is_some(), window, cx);
                }
                match result {
                    Ok((m, _)) => {
                        let ext = m.url.rsplit('.').next().unwrap_or("");
                        let what = if is_clip { "Clip" } else { "Image" };
                        v.show_toast(format!("{what} uploaded ({size_kb} KB {ext})"), None, cx);
                        None
                    }
                    Err(e) => {
                        let failed = format!("Upload failed: {e}");
                        v.show_toast(failed.clone(), None, cx);
                        Some(format!("{failed}."))
                    }
                }
            })
            .ok()
            .flatten()
        }))
    }
}

#[cfg(test)]
#[path = "clip_upload_tests.rs"]
mod clip_upload_tests;
#[cfg(test)]
#[path = "upload_batch_tests.rs"]
mod upload_batch_tests;
