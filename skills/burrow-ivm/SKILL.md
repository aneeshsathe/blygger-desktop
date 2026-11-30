---
name: burrow-ivm
description: Keep a list, order or count up to date from the change instead of reading it again, with the incremental-view-maintenance engine in crates/blyg-ivm. Use when a view is re-read on every event, when adding or changing an operator or a law there, when making a core event precise enough to step a view, or when showing a write before it lands.
---

# A view that costs the change, not the collection

`crates/blyg-ivm` takes batches of **keyed deltas** — what a row was, and
what it became — and answers with the changes they caused, so one edited
row costs one edited row instead of a walk of what is on screen. It is
wired into the product: `crates/blyg-app/src/vm.rs` keeps the Posts list as
an ordered index, `crates/blyg-app/src/app/posts_index.rs` decides per
event whether to step it or re-read, and
`crates/blyg-core/src/row_change.rs` is the payload that makes stepping
possible.

## Read the inventory before concluding an operator is missing

**Twice, an agent reasoned about this engine from the part of it they
happened to open, concluded a real feature was impossible, and committed
that conclusion as a fact.** Both said `blyg-ivm` has no join. It has two,
each with its own oracle fault controls, and one of those agents nearly
abandoned a feature over it. A third instance of the claim was already in
`crates/blyg-ivm/src/delta.rs` — true when written, left standing after the
joins arrived — which is how the reading was there to be copied.

The tables below are the whole engine. Each type's own doc comment is the
specification; this is the index.

### World functions — `crates/blyg-ivm/src/ops.rs`

| operator | answers | state held | a step costs |
|---|---|---|---|
| `Filter` | rows whose value passes a predicate | none | the batch |
| `MapValue` | each value rewritten, key kept | none | the batch |
| `FlatMapKeys` | one row to many groups; key `(group, key)` | none | the batch and each row's groups |
| `CountBy` | each group's size, as a delta of counts | one per non-empty group | the batch, and three per group moved |
| `Ordered` | rows in sort order by **rank** (`len`, `at`, `rank`, `range`) | every row (a map, plus a sorted `Vec` for ranks) | `O(log n)` comparisons per change — **plus `O(n)` element moves no counter sees** |
| `Join` | inner join on an extracted key; key `(left key, right key)` | **both collections in full** plus two bucket indices | the batch and the rows it matches, which is its own output |
| `LeftJoin` | the above plus a null-extended row per unmatched left row; key `(left key, Option<right key>)` | as `Join` | as `Join`, plus left rows whose match count crossed zero |
| `Union` | `UNION ALL`; key `(which side, key)` | **none** — the side is in the key | twice the batch, at any collection size |
| `ArgMax` | the winning row per group, by a caller's ordering | every row of every group, plus one per group | a logarithm per change; a group of a thousand costs what a group of two does |
| `ParamFilter` | `Filter` whose predicate the caller can **change** | **the whole collection**, failing rows included | the batch; a predicate change costs one pass |

`Ordered`, `ArgMax` and `ParamFilter` also have **`reparameterise`**: the
query moving while the data stands still. `Smart::Today` is
`is_today(row, now)`, so at midnight the predicate's answer changes for
rows nothing touched and there is no delta anywhere to carry it.
`reparameterise` takes the **new closure** — the parameter is whatever that
closure captured, so no signature here has a parameter type — and emits
what a recompute under the new parameter would differ by. `CountBy` has
none on purpose: a count holds counts, so it could not name the rows a new
grouping moves. Put a `ParamFilter` in front and reparameterise that.

### History functions — `crates/blyg-ivm/src/history.rs`

Not functions of the latest collection, so they answer to a different law.
Both publish an `OrderStep`, which carries **both** readings a list can
use: an `OrderChange` (two lengths, a span to redraw) and the exact
rank-keyed deltas.

- **`KeepOrder`** maintains `blyg_app::reading::keep_order`
  (`crates/blyg-app/src/reading/mod.rs`): newcomers on top in the incoming
  order, held rows **where they were** with fresh data, departed rows
  dropped — so the row you are reading does not move. It is deliberately
  **not idempotent** when one row identity reaches it twice; that is
  specification, and its docs write the case out.
