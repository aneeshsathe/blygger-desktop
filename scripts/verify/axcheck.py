#!/usr/bin/env python3
"""Check an AX dump (axdump.swift) against HIG plan 01's law O2.

    axcheck.py [--scene NAME] <dump.jsonl> <toolbar.tsv>

The law, in one window (the standard window that holds the most of them):
every `always` row of `blygger +toolbar`, and one of the `one-of` rows, is
an element carrying the row's identifier (`toolbar.<Action>`), named by one
of the row's names, with a press action unless it says it's disabled. An
`if-shown` row is checked only when its identifier is present. And no
actionable element (a press action, or a button-like role) is nameless.

A name is the title, the description, or a title element's text
(`titled_by`), or for static text its value (`value_text`: AccessKit puts
a static text's label there, a list row's among them, and VoiceOver reads
it as the name; another role's value is its state, never its name), and it
must hold a letter or digit ("×" names nothing). It matches a row's name
exactly, case aside, once a trailing "…" and a trailing key ("⌘⏎",
"Ctrl+Enter") are dropped: "New folder" is not "New".

And the pointer finds what is under it: asked what is at an element's own
centre (the dump's `hit`), AX answers with the element or something inside it.
Anything further up (the window, a container) or nothing at all is the fault
GPUI had, its view never passing the question on (`platform::
forward_hit_tests`). Other answers that are right, counted in the summary:
  web      a web view's content, shown over a container's centre
  over     another element whose own frame holds the point, drawn over this one
           (a row scrolled under the compose box)
  buttons  a title-bar button, for AppKit's own groups inside it
A dump with no `hits` count (an older one) isn't checked for this.

AppKit's traffic lights (AXButton with a window-button subrole, a direct
child of the window) are left out of the nameless rule: VoiceOver names
them by subrole. The same subrole anywhere else is not exempt.

Exit 0 PASS, 1 FAIL, 2 inconclusive or bad input: a dump not settled,
capped, with AX errors (checked first: a hung app reads as no window), whose
element count disagrees with its header, or whose toolbar window's app view
is empty (`empty_views`) is no evidence either way; another empty window is
only a warning, nor is a toolbar list with an unknown presence
or no `always` rows. Standard library only.
"""

import json
import re
import sys
from collections import Counter

WINDOW_BUTTONS = {"AXCloseButton", "AXMinimizeButton", "AXZoomButton", "AXFullScreenButton"}
ACTIONABLE_ROLES = {
    "AXButton", "AXLink", "AXMenuItem", "AXMenuButton", "AXCheckBox", "AXRadioButton",
    "AXPopUpButton", "AXDisclosureTriangle", "AXIncrementor", "AXSlider", "AXTab",
}
# Roles whose name AccessKit exposes in AXValue (`label_is_exposed_in_value`).
VALUE_NAMED = {"AXStaticText"}
PRESENCES = {"always", "one-of", "if-shown"}
KEY_SUFFIX = re.compile(r"\s+(?:[⌘⌥⇧⌃][^\s]*|[⏎⌫⇥⎋]|(?:ctrl|alt|shift|win)\+\S+)$", re.I)


class Inconclusive(Exception):
    pass


def norm(s):
    s = s.strip()
    while True:
        t = KEY_SUFFIX.sub("", s).rstrip("…").strip()
        if t == s:
            return s.casefold()
        s = t


def has_name(e):
    # titled_by is the title element's text (older dumps wrote a bool: no name).
    tb = e.get("titled_by")
    keys = ("title", "description") + (("value_text",) if e.get("role") in VALUE_NAMED else ())
    return any(re.search(r"\w", e.get(k, "") or "") for k in keys) or (
        isinstance(tb, str) and bool(re.search(r"\w", tb)))


def element_names(e):
    return {norm(e.get(k, "") or "") for k in ("title", "description")
            if re.search(r"\w", e.get(k, "") or "")}


