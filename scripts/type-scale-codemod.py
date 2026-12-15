#!/usr/bin/env python3
"""Moves literal text sizes onto the type scale (HIG 01:A17).

  scripts/type-scale-codemod.py                     say what it would do
  scripts/type-scale-codemod.py --write [file …]    do it
  scripts/type-scale-codemod.py --self-test

For a branch that began before text was sized on the scale: clippy refuses
its `.text_size(…)`. With no file it takes all of crates/blyg-app/src but the
tests. On a conflict with that move, take the branch's side and run this.

It rewrites `.text_size(px(11.5))` to `.ui_text(TextSize::Label)`, only when
the size is a bare number with a token in src/type_scale.rs, and adds the
`use`. Everything else it lists, to do by hand: a computed size
(src/type_scale.rs says which method; fixtures/type-scale-computed.txt is the
reviewed answer for each), a size with no token, a file where it can't place
the `use`. A size inside another file-level `mod x { … }` gets the file's `use`, which the compiler will refuse.
A file that takes its parent's names with `use super::*` may get the trait
twice: clippy then calls `UiText` an unused import, and it can go.

Safe to run again. It goes when no branch from before the move is left.
"""

import pathlib
import re
import sys

APP = pathlib.Path(__file__).resolve().parent.parent / "crates/blyg-app"
USE = "use crate::type_scale::{TextSize, UiText as _};\n"
# As src/key_handlers_tests.rs reads a file: not comments, strings or chars.
BLANK = re.compile(
    r"//[^\n]*"
    r'|(?<![\w])b?r(?P<h>#*)".*?"(?P=h)'
    r'|"(?:\\.|[^"\\])*"'
    r"|'(?:\\[^\n]*?|[^'\\\n])'(?!\w)",
    re.S,
)
CALL = re.compile(r"\.\s*text_size\s*\(")
LITERAL = re.compile(r"\s*px\(\s*(\d+(?:\.\d*)?)(?:_?f32)?\s*\)\s*,?\s*")


def blank(src):
    """`src` with comments and literals as spaces, the same length."""

    def wipe(text):
        return re.sub(r"[^\n]", " ", text)

    out, i = [], 0
    while i < len(src):
        if src.startswith("/*", i):  # they nest
            depth, j = 1, i + 2
            while j < len(src) and depth:
                two = src[j : j + 2]
                depth += (two == "/*") - (two == "*/")
                j += 2 if two in ("/*", "*/") else 1
            out.append(wipe(src[i:j]))
            i = j
        elif m := BLANK.match(src, i):
            out.append(wipe(m[0]))
            i = m.end()
        else:
            out.append(src[i])
            i += 1
    return "".join(out)


def tokens():
    rows = re.search(
        r"^text_sizes! \{\n(.*?)^\}", (APP / "src/type_scale.rs").read_text(), re.M | re.S
    )
    return {
        float(pt): name for name, pt in re.findall(r"^    (\w+) = ([\d.]+),", rows[1], re.M)
    }


def close_of(code, at):
    depth = 0
    for i in range(at, len(code)):
        depth += (code[i] in "([{") - (code[i] in ")]}")
        if depth == 0:
            return i
    return len(code)


def with_use(src, code):
    """`src` with the `use`, or None when there's no plain place for it."""
    if USE in src:
        return src
    lines = code.splitlines(keepends=True)
    places = [
        n
        for n, line in enumerate(lines)
        if line.startswith("use ") and not (n and lines[n - 1].lstrip().startswith("#"))
    ]
    if not places:
        return None
    n = next((n for n in places if lines[n].startswith("use crate::")), places[0])
    at = sum(map(len, lines[:n]))
    return src[:at] + USE + src[at:]


