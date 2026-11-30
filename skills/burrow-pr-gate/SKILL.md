---
name: burrow-pr-gate
description: The checks a Burrow change must pass before it becomes a PR or is merged, applied at authoring time instead of in review. Use before committing a feature, before opening or merging a PR, and when reviewing an outside contribution.
---

# The pre-PR gate

These are the checks reviewers used to catch in PRs. Run them while writing.

## Mechanical (must pass)

```sh
scripts/check.sh --fix          # Windows: bash scripts/check.sh --fix (Git Bash)
scripts/check.sh docs           # also, after changing site/
```

`scripts/check.sh` is the gate and CI calls it, step by step, so what passes
here passes there. It formats (`--fix`), checks the community extension list
and the CI skip list (`scripts/ci-skip.py`), then runs clippy with `-D warnings`,
the workspace tests, and blyg-app's tests again with every UI string spelled
as Windows does (`Ctrl+B`, not `⌘B`), so a test that expects Mac glyphs fails
on your Mac instead of on Windows CI. Cargo runs `--locked`. Add a new
mechanical check as a step there, not as a line in this skill.

Commit tests before the feature: the first commit adds tests that fail,
later ones make them pass. `scripts/test-first.sh <base> <branch>` checks the
order (`--run` also runs those tests without the feature and wants a
failure). CI's `test-first` job fails a PR that changes product code but no
test, unless a commit has a `No-test: <reason>` trailer.

That trailer must sit in the **same final block** as `Co-Authored-By:`,
with no blank line between them: git parses only the message's last
paragraph as trailers, so a `No-test:` line in a paragraph of its own is
ordinary prose and the check still fails — naming the product file, not the
format, which sends you looking in the wrong place. Confirm it parsed
before you trust it: `git log -1 --format='%(trailers:key=No-test,valueonly)'`
prints the reason, or nothing at all.

A test drives the path the app runs. A `#[cfg(test)]` twin of a production
function (the same job with different inputs, or on another thread) proves
the twin only: a synchronous, test-only list rebuild always passed one flag
as false while the app's background rebuild computed it, so every test
passed on a value the app never used. Call the production function from the
test and wait for its result; if that's hard, change the function's shape
(`burrow-code-shape`), don't copy it.

A user-visible change adds a changelog fragment,
`changes/unreleased/<slug>.md` (`section: Added`, a blank line, `- ` entries;
format in `changes/unreleased/README.md`). Don't edit `CHANGELOG.md`: the
release stitches the fragments into it (`burrow-release`), and the workspace
tests check their format (`scripts/changelog-stitch.py check`).

Server-facing changes also run the real-studio e2e
(`BLYG_WORKER_DIR=<scratch studio build> scripts/e2e-local.sh`); browser pane
and web app changes run `scripts/browser-*-check.sh`.

When the maintainer turns on branch protection for `main`, the required
checks must include CI's `what changed` job (`changes`) as well as the Rust
jobs. If it fails, the Rust jobs are skipped, and GitHub counts a skipped
job as passing.

Before pushing again to a branch whose CI is still running, check for a run
in progress and let it finish when its output is what you're waiting on: a
push cancels it, and the non-blocking `timing` job is the only place its
figures exist, so cancelling one costs another full cycle to get them back.

## Judgement: the PR body

Fill in `.github/pull_request_template.md` (GitHub puts it in every new PR):
Why, What changed, Scope, Tradeoffs, Blast Radius, Verification. Its Blast
Radius and Verification prompts hold the questions a reviewer would ask:
public-repo hygiene, never-renamed identifiers, the `Backend` contract and
typing budget, security, both platforms, studio parity, tests against a real
studio, docs. Answer them there, not from memory.

Titles, of commits and of the PR, read `Area: what it does now` ("Writer
tests: move the caret the same way on Windows"). A new check's first commit
is `Check: <rule> (red: <what it caught>)`.

After a "keep both sides" merge of conflicting edits, run the gate and grep
for duplicated or dropped lines.

## Outside contributions

Read the whole diff before merging. CI checks new dependencies: the `deny`
job (policy in `deny.toml`) fails on a licence outside the allowed list or
a source other than crates.io on every PR, and on a RustSec advisory when
the PR changes `Cargo.lock` or `deny.toml` (and weekly, and on main). Run
`scripts/check.sh deny` after changing dependencies. A change to
`deny.toml` is a policy change; it needs its reason.

No check can judge a change to `.github/workflows/`, a `build.rs`, or a
script CI runs (`scripts/`). Reviewing those stays with the maintainer:
an outside contribution that touches them waits for the maintainer's own
read. A new exception to the `unsafe` or process-spawning ban shows up as
a change to `crates/blyg-core/tests/fixtures/lint-exceptions.txt`: read
that file's diff. New network calls inside the crates allowed an HTTP
client still need a read. Merging a version bump releases
(`burrow-release`).
