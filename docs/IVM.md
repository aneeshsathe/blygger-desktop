# blyg-ivm: a live query costs the change, not the collection

`crates/blyg-ivm` is Burrow's incremental-view-maintenance engine: operators
that take a batch of keyed changes and answer with the changes those caused,
so one edited row costs the row and not a walk of everything on screen.

This file is the subsystem's **explanation** — what the thing is, why it is
shaped this way, what the laws mean, and what was deliberately left out. The
binding rules and their enforcers are in `CLAUDE.md`'s table; the checklist
for doing a task in here is the `burrow-ivm` skill (`skills/README.md` lists
it). The operators' own module docs are the detail: start at
`crates/blyg-ivm/src/lib.rs`.

## Why there is a second shape at all

`Backend` is pull-shaped. The UI asks for a whole collection (`items`,
`reading`, `unread_count`), and sorts and filters it again whenever a coarse
`CoreEvent::ItemsChanged` or `ReadingChanged` arrives. Those events mean
"read it again", and they are not a mistake: a sync that merged a page of
rows it never diffed cannot honestly say which ones moved, and anything that
forced it to would make it guess. What they cannot serve is a consumer that
keeps a view, because re-reading is the cost that consumer exists to avoid.

So the emitters that *do* hold the row they changed send it, with what the
row was: `CoreEvent::ItemRows`, built through `RowChange::moved`
(`crates/blyg-core/src/row_change.rs`). Eight call sites in
`crates/blyg-core/src/live.rs` go through `item_moved`; a path that also
writes something an `Item` doesn't carry, or can move a second row, says
`ItemsChanged` and means it — a precise event that under-reports is worse
than a coarse one, because the consumer that trusts it cannot notice.

## What flows between operators

A change is a key and two values: what the row was (`old`) and what it
became (`new`). An arrival has no `old`, a departure no `new`, an update
both. The alternative — a row and a weight, `+1` arriving and `-1` leaving —
looks simpler and is not:

- **An update is one change, not two.** Two weighted changes on one key have
  an order, and a consumer that applies them to a map the wrong way round
  does insert-then-remove and loses the row. On a count going `3 → 2` that
  happens on every decrement and never on an increment, and no law stated
  about sums can see it, because addition does not care about order.
  `Batch::canonical` holds at most one delta per key, so it is safe to apply
  in any order, and `==` on two canonical batches means "means the same
  thing" rather than "was built the same way".
