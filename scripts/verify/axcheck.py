#!/usr/bin/env python3
"""Check an AX dump (axdump.swift) against HIG plan 01's law O2.

    axcheck.py [--scene NAME] <dump.jsonl> <toolbar.tsv>

The law: the window exposes the toolbar's buttons by name (each `always`
row of `blygger +toolbar`, and one of the `one-of` rows), and no element
with a press action (AXPress) has an empty title and an empty description
(AppKit's traffic lights aside: VoiceOver names them by their subrole).
A dump with no window fails too: then nothing was checked.

A button counts as named when an element with a press action, or a button
role, has a title or description equal to one of the row's names (case and
a trailing "…" aside), or starting with it and a space ("Publish ⌘⏎").

Prints a summary, one line per violation, and `ax: PASS` or `ax: FAIL`.
Exit 0 on PASS, 1 on FAIL, 2 on bad input. Standard library only.
"""

import json
import sys
from collections import Counter

# AppKit's own title-bar buttons (the traffic lights) carry no title or
# description: VoiceOver names them from the subrole ("close button"). They
# aren't Burrow's elements, so the press-target rule leaves them out.
WINDOW_BUTTONS = {"AXCloseButton", "AXMinimizeButton", "AXZoomButton", "AXFullScreenButton"}
BUTTON_ROLES = {"AXButton", "AXCheckBox", "AXRadioButton", "AXMenuButton", "AXPopUpButton"}


def norm(s):
    return s.strip().rstrip("…").strip().casefold()


def names_match(text, names):
    t = norm(text)
    return bool(t) and any(t == n or t.startswith(n + " ") for n in names)


def load(dump_path, toolbar_path):
    meta, elements = None, []
    with open(dump_path, encoding="utf-8") as f:
        for line in f:
            if not line.strip():
                continue
            o = json.loads(line)
            if o.get("meta"):
                meta = o
            else:
                elements.append(o)
    rows = []
    with open(toolbar_path, encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n")
            if not line or line.startswith("#"):
                continue
            action, presence, names = line.split("\t")
            rows.append((action, presence, [n for n in names.split("|") if n]))
    return meta, elements, rows


def check(meta, elements, rows):
    """Returns (summary lines, violation lines)."""
    summary, bad = [], []
    windows = (meta or {}).get("windows", 0)
    press = [e for e in elements if e.get("press")]
    roles = Counter(e.get("role") or "(none)" for e in elements)
    summary.append(
        f"{windows} window(s), {len(elements)} element(s), {len(press)} with a press action"
        + (f"; settled after {meta.get('reads')} read(s)" if meta and meta.get("settled") else
           f"; NOT settled after {(meta or {}).get('reads', 0)} read(s)")
        + ("; capped" if meta and meta.get("capped") else "")
    )
    summary.append("roles: " + (", ".join(f"{r} {n}" for r, n in roles.most_common()) or "none"))
    if meta is None or windows == 0:
        bad.append("no window in the dump: nothing to check (is the app on screen?)")
        return summary, bad

    candidates = [e for e in elements if e.get("press") or e.get("role") in BUTTON_ROLES]

    def named(row):
        ns = [norm(n) for n in row[2]]
        return any(names_match(e.get("title", ""), ns) or names_match(e.get("description", ""), ns)
                   for e in candidates)

    for row in rows:
        if row[1] == "always" and not named(row):
            bad.append(f"toolbar button not exposed by name: {row[0]} ({' | '.join(row[2])})")
    slot = [r for r in rows if r[1] == "one-of"]
    if slot and not any(named(r) for r in slot):
        bad.append("toolbar button not exposed by name: one of "
                   + ", ".join(f"{r[0]} ({' | '.join(r[2])})" for r in slot))
    for e in press:
        if e.get("subrole") in WINDOW_BUTTONS:
            continue
        if not e.get("title", "").strip() and not e.get("description", "").strip():
            bad.append(f"press target with no name: {e.get('path')} {e.get('role')}"
                       f"{'/' + e['subrole'] if e.get('subrole') else ''}"
                       f" identifier={e.get('identifier') or '-'}")
    return summary, bad


def main(argv):
    scene = None
    if len(argv) > 1 and argv[0] == "--scene":
        scene, argv = argv[1], argv[2:]
    if len(argv) != 2:
        print(__doc__.strip().splitlines()[2].strip(), file=sys.stderr)
        return 2
    try:
        meta, elements, rows = load(*argv)
    except (OSError, ValueError) as e:
        print(f"axcheck: {e}", file=sys.stderr)
        return 2
    summary, bad = check(meta, elements, rows)
    head = f"ax: scene {scene}: " if scene else "ax: "
    print(head + summary[0])
    for s in summary[1:]:
        print("ax: " + s)
    for b in bad:
        print("FAIL  " + b)
    print(f"ax: {'FAIL' if bad else 'PASS'} ({len(bad)} violation(s))")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
