section: Added

- **Images: big ones shrink before they upload.** As studio 0.78 does, a
  JPEG, PNG or WebP over 2400 px on its longest side, or over 5 MB, is
  scaled to fit and saved again (photos as JPEG at quality 85, PNG without
  loss), in the editor, scratch notes and the avatar. It's turned upright
  from its EXIF orientation first, and the new file has no EXIF, so no GPS
  position goes up. GIF and SVG go up untouched, and so does anything the
  resize can't make smaller. Where studio writes WebP lossy, Burrow writes
  it lossless, or as a JPEG when that is what makes it smaller
  (`image_fit.rs`).
