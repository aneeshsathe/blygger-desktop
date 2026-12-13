#!/usr/bin/env python3
"""Mirror Apple's Human Interface Guidelines as Markdown, for private reference.

The HIG site renders client-side; each page's content is served as DocC JSON at
  https://developer.apple.com/tutorials/data/design/human-interface-guidelines/<slug>.json
This walks the page tree from the index, follows every
doc://com.apple.HIG/design/Human-Interface-Guidelines/<slug> reference, and writes
one Markdown file per page plus INDEX.md (slug, title, fetch date).

Apple's text is copyrighted: the output belongs in docs/private/ (gitignored) and is
never committed. Usage:
  python3 -I scripts/hig-mirror.py            # writes docs/private/hig/
"""

import datetime
import json
import pathlib
import re
import sys
import time
import urllib.error
import urllib.request

BASE = "https://developer.apple.com/tutorials/data/design/human-interface-guidelines"
SITE = "https://developer.apple.com/design/human-interface-guidelines"
REF = re.compile(r"doc://com\.apple\.HIG/design/Human-Interface-Guidelines/([A-Za-z0-9-]+)")
UA = "hig-mirror/1.0 (personal reference copy)"
DELAY = 0.4  # seconds between requests


def fetch(slug):
    url = f"{BASE}.json" if slug is None else f"{BASE}/{slug}.json"
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    for attempt in range(3):
        try:
            with urllib.request.urlopen(req, timeout=30) as r:
                return json.load(r)
        except urllib.error.HTTPError as e:
            if e.code == 404:
                return None
            if attempt == 2:
                raise
        except urllib.error.URLError:
            if attempt == 2:
                raise
        time.sleep(2 * (attempt + 1))
    return None


class Renderer:
    def __init__(self, refs):
        self.refs = refs

    def ref_title(self, ident):
        r = self.refs.get(ident, {})
        title = r.get("title") or ident.rsplit("/", 1)[-1]
        m = REF.match(ident)
        if m:
            return f"[{title}]({m.group(1).lower()}.md)"
        url = r.get("url")
        if url and url.startswith("http"):
            return f"[{title}]({url})"
        if url:
            return f"[{title}](https://developer.apple.com{url})"
        return title

    def inline(self, nodes):
        out = []
        for n in nodes or []:
            t = n.get("type")
            if t == "text":
                out.append(n.get("text", ""))
            elif t == "codeVoice":
                out.append(f"`{n.get('code', '')}`")
            elif t == "emphasis":
                out.append(f"*{self.inline(n.get('inlineContent'))}*")
            elif t == "strong":
                out.append(f"**{self.inline(n.get('inlineContent'))}**")
            elif t == "reference":
                out.append(self.ref_title(n.get("identifier", "")))
            elif t == "link":
                out.append(f"[{n.get('title', n.get('destination', ''))}]({n.get('destination', '')})")
            elif t == "image":
                r = self.refs.get(n.get("identifier", ""), {})
                alt = r.get("alt") or ""
                out.append(f"[image: {alt}]" if alt else "")
            elif "inlineContent" in n:
                out.append(self.inline(n["inlineContent"]))
        return "".join(out)

    def blocks(self, nodes, depth=0):
        out = []
        for n in nodes or []:
            out.extend(self.block(n, depth))
        return out

    def block(self, n, depth):
        t = n.get("type")
        ind = "  " * depth
        if t == "heading":
            return [f"{'#' * min(6, n.get('level', 2) + 1)} {n.get('text', '')}", ""]
        if t == "paragraph":
            return [ind + self.inline(n.get("inlineContent")), ""]
        if t in ("unorderedList", "orderedList"):
            lines = []
            for i, item in enumerate(n.get("items", []), 1):
                mark = f"{i}." if t == "orderedList" else "-"
                body = [l for l in self.blocks(item.get("content"), depth + 1) if l.strip()]
                first = body[0].strip() if body else ""
                lines.append(f"{ind}{mark} {first}")
                lines.extend(body[1:])
            return lines + [""]
        if t == "aside":
            body = [l for l in self.blocks(n.get("content")) if l.strip()]
            name = n.get("name") or n.get("style", "note").title()
            return [f"> **{name}:** " + (body[0] if body else "")] + [f"> {l}" for l in body[1:]] + [""]
        if t == "table":
            rows = n.get("rows", [])
            if not rows:
                return []
            cells = [[" ".join(l.strip() for l in self.blocks(c) if l.strip()).replace("|", "\\|") for c in r] for r in rows]
            width = max(len(r) for r in cells)
            cells = [r + [""] * (width - len(r)) for r in cells]
            lines = ["| " + " | ".join(cells[0]) + " |", "|" + "---|" * width]
            lines += ["| " + " | ".join(r) + " |" for r in cells[1:]]
            return lines + [""]
        if t == "codeListing":
            return ["```" + (n.get("syntax") or ""), *n.get("code", []), "```", ""]
        if t == "row":
            out = []
            for col in n.get("columns", []):
                out.extend(self.blocks(col.get("content"), depth))
            return out
        if t == "tabNavigator":
            out = []
            for tab in n.get("tabs", []):
                out += [f"**{tab.get('title', '')}**", ""] + self.blocks(tab.get("content"), depth)
            return out
        if t in ("links", "termList"):
            if t == "links":
                return [f"- {self.ref_title(i)}" for i in n.get("items", [])] + [""]
            out = []
            for item in n.get("items", []):
                term = self.inline(item.get("term", {}).get("inlineContent"))
                out.append(f"- **{term}**: " + " ".join(l.strip() for l in self.blocks(item.get("definition", {}).get("content")) if l.strip()))
            return out + [""]
        if t == "small":
            return [self.inline(n.get("inlineContent")), ""]
        # Unknown block: keep any nested text rather than drop it.
        for key in ("content", "inlineContent"):
            if key in n:
                return self.blocks(n[key], depth) if key == "content" else [self.inline(n[key]), ""]
        return []


