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

/// `bytes` in MB to one place, as the studio says a size (`megabytes`,
/// `clip-check.ts:29`): `9.2`, `7` (no `.0`).
pub fn megabytes(bytes: u64) -> String {
    let s = format!("{:.1}", bytes as f64 / MB as f64);
    s.strip_suffix(".0").map(str::to_string).unwrap_or(s)
}

/// The studio's sentence for a clip named `name` of `len` bytes over a
/// limit of `mb` MB (`clip-check.ts:92`).
pub fn too_big(name: &str, len: u64, mb: u32) -> String {
    format!(
        "{name} is {} MB; clips may be at most {mb} MB. Trim it, or put it on a video service \
         like YouTube and link to it.",
        megabytes(len)
    )
}

/// The studio's sentence for a clip named `name` when clips are turned off
/// (`clip-check.ts:90`).
pub fn turned_off(name: &str) -> String {
    format!("{name} can't be attached: video clips are turned off in Settings.")
}

// ---------------------------------------------------------------- QuickTime

/// The sample-entry code of the first video track in an ISO BMFF file
/// (`avc1`, `hvc1`, …), walking moov → trak → mdia → minf → stbl → stsd,
/// or `None` when the file doesn't say: the studio's `videoCodec`
/// (`src/ui/clip-check.ts`, other repo: blygger-studio). It reads boxes and
/// never searches the bytes, so a codec name in the media data can't fool
/// it; boxes that don't add up (a size past the parent's end, a header cut
/// short) say nothing.
pub fn video_codec(bytes: &[u8]) -> Option<String> {
    walk(bytes, 0, bytes.len(), b"", None).ok().flatten()
}

/// The four bytes at `at` as text, or a malformed walk.
fn four(bytes: &[u8], at: usize) -> Result<[u8; 4], ()> {
    bytes
        .get(at..at + 4)
        .and_then(|b| b.try_into().ok())
        .ok_or(())
}

/// One level of the walk: `Err` when the boxes don't add up. A track's
/// handler (mdia's `hdlr`) comes before its `minf`, so the walk knows by
/// the sample table whether the track is video; QuickTime's `minf` holds a
/// data handler (`alis`) too, which isn't the track's.
fn walk(
    bytes: &[u8],
    start: usize,
    end: usize,
    parent: &[u8],
    mut handler: Option<[u8; 4]>,
) -> Result<Option<String>, ()> {
    const CONTAINERS: [&[u8; 4]; 5] = [b"moov", b"trak", b"mdia", b"minf", b"stbl"];
    let mut at = start;
    while at < end {
        let small = u32::from_be_bytes(four(bytes, at)?) as usize;
        let header = if small == 1 { 16 } else { 8 };
        let size = match small {
            1 => {
                let big = bytes.get(at + 8..at + 16).ok_or(())?;
                usize::try_from(u64::from_be_bytes(big.try_into().map_err(|_| ())?))
                    .map_err(|_| ())?
            }
            0 => end - at,
            n => n,
        };
        if size < header || size > end - at {
            return Err(());
        }
        let name = four(bytes, at + 4)?;
        let body = at + header;
        if &name == b"hdlr" && parent == b"mdia" {
            handler = Some(four(bytes, body + 8)?);
        } else if &name == b"stsd" && handler == Some(*b"vide") {
            let code = four(bytes, body + 12)?;
            return Ok(Some(String::from_utf8_lossy(&code).into_owned()));
        } else if CONTAINERS.contains(&&name)
            && let Some(found) = walk(bytes, body, at + size, &name, handler)?
        {
            return Ok(Some(found));
        }
        at += size;
    }
    Ok(None)
}

/// What a QuickTime file (an iPhone's `.mov`) can be sent as, by its video
/// codec: H.264 goes up as MP4 (the same ISO BMFF family, which the
/// Worker's byte check reads as one); HEVC and anything else are refused
/// with the way out. The studio's `planUpload` (`clip-check.ts:94-106`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickTime {
    /// H.264 (`avc1`, `avc3`): sent renamed `.mp4`, as `video/mp4`.
    Mp4,
    /// HEVC (`hvc1`, `hev1`): plays in Safari only.
    Hevc,
    /// A codec the reader can't read (named when the file names it).
    Unreadable(Option<String>),
}

/// The plan for a QuickTime file's bytes (all of them: `moov` is often at
/// the end).
pub fn quicktime(bytes: &[u8]) -> QuickTime {
    match video_codec(bytes).as_deref() {
        Some("avc1" | "avc3") => QuickTime::Mp4,
        Some("hvc1" | "hev1") => QuickTime::Hevc,
        other => QuickTime::Unreadable(other.map(str::to_string)),
    }
}

impl QuickTime {
    /// Why the file named `name` can't go up, in the studio's words, or
    /// `None` when it can.
    pub fn refusal(&self, name: &str) -> Option<String> {
        self.refusal_by(name, "the studio")
    }

    /// [`refusal`](Self::refusal) said by `who` ("Burrow" on the desktop,
    /// which is the one reading the file there). An iPhone's Dolby Vision
    /// HDR (`dvh1`, `dvhe`) or ProRes (`apch`) video names the Camera
    /// settings that record H.264 instead.
    pub fn refusal_by(&self, name: &str, who: &str) -> Option<String> {
        match self {
            QuickTime::Mp4 => None,
            QuickTime::Hevc => Some(format!(
                "{name} is HEVC (\"High Efficiency\") video, which most browsers outside Safari \
                 can't play. Record with Camera → Formats → Most Compatible, or convert it to \
                 MP4 first."
            )),
            QuickTime::Unreadable(code) => {
                let named = code.as_ref().map(|c| format!(" ({c})")).unwrap_or_default();
                let iphone = matches!(code.as_deref(), Some("dvh1" | "dvhe" | "apch"));
                Some(if iphone {
                    format!(
                        "{name} is a QuickTime file whose video {who} can't read{named}. On an \
                         iPhone, set Settings › Camera › Formats › Most Compatible, with HDR \
                         Video off and ProRes off, and record it again; or convert it to MP4 \
                         first."
                    )
                } else {
                    format!(
                        "{name} is a QuickTime file whose video {who} can't read{named}. Convert \
                         it to MP4 first."
                    )
                })
            }
        }
    }
}

/// A QuickTime file's name as it goes up: `.mov` (any case) becomes `.mp4`.
pub fn mp4_name(name: &str) -> String {
    let stem = match name.len().checked_sub(4) {
        Some(i) if name.is_char_boundary(i) && name[i..].eq_ignore_ascii_case(".mov") => &name[..i],
        _ => name,
    };
    format!("{stem}.mp4")
}
