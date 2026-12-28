section: Added

- **Writing: Post › Scan Text… reads the words in an image into your post, on
  this Mac.** Pick a photo, a screenshot or a scanned page, and macOS's own
  text recognition reads it (in your Mac's languages where it can); the image
  is never uploaded and nothing is fetched. The text goes in at the caret
  (or over a selection) as a paragraph of its own, with a blank line
  between it and any text beside it, as one edit you can undo, tidied as the web studio's scan tidies it: a word
  broken at a line's end is joined, a paragraph's lines become one, and
  blank lines between paragraphs stay. An image with no text, a file that
  isn't an image, or one that can't be opened says so. One image is read
  at a time: Scan Text while a scan is under way says so and starts no
  other. A reader that gives no answer in 2 minutes is stopped and says so
  (the first scan, while macOS loads its text recognition, has taken a
  minute and a half on a busy Mac; later ones take under a second). Mac
  only: the reader
  is a small Swift helper (`packaging/ocr/burrow-ocr.swift`) the build
  compiles into `Burrow.app/Contents/Helpers/`. The tour's Writing tour
  shows it.