def migrate(src, by_size):
    """(new source, sites moved, [(line, why not)])"""
    code = blank(src)
    tail = re.search(r"^[ \t]*#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub\S* )?mod \w+ \{", code, re.M)
    live = tail.start() if tail else len(code)
    edits, by_hand = [], []
    for m in CALL.finditer(code, 0, live):
        end = close_of(code, m.end() - 1)
        arg = src[m.end() : end]
        literal = LITERAL.fullmatch(arg)
        token = literal and by_size.get(float(literal[1]))
        if token:
            edits.append((m.start(), end + 1, f".ui_text(TextSize::{token})"))
        else:
            why = "no token for" if literal else "computed:"
            line = src.count("\n", 0, m.start()) + 1
            by_hand.append((line, f"{why} {' '.join(arg.split())}"))
    out = src
    for a, b, new in reversed(edits):
        out = out[:a] + new + out[b:]
    if edits:
        out = with_use(out, blank(out))
        if out is None:
            return src, 0, [(1, f"no plain top-level `use` to put it by: {len(edits)} sizes left"), *by_hand]
    return out, len(edits), by_hand


def sources():
    """The files the scale is for: not tests, nor the scale itself."""
    src = APP / "src"
    for path in sorted(src.rglob("*.rs")):
        name, parts = path.name, path.relative_to(src).parts[:-1]
        test = name.endswith(("_tests.rs", "_e2e.rs")) or name in ("tests.rs", "test_wait.rs")
        if not test and "tests" not in parts and name != "type_scale.rs":
            yield path


def run(files, write):
    by_size, total, left = tokens(), 0, 0
    for path in files or sources():
        path = pathlib.Path(path).resolve()
        # Bytes, so a file's line endings stay as they are.
        out, moved, by_hand = migrate(path.read_bytes().decode(), by_size)
        total, left = total + moved, left + len(by_hand)
        if moved and write:
            path.write_bytes(out.encode())
        shown = path.relative_to(APP) if path.is_relative_to(APP) else path
        if moved:
            print(f"{shown}: {moved} {'moved' if write else 'to move'}")
        for line, why in by_hand:
            print(f"{shown}:{line}: by hand, {why}")
    print(f"{total} sizes {'moved' if write else 'to move'}, {left} by hand")
    if write and total:
        print("now: cargo fmt, then clippy")


def self_test():
    by_size = {11.0: "Small", 11.5: "Label"}
    src = '''//! .text_size(px(11.))
use gpui_kit::*;

use crate::x;
fn f<'a>(c: char) {
    let q = ('"', "text_size(px(11.))", r#"a " .text_size(px(11.))"#);
    /* .text_size(px(11.)) /* nested */ .text_size(px(11.)) */
    d.text_size(px(11.)) // .text_size(px(11.))
        .text_size(
            px(11.5),
        )
        .text_size(px(9.))
        .text_size(px(11. * k));
}
#[cfg(test)]
mod tests {
    fn g() { d.text_size(px(11.)); }
}
'''
    out, moved, by_hand = migrate(src, by_size)
    want = (
        src.replace("use crate::x;", USE + "use crate::x;")
        .replace("d.text_size(px(11.)) //", "d.ui_text(TextSize::Small) //")
        .replace(".text_size(\n            px(11.5),\n        )", ".ui_text(TextSize::Label)")
    )
    assert out == want, out
    assert (moved, by_hand) == (2, [(12, "no token for px(9.)"), (13, "computed: px(11. * k)")])
    assert migrate(out, by_size)[:2] == (out, 0), "a second run changes nothing"
    one = "fn f() { d.text_size(px(11.)); }\n"
    for head in ["", "#[cfg(unix)]\nuse a::b;\n"]:
        assert migrate(head + one, by_size)[:2] == (head + one, 0), "no plain place for the use"
    print("type-scale-codemod: self-test ok")


if __name__ == "__main__":
    args = sys.argv[1:]
    if args == ["--self-test"]:
        self_test()
    elif args and args[0].startswith("-") and args[0] != "--write":
        sys.exit(__doc__)
    else:
        write = args[:1] == ["--write"]
        run(args[write:], write)
