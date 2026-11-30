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