- **`PaceLayered`** maintains the pace-layered reader order
  (`crates/blyg-core/src/pace.rs`): an arrival is a *tick* that sinks every
  other entry by `2^-layer`, a new version climbs. Depth is exact integer
  arithmetic, not `f64`. Its docs name what is **not** modelled (pin-weight
  propagation, changelogs, thread bursts, the replay window,
  `clampedTime`), because the crate is a leaf and cannot read the studio's
  tables.

### What is genuinely not here

`UNION` distinct (the rule for which copy wins is `ArgMax`); any aggregate
but `CountBy` and `ArgMax` — no sum, min or average; top-k or a pushed
window (`Ordered` answers ranks instead: a pushed window would have to be
as large as the list for the list to scroll, making any bounded-work claim
vacuous); recursion; and **no query IR, optimiser or query hashing** —
a decision, not a gap, because Burrow's queries are composed at compile
time, where the optimiser is rustc and a query's identity is its type.

## When to reach for it, and what it costs

Reach for it when **a view is re-read because something small changed** and
the read grows with the collection: a list on screen, a count in a header,
an order a single edited row currently re-sorts.

Don't, when the change *is* the whole answer (a whole-list pull, a typed
search whose results are the backend's answer to a question no index
holds), or when nothing upstream can say what a row **was**. Without the
previous value every retraction downstream is a guess, and a count or an
order built from guesses drifts without ever saying so.

The cost of adopting it:

- **A precise emitter.** It must hold the row before and after. A path that
  also writes something the row doesn't carry, or that can move a second
  row, stays coarse — `crates/blyg-core/src/live.rs` says so at
  `item_moved`, because a precise event that under-reports is worse than a
  coarse one: the consumer that trusts it cannot notice.
- **State.** `Join` holds both collections, `ParamFilter` the rows that
  fail, `ArgMax` the losers. None has a smaller answer and each says why.
  The rows are in SQLite either way, so what is bought is the
  **difference**, not the storage.
- **A decision site with a fallback**, and **laws plus a control**. An
  operator added without a law and a deliberately-wrong twin is one nobody
  can trust; that is most of the work.

## The laws

Seven lettered laws, (a) to (g), plus the refusal precondition they all
stand on. **They are written out in exactly one place**, the module docs of
`crates/blyg-ivm/src/tests/oracle`, and that is deliberate: the "six laws,
lettered (a) to (f)" that `crates/blyg-ivm/src/lib.rs` carried was stale
before anyone noticed, because a law described twice is a law that can
disagree with itself. Read them there before adding or changing an
operator. What follows is only what the letters themselves don't tell you.

- **(d), state size, is the only law that can see a leak.** An operator can
  be output-correct for ever while its state grows by an entry per edit
  ever made. That the other six are blind to it is proved rather than
  asserted: `a_leaked_row_slips_past_every_law_but_the_state_size` runs the
  leaking operator against all of them *together* and requires them to stay
  quiet. So count every index, not just the rows — a `Join` bucket that is
  never emptied is a leak a law stated about rows alone cannot see. It
  bites hardest on the history operators, whose answers legitimately depend
  on rows they no longer draw: "it still needs that row" is always
  available as an excuse, and (d) plus a zero-held end is what makes the
  excuse checkable.
- **The replay law is a different model, not an eighth letter.** A
  `KeepOrder` that re-sorts on every edit **passes every law the harness
  has** against a snapshot model and fails against the replay model —
  `a_resorting_keep_order_is_right_about_the_wrong_question` states the
  result both ways round. No world-function law can tell a maintained order
  from a re-sorted one, which is the one behaviour `keep_order` exists to
  prevent. Law (c) is false of it too, for a reason its own docs give.
