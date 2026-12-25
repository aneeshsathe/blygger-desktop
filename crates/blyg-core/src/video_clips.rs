//! --- video clips --- Short clips (studio 0.81-0.82, contracts 7.8.0 and
//! 7.9.0; studio ROADMAP row 190): an MP4 or WebM uploads like an image
//! (`POST /api/media`), with an optional `poster` (a JPEG of at most
//! 256 KB, video only), and `![alt](clip.mp4)` publishes as
//! `<video controls preload="metadata" playsinline>`.
//!
//! - Settings `videoClipMb` (the largest clip, default 7) and
//!   `videoClipsMax` (how many, default 100; 0 turns uploads off), written
//!   partially ([`ClipSettings::to_json`]); `videoClipMbCeiling` is the
//!   blyg's own read-only bound on `videoClipMb` (what one upload carries,
//!   49 MB at the Worker's default 50 MB media body limit).
//! - Gated on the settings carrying the keys (a studio before 0.81 has
//!   neither and takes no clip), never on a version.
//! - A clip is checked here before it's sent ([`check`]): the type from its
//!   bytes, as the studio sniffs it, and its size against the setting, so a
//!   refused clip costs no upload.

use std::path::Path;

use serde_json::{Map, Value, json};

/// `videoClipMb`'s range in the contract (the ceiling may say less).
pub const MB_MAX: u32 = 500;
/// `videoClipsMax`'s range in the contract.
pub const CLIPS_MAX: u32 = 100_000;
/// The largest poster an upload may carry (`POSTER_MAX_BYTES`).
pub const POSTER_MAX_BYTES: usize = 256 * 1024;
/// A megabyte, as the studio counts one for `videoClipMb`.
const MB: usize = 1024 * 1024;

/// The clip settings. A `None` is "not served" when read and "leave it"
/// when written: only the keys that are `Some` are sent (skill
/// `capability-gating`). `ceiling` is read only.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipSettings {
    pub mb: Option<u32>,
    pub max: Option<u32>,
    pub ceiling: Option<u32>,
}

fn whole(v: &Value, key: &str) -> Option<u32> {
    v.get(key)
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
}

impl ClipSettings {
    /// The keys of `GET /api/settings` (or a `PATCH`'s answer). `None`
    /// when it carries neither setting: a studio before 0.81.
    pub fn from_settings(v: &Value) -> Option<Self> {
        let s = Self {
            mb: whole(v, "videoClipMb"),
            max: whole(v, "videoClipsMax"),
            ceiling: whole(v, "videoClipMbCeiling"),
        };
        (s.mb.is_some() || s.max.is_some()).then_some(s)
    }

    /// The largest `videoClipMb` this blyg takes: its ceiling, else the
    /// contract's maximum.
    pub fn ceiling_mb(&self) -> u32 {
        self.ceiling.unwrap_or(MB_MAX).min(MB_MAX)
    }

    /// The `PATCH /api/settings` body: the keys that are `Some` and in
    /// range. One out of range is left out rather than refused by the
    /// studio's whole-body check; the ceiling is never sent.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        if let Some(n) = self.mb.filter(|n| (1..=self.ceiling_mb()).contains(n)) {
            m.insert("videoClipMb".into(), json!(n));
        }
        if let Some(n) = self.max.filter(|n| *n <= CLIPS_MAX) {
            m.insert("videoClipsMax".into(), json!(n));
        }
        Value::Object(m)
    }
}

/// A clip's type from its bytes, as the studio's `sniffVideo` reads them:
/// an ISO BMFF `ftyp` box (MP4), or EBML's magic (WebM).
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        return Some("video/mp4");
    }
    if bytes.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        return Some("video/webm");
    }
    None
}

/// The clip type a file name's extension says (any case): `mp4`, `webm`.
pub fn mime_for_ext(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "mp4" => Some("video/mp4"),
        "webm" => Some("video/webm"),
        _ => None,
    }
}

/// Whether `bytes` may go up as a clip's poster: a JPEG (SOI, then a
/// marker) of at most [`POSTER_MAX_BYTES`].
pub fn poster_ok(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xff, 0xd8, 0xff]) && bytes.len() <= POSTER_MAX_BYTES
}

/// A clip's poster: a JPEG beside it with the same name (`walk.mp4`,
/// `walk.jpg` or `walk.jpeg`, any case), when there is one that
/// [`poster_ok`] takes.
pub fn poster_beside(clip: &Path) -> Option<Vec<u8>> {
    let stem = clip.file_stem()?.to_str()?.to_string();
    let dir = clip.parent()?;
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_stem().and_then(|s| s.to_str()) == Some(stem.as_str())
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "jpg" | "jpeg"))
        })
        .find_map(|p| std::fs::read(p).ok().filter(|b| poster_ok(b)))
}

/// Why a clip won't go up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The blyg takes no clips (a studio before 0.81).
    NotServed,
    /// `videoClipsMax` is 0.
    Off,
    /// Over `videoClipMb`, poster included.
    TooBig { mb: u32 },
    /// The bytes are neither an MP4 nor a WebM.
    NotAClip,
}

impl Refusal {
    /// The studio's words where it has them.
    pub fn message(&self) -> String {
        match self {
            Refusal::NotServed => {
                "this blyg takes no video clips (it needs studio 0.81 or later)".into()
            }
            Refusal::Off => "video clips are turned off in Settings".into(),
            Refusal::TooBig { mb } => format!("a clip may be at most {mb} MB"),
            Refusal::NotAClip => "the file is not an MP4 or WebM video".into(),
        }
    }
}

/// Check a clip of `bytes` (with a poster of `poster_len` bytes) against
/// the blyg's settings before sending it: its type (returned), whether
/// clips are on, and its size.
pub fn check(bytes: &[u8], poster_len: usize, s: &ClipSettings) -> Result<&'static str, Refusal> {
    check_head(bytes, bytes.len(), poster_len, s)
}

/// [`check`] for a clip of `len` bytes of which only the first are at hand
/// (`head`, a dozen are enough for [`sniff`]): the web app checks a file
/// before reading it whole.
pub fn check_head(
    head: &[u8],
    len: usize,
    poster_len: usize,
    s: &ClipSettings,
) -> Result<&'static str, Refusal> {
    if s.mb.is_none() && s.max.is_none() {
        return Err(Refusal::NotServed);
    }
    let mime = sniff(head).ok_or(Refusal::NotAClip)?;
    if s.max == Some(0) {
        return Err(Refusal::Off);
    }
    fits(len, poster_len, s)?;
    Ok(mime)
}

/// Whether a clip of `len` bytes and its poster of `poster_len` are under
/// the blyg's `videoClipMb` (7 when unsaid, as the studio's default).
pub fn fits(len: usize, poster_len: usize, s: &ClipSettings) -> Result<(), Refusal> {
    let mb = s.mb.unwrap_or(7);
    if len + poster_len > mb as usize * MB {
        return Err(Refusal::TooBig { mb });
    }
    Ok(())
}
