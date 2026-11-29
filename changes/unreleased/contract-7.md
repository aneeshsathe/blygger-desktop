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
- **A blyg that records AI disclosure itself is asked once a session, not once
  a save.** Studio 0.73 stopped accepting a client's generation provenance,
  because the studio owns it now. Burrow used to meet that refusal with a
  four-step retry ladder and two saves — up to six requests where one would do,
  on every save of a post with generated text. A body that refuses the field
  outright is now told apart from one that refuses its contents, and the answer
  is kept for the session (`api::refuses_key`). A blyg that takes disclosure
  again is believed at the next launch, so one refusal can't end disclosure
  there for good.
- **Burrow lets the blyg's own poll set the pace, instead of a timer.** A
  studio short-circuits a conditional read only for the operations in its
  allow-list; `GET /api/reading`, which the Background lens is read through, is
  deliberately left out, because the lens can depend on an import that
  advances no counter. It is built and hashed in full before the `ETag` check,
  so a 304 saves the body and costs the blyg every row it walked — about 16,000
  on a small node. Read once a minute, that was roughly a million database rows
  an hour while Burrow was open, enough to spend a free Cloudflare D1 tier in a
  few hours.

  Burrow now watches with a read the studio *does* short-circuit (`GET
  /api/reading/imported`, which costs the blyg nothing when nothing changed),
  and reads the lens only once that says the list has moved — so about as often
  as the blyg's own half-hourly poll of the blygs you follow lands something,
  and never oftener than every five minutes (`sync::BACKGROUND_GAP`; fifteen on
  `sync-cadence = low`). Your own moves still show at once, Sync now still
  re-reads everything, and new posts still arrive within a minute of the blyg
  having them.
