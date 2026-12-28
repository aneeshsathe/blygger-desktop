//! --- video clips --- and --- impyrt sources --- (studio 0.81-0.83) on
//! the sample blyg: its clip settings, a clip upload checked as the studio
//! checks one, and whether it reads the names in an `impyrt` scope.

use blyg_core::video_clips::{self, ClipSettings, Refusal};

use super::*;

impl FakeBackend {
    pub(super) fn names_impyrt_sources(&self) -> bool {
        self.lock().names_sources
    }

    /// The sample blyg resolves every name it's given, unless a test says
    /// otherwise.
    pub(super) fn unresolved_sources(&self, id: &LocalId) -> Vec<String> {
        self.lock().unresolved.get(id).cloned().unwrap_or_default()
    }

    pub(super) fn video_clip_settings(&self) -> Result<Option<ClipSettings>> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        Ok(self.lock().clips.clone())
    }

    /// A partial write: only the keys that are `Some` (and in range) change.
    pub(super) fn save_video_clip_settings(&self, s: &ClipSettings) -> Result<ClipSettings> {
        simulate_latency(self.timing.network);
        self.remote_guard()?;
        let mut st = self.lock();
        let Some(kept) = st.clips.as_mut() else {
            return Err(CoreError::Other(Refusal::NotServed.message()));
        };
        if let Some(n) = s.mb {
            if !(1..=kept.ceiling_mb()).contains(&n) {
                return Err(CoreError::Rejected {
                    status: 400,
                    message: format!("videoClipMb must be 1-{}", kept.ceiling_mb()),
                    details: vec![],
                });
            }
            kept.mb = Some(n);
        }
        if let Some(n) = s.max.filter(|n| *n <= video_clips::CLIPS_MAX) {
            kept.max = Some(n);
        }
        Ok(kept.clone())
    }

    pub(super) fn upload_clip(&self, bytes: Vec<u8>, poster: Option<Vec<u8>>) -> Result<MediaRef> {
        let refuse = |message: String| CoreError::Rejected {
            status: 400,
            message,
            details: vec![],
        };
        if poster.as_ref().is_some_and(|p| !video_clips::poster_ok(p)) {
            return Err(refuse("a poster is a JPEG of at most 256 KB".into()));
        }
        let settings = self.video_clip_settings()?.unwrap_or_default();
        let mime = video_clips::check(&bytes, poster.as_ref().map_or(0, Vec::len), &settings)
            .map_err(|r| refuse(r.message()))?;
        let m = self.upload_media(bytes, mime, None, None)?;
        // A clip with a poster is stored as `….p.mp4` (studio 0.82).
        Ok(match poster {
            Some(_) => MediaRef {
                url: m
                    .url
                    .replacen(".mp4", ".p.mp4", 1)
                    .replacen(".webm", ".p.webm", 1),
                mime: m.mime,
            },
            None => m,
        })
    }
}

/// --- video clips --- The remote id of [`FakeBackend::add_clip_post`]'s post.
pub const CLIP_POST: &str = "01k2rue0c11p0000000000001";

impl FakeBackend {
    /// --- video clips --- The `rd-clip` scene and its tests: a fragment
    /// from Rue with a clip and its poster, as Rue's blyg (studio 0.82)
    /// publishes one, newest of all. The clip isn't served anywhere.
    pub fn add_clip_post(&self) -> Option<RemoteId> {
        let sink = {
            let mut st = self.lock();
            let mut r = st
                .rd
                .reading
                .iter()
                .find(|r| r.remote_id == super::reading_seed::RUE_TRUST)?
                .clone();
            let clip = format!(
                "{}media/01k2rue0c11p0000000000001/{}.p",
                r.origin,
                "4f1c".repeat(16)
            );
            r.remote_id = RemoteId::from(CLIP_POST);
            r.kind = Kind::Fragment;
            r.version = 1;
            r.read_version = None;
            r.content_md = format!(
                "The harbour at low tide, walked end to end.\n\n![the harbour]({clip}.mp4)\n"
            );
            r.content_html = format!(
                "<p>The harbour at low tide, walked end to end.</p>\n\
                 <p><video src=\"{clip}.mp4\" poster=\"{clip}.jpg\" controls=\"\" \
                 preload=\"metadata\" playsinline=\"\"><a href=\"{clip}.mp4\">the harbour</a>\
                 </video></p>\n"
            );
            r.page = Some(format!("f/{}", r.remote_id));
            r.thumb = None;
            r.transclusions = Vec::new();
            r.stub_of = None;
            r.forked_from = None;
            let now = chrono::Utc::now().to_rfc3339();
            r.created = Some(now.clone());
            r.updated = Some(now.clone());
            r.observed_at = now;
            let id = r.remote_id.clone();
            st.rd.reading.push(r);
            (st.sink.clone(), id)
        };
        Self::emit(&sink.0, CoreEvent::ReadingChanged);
        Some(sink.1)
    }
}
