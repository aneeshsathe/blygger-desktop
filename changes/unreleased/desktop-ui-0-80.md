section: Added

- **Stale Refs, and quote refresh** (studio 0.79). Blyg › Stale Quotes… is now
  **Blyg › Stale Refs…**. On a studio that runs quote refresh, every row has its
  own refresh, which republishes that thread or says it needs your judgment;
  Refresh All says what it will do (threads ready, quotes re-baked, threads
  needing judgment, threads with unpublished edits left alone) and asks first;
  and the latest outcome stays at the top. A Quote refresh section shows the
  schedule, Run now and the last run (a click shows 30, each with its largest
  gap). Re-baked quotes wait as flags with a before-and-after word diff
  (Fine, Open the thread), and threads whose quoted source is gone show why in
  the warn colour and take a notice, a mark for editing or a withdrawal (which
  asks), one thread or several at once, each saying what happened.
- **Settings › HOUSEKEEPING** (studio 0.79): how often quote refresh runs (Run
  now only, every hour, every 6 hours, daily at 07:00, Mondays at 07:00) and how
  many threads one run may re-bake. Hidden on a studio without it.
- **A reply in Reading says what it answers** (studio 0.79): "↩ in response to
  …" on its card and in its full view, with about two lines of what it answers
  when it quotes none of it. A click opens it. Only the cards on screen ask.
- **Openings as written** (studio 0.80): the [[ picker's rows and the hover
  cards on links show a post's opening with its formatting (strike,
  superscript and subscript, maths, images), leaving out blocks quoted from
  other posts unless the post is only a quote.
- The unused `unicode-general-category` dependency is gone from blyg-render.
