section: Added

- **Studio 0.83 parity: generated text names its sources.** Text Burrow's
  own AI writes is saved in the `impyrt` form, naming the model and the
  posts and pages it came from, so a contract 7 blyg (which takes no
  provenance from an app) discloses it and, from studio 0.83, records the
  sources (`blyg_core::impyrt`). Proofread's fixes are disclosed too, and
  a reply names the post it answers. A name the blyg couldn't resolve is a
  quiet note in the status bar, never a refusal. Older blygs keep working.
- **Video clips (studio 0.81-0.82).** MP4 and WebM clips upload from the
  composer with the JPEG beside them as a poster, checked against the
  blyg's limits first. Settings › VIDEO CLIPS sets the largest clip and how
  many the blyg holds, and shows its ceiling. The reader and preview show a
  poster and "Video" that open the clip; the web app plays it. blyg-render
  draws clips as studio 0.83 does (parity 355/355).
- **"More like this" / "Less like this"** name the thumbs, as in studio 0.81.
- **Posts are dated from their first publish** (studio 0.82.3): a pull now
  takes the blyg's `created`, so a draft started long ago shows and sorts by
  when it was published.
