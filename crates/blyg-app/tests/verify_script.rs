//! `scripts/verify/burrow-verify.sh selftest`: the verification script
//! still reads the app's demo scenes (from this build's `blygger +scenes`,
//! the registry in `src/scenes.rs`) and still refuses what would touch real
//! data: a release or installed build, overriding the data/config/token
//! variables, a config naming a real blyg. It starts no app. The selftest
//! runs once; each test below reads its output.

#![cfg_attr(
    target_os = "macos",
    expect(clippy::disallowed_types, reason = "tests run the verification script")
)]

#[cfg(target_os = "macos")]
struct Selftest {
    ok: bool,
    stdout: String,
    stderr: String,
}

#[cfg(target_os = "macos")]
fn selftest() -> &'static Selftest {
    static RUN: std::sync::OnceLock<Selftest> = std::sync::OnceLock::new();
    RUN.get_or_init(|| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let out = std::process::Command::new("bash")
            .arg(root.join("scripts/verify/burrow-verify.sh"))
            .arg("selftest")
            .env("BLYGGER_BIN", env!("CARGO_BIN_EXE_blygger"))
            .output()
            .expect("run bash");
        Selftest {
            ok: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    })
}

#[cfg(target_os = "macos")]
fn has_lines(lines: &[&str]) {
    let s = selftest();
    for line in lines {
        assert!(
            s.stdout.contains(line),
            "missing '{line}':\n{}{}",
            s.stdout,
            s.stderr
        );
    }
}

#[cfg(target_os = "macos")]
#[test]
fn the_verify_script_passes_its_selftest() {
    let s = selftest();
    assert!(s.ok, "{}{}", s.stdout, s.stderr);
    has_lines(&["rd-stream among them"]);
}

/// The 0.28 user-testing pass took its shots while the Mac was locked and
/// read nothing wrong into them. The script refuses a locked console
/// (`IOConsoleLocked` in `ioreg -n Root -d1 -a`) and fails a shot that is
/// one flat colour; its selftest feeds each check both answers.
#[cfg(target_os = "macos")]
#[test]
fn the_verify_script_refuses_a_locked_screen_and_a_blank_shot() {
    has_lines(&[
        "ok: refused a locked console",
        "ok: allowed an unlocked console",
        "ok: refused a blank shot",
        "ok: allowed a drawn shot",
    ]);
}

/// HIG plan 01, O2: `burrow-verify.sh ax <run dir>` dumps the running app's
/// accessibility tree (read-only: `scripts/verify/axdump.swift`) and checks
/// it with `scripts/verify/axcheck.py`. The selftest feeds the checker canned
/// dumps: the toolbar's buttons must sit in one window, each with its
/// identifier and an exact name; a bare press target (the `split-close`
/// "×") fails; a dump it can't trust (not settled, capped, AX errors, a
/// count that disagrees, an empty view in the window it checks, AX errors
/// even with no window) is inconclusive, not a pass, while an empty second
/// window doesn't hide the main window's failures; a list row AccessKit
/// gives as static text (a `ListBoxOption`, the posts and stream rows) is
/// named by its value, as VoiceOver reads it, while a button's value names
/// nothing; and `ax` refuses a run
/// it didn't start, outside the evidence dir, or not a debug build.
#[cfg(target_os = "macos")]
#[test]
fn the_verify_script_checks_the_ax_tree() {
    has_lines(&[
        "ok: the toolbar list names Publish",
        "ok: +toolbar refused show-buttons = false",
        "ok: axcheck failed a window with no toolbar buttons",
        "ok: axcheck failed an unnamed press target",
        "ok: axcheck passed a named window",
        "ok: axcheck failed a dump with no window",
        "ok: axcheck failed a near-miss name",
        "ok: axcheck failed a right name with the wrong identifier",
        "ok: axcheck failed a one-of slot with neither present",
        "ok: axcheck passed without an absent if-shown button",
        "ok: axcheck passed a second window holding the toolbar",
        "ok: axcheck failed a toolbar split across two windows",
        "ok: axcheck failed a window-button subrole away from the title bar",
        "ok: axcheck failed a nameless button with no press action",
        "ok: axcheck failed a toolbar button with no press action",
        "ok: axcheck failed a name with no letter or digit",
        "ok: axcheck passed a button named by its title element",
        "ok: axcheck called a not-settled dump inconclusive",
        "ok: axcheck called a capped dump inconclusive",
        "ok: axcheck called a dump with AX errors inconclusive",
        "ok: axcheck called a dump whose count disagrees inconclusive",
        "ok: axcheck failed a main window beside an empty second window",
        "ok: axcheck called an empty toolbar window inconclusive",
        "ok: axcheck called a dump with AX errors and no window inconclusive",
        "ok: axcheck didn't take an empty title element as a name",
        "ok: axcheck passed a pressable static text named by its value",
        "ok: axcheck failed a pressable static text with no value text",
        "ok: axcheck didn't take a button's value as its name",
        "ok: axcheck refused a toolbar list with an unknown presence",
        "ok: axcheck refused a toolbar list with no always rows",
        "ok: refused ax on a missing run dir",
        "ok: refused ax on a run outside the evidence dir",
        "ok: refused ax on a run whose binary isn't a debug build",
        "ok: refused ax on a run whose app isn't ours",
    ]);
}