- **An operator is four edits, not one, and sometimes a fifth.** The
  operator itself; a shell in
  `crates/blyg-ivm/src/tests/oracle/pipes.rs` so the laws can read it; a
  from-scratch model in `crates/blyg-ivm/src/tests/oracle/model.rs`, which
  may name nothing from `ops` and is held to that by a source scan
  (`crates/blyg-ivm/src/tests/oracle/independence_tests.rs`); a `Fault`
  variant with its control; and a census state, if your operator has a hard
  case a random history would reach rarely.

## Making a query precise, end to end

Four files and one decision. This is the path to follow.

**1. An event that carries the previous value.** The emitter reads the row
before, makes the change, and goes through
`crates/blyg-core/src/row_change.rs`:

```rust
// crates/blyg-core/src/live.rs
fn item_moved(&self, id: &LocalId, was: Option<Item>) {
    if let Some(change) = crate::RowChange::moved(id.clone(), was, self.item(id)) {
        self.e().emit(CoreEvent::ItemRows(vec![change]));
    }
}
```

`RowChange::moved` refuses a non-change (absent both times, identical both
times), so every row in an event is a row that moved. `CoreEvent::ItemRows`
is `CoreEvent::ItemsChanged` **with the rows in it**, and `CoreEvent::coarse`
says so, so a consumer that re-reads needs no change at all. The coarse
variants stay for ever: a sync that merged a page of rows it didn't diff
cannot honestly say which moved.

**2. A view model that keeps the index.** `crates/blyg-app/src/vm.rs` holds
an `Option` of an `Ordered`, dropped to `None` whenever it isn't known to
hold exactly the rows listed. Copy its two non-obvious moves, which its own
docs justify: the sort key folds the **whole** order so that no two rows
compare equal — `Ordered`'s trailing key is a determinism guarantee of last
resort and **not** your app's tie-break, and Burrow's real comparison is
descending, so ordering on an ascending key lists genuine ties backwards
and looks almost right — and the index is built one row at a time in list
order, so the sorted `Vec` only ever pushes.

**3. One place decides step-or-re-read.** `MainView::posts_for_core_event`
in `crates/blyg-app/src/app/posts_index.rs` answers `ListPath::Stepped` or
`ListPath::Repull` and nothing else chooses — for the reason
`reading_for_new_backend` exists: a decision spread across a view is a
decision each site can get differently wrong.

**4. Refuse rather than guess.** Every disagreement drops the index and
re-reads: a coarse event, a typed query, a search on its way, an index that
turns out not to describe the rows listed, a batch whose third change won't
land. A refusal leaves the index dropped, so the next call refuses too
until a whole read has been through the one funnel that rebuilds it. A
patch would be a quiet wrong answer rather than a slow right one.

**5. The tests that prove it**, at two levels.
`crates/blyg-app/src/app/posts_index_tests.rs` makes four claims, each its
own test because they fail for different reasons: the patched list **is**
what a whole read would list (without this the others are worthless); a
step's work doesn't grow with the collection; the window doesn't read the
store (counted by a progress handler **inside** SQLite); anything else that
touches the rows drops the index. Then
`crates/blyg-app/tests/ivm_events.rs` says the payloads are **sufficient**
for any pipeline — it drives `Filter` into `Ordered` and `CountBy` from
nothing but `CoreEvent`s and compares with a from-scratch recompute, because
fields on an event prove nothing on their own. It lives in blyg-app because
blyg-core may not depend on blyg-ivm
(`crates/blyg-core/tests/it/crate_graph.rs`).

## The optimistic overlay

`crates/blyg-ivm/src/overlay.rs` shows a write before the collection
agrees, and guarantees an **exact undo** on failure plus **total**
reconciliation: every pending change ends confirmed, superseded or rolled
back, and a run that answers every write leaves nothing held. Its module
docs carry the design, and `crates/blyg-ivm/src/overlay_tests.rs` the three
claims. Two things to take away before reading them:

- **It is built out of the operators, not beside them**: `Union` →
  `ArgMax` → `MapValue` → `Filter`, with no new operator. The confirmed row
  and the pending row are two rows under one key, and **the undo is not
  computed anywhere** — it is `ArgMax` naming the runner-up when the winner
  leaves, so it inherits the laws instead of being a correctness claim with
  nothing behind it. That is the whole reason for the shape.
