section: Development

- **The version check reads comparisons under any names.**
  `version_gates.rs` now also finds a function that orders versions it
  parses on their dots (an `Ordering` from `split('.')` and `.parse`), and
  every function that calls one, whatever their parameters are called; it
  found `setup_walk`'s `compare`, `newest` and `whats_new`, which choose
  which settings the setup walk shows as new and gate no feature, and are
  on its reviewed list with that reason.