def render(slug, d):
    r = Renderer(d.get("references", {}))
    meta = d.get("metadata", {})
    title = meta.get("title", slug)
    lines = [f"# {title}", "", f"Source: {SITE}/{slug}", ""]
    if d.get("abstract"):
        lines += [r.inline(d["abstract"]), ""]
    for sec in d.get("primaryContentSections", []):
        lines += r.blocks(sec.get("content"))
    for ts in d.get("topicSections", []):
        if ts.get("title"):
            lines += [f"## {ts['title']}", ""]
        lines += [f"- {r.ref_title(i)}" for i in ts.get("identifiers", [])] + [""]
    for ss in d.get("seeAlsoSections", []):
        lines += [f"## {ss.get('title', 'See also')}", ""]
        lines += [f"- {r.ref_title(i)}" for i in ss.get("identifiers", [])] + [""]
    text = "\n".join(lines)
    return title, re.sub(r"\n{3,}", "\n\n", text).strip() + "\n"


def main():
    out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "docs/private/hig")
    out.mkdir(parents=True, exist_ok=True)
    today = datetime.date.today().isoformat()
    root = fetch(None)
    if root is None:
        sys.exit("index not found")
    queue = sorted({m.lower() for m in REF.findall(json.dumps(root))})
    seen, index, missing = set(), [], []
    while queue:
        slug = queue.pop(0)
        if slug in seen:
            continue
        seen.add(slug)
        time.sleep(DELAY)
        d = fetch(slug)
        if d is None:
            missing.append(slug)
            continue
        title, md = render(slug, d)
        (out / f"{slug}.md").write_text(md, encoding="utf-8")
        index.append((slug, title, len(md)))
        for m in sorted({m.lower() for m in REF.findall(json.dumps(d))}):
            if m not in seen:
                queue.append(m)
        print(f"{len(index):4d} {slug}", flush=True)
    rows = "\n".join(f"| [{t}]({s}.md) | `{s}` | {n} |" for s, t, n in sorted(index))
    (out / "INDEX.md").write_text(
        f"# HIG mirror\n\nFetched {today} from {SITE} (DocC JSON). Apple's copyrighted text: private reference only, never commit.\n\n"
        f"{len(index)} pages; {len(missing)} linked slugs returned 404: {', '.join(missing) or 'none'}.\n\n"
        f"| Page | Slug | Bytes |\n|---|---|---|\n{rows}\n",
        encoding="utf-8",
    )
    print(f"done: {len(index)} pages, {len(missing)} missing -> {out}")


if __name__ == "__main__":
    main()