- **A downstream operator can retract what it published.** Grouping,
  counting or ordering a row requires knowing which group or place it is
  leaving, and only the row as it was can say. (It is the same reason
  TanStack DB's sync API refuses an update without its previous value.)

- **A weight would be either always one, or a value.** The argument
  `crates/blyg-ivm/src/delta.rs` first made was that with no join, no union
  and no re-keying a row could never arrive twice. All three premises were
  falsified by operators added later — `Join`, `LeftJoin`, `Union`, and
  `FlatMapKeys` re-keys — so the conclusion is now reached from the output
  keys instead. Every operator's key **keeps** the input key, **extends** it
  injectively (`FlatMapKeys` publishes `(group, key)`, `Join` `(left key,
  right key)`, `Union` `(side, key)`), or names a **group** (`CountBy`,
  `ArgMax`). An extension keeps the input key as a component, so a
  multiplicity above one has nowhere to arise; a group is one row by
  definition, and that is where this crate's weight really is — `CountBy`'s
  value *is* the count, so a multiplicity is a number in a row rather than
  one in the stream, where it can be read, retracted and refused
  (`Illegal::CountBelowZero`). What would overturn that is named in
  `delta.rs`: a key that **projects** the input key while the output is
  still a collection of input rows.

## The operators

| Operator | Holds state | Notes |
|---|---|---|
| `Filter` | no | the predicate runs on `old` and `new` separately; which of them passed decides the change |
| `MapValue` | no | a non-injective rewrite flattens an update to no change, and drops it here |
| `FlatMapKeys` | no | re-keys |
| `Union` | no | puts the side **into** the key, so one keyed collection holds both |
| `CountBy` | yes | a count per group |
| `Ordered` | yes | a sorted index that publishes ranks |
| `Join`, `LeftJoin` | yes | two inputs, one step; refusals name the `Side` |
| `ArgMax` | yes | the winner per group, and the runner-up when a winner leaves |
| `ParamFilter` | yes | a predicate that can change |
| `KeepOrder`, `PaceLayered` | yes | in `history.rs` — see below |

The stateless four cannot be given illegal input and return a plain `Batch`.
The rest return `Result<_, Illegal<K>>`.

`ParamFilter`, `Ordered` and `ArgMax` also have `reparameterise`, because
several of Burrow's filters are not pure functions of a row: `Smart::Today`
is `is_today(row, now)`, so at midnight the predicate's answer changes with
**no input delta at all**, and a row retracted after midnight was inserted
under yesterday's predicate. Switching source, typing in the omnibar and
changing a sort order are the same shape. `CountBy` has none on purpose: a
count holds counts, so it could not name the rows a new grouping moves — put
a `ParamFilter` in front of it and reparameterise that.

## Two shapes of operator, and two laws

Everything in `ops.rs` is a **world function**: its answer is a function of
the latest collection. For those the law is

```text
step(d)  ==  diff( f(s), f(s + d) )
```

`history.rs` holds the two whose answer is not. `KeepOrder` maintains the
reading list's `keep_order` (`crates/blyg-app/src/reading/mod.rs`) —
newcomers on top, held rows left **where they were** — whose whole purpose
is that the row you are reading does not move when the list refreshes; a law
defined on the latest collection would demand it move on every edit. `PaceLayered` maintains the pace-layered
reader order, whose entry clock is when *this reader* first saw an item. For
both, the law is the same equation over a from-scratch **replay of the whole
history**:

```text
step(d)  ==  replay(h + d) − replay(h)
```

That is a second model, not a second harness: the oracle's models are handed
every world so far rather than the latest one. Two of the claims made of
world functions a history operator provably cannot make — law (c) (a split
batch ends where the atomic one did) is false of `KeepOrder`, because the
step boundary *is* part of its input, and "a legal input that changes
nothing leaves the operator alone" is false of both. Each deviation is
proven with a counterexample rather than asserted in a comment.

## The laws, and why an operator is never the authority

An operator may hold state, but it must never be consulted about what the
right answer is. The right answer is always a from-scratch recompute over
the whole collection; the operator's job is only to reach it without doing
one. So the oracle (`crates/blyg-ivm/src/tests/oracle/`, test-only) keeps a
history of whole worlds that no operator ever sees, recomputes over two of
them, and asserts the difference against what the operator emitted when it
was shown nothing but the difference between those worlds. Its model lives
in its own file and names nothing from `ops`; a scan of that file's source
is what says so, rather than a convention.

Seven laws, lettered (a) to (g). (a) to (f) are asked of every operator;
(g) only of the ones whose query can move, because it needs a schedule of
parameter changes as well as a history. The refusal of illegal input is a
precondition of all seven rather than an eighth law. Each letter exists
because something the others cannot see can be wrong:

- **(a) delta** — a step is the difference of two recomputes.
- **(b) materialised** — applying every batch so far gives the latest
  recompute. This catches the operator whose stream is self-consistent and
  wrong: every step agreeing with its own previous answer while the total
  drifts.
- **(c) partitioned** — one batch delivered in pieces ends at the same
  output *and the same state* as the atomic one, and the fork runs to the
  end of the history, so divergence in state nobody publishes is still seen.
- **(d) state size** — `state_rows()` equals a figure the model computed
  without asking the operator, and every history ends with the world
  departed and every operator holding **zero** rows. An operator can be
  output-correct for ever while its state grows by an entry per edit ever
  made, and (a), (b) and (c) are all blind to it.
- **(e) minimal output** — no duplicate keys, no delta whose `old == new`.
- **(f) `dirty()` is sound** — every rank whose occupant changed is inside
  the range reported. Soundness, **not** minimality: the span runs from the
  lowest disturbed sort key to the highest, because proving which ranks
  between them moved costs more than redrawing them. A minimality law would
  fail against correct code, and the case is pinned down rather than left
  implied.
- **(g) reparameterise** — the emitted batch is the difference two
  recomputes of an **unchanged** world under the old and new parameter
  differ by.

The laws are checked against **bent operators**: nine deliberately wrong
stand-ins, each able to carry any of a list of named faults, and each fault
asserted to be caught by the letter it is named for — and,
where the module docs claim a law is the only one that sees a fault, caught
by that letter *alone*. A leaked row and a too-narrow dirty range each have a
test saying the other five laws do not notice.

### Seeds, fixed histories, and reach that is declared

Every property runs as a **campaign**: seeds 1, 2 and 3, then one random
seed, a quarter of the case budget each, so every run asks at least the same
three quarters of the cases and still looks somewhere new. A failure prints
its seed and the line that runs it alone:

```text
PROPTEST_RNG_SEED=<seed> cargo test -p blyg-ivm --locked <test path> -- --exact
```

A seed is still a sample. So the laws also run, on every run, over a list
of **fixed histories** written by hand: twenty rows with the top removed each
time (the size and the run of removals the generator never reaches), the
straddling changes, the counterexamples, and one history built to enter each
state the census counts and each refusal. The census's floors are *measured*
reach; that list is *declared* reach, and the census's own reading checks
each history enters its state.

The oracle's files hold laws and what keeps them honest — calibration,
coverage, self-tests, counterexamples pinned to fixed histories. A test that
writes out one history's answer by hand is an example and lives with the
operator's own tests (`crates/blyg-ivm/src/ops_tests.rs`,
`crates/blyg-ivm/src/history_tests.rs`). The cost tests stay beside the laws,
exempt and saying why: no law can state a cost.