def load(dump_path, toolbar_path):
    meta, elements = None, []
    with open(dump_path, encoding="utf-8") as f:
        for line in f:
            if line.strip():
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
            parts = line.split("\t")
            if len(parts) != 4:
                raise Inconclusive(f"toolbar list: expected 4 columns, got {parts!r}")
            action, presence, ident, names = parts
            if presence not in PRESENCES:
                raise Inconclusive(f"toolbar list: unknown presence {presence!r} for {action}")
            rows.append((action, presence, ident, [n for n in names.split("|") if n]))
    if not any(r[1] == "always" for r in rows):
        raise Inconclusive("toolbar list: no `always` rows, so nothing to check")
    return meta, elements, rows


def trust(meta, elements):
    """Raises Inconclusive when the dump can't be read either way."""
    if meta is None:
        raise Inconclusive("no header line in the dump")
    if meta.get("errors"):
        # First: a hung app times out on AXWindows too, and reads as no window.
        raise Inconclusive(f"{meta['errors']} AX error(s) {meta.get('error_codes')}")
    if meta.get("windows", 0) == 0:
        return  # a FAIL, below: the app had no window to read
    why = []
    if not meta.get("settled"):
        why.append("not settled: " + meta.get("unsettled", f"after {meta.get('reads')} reads"))
    if meta.get("capped"):
        why.append("capped: the tree was cut off")
    if meta.get("nodes") != len(elements):
        why.append(f"the header says {meta.get('nodes')} element(s), the dump has {len(elements)}")
    if why:
        raise Inconclusive("; ".join(why))


def toolbar_violations(win_elements, rows):
    bad = []
    by_id = {}
    for e in win_elements:
        if e.get("identifier"):
            by_id.setdefault(e["identifier"], []).append(e)

    def check(row):
        found = by_id.get(row[2], [])
        if not found:
            return f"no element with identifier {row[2]} ({row[0]})"
        want = {norm(n) for n in row[3]}
        for e in found:
            if not element_names(e) & want:
                continue
            if not e.get("press") and e.get("enabled") is not False:
                return f"{row[2]} is named but has no press action and doesn't say it's disabled"
            return None
        got = sorted({e.get("title") or e.get("description") or "" for e in found})
        return f"{row[2]} isn't named {' | '.join(row[3])} (it has {got})"

    for row in rows:
        if row[1] == "always" or (row[1] == "if-shown" and row[2] in by_id):
            why = check(row)
            if why:
                bad.append("toolbar: " + why)
    slot = [r for r in rows if r[1] == "one-of"]
    if slot:
        whys = [check(r) for r in slot]
        if all(whys):
            bad.append("toolbar: none of the slot " + ", ".join(r[2] for r in slot)
                       + " is there: " + "; ".join(whys))
    return bad


def hit_violations(elements):
    """Returns (Counter of the answers, violation lines)."""
    tally, bad = Counter(), []
    by_path = {e.get("path"): e for e in elements}
    for e in elements:
        hit, path = e.get("hit"), e.get("path", "")
        if hit is None:
            continue
        got = hit.get("path")
        if got is not None and (got == path or got.startswith(path + ".")):
            tally["itself or inside"] += 1
        elif hit.get("web"):
            tally["web"] += 1
        elif got is not None and path.startswith(got + "."):
            if by_path.get(got, {}).get("subrole") in WINDOW_BUTTONS:
                tally["buttons"] += 1
                continue
            tally["wrong"] += 1
            what = "the window" if hit.get("window") else f"its container {got}"
            bad.append((e, f"{what} ({hit.get('role')})"))
        elif got is not None and hit.get("holds"):
            tally["over"] += 1
        else:
            tally["wrong"] += 1
            bad.append((e, f"nothing (AX error {hit['error']})" if "error" in hit else
                        f"{hit.get('role')} {hit.get('identifier') or got or 'outside the dump'}"))
    return tally, [f"pointer: at the centre of window {e.get('window')} {e.get('path')} {e.get('role')} "
                   f"{e.get('identifier') or '-'}, AX finds {what}" for e, what in bad]


