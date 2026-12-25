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
/// nothing; the pointer finds an element, or something inside it, at its own
/// centre, not the window, its container or nothing (GPUI's fault that
/// `platform::forward_hit_tests` works around); and `ax` refuses a run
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
        "ok: axcheck failed a tab the pointer finds only the window at",
        "ok: axcheck failed a tab the pointer finds only its container at",
        "ok: axcheck failed a tab the pointer finds nothing at",
        "ok: axcheck failed a tab the pointer finds a button elsewhere at",
        "ok: axcheck passed itself, inside, a web view, one drawn over, and a title-bar button",
        "ok: axcheck called a dump with nothing hit-tested inconclusive",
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

/// The bundle's own refusal as `main` wires it, seen from outside: started
/// with nothing, an empty or default data dir, or no config, it exits 2. Its
/// extensions are the same binary run as `+ext <name>` with every
/// `BLYGGER_*` scrubbed, so they must start there (they were refused, and no
/// bundled extension ran in a `--bundle` run).
#[cfg(target_os = "macos")]
#[test]
fn the_verify_script_checks_the_bundles_own_refusal() {
    has_lines(&[
        "ok: the bundle refuses an empty environment",
        "ok: the bundle refuses an empty BLYGGER_DATA_DIR",
        "ok: the bundle refuses the default data dir by name",
        "ok: the bundle refuses an empty BLYGGER_CONFIG",
        "ok: the bundle runs with fake mode, its own data dir and config",
        "ok: the bundle serves its extensions in their scrubbed environment",
    ]);
}

/// A menu dump is evidence people share. The Services submenu lists the
/// tools this Mac has, so only its title is kept; a dump naming the account
/// or the computer is deleted, without saying what matched; and a read that
/// fails or is interrupted leaves no file.
#[cfg(target_os = "macos")]
#[test]
fn the_verify_script_keeps_personal_data_out_of_a_menu_dump() {
    has_lines(&[
        "ok: kept a menu dump with the Services submenu's title alone",
        "ok: refused a menu dump holding the Services submenu's items",
        "ok: deleted a menu dump holding the Services submenu's items",
        "ok: deleted a menu dump holding the account's full name",
        "ok: deleted a menu dump holding the account's short name",
        "ok: deleted a menu dump holding the computer's name",
        "ok: the refusal doesn't print the account's full name",
        "ok: the refusal doesn't print the account's short name",
        "ok: the refusal doesn't print the computer's name",
        "ok: refused a menu dump when no name can be read to check it against",
        "ok: a clean menu read is kept as evidence",
        "ok: a failed read left no menu dump",
        "ok: an interrupted read left no menu dump",
        "ok: a read holding a name left no menu dump",
        "ok: the kept Info.plist says ~ for the home folder",
    ]);
}

/// `stop` signals the app its run started and nothing else (a launch that
/// died early used to leave run.env naming the script's own shell), and a
/// launch that fails or is interrupted, before or after its app starts,
/// leaves no marker, bundle, lock or app. One bundled run lives at a time
/// across evidence dirs.
#[cfg(target_os = "macos")]
#[test]
fn the_verify_script_signals_and_leaves_only_its_own() {
    has_lines(&[
        "ok: stop left the shell of a run that never started its app running",
        "ok: stop left a shell that run.env calls the app running",
        "ok: a PID with another start time isn't the run's",
        "ok: a run records when its process started",
        "ok: a launch whose bundle wouldn't build left nothing behind",
        "ok: a launch interrupted before its app started left nothing behind",
        "ok: a launch with no window lister left nothing behind",
        "ok: a launch interrupted after its app started left nothing behind",
        "ok: refused a bundled launch beside a live one in another evidence dir",
        "ok: took over a dead run's lock",
        "ok: a run leaves another run's lock alone",
        "ok: stop dropped its run's lock",
    ]);
}

/// Settings is a window of its own since 0.36.0, so a scene that opens it
/// ends with two windows. `shot` captures each window the app owns (the
/// lister's ids for its PID) and nothing else; the in-app snapshot picks
/// the Settings window itself (`src/demo_window_tests.rs`).
#[cfg(target_os = "macos")]
#[test]
fn the_verify_script_shoots_every_window_the_app_owns() {
    has_lines(&[
        "ok: a shot is of each window the app owns (Settings and the main window), and no other",
    ]);
}
