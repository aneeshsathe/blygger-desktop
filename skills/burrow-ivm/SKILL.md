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

## The laws, and what each asks of you

Seven lettered laws and a precondition, stated in
`crates/blyg-ivm/src/tests/oracle`. Its model lives in its own file, names
nothing from `ops`, and a **source scan** says so
(`crates/blyg-ivm/src/tests/oracle/independence_tests.rs`).

- **(a) delta.** Your canonical output is `diff(recompute(before),
  recompute(after))`. You are never the authority on the right answer — a
  from-scratch recompute is, and your job is to reach it without doing one.
- **(b) materialised.** Every batch you ever emitted, applied to an empty
  map, is the recompute *now*. This catches the operator whose stream is
  self-consistent and wrong: each step agreeing with its own last answer
  while the total drifts.
- **(c) partitioned.** One batch delivered in pieces ends at the same
  output **and the same state** as the atomic one, and the fork runs to the
  end of the history, so divergence in state nobody publishes is still
  seen. Don't let a step boundary mean anything.
- **(d) state size.** `state_rows()` equals a figure the model computed
  without asking you, and every history ends with the collection departed
  and **zero** rows held.
- **(e) minimal output.** Given canonical input: no duplicate keys, no
  delta whose `old == new`. Not sortedness.
- **(f) `dirty()` is sound.** Every rank whose occupant changed is inside
  the range you report. **Soundness, not minimality** — the UI redraws only
  that range, so a rank left out is a stale row on screen, while a rank
  wrongly included is a repaint. A minimality law would fail against
  correct code.
- **(g) reparameterise.** It emits exactly `diff(recompute(world, p1),
  recompute(world, p2))` over an **unchanged** world: (a) with the world
  standing still.
- **Refusal**, a precondition of all seven: input that is not a legal
  change to what you hold raises `Illegal` and **nothing lands**. Check the
  whole batch first, and against *itself* as well as your state, so a batch
  that departs a row and brings it back is legal and one that arrives the
  same row twice is not.

**(d) is the one to understand: it is the only law that can see a leak.**
An operator can be output-correct for ever while its state grows by an
entry per edit ever made, and the other six are blind to it. That blindness
is proved rather than asserted — `a_leaked_row_slips_past_every_law_but_the_state_size`
runs the leaking operator against all the others *together* and requires
them to stay quiet. Count every index, not just the rows: a `Join` bucket
that is never emptied is a leak a law about rows alone cannot see. It bites
hardest on the history operators, whose answers legitimately depend on rows
they no longer draw — "it still needs that row" is always available as an
excuse, and (d) plus a zero-held end is what makes the excuse checkable.

**The replay law is a different model, not an eighth letter.** For a
history operator the equation is `step(d) == replay(h + d) − replay(h)`, a
fold over the whole history (`crates/blyg-ivm/src/tests/oracle/replay.rs`)
rather than a recompute of the latest world; the harness is the same one
and the models are handed every world so far. This is not a technicality:
a `KeepOrder` that re-sorts on every edit **passes every law the harness
has** against a snapshot model and fails against the replay model. No
world-function law can tell a maintained order from a re-sorted one, which
is the one behaviour `keep_order` exists to prevent. Law (c) is also false
of `KeepOrder` — its step boundary *is* part of its input — and the
counterexample lives in
`crates/blyg-ivm/src/tests/oracle/history_law_tests.rs` rather than in a
comment.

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
hold exactly the rows listed. Two things there are worth copying: the sort
key folds the **whole** order, tie-breaks included, and is built so no two
rows compare equal — `Ordered` sorts ascending by `(sort_key, key)` and
that trailing key is a determinism guarantee of last resort, **not** your
app's tie-break, and Burrow's own comparison is descending, so ordering on
an ascending key would list genuine ties backwards and look almost right.
And the index is built one row at a time in list order, so the sorted `Vec`
behind it only ever pushes; fed as one batch it would insert into the
middle of a growing `Vec` n times over.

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
agrees. It guarantees an **exact undo** on failure, and **total**
reconciliation: every pending change ends confirmed, superseded or rolled
back, and a run that answers every write leaves nothing held.

It is built **out of** the operators: `Union` → `ArgMax` → `MapValue` →
`Filter`, with no new operator.

- The confirmed row and the pending row are **two rows under one key**.
  `Union` puts the side into the key so a keyed collection can hold both,
  and needs no state to do it; `ArgMax` groups by the row's key and orders
  by the side, and `Which` orders `Left < Right`, so the pending side wins.
- **The undo is not computed here.** It is `ArgMax` naming the runner-up
  when the winner leaves — already covered by laws (a) to (f). A
  hand-rolled `(was, wanted)` subtraction would be a correctness claim with
  no law behind it, which is the whole reason for this shape.
- **A confirmation is a no-op because `MapValue` drops a no-op update.**
  When the authoritative value turns out to be the pending one, the winner
  moves from the pending row to the confirmed row: a real change to
  `ArgMax`'s output, no change at all to the value. `MapValue` strips the
  side and drops the flattened update, so nothing downstream repaints a row
  that did not move. That drop is the bug the relational wave's oracle
  found and fixed under law (e); the overlay is its payoff.
- A pending deletion is `Shown::Gone`, which `Filter`'s four-case table
  turns into a departure; the failure of that write is an arrival of
  exactly the row that left.

What is **not** an operator is the **ledger** — when a pending change stops
being pending. No operator could decide it, and it is where (d) bites. What
makes reconciliation total: **any** authoritative change on a key retires
that key's pending change, agreeing or not; a whole read retires every one
(`Overlay::forget`); and a second change on a key that already has one is
refused, because with two live one outcome would have to retire a change it
was not about.

In the app only the Posts **delete** is optimistic, and
`crates/blyg-app/src/app/posts_index.rs` says why: a deletion is the one
write whose result the app can predict exactly. The other emitters stamp
`updated` from the clock, so every confirmation would be a supersession and
the row would jump when the write landed — worse than waiting.

## How to calibrate

**A property test that passes tells you nothing until you know it can
fail.** The controls are in `crates/blyg-ivm/src/tests/oracle/bent.rs`: one
`Fault` variant per deliberate bug, and a table in
`crates/blyg-ivm/src/tests/oracle/fault_tests.rs` naming which operator
carries it and **which letter must fire**. A fault marked `alone` must be
caught by that letter and *no other* — the claim that justifies (d) and (f)
existing. `Fault::None` is the self-test: the same code with the knob off
passes every law, so a control that fails can only be failing for the
reason it is named for.

Three things there that are design, not accident. The bent operators are
**written from scratch**, not wrapped around the real ones — a wrapper can
only corrupt what an operator published, and half the faults are about what
it *holds*. `Fault::next` and `Home::next` are **chains of exhaustive
matches**, not arrays, so a new variant cannot be added without the
compiler asking for an arm, and `Fault::all()` and `homes()` walk them. And
the generator's design is justified by a **number**:
`crates/blyg-ivm/src/tests/oracle/census.rs` counts how often each state
the laws are for is actually reached, correlated worlds against
independently drawn ones, and sets a floor — including every `Illegal`
variant, because a refusal nothing asks for is not proven either.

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