def check(meta, elements, rows):
    """Returns (summary lines, violation lines); raises Inconclusive."""
    trust(meta, elements)
    summary, bad = [], []
    windows = meta.get("windows", 0)
    press = [e for e in elements if e.get("press")]
    roles = Counter(e.get("role") or "(none)" for e in elements)
    summary.append(f"{windows} window(s), {len(elements)} element(s), {len(press)} with a press "
                   f"action; settled after {meta.get('reads')} read(s)")
    summary.append("roles: " + (", ".join(f"{r} {n}" for r, n in roles.most_common()) or "none"))
    if windows == 0:
        bad.append("no window in the dump: nothing to check (is the app on screen?)")
        return summary, bad

    tops = {e["window"]: e for e in elements if e.get("depth") == 0}
    standard = [w for w, e in tops.items() if e.get("subrole") == "AXStandardWindow"] or list(tops)
    best = None
    for w in standard:
        v = toolbar_violations([e for e in elements if e.get("window") == w], rows)
        if best is None or len(v) < len(best[1]):
            best = (w, v)
    if best is None:
        raise Inconclusive(f"the header says {windows} window(s), but the dump has no window element")
    w, tv = best
    empty = set(meta.get("empty_views", []))
    if w in empty:
        raise Inconclusive(f"window {w} ({tops[w].get('title') or 'untitled'}), the one the toolbar "
                           "is checked in, has an app view exposing no elements: an inactive AX "
                           "tree and an empty one read the same")
    summary.append(f"toolbar checked in window {w} ({tops[w].get('title') or 'untitled'})")
    for e in sorted(empty - {w}):
        summary.append(f"warning: window {e} ({tops.get(e, {}).get('title') or 'untitled'}) "
                       "has an app view exposing no elements; nothing in it was checked")
    bad += tv

    for e in elements:
        actionable = e.get("press") or e.get("role") in ACTIONABLE_ROLES
        if not actionable or has_name(e):
            continue
        if (e.get("role") == "AXButton" and e.get("subrole") in WINDOW_BUTTONS
                and e.get("depth") == 1):
            continue
        bad.append(f"nameless actionable element: window {e.get('window')} {e.get('path')} "
                   f"{e.get('role')}{'/' + e['subrole'] if e.get('subrole') else ''}"
                   f" press={'yes' if e.get('press') else 'no'}"
                   f" identifier={e.get('identifier') or '-'}")
    if "hits" in meta:
        tally, wrong = hit_violations(elements)
        if sum(tally.values()) != meta["hits"] or not meta["hits"]:
            raise Inconclusive(f"the header says {meta['hits']} element(s) were hit-tested, "
                               f"the dump has {sum(tally.values())}")
        summary.append(f"pointer: of {meta['hits']} centre(s): "
                       + ", ".join(f"{k} {n}" for k, n in tally.most_common()))
        bad += wrong
    return summary, bad


def main(argv):
    scene = None
    if len(argv) > 1 and argv[0] == "--scene":
        scene, argv = argv[1], argv[2:]
    if len(argv) != 2:
        print("usage: axcheck.py [--scene NAME] <dump.jsonl> <toolbar.tsv>", file=sys.stderr)
        return 2
    head = f"ax: scene {scene}: " if scene else "ax: "
    try:
        meta, elements, rows = load(*argv)
        summary, bad = check(meta, elements, rows)
    except Inconclusive as e:
        print(f"{head}INCONCLUSIVE: {e}")
        return 2
    except (OSError, ValueError) as e:
        print(f"axcheck: {e}", file=sys.stderr)
        return 2
    print(head + summary[0])
    for s in summary[1:]:
        print("ax: " + s)
    for b in bad:
        print("FAIL  " + b)
    print(f"ax: {'FAIL' if bad else 'PASS'} ({len(bad)} violation(s))")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
