section: Development

- **blyg-ivm: the note on why keyed deltas beat a weight per row is
  re-derived for the operators the crate now has, and the property it rests
  on is checked.** `delta.rs` argued that a weight bought nothing because,
  with no join, no union and no re-keying, a row could never arrive twice.
  All three premises are false — `Join`, `LeftJoin`, `Union` and the
  re-keying `FlatMapKeys` are in `ops.rs` — and the conclusion holds for
  another reason, which is now what the paragraph says. Every operator's
  output key either keeps the input key, **extends** it (`FlatMapKeys`
  publishes `(group, key)`, `Join` `(left key, right key)`, `Union`
  `(side, key)`), so the re-keying is injective and two input rows cannot
  land on one output key, or names a **group**, where one row per group is
  the answer and the multiplicity is in the value: `CountBy`'s value *is*
  the count, so the crate does have a weight — in a row, where it can be
  read, retracted and refused (`Illegal::CountBelowZero`). `ops.rs`'s
  module docs hold that as a table, and `ops_tests`'s
  `every_operator_says_what_key_it_publishes` keeps it true of the file: a
  new `pub struct` there fails until it names the type its step publishes
  and which of the three its key is, with the classification checked
  against the type rather than taken on trust. The shape that would break
  the argument is a key that *projects* the input key over a collection of
  input rows, and `the_group_alone_could_not_be_the_key_and_canonical_is
  _where_it_would_show` is that loss, constructed. No operator was
  changed and no behaviour with it; `two_rows_in_one_group_keep_their_own
  _output_keys` is the case `FlatMapKeys` had no test for, two keys
  meeting in one group rather than one key moving between groups.
- **The same table, and the same guard, over `history.rs` — and the
  guard's own scope is now derived rather than conventional.** The scan
  read `ops.rs` alone, so it classified nine of the crate's eleven
  operators and said nothing about `history.rs`, which is where the next
  ordered or paced operator would go. `KeepOrder` and `PaceLayered` are
  now rows of a table in their own module docs, publishing
  `Batch<usize, (K, V)>` under a fourth word, **ranks**: a rank is an
  index into the order the step publishes, so it holds one row by
  construction, and the delta's value carries the row's own key, so a
  consumer can still say which row a rank now holds. Both halves are
  checked — a `Batch<usize, V>` is refused. On top of that,
  `no_operator_lives_outside_the_scan` walks the crate's `src/` and
  refuses any product file outside the scan that declares `pub fn step`,
  or that publishes a `Batch<…>` from a `pub fn` return or a `pub type`
  under any key but the input `K`. A file added before it is even wired
  into `lib.rs` fails, which is how it was calibrated. What it proves in
  passing is worth saying: `overlay.rs` publishes batches without a
  `step`, and does so under the input key — checked, not exempted.
- **The oracle said six laws and states seven.** `enum Law` has (a) to
  (g) plus the refusal precondition, so three claims in
  `tests/oracle/mod.rs` were stale — refusal as "a precondition of all
  six, not a seventh law" (wrong twice: all seven, and it would be an
  eighth), and the enum's own two. Two others that say "six" are right
  and stayed: `laws_of_stage` really checks (a) to (f), and the replay
  law really is six, because the history operators have no
  `reparameterise` and (g) is not a claim that can be made about them.
  Both now say *which* six, so the next reader cannot take either for the
  crate's total. One more in `fault_tests.rs` was stale the same way.
- **`Law::all()` is now derived from the declaration.** `Law::bit`'s
  exhaustive `match` forces a new law to be *acknowledged*, but nothing
  forced it into `Law::all()` (a literal array) or into `Laws::ALL` (a
  literal `0xff`) — and a law missing from the first has no control
  calibrated against it, while one missing from the second is checked by
  no property run at all, both with every test green. That is `FAULTS`'s
  failure in another shape, so `every_law_is_one_the_harness_asks_on_its
  _own` reads the variants out of the `enum Law` declaration and asserts
  `Law::all()` lists each one, and that `Laws::ALL` has every law's bit.
  No count was raised or lowered to make anything agree.