/// HIG plan 04, T8: `burrow-verify.sh launch --bundle <scene>` wraps the
/// debug binary in a throwaway `.app` inside the run dir, so Info.plist
/// features (Services, URL schemes) and the menu bar can be seen. Its bundle
/// ID is the real one plus `.verify`, never the real one (LaunchServices,
/// the Keychain and saved state key on it), its name isn't Burrow, it is
/// ad-hoc signed, and only a `.../debug/blygger` build goes inside. `stop`
/// unregisters it only inside the evidence dir. The `menu` step's reader
/// renders a canned menu-bar dump; it refuses a run dir it didn't start.
#[cfg(target_os = "macos")]
#[test]
fn the_verify_script_builds_a_throwaway_bundle() {
    has_lines(&[
        "ok: refused the real bundle id",
        "ok: refused a bundle id without the .verify suffix",
        "ok: allowed the .verify bundle id",
        "ok: refused to bundle a non-debug binary",
        "ok: refused to bundle an installed app's binary",
        "ok: refused launch --bundle with no scene",
        "ok: refused an unknown launch option",
        "ok: the bundle's Info.plist has the .verify id",
        "ok: the bundle's name isn't the real app's",
        "ok: the bundle is ad-hoc signed",
        "ok: the bundled binary runs (--version)",
        "ok: refused to unregister a bundle outside the evidence dir",
        "ok: menu text renders a canned menu dump",
        "ok: refused a menu dump holding the Apple menu's items",
        "ok: deleted a menu dump holding the Apple menu's items",
        "ok: kept a menu dump of the app's own menus",
        "ok: stop dropped the .verify id's preferences file and kept the real one",
        "ok: refused menu on a missing run dir",
        "ok: refused axdump --menu without a pid",
    ]);
}

/// The bundle stays fake when LaunchServices starts it without the script
/// (Services, a Dock recent, reopen at login, a double-click): its
/// Info.plist's `LSEnvironment` forces fake mode and the run's own data,
/// config and extensions dirs, and a bundle without them is refused. Two
/// bundled runs never live at once (they share the `.verify` ID); a dead
/// run's bundle is swept; `stop` finds the bundle in the run dir itself and
/// cleans the `.verify` ID's files (never the real ID's); run dirs are
/// compared resolved; the menu outline shows glyph keys (↩).
#[cfg(target_os = "macos")]
#[test]
fn the_verify_script_keeps_its_bundle_fake_outside_it() {
    has_lines(&[
        "ok: the bundle's LSEnvironment forces fake mode and the run's own dirs",
        "ok: refused a bundle whose LSEnvironment has no BLYGGER_FAKE",
        "ok: refused launch --bundle beside a live bundled run",
        "ok: swept a dead run's bundle",
        "ok: kept a live run's bundle while sweeping",
        "ok: stop cleaned a bundle its run.env doesn't name",
        "ok: forgot the .verify ID's files and kept the real ID's",
        "ok: a run.env with an empty BUNDLE isn't a bundled run",
        "ok: check_run took a relative bundled run dir with a trailing slash",
        "ok: refused ax on a run whose binary is inside an app bundle",
        "ok: sed replacements keep / & and \\ literal",
        "ok: menu text shows a glyph key",
    ]);
}

/// The last review's fixes: doctor checks a relative or trailing-slash run
/// dir's bundle against its resolved paths, a bundle made in a relative dir
/// holds absolute paths in its LSEnvironment, and a bundled launch marks its
/// run as live before the bundle exists, so a concurrent `launch --bundle`
/// refuses instead of sweeping it.
#[cfg(target_os = "macos")]
#[test]
fn the_verify_script_resolves_bundle_paths_and_marks_a_starting_run() {
    has_lines(&[
        "ok: doctor's bundle check took a relative run dir with a trailing slash",
        "ok: a bundle made in a relative dir holds absolute paths",
        "ok: a starting bundled run reads as live before its bundle exists",
    ]);
}
