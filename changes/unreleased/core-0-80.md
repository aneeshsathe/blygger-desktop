section: Added

- **Core: studio 0.80 (contract 7.7.0) is the target.** blyg-core reads
  quote refresh's runs list and runs it now (all stale threads, or chosen
  ones), reads and partly writes its schedule and per-run limit
  (`quoteRefresh`, `quoteRefreshLimit`, every other setting left as it
  is), and reads the editorial queue with its dismiss and its notice,
  mark and withdraw actions (results per thread, in the order sent).
  Each is asked only where the blyg lists its operation
  (`crates/blyg-core/src/quote_refresh.rs`, `crates/blyg-core/src/editorial.rs`).
- **Sign-in: asks for `owner:editorial`** where the blyg offers it, so the
  editorial queue can be read. A sign-in made before keeps working; the
  queue is absent there until you sign in again.
- **Quote refresh: a blocked republish names each quote's class** (source
  withdrawn, source gone, quoted passage removed, ambiguous source) from
  studio 0.79's refusal, instead of one sentence.
- **Reading: "in response to" for a reply**, read from what this Mac holds
  as the studio reads it from what it holds: the target's heading, its
  opening when the reply quotes nothing, and where it reads here
  (`crates/blyg-core/src/in_response_to.rs`). The reading list gains an
  index for it (schema v26), so labelling a reply costs the target, not
  the list.
- **Editor: no TK position warning on a blyg that keeps each record with
  its scope** (studio 0.79.1+), on the desktop and the web. Older blygs
  still warn.