Each law names where its promise is written — a doc comment in the crate,
never an operator's behaviour — and what it does not check; the table is in
the oracle's module docs with the laws.

## Being right and being cheap are two claims

The law settles only the first. An operator that rescans everything it holds
on every step passes every law above; so does one whose state grows for ever.
So there are two counts, and the difference matters:

- `Work` is what an **operator says about itself**. Useful, and not
  evidence: an operator that reported one row touched while `clone()` or
  `retain` walked its whole state would read as cheap.
- `Counted` counts **from inside the element**: its `cmp`, `eq` and `clone`
  bump a shared tally, so what is measured is what the data structures did,
  whatever the operator believes. A test that cares whether a step is cheap
  uses this.

Its blind spot is stated rather than left to be discovered: `Counted` does
not see bytes moved, so an operator holding a sorted `Vec` shows `O(log n)`
comparisons on a step whose element moves are `O(n)`, and its doc comment
says so.

A count is asserted as an **equality**, not a bound, because a bound catches
less — and that puts a condition on the data: the count has to be a function
of what the test wrote, or the equality is a coin toss. It went wrong twice
the same way. Burrow's Posts list sorts by `updated`
(`crates/blyg-app/src/vm.rs`'s `place`), the store stamps `updated` from a
millisecond clock, and a loop that seeds posts faster than that gives several
of them one stamp — so the length of the index's run of equal sort keys, and
with it the work a step costs, came out as a function of how fast the machine
ran. Neither fix was in this crate: a build with `test-support` now stamps
distinctly (`blyg_core::util`), so a test can keep the product's own key.

## Illegal input is loud

A delta says what a row was, so an operator can tell a batch that does not
fit the state it holds: an arrival of a row already there, a departure of one
that is not, an `old` that is not what is held. Those are `Illegal`, not
rows — absorbing them quietly would leave the operator's state and the
collection's disagreeing with nothing to say so. A batch is checked whole
before any of it lands, so a failed step leaves the operator exactly as it
was.

## The optimistic overlay

`overlay.rs` is the one thing built **out of** the operators rather than
beside them: what the user just did, laid over what the collection says, so
a view can show the result of a write before the write lands.

The cheap thing — reach into the kept view and edit the row — cannot be
undone, because once the pending value has replaced the confirmed one
nothing is left that says what the row was. So the confirmed row and the
pending row are two rows under one key, which is a `Union` (the side goes
into the key) and an `ArgMax` (the pending side wins by being greater), with
`MapValue` dropping the side again — and that is where a **confirmation
becomes a no-op**, because the winner moving from the pending row to the
confirmed one is a real change to `ArgMax`'s output and no change at all to
the value. A `Filter` turns a pending deletion into a row that is not there.
The undo is not computed here at all: it is `ArgMax` naming the runner-up
when the winner leaves, which the laws already cover. A hand-rolled undo
would be a correctness claim with no law behind it.

What is *not* an operator is the **ledger** — when a pending change stops
being pending. No operator could make that call: it is driven by events from
outside the collection, and it is exactly where law (d) bites.
Reconciliation is total — every pending change ends confirmed, superseded or
rolled back — and what makes it total is that **any** authoritative change
on a key retires that key's pending change, agreeing or not. A per-transaction
layer over this (several writes answered as one) is in flight and not built.

## Where it is wired in

- `crates/blyg-app/src/vm.rs`'s `ListModel` keeps the Posts results as an
  `Ordered` index plus an `Overlay`.
- `crates/blyg-app/src/app/posts_index.rs` is the one place that decides
  what a core event costs the Posts list: patch the rows the event carried,
  or read the list again. It refuses to patch whenever the list it would
  patch isn't the list the index is of.
- `crates/blyg-web/Cargo.toml` depends on blyg-ivm because blyg-web compiles
  `crates/blyg-app/src/vm.rs` unchanged, by path. A file compiled in two
  crates cannot have one dependency here and another there.
- **blyg-core may not depend on blyg-ivm** (`crates/blyg-core/tests/it/crate_graph.rs`
  allows it only `blyg-core` and `blyg-render`), so `RowChange` restates the
  delta shape rather than sharing it. What holds the two together is a test
  in the one crate the graph lets see both:
  `crates/blyg-app/tests/ivm_events.rs` drives a pipeline from nothing but
  those events and checks it against a from-scratch recompute.

The reading list is not wired to the engine; it still re-reads.

## What was deliberately not built

- **Weights and multiplicities.** See above: the operators' output keys
  leave a multiplicity above one nowhere to arise, and a group's belongs in
  the row. The one thing the keyed shape genuinely cannot express is a row
  twice under one key, which `FlatMapKeys` meets when its closure names a
  group twice and answers by reading it as one group — a decision rather
  than a theorem, and `delta.rs` says so.
- **A `reparameterise` on `CountBy`.** A count cannot name the rows a new
  grouping moves.
- **Two entry points for a history step's two readings.** A step always
  works the deltas out, which costs `O(n)` on a tick or a refresh with a
  newcomer, where a windowed list reading only the dirty span would have
  been happy with the span and a look-up per visible rank. Splitting them
  would buy that back; the cost is measured rather than left implied.
- **Most of what the studio's pace-layered order reads.** blyg-ivm is a
  leaf, so pin weight and its propagation, changelogs, thread bursts, the
  500-entry replay window and `clampedTime` are the caller's to resolve
  before a row arrives. A faithful subset with a stated boundary beats an
  unfaithful whole, and the boundary is the list in `PaceLayered`'s docs.
  What is inside it — the tick, the layered sink, the climb, the tie-break
  and the order — is exact. A tick is `Θ(n)` and no implementation can be
  sublinear: the output itself is `Θ(n)`.
- **An optimistic anything but the delete.** Of the eight precise emitters,
  a deletion is the one whose result the app can predict exactly. `promote`
  and `create_scratch` stamp `updated` from the clock and `create_scratch`
  mints the id, so every confirmation would be a supersession and the row
  would jump when the write landed. Worse than waiting.
- **An incremental loose-ends summary.** Whether nothing points at a post
  depends on every other post's links, which is a join — and `Join` and
  `LeftJoin` exist, so this is a candidate and not a dead end. It was left
  for scope.

## The two ratchets, and the merge that beat one

`FAULTS` and `HOMES` are constants that say how long the fault list and the
bent-operator list are, so that a variant added to either enum and given a
control, but not spliced into the chain that walks it, fails a test instead
of quietly going uncontrolled.

A cohort merge beat `FAULTS` once, and the shape is worth knowing. Two waves
each added five faults and each raised the constant 13 → 18. Git merged the
two identical edits to 18 with no conflict at all, the variant list and the
chain were resolved as a union, and `Fault::all()` then walked one wave's
tail, stopped at its `None`, counted 18 and agreed with the constant — five
faults uncontrolled, with 153 tests passing. Clippy caught it, by the luck
of the two waves having spliced at the same variant and so left a duplicate
match arm. A ratchet whose own subject moved on both sides at once cannot
see the move; `crates/blyg-core/tests/it/chain_scan.rs` checks the chain's
shape instead, which no merge can satisfy by agreeing with itself.
