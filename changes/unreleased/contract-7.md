section: Fixed

- **Studio 0.73 and newer: a post of yours missing from the blyg's lists is no
  longer deleted here.** Contract 7 moved private items behind a permission of
  their own, `owner:private`, which a sign-in made before studio 0.73 doesn't
  have. Without it a private item isn't refused, it is simply absent: left out
  of item lists, the counts, search, your own reader sources and hopper
  memberships, and answering like an id no post has. Burrow reads the
  permissions its sign-in holds (`scopes` in `GET /api/capabilities`) and, while
  that permission is missing, removes nothing of yours on the word of a list
  (`api::hides_items`, `crates/blyg-core/tests/it/private_scope.rs`). Sign in
  again and the next check starts pruning without a restart.
- **A blyg that records AI disclosure itself is asked once, not six times.**
  Studio 0.73 stopped accepting a client's generation provenance, because the
  studio owns it now. Burrow used to meet that refusal with a four-step retry
  ladder and two saves — six requests where one would do, on every save of a
  post with generated text. A body that refuses the field outright is now told
  apart from one that refuses its contents, remembered, and never asked again
  (`api::refuses_key`).
- **The reading list is re-read every five minutes, not every minute.**
  `/api/reading` and `/api/reading/summary` are the two reads a studio
  deliberately leaves out of its conditional short-circuit, because both can
  depend on an import that advances no counter: they are built and hashed in
  full before the `ETag` check, so a 304 saves the body but not the database
  reads behind it. At a minute apart that cost a small blyg about a million
  database rows an hour while Burrow was open — enough to spend a free
  Cloudflare D1 tier in about five hours. Five minutes is what the studio's own
  Studio does since 0.72.2 (`sync::READING_GAP`). Everything else Burrow polls
  is inside that short-circuit and already costs the blyg nothing, so the wait
  is on this one read rather than the whole schedule; `sync-cadence = low` still
  makes it ten minutes.
