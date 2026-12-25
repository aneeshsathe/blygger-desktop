section: Fixed

- **Attach: a refused file changes nothing.** Files dropped, pasted or
  attached are judged before anything goes into the text, in the studio's
  order (`clip-check.ts:90-102`): clips turned on, then the size from the
  file's metadata (a clip over the limit is never read), then what's
  inside. A clip over the limit no longer leaves a placeholder behind or
  an `![uploading…]()` that Undo brings back. Files are read off the
  interface's thread, so a 40 MB `.mov` doesn't stall it
  (`app/upload_plan.rs`).
- **Attach: an upload that fails leaves no trace.** The placeholder goes
  with no undo step and no change to the spaces round it; an image that
  lands is one undo step, with no placeholder between (`app/upload_plan.rs`).
- **Attach: refusals are said last, and stay.** Whatever can't go is said
  in one notice after the batch's uploads, as the studio does
  (`authoring.tsx:741-747`), so "Image uploaded" no longer covers it; it
  stays until it's dismissed. A `.mov` that can't be read is named there
  with the rest, and files go up in the order they were dropped.
- **Attach: the studio's words for a clip too big.** "walk.mp4 is 9.2 MB;
  clips may be at most 7 MB. Trim it, or put it on a video service like
  YouTube and link to it.", under "Can't attach that", with where Burrow's
  Largest clip setting is. Burrow says what *it* can't read, and an
  iPhone's Dolby Vision or ProRes video names the Camera settings to change.
  The list of images Burrow takes is the true one (PNG, JPEG, GIF, WebP):
  HEIC and AVIF, which a blyg refuses, are refused before the upload.
