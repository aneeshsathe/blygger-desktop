section: Added

- **Web app: attach image or video.** The web composer uploads MP4 and
  WebM clips, as the studio's "attach image or video" does: 🖼 Attach in
  the action row (⋯ Post › Attach image or video… and the editor bar's 🖼
  on a phone), or paste or drop a clip. It's checked before anything is
  sent, by the desktop's rule (type by its bytes, clips on, its size under
  the blyg's `videoClipMb`), and refused in the studio's words when it
  doesn't fit. The browser picks a poster from inside the clip as the
  studio does, and the clip lands in the text as `![](url)`
  (`crates/blyg-web/src/web_clips.rs`, `crates/blyg-web/www/clip-poster.js`,
  `video_clips::check_head`).
