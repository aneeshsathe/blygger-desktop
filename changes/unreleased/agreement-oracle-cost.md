section: Development

- **Tests: a case in a GPUI property test closes its window, and the app's
  globals are set once.** The reading list's read-mark agreement oracle
  (`crates/blyg-app/src/reading/read_mark_agreement_tests.rs`) runs 128
  histories twice over in one GPUI app, and left every case's window open
  and re-ran `bind_keys` per case — so a refresh drew every window a case
  had ever opened, through a keymap each case made one table longer, and
  every case's `LiveBackend` (two SQLite connections and a writer thread)
  stayed alive. A case cost 271 ms at the start of the run and 1,080 ms
  thirty-two cases in; it now costs the same at both ends, the test goes
  from 264 s to 32 s, and blyg-app's suite from ~264 s (bounded below by
  this one test) to 75 s. Same 128 cases, same six properties, same
  histories. Closing the window also drops the backend, and so both SQLite
  connections, before the case's `TempDir` is removed, and joins the typing
  writer: 256 of each used to stay alive to the end of the test, with the
  databases' files unlinked under them.
- **The same oracle's calibration now has a case that is certain, not
  merely likely.** The fault it was calibrated on — `r.refilter()` gone
  from `MainView::read_marked`, which leaves All unread listing a post it
  has just marked read — was caught by three of four runs of the drawn
  histories and missed by the fourth, because the runner is seeded from
  entropy and reaching the state needs All unread to be picked *and* a
  later mark to raise a listed row. The minimal history it shrinks to (one
  held row, two events) is now
  `a_mark_in_all_unread_stops_listing_the_row_it_read`, which runs every
  time and asks the same six properties through the same path. The search
  still draws 128 fresh histories; nothing was narrowed to make the
  calibration repeatable.
- **Known residual, Windows.** The per-case setup that is left is
  `crate::test_wait::settle`'s twenty 2 ms sleeps (15 s of the test's 32 s
  on macOS, 10 s of it real sleeping). `std::thread::sleep` on Windows
  honours the system timer period, typically about 15.6 ms, so the same
  twenty rounds cost roughly 0.3 s a run there instead of 0.04 s — about
  80 s over the test rather than 15 s. Left alone deliberately: `settle`
  waits for background work that has already started, and no cheaper
  condition for "the view's startup work has landed" was identified.
- **Known issue, Windows: the 128-case agreement search does not run there.** It
  hangs and takes the whole test binary with it — CI showed 631 tests completing
  in the three minutes before it started and none after, then the 90-minute job
  timeout. The written case runs on both platforms, so the fault this oracle is
  calibrated against stays covered; what Windows loses is the random search. The
  suspected cause (unverified) is `remove_window()` waiting on a platform event a
  headless runner never delivers.
