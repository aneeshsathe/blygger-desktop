//! --- video clips --- The web composer's "attach image or video"
//! (blygger-studio 0.83 `authoring.tsx:483-491`, other repo:
//! blygger-studio). A clip handed to the picker, a paste or a drop is
//! checked as the desktop checks one, by `blyg_core::video_clips` (its
//! type by its first bytes, clips on, its size under the blyg's
//! `videoClipMb`, read with the settings), before anything is sent; a
//! refusal is said in the studio's words (`src/ui/clip-check.ts`, other
//! repo: blygger-studio). The page then picks a poster as the studio does
//! (`www/clip-poster.js`), sends both to `POST /api/media` (same-origin,
//! `inline`), and puts `![](url)` where the placeholder was, through the
//! image path's `w_upload_answer`.
//!
//! QuickTime (an iPhone's `.mov`) as the studio takes it
//! (`clip-check.ts:94-106`): checked for clips on and its size from what
//! the browser says, then (`{plan: "whole"}`) read whole and its boxes
//! walked (`video_clips::quicktime`, `w_clip_quicktime`): H.264 goes up as
//! `.mp4`, HEVC and the rest are refused in the studio's words. Only MP4,
//! WebM and QuickTime are clips: Matroska or 3GP is refused, as the studio
//! refuses it, even where its bytes would pass for WebM or MP4.

use blyg_core::video_clips::{self, ClipSettings, Refusal};
use serde_json::json;
use wasm_bindgen::prelude::*;

use crate::Burrow;

/// What the file picker offers: any image (one the blyg doesn't take is
/// re-encoded, as before), and the clips the studio takes.
const ACCEPT: &str = "image/*,video/mp4,video/webm,video/quicktime,.mov";

/// The clip types the studio takes as they are (`CLIP_TYPES`).
const CLIP_TYPES: [&str; 2] = ["video/mp4", "video/webm"];

/// The studio's own count: one decimal, none when it's whole.
fn megabytes(size: f64) -> String {
    let s = format!("{:.1}", size / 1024.0 / 1024.0);
    s.strip_suffix(".0").map(str::to_string).unwrap_or(s)
}

fn refuse(why: String) -> String {
    json!({ "plan": "refuse", "why": why }).to_string()
}

impl Burrow {
    fn w_clip_settings(&self) -> ClipSettings {
        ClipSettings::from_settings(&self.w_settings()).unwrap_or_default()
    }

    /// A refusal in the studio's words.
    fn clip_refusal(&self, name: &str, size: f64, r: Refusal) -> String {
        match r {
            Refusal::TooBig { mb } => refuse(format!(
                "{name} is {} MB; clips may be at most {mb} MB. Trim it, or put it on a video \
                 service like YouTube and link to it.",
                megabytes(size)
            )),
            r => refuse(format!("{name} can't be attached: {}.", r.message())),
        }
    }
}

#[wasm_bindgen]
impl Burrow {
    /// The file input's `accept`.
    pub fn w_upload_accept() -> String {
        ACCEPT.into()
    }

    /// Whether a file that isn't an image can go up as a clip:
    /// `{plan: "clip", mime, ext}`, or `{plan: "refuse", why}`. `head` is
    /// the file's first bytes (a dozen are enough), `size` its length.
    pub fn w_clip_plan(&self, mime: &str, name: &str, size: f64, head: &[u8]) -> String {
        if !self.is_live() {
            return refuse(
                "Adding a clip needs your blyg: this is the demo, with nowhere to put it.".into(),
            );
        }
        if self.offline {
            return refuse(
                "Adding a clip needs a connection. Your text is kept; add it when you're back."
                    .into(),
            );
        }
        let mime = mime.trim().to_ascii_lowercase();
        let name = match name.trim() {
            "" => "the file",
            n => n,
        };
        let ext = name
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        // The studio's `isQuickTime`: its type says so, or no type and a
        // `.mov` name.
        let quicktime = mime == "video/quicktime" || (mime.is_empty() && ext == "mov");
        let said_clip = CLIP_TYPES.contains(&mime.as_str())
            || (mime.is_empty() && video_clips::mime_for_ext(&ext).is_some());
        if !said_clip && !quicktime {
            let kind = if !mime.is_empty() {
                mime
            } else if !ext.is_empty() {
                format!(".{ext}")
            } else {
                "this kind of file".into()
            };
            return refuse(format!(
                "{name} can't be attached ({kind}): images (PNG, JPEG, GIF, WebP, SVG) and MP4 \
                 or WebM clips can."
            ));
        }
        if !self.w_settings_read() {
            return refuse(format!(
                "{name} can't be attached yet: Settings are still loading. Try again in a moment."
            ));
        }
        let s = self.w_clip_settings();
        if quicktime {
            // Clips on and the size first, as the studio checks them; then
            // the page reads the file whole for its codec.
            let checked = match (s.mb, s.max) {
                (None, None) => Err(Refusal::NotServed),
                (_, Some(0)) => Err(Refusal::Off),
                _ => video_clips::fits(size.max(0.0) as usize, 0, &s),
            };
            return match checked {
                Ok(()) => json!({ "plan": "whole" }).to_string(),
                Err(r) => self.clip_refusal(name, size, r),
            };
        }
        match video_clips::check_head(head, size.max(0.0) as usize, 0, &s) {
            Ok(mime) => json!({
                "plan": "clip",
                "mime": mime,
                "ext": if mime == "video/webm" { "webm" } else { "mp4" },
            })
            .to_string(),
            Err(r) => self.clip_refusal(name, size, r),
        }
    }

    /// A QuickTime file read whole (after `w_clip_plan` said `whole`):
    /// `{plan: "clip", mime: "video/mp4", ext: "mp4"}` for H.264, or
    /// `{plan: "refuse", why}`.
    pub fn w_clip_quicktime(&self, name: &str, bytes: &[u8]) -> String {
        let name = match name.trim() {
            "" => "the file",
            n => n,
        };
        let plan = video_clips::quicktime(bytes);
        match plan.refusal(name) {
            Some(why) => refuse(why),
            None => json!({ "plan": "clip", "mime": "video/mp4", "ext": "mp4" }).to_string(),
        }
    }

    /// Whether `poster` goes up with a clip of `clip_size` bytes: a JPEG of
    /// at most 256 KB that leaves the two under the blyg's limit. Else the
    /// clip goes without one and plays from its first frame.
    pub fn w_clip_poster_ok(&self, clip_size: f64, poster: &[u8]) -> bool {
        video_clips::poster_ok(poster)
            && video_clips::fits(
                clip_size.max(0.0) as usize,
                poster.len(),
                &self.w_clip_settings(),
            )
            .is_ok()
    }
}