- **A confirmation is a no-op because `MapValue` drops a no-op update.**
  When the authoritative value turns out to be the pending one, the winner
  moves from the pending row to the confirmed row: a real change to
  `ArgMax`'s output, no change at all to the value. That drop is the bug
  the relational wave's oracle found and fixed under law (e), and the
  overlay is its payoff — the clearest case in the repo for building the
  oracle first.

What is **not** an operator is the **ledger**, the decision about when a
pending change stops being pending. No operator could make it, and it is
where (d) bites: reconciliation is total only because **any** authoritative
change on a key retires that key's pending change, agreeing or not.

In the app only the Posts **delete** is optimistic, and
`crates/blyg-app/src/app/posts_index.rs` says why: a deletion is the one
write whose result the app can predict exactly. The others stamp `updated`
from the clock, so every confirmation would be a supersession and the row
would jump when the write landed — worse than waiting.

## How to calibrate

**A property test that passes tells you nothing until you know it can
fail.** The controls are in `crates/blyg-ivm/src/tests/oracle/bent.rs`: one
`Fault` variant per deliberate bug, and a table in
`crates/blyg-ivm/src/tests/oracle/fault_tests.rs` naming which operator
carries it and **which letter must fire** — `alone` meaning that letter and
*no other*, which is the claim that justifies (d) and (f) existing at all.
`Fault::None` is the self-test. Both files explain their own shape; the two
ideas worth carrying to another crate are that a control is **written from
scratch** rather than wrapped around the code it calibrates (a wrapper can
only corrupt what an operator published, and half the faults are about what
it *holds*), and that the generator's design is justified by a **number** —
`crates/blyg-ivm/src/tests/oracle/census.rs` counts how often each state
the laws are for is actually reached, and sets a floor.

Then the discipline, which is the part that catches things:

> **Neuter your own fix and watch the named test fail.**

