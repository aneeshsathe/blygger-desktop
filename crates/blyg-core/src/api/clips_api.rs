//! --- video clips --- The clip settings on `GET`/`PATCH /api/settings`
//! (studio 0.81-0.82, contracts 7.8.0-7.9.0; shapes in
//! `crate::video_clips`). A studio before 0.81 serves neither key, which
//! reads as "not served". The upload itself is `Api::upload_media_with`.

use serde_json::Value;

use super::Api;
use crate::backend::{CoreError, Result};
use crate::video_clips::ClipSettings;

impl Api {
    /// The clip settings, `Ok(None)` on a blyg that serves none.
    pub fn video_clip_settings(&self) -> Result<Option<ClipSettings>> {
        let v: Option<Value> = Self::optional(self.call("GET", "/api/settings", None))?;
        Ok(v.and_then(|v| ClipSettings::from_settings(&v)))
    }

    /// `PATCH /api/settings` with the clip keys that are `Some` and in
    /// range only; the stored values back.
    pub fn put_video_clip_settings(&self, s: &ClipSettings) -> Result<ClipSettings> {
        let body = s.to_json();
        if body.as_object().is_none_or(|m| m.is_empty()) {
            return Err(CoreError::Other("nothing to change".into()));
        }
        let v = self.call("PATCH", "/api/settings", Some(body))?;
        // The settings changed: what the pull cached of them is read again.
        self.new_pull();
        ClipSettings::from_settings(&v)
            .ok_or_else(|| CoreError::Other("unexpected response from /api/settings".into()))
    }
}
