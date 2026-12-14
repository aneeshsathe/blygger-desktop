# Burrow

Burrow is a blygger client: a native (Rust + GPUI), Notational-Velocity-fast, local-first studio for Blygger blogs
("blygs", https://blygger.org). Read `docs/SPEC.md` first. The agreed UX lives in the
clickable mocks under `docs/prototype/`.

- `crates/blyg-core`: API client, SQLite store, sync, and the `Backend` trait (the contract).
- `crates/blyg-ai`: AI providers, sign-in, TK prompts.
- `crates/blyg-ivm`: the incremental-view-maintenance operators — a batch of keyed changes in, the changes it caused out, so a live query costs the change and not the collection.
- `crates/blyg-app`: the GPUI UI. It talks only to `Arc<dyn Backend>`. `BLYGGER_FAKE=1 cargo run -p blyg-app` runs it on in-memory sample data.
- Server requirements (owner-API extensions to the reference Worker): `docs/SERVER.md`.
- One subsystem note per crate or layer, each saying why it is shaped as it is and what it deliberately doesn't do: `docs/CORE.md`, `docs/RENDER.md`, `docs/EXTENSIONS.md`, `docs/IVM.md`, `docs/AI.md`, `docs/THEMES.md`.
- Development checklists live in `skills/`. Read `skills/README.md` and follow every skill that matches the task: `burrow-pr-gate` before a commit, `burrow-release` for a release, `burrow-ivm` in or on the incremental engine.

Rules
- **This is a public repo.** Never commit personal data: names, emails, real blyg URLs,
  home-directory paths, account ids. Use `blyg.example.com` and invented sample content.
  User configuration lives in the Ghostty-style config file (`~/.config/blygger/config`),
  and secrets live in the macOS Keychain. Neither is ever in the repo.
- Never publish to, or write to, a real blyg during development. Use mocks or `wrangler dev`.
- Never print or log tokens.
- Never send synthetic keystrokes to the OS, or `pkill` by name, when testing the UI. Kill only PIDs you started, and capture only the app's own windows
  (`scripts/verify/burrow-verify.sh` does it this way; see `skills/verify-burrow`).
- The app was renamed from Blygger to Burrow in display only (see "Naming" in `docs/SPEC.md`).
  Never rename the bundle ID, Keychain service/accounts, data dir or db names, config path,
  `BLYGGER_*` env vars, the `blygger` binary, key contexts or action namespaces, or crates.
- `scripts/check.sh --fix` must pass before any commit: it formats, then runs what CI runs (fmt, the extension-list and CI-skip checks, clippy `-D warnings`, tests, and the Windows-wording tests; cargo `--locked`). After changing `site/`, run the docs step **as well** (`scripts/check.sh docs`, or `scripts/check.sh all`): a step name is not an addition, so `--fix docs` runs that one step and nothing else, and exits 0 having checked almost nothing.
- Personal and orchestration notes go in `CLAUDE.local.md` and `docs/private/` (both gitignored).
- A mistake that happens twice gets a check, not another sentence here; code is shaped so a
  correct change needs little context. How: `skills/burrow-code-shape`.

Rules with an enforcer (a new row needs a check shown failing on a real past instance; a row
goes once its mistake is a compile error):

| Rule | Enforced by |
|---|---|
| fmt, clippy (`-D warnings`) and tests pass | `scripts/check.sh`, which every CI step in `.github/workflows/ci.yml` calls (macOS and Windows) |
| `BLYGGER_*` and other env vars are read only through `DevFlags` | `crates/blyg-app/clippy.toml` bans `std::env::var`/`var_os`; read `crate::dev_flags::get()` |
| a main-window feature lives in its own file (`app/<feature>.rs`, an `impl MainView` block), not in `app.rs` | `crates/blyg-app/src/app/size_cap.rs`: `app.rs` may not grow past `APP_RS_MAX_LINES` (lowered, never raised) |
| tests wait for a condition, never a fixed sleep | `clippy.toml` bans `std::thread::sleep` in blyg-app (use `crate::test_wait`) and in blyg-core, blyg-ai, `blyg-ext*` (use `blyg_core::wait`) |
| `blygger --version`/`--help`/`--option` never start the app | `cli::route` + `crates/blyg-app/tests/cli.rs` |
| text naming the studio floor says `MIN_STUDIO` | `server_notice.rs` tests (scan of code and `site/src`) |
| `site/src/generated/*` match the keymap and config keys | `keymap_docs.rs`, `blyg-core/tests/it/config_docs.rs` |
| the running version has a `releases.md` heading | `update/tests.rs` |
| UI verification never touches real data | `scripts/verify/burrow-verify.sh` refusals, `tests/verify_script.rs` |
| no verification shot is taken while the screen is locked, and a blank (one-colour) shot fails | `scripts/verify/burrow-verify.sh` (`check_unlocked`, `scripts/verify/shotcheck.swift`), `tests/verify_script.rs` |
| UI text with ⌘ ⌥ ⇧ ⌃ is respelled on Windows (`keymap::hint` or `platform_text::Text`) | `platform_text.rs` scan of blyg-app's string literals; `steps.rs` Windows-wording test |
| UI text tests hold on both platforms' spelling | the `windows` job, which runs every test that runs on both in Windows' spelling natively; `scripts/check.sh wording` (CI's macOS step "Test (Windows wording)") for the blyg-app tests Windows never runs, which it names on its command line; `platform_text::spelled_as` for one test |
| the wording pass names every blyg-app test Windows never runs (one it misses has no Windows spelling checked anywhere) | `blyg-core/tests/it/wording_scan.rs` (walks blyg-app's module tree for `#[cfg]`s macOS keeps and Windows drops, against the filters in `scripts/check.sh`) |
| tests move the caret and edit with keys both platforms read alike (no ⌘+arrow, ⌥+←/→, no literal redo: `platform_text::redo_keys()`) | `platform_text.rs` `tests_dont_send_macos_only_caret_keys` (scan of blyg-app's sources) |
| Windows keys: no AltGr characters, no clashes, overrides name real keys | `keymap.rs` tests `no_windows_key_is_an_altgr_character`, `windows_overrides_are_real_and_clash_with_nothing` (run on every platform) |
| tour steps quote real keys (bound to what the step waits for), menu items and “labels” | `onboarding/caption_tests.rs` (both platforms' wording) |
| the reading list converges, prunes only after a whole walk, and stays cheap | `blyg-core/src/sync/walk_model_tests.rs` (proptest model driving `walk::Read`) |
| crates depend only on what their runtime allows (GPUI in `blyg-app` only) | `blyg-core/tests/it/crate_graph.rs` (`cargo metadata`) |
| each new thing in the target studio's contract gets a test before it's built (or an exemption with a reason); a sync starts at `[target]` | `blyg-core/tests/it/contract_coverage.rs` over `openapi-current.json` and `tests/fixtures/contract-coverage.toml` |
| tests are committed before the code they test, and fail without it | `scripts/test-first.sh` (`--run` before each merge); CI's `test-first` job fails a PR changing product code with no test, unless a commit has `No-test: <reason>` |
| every repo path or file name a dev doc names in backticks exists (another repo's path followed by `(other repo: <name>)`) | `blyg-core/tests/it/doc_paths.rs` |
| a PR skips the Rust jobs only for paths no code reads | `scripts/ci-skip.py check` (CI `changes` job) |
| new dependencies pass licences and sources (and RustSec advisories when dependencies change, weekly and on main) | `deny.toml` + CI `deny` job |
| unsafe code only in blyg-app, item by item | every other crate root has `#![forbid(unsafe_code)]` (`crate_graph.rs`); `[workspace.lints] unsafe_code = "deny"` + `#[expect(unsafe_code, reason)]` in blyg-app |
| process spawning only where a module says why | clippy `disallowed-types` `std::process::Command` in each crate's `clippy.toml` |
| the files lifting the unsafe or `Command` ban are one reviewed list | `blyg-core/tests/it/lint_exceptions.rs` + `tests/fixtures/lint-exceptions.txt` |
| a silenced lint says why, and goes once stale | clippy `allow_attributes` + `allow_attributes_without_reason` (workspace lints) |
| every crate has a `clippy.toml` and `[lints] workspace = true`; tracked crates are members; only the NETWORK crates have direct HTTP-client dependencies | `blyg-core/tests/it/crate_graph.rs` |
| no personal data that a pattern can find (home paths, emails, blyg-named hosts, GitHub owners) in tracked or new files; names and account ids still need the rule above | `blyg-core/tests/it/personal_data.rs` + `tests/fixtures/personal-data-allow.txt` |
| checks that read git don't skip on CI | `blyg-core/tests/it/no_git.rs` |
| names existing installs depend on never change (bundle ID, Keychain, data dir, db, config path, binary, key contexts, action namespaces, `BLYGGER_*` names DevFlags reads) | `crates/blyg-app/src/never_rename_tests.rs` |
| e2e signs in only through `studio_login` and waits out a 429 only through `retry_429` | `crates/blyg-core/tests/it/e2e/sign_in_path.rs` (`one_sign_in_path`, runs in the normal `cargo test`) |
| no entries are written into `CHANGELOG.md` between releases (a change adds a fragment in `changes/unreleased/`) | `scripts/changelog-stitch.py check`, run by `blyg-core/tests/it/changelog_stitch.rs` (`the_repos_fragments_pass_check`) |
| tests assert time only through `wait::Budget`, in ignored `timing_…` reports run one at a time by CI's non-blocking `timing` job (macOS only; Windows timing isn't measured); tests guarding an algorithm count work | `blyg-core/tests/it/timing_scan.rs` (`the_timing_job_runs_one_report_at_a_time`: several at once and each report times the others) |
| `Budget::fastest` only where a step's runs are samples of one quantity; a cache its first call fills (one inside a callee counts) makes them two, and the minimum then reads as a cautious figure for the step while being a confident one for another question | `blyg-core/src/wait_tests.rs` (`runs_that_fall_are_told_from_runs_that_sit_together`, over the runs CI printed), and a fastest-of line says so when its runs fall |
| a backend swap rebuilds the reading state only through `reading_for_new_backend` | `crates/blyg-app/src/reading/count_read_tests.rs` (`the_reading_state_is_rebuilt_in_one_place`; its self-test holds the old `finish_connect` shape) |
| blyg-core's test-only hooks (`test-support`) are enabled only in `[dev-dependencies]` | `blyg-core/tests/it/crate_graph.rs` (`test_support_is_only_a_dev_dependency`) |
| the contract Burrow targets is one its own guard accepts (widen `api::contract` in the change that vendors a new major) | `blyg-core/tests/it/contract_coverage.rs` (`burrow_accepts_the_vendored_contract`) |
| no feature is gated on a parsed version (`contractVersion` or a studio version); the functions that may read one are one reviewed list | `blyg-core/tests/it/version_gates.rs` (scan of product code; `ALLOWED`) |
| every capability gate is listed as guarding a read or a write and asks for a named `…OPERATION…` constant; a read or display gate names only operations the contract grants on the read scope | `blyg-core/tests/it/capability_gates.rs` (`GATES`, over `openapi-current.json`'s `security` scopes) |
| a store function that deletes rows of a list table (subscriptions, hoppers, reading, items, versions, shelf) names the prune decision (`api::Prune`), is private, or is on the reviewed list | `blyg-core/tests/it/list_prune_scan.rs` + `tests/fixtures/list-prune-allow.txt` |
| every e2e subscription is bound to a drop guard that names it (`Unsub`, `ApiUnsub`) | `blyg-core/tests/it/e2e/subscribe_guard.rs` (runs in the normal `cargo test`) |
| a `BLYGGER_*` variable this build ignores is said at startup (a debug build refuses to start); every variable has a class | `crates/blyg-app/src/dev_flags.rs` (`ignored`, and the test `every_blygger_name_has_a_class`) |
| a key or click modifier handled outside the keymap is on a reviewed list with its chord (checked against the Windows keymap), and none reads the platform key alone | `crates/blyg-app/src/key_handlers_tests.rs` + `crates/blyg-app/fixtures/key-handlers-allow.txt` |
| tests hold cmd for a click through `Modifiers::secondary_key(cx)` or a per-platform `match`, never the platform key bare (a deliberate use says `the platform key itself` in a comment) | `crates/blyg-app/src/key_handlers_tests.rs` (`tests_dont_hold_the_platform_key_bare`) |
| a test's extension processes end when the test does (a window's host is made through `extensions::new_host`, which stops it at the test's end) | `crates/blyg-app/src/extensions/children_tests.rs` (`a_tests_extension_children_end_with_it`) |
| shell that CI or a release runs has no bash pattern substitution (`${var//…}`), and the release-notes script finishes on a large changelog under `/bin/bash` 3.2 | `blyg-core/tests/it/shell_scripts.rs` |
| sample data's HTML is what a blyg serves: no raw `[[`, `![[` or `[[+` outside code | `crates/blyg-app/src/fake/sample_html_tests.rs` (`sample_html_has_no_raw_brackets`) |
| a stamp a `test-support` build writes is greater than the last, so how many rows share an `updated` is not a function of how fast the test ran — a work count can stay an equality and keep the product's own key | `blyg-core/src/util.rs` (`stamp_ms`), `store/tests.rs` (`stamps_in_a_burst_are_all_different`, `posts_seeded_in_a_loop_get_one_timestamp_each`) |
| an exhaustive `next(self) -> Option<Self>` chain walks every variant once (one head, one tail, no fork): a merge that splices each wave's own tail orphans the variants after the first, and a count both waves raised alike agrees with the severed walk | `blyg-core/tests/it/chain_scan.rs` (`every_next_chain_walks_every_variant_once`; `the_merge_that_spliced_two_tails_is_caught` holds that merge of blyg-ivm's `Fault` chain verbatim) |
| every click target (`.on_click`, `.on_mouse_down`) has a `.role(…)` (not `GenericContainer`) and an `.aria_label(…)` that names something (not empty, not only a glyph) on its own chain (a text child is no name), or is rooted at an `a11y::` control constructor, called by that path (directly, or through the nearest same-file closure in its `fn` or a same-file `fn`/method; a literal id, or a tuple id's name, is `area.thing`, a literal label has a letter or digit; `decorative` and containers are refused a click, not a mouse-down); a mouse-down-only target also needs a press action; the baseline of today's unnamed ones only shrinks | `crates/blyg-app/src/a11y_names_tests.rs` + `crates/blyg-app/fixtures/a11y-unlabelled-allow.txt` (`the_bare_split_close_is_caught` holds `split.rs`'s bare "×" verbatim) |
| an animation that moves, resizes or repeats sits in the `Moving` branch of `delight::motion(site)` (or a branch `delight::reduce_motion()` chooses), and each site's scene goes `Still` under Reduce Motion (fades may run either way; only macOS reports the setting); the baseline, keyed by what moves, only shrinks | `crates/blyg-app/src/reduce_motion_tests.rs` + `crates/blyg-app/fixtures/reduce-motion-allow.txt` (`the_syncing_pulse_and_the_error_shake_are_caught`: gating the pulse alone leaves the shake caught), `crates/blyg-app/src/app/reduce_motion_sites_tests.rs` |
| interface text written as a number in `.text_size(…)`, or in the `let` of a name used as the whole size, is at least 10 pt; the baseline, keyed by the size, only shrinks | `crates/blyg-app/src/text_floor_tests.rs` + `crates/blyg-app/fixtures/text-floor-allow.txt` (`the_side_tab_label_at_eight_and_a_half_is_caught`, `a_let_bound_size_floored_at_nine_is_caught`) |
| the menu bar has the HIG's menus in its order (Burrow, File, Edit, Format, View, Blyg, Post, Window, Help) with their standard items in their order (About alone first, Settings…, Services, Hide, Hide Others, Show All, Quit last; Undo … Select All; Window's Minimize, Zoom, Bring All to Front), and Windows has its own tree without the Mac's window items. A File menu with Close Window, a top-level Format and Help starting with Burrow Help are Burrow's decisions (the HIG plan's Decisions), not the HIG's for every app. Today's misses are a baseline that only shrinks: a fix deletes its line | `crates/blyg-app/src/hig_menu_structure_tests.rs` + `crates/blyg-app/fixtures/hig-menu-structure-baseline.txt` |
| a standard key of the HIG's table (both platforms' keymaps, shifted symbols as their key with shift) does its standard command or nothing, the keys of commands every app offers are carried by that command's menu item (full path), and ⌘. is bound to Cancel (baseline, as above) | `crates/blyg-app/src/hig_standard_keys_tests.rs` + `crates/blyg-app/fixtures/hig-standard-keys-baseline.txt` |
| turning one listed toggle on changes its own menu items (check or label) and nothing else in the bar, whose shape stays the same; the Windows Menu panel's item arm binds and uses `checked` (a reading of its source, which only Windows compiles) (baseline, as above) | `crates/blyg-app/src/hig_toggle_state_tests.rs` + `crates/blyg-app/fixtures/hig-toggle-state-baseline.txt` |
| a relaunch through `open_main` reopens the window's frame (through `WindowOptions` bounds), screen and post (baseline, as above) | `crates/blyg-app/src/app/hig_restoration_tests.rs` + `crates/blyg-app/fixtures/hig-restoration-baseline.txt` |
| text reads in every built-in theme: the listed text/ground pairs (palette tokens, the derived palettes and grounds, status text through its helpers) meet their size class (the HIG's table: 4.5:1 below 18 pt regular, 3:1 at 18 pt or bold), and text isn't dimmed with `.opacity(` where it is drawn (outside `theme.rs`); misses are a baseline that only shrinks (the contrast one is empty), under the old 3:1/4.5:1 floor | `crates/blyg-app/src/hig_visual_tests/contrast_tests.rs`, `crates/blyg-app/src/hig_visual_tests/text_dimming_tests.rs` + `crates/blyg-app/fixtures/hig-contrast-baseline.txt`, `crates/blyg-app/fixtures/hig-text-dimming-baseline.txt` |
| a status colour (`over`, `warn`, `amber`, `green`) reaches `.text_color` only through its readable helper (`over_text()`, `warn_text()`, `amber_text()`, `green_text()`, or `on_status_text(..)` on the status bar); the raw tokens stay light for marks | `crates/blyg-app/src/hig_visual_tests/status_text_tests.rs` (`the_scan_catches_raw_status_text` holds Site's raw green "Saved") |
| every click target the Posts and Reader scenes measure is at least 20×20 pt | `crates/blyg-app/src/hig_visual_tests/hit_targets_tests.rs` + `crates/blyg-app/fixtures/hig-hit-target-baseline.txt` |
| in the listed nestings, a corner is no rounder than its parent's radius less its inset (`max(R − d, 0)`; capsules exempt) | `crates/blyg-app/src/hig_visual_tests/concentric_tests.rs` + `crates/blyg-app/fixtures/hig-concentric-baseline.txt` |
| `packaging/Info.plist.in`'s Services `NSMessage`s and URL schemes each have exactly one handler in blyg-app, every handler is declared, and the `blygger` scheme the HIG plan settled is declared, handled and registered on Windows (HIG 04 O1; red on the missing `blygger` scheme) | `blyg-core/tests/it/hig_entry_points.rs` + `tests/fixtures/hig-entry-points-baseline.txt` (shrinks only) |
| a command line carrying a `blygger:` URL starts the app, and a Services capture's address stays inside its one attribution link (proptests over hostile URLs); each way in for outside URLs is a reviewed entry whose file doesn't name the backend (a substring proxy, not a proof that it doesn't write) (HIG 04 O2; red on the Services breakout and on a split URL running `+import-opml`) | `crates/blyg-app/src/hig_deep_links_tests.rs` + `crates/blyg-app/fixtures/hig-deep-links-baseline.txt` (shrinks only) |
| the OS's notifications are called only from a reviewed sink that calls `notify::decide(`, and once blyg-core has a notify module the laws must drive it; the laws themselves (timely only, never in front or opted out, one live per item, liveness, badge) hold only a model until 04:T5 (HIG 04 O3; shown failing on the ungated GPUI call) | `blyg-core/tests/it/hig_notifications.rs` + `tests/fixtures/hig-notifications-baseline.txt` |
| a function in blyg-app's AI code that writes post text records provenance, or is listed with its reviewed write set (proofread is the one undisclosed entry) (HIG 04 O5; red on proofread) | `blyg-core/tests/it/hig_ai_disclosure.rs` + `tests/fixtures/hig-ai-disclosure-baseline.txt` (shrinks only) |