A test that passes with and without the mechanism is worth nothing. Put the
slow or wrong shape back — the types usually still allow it — run the test
you are relying on, see it fail, revert. Here this has caught several real
problems and found one bug whose author had already written a justification
for it and believed it (`PaceLayered`'s window, unsound for a climb).
`skills/work-counting/SKILL.md` has the same rule for cost tests, and where
a counter has to live: **inside the type that performs the work**, never
self-reported.

Running the oracle: `cargo test -p blyg-ivm law`, or
`cargo test -p blyg-ivm law_long -- --ignored` for many more and longer
histories.

## Traps, each with the instance that earned it

- **A clock-derived value in a key a work count is asserted against.**
  `main` went red on `the_changes_cost_the_change_and_not_the_collection`
  with 22 against 20 where it asserts the two are equal, having passed on
  the same content in the PR. The sort key was
  `Reverse((updated, local_id))` and the store stamps `updated` from
  `now_iso()`, which is millisecond-granular — so how many seeded rows
  shared a timestamp depended on how fast the seeding loop ran, which moved
  where a mutated row ranked and so how many rows `Ordered` touched. The
  key is now `(status, content, local_id)`: **every part fixed by the
  test's own data**, so the assertion stays an equality instead of being
  widened into a bound that would catch less. The note is kept in
  `crates/blyg-app/tests/ivm_events.rs`. The engine-side cousin is a
  separate rule: a sort, group or join key is **stored at insertion and
  never recomputed**, or an extractor reading the clock computes a
  different place for a departing row than the one it is in and leaves a
  ghost that can never be retracted.
- **Hand-editing a ratchet constant.** Two agents working in parallel
  independently raised `FAULTS` from 13 to 18 when the union of their work
  was 23. Git merged the identical edit with **no conflict at all**, 153
  tests passed — *identical to the correct tree* — and five faults were
  silently orphaned, because `Fault::all()` walks the chain the merge
  severed, so the derivation returned 18 and **agreed with the slack
  constant**. The assertion was satisfied by two defects agreeing, not
  bypassed. Only `clippy -D warnings` caught it, as an unreachable pattern,
  and that was luck about where the two chains were stitched. So: a count
  asserted against a derived value catches a one-sided mistake and
  **cannot** catch a cohort merge, which moves both sides at once. Name
  every count's true post-change value **with a source outside the merged
  branch**; "I counted the entries in the list" proves nothing, and running
  the gate on the merged branch is necessary and not sufficient. The silent
  direction is always the slack one. Same class: a `Cargo.lock` that merges
  cleanly across a version bump.
- **Derive the list; don't maintain a parallel one.** The same merge left
  seven operators in one wave's hand-written list, five in the other's and
  nine in the enum, with a green self-test that would have quietly skipped
  whichever four the surviving list omitted. `homes()` is now walked from
  an exhaustive `Home::next`, and `HOMES` ratchets the other half — a
  variant nothing points *at* would satisfy the match and never be reached.
  Declared array lengths are compile-checked in Rust, so the dangerous
  shapes are a bare `usize` and a text fixture.
- **`iter().nth(k)` walks the collection while reporting one row touched.**
  Hence two counts in `crates/blyg-ivm/src/work.rs`: `Work`, what an
  operator *says about itself*, which is not evidence; and
  `Counted`/`Tally`, whose `Ord`, `PartialEq` and `Clone` bump a shared
  tally from inside the element. A test that cares whether a step is cheap
  uses the second — full treatment in `skills/work-counting/SKILL.md`. And
  **state the blind spot**: neither sees bytes moved. `Ordered` and both
  history operators keep a sorted `Vec` so a rank can be an index, and
  `Vec::insert` shifts its tail with a `memmove` that neither compares nor
  clones, so **never claim `Ordered::step` is sublinear in the collection**
  and don't let a comparison count imply it.
- **A fixture that validates a change but was generated by it.**
  `crates/blyg-render/tests/it/engine_parity.rs` asserts a literal case
  count against the JSON it parses — both sides of one generator run. It
  catches a truncated file and **cannot** catch a coordinated
  regeneration, because it only proves the generator agrees with itself. A
  fixture that validates a change must **predate** it: fixed, committed
  inputs produced under the old implementation, compared against the new.
- **A line number in a backticked path — and an enforcer's own blind
  spot.** `crates/blyg-core/tests/it/doc_paths.rs` checks that every repo
  path a dev doc names in backticks exists. Append a line number to a full
  path and it **fails**: the leading `crates` still makes the span read as
  a path, and it cannot resolve. Append one to a bare file name
  (`ops.rs:123`) and it passes **unchecked** — the colon fails the
  bare-name charset, so the span is never read as a path at all. A line
  number is therefore either a build break or a silently unverified claim,
  and it rots either way. Name a function or a type. The general lesson is
  the one worth keeping: **know which of your claims your checker is
  actually reading**, because a check with a quiet hole reads exactly like
  a check that passed.
- **A bound asserted equal at two sizes where a logarithm is real.** A
  `BTreeMap` probe and a binary search both grow, so `Ordered`'s test holds
  comparisons **per bit of collection size** across three decades rather
  than a flat equality that correct code would break. A scanning step would
  need hundreds of times the ceiling and is still caught decisively.

## In flight — don't treat these as done

- **A per-transaction layer over the overlay**, so several changes confirm
  or roll back as a unit. Today `Overlay` refuses a second change on a key
  that already has one pending and retires each change on its own; nothing
  in the crate implements a transaction yet.
- **A re-derivation of `crates/blyg-ivm/src/delta.rs`'s
  keyed-deltas-over-weights rationale.** Its third bullet ("weights bought
  nothing here") rests on three premises — no join, no union, no re-keying
  — which `Join`, `LeftJoin`, `Union` and `FlatMapKeys` all falsified. The
  note there says so and marks the conclusion unexamined. The other two
  reasons for keyed deltas — an update is one change and not two, and a
  downstream operator can retract what it published — are unaffected, and
  are the load-bearing ones.
