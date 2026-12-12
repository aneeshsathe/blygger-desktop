//! The editor's formatting edits as plain text transforms: what the
//! formatting row (studio 0.78's *Aa* row, `more-tools.tsx`) and the format
//! keys write. Each takes the text and the selection (byte offsets) and
//! answers one [`FormatEdit`]: one replacement and the selection after it,
//! so the editor applies it as one undo step.
//!
//! No GPUI here and nothing but `std`, so another front end can include
//! this file by path (`#[path]`) and share the transforms as written (the
//! web app does: `crates/blyg-web/src/web_format.rs`). Bold and italic are
//! [`emphasis`] (studio's `formatEdit`); the rest are studio 0.78's
//! `format-extras.ts` and `format-shortcuts.ts` (`linkEdit`), in byte
//! offsets where the studio counts UTF-16 units.

/// Replace `from..to` with `insert`, then select `start..end` (byte offsets).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatEdit {
    pub from: usize,
    pub to: usize,
    pub insert: String,
    pub start: usize,
    pub end: usize,
}

impl FormatEdit {
    /// The whole text after the edit.
    pub fn apply(&self, text: &str) -> String {
        format!("{}{}{}", &text[..self.from], self.insert, &text[self.to..])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Emphasis {
    Bold,
    Italic,
}

impl Emphasis {
    fn width(self) -> usize {
        match self {
            Emphasis::Bold => 2,
            Emphasis::Italic => 1,
        }
    }

    /// Asterisks in a run: 1 italic, 2 bold, 3 both.
    fn is_on(self, run: usize) -> bool {
        match self {
            Emphasis::Bold => run >= 2,
            Emphasis::Italic => run % 2 == 1,
        }
    }
}

fn stars(s: &str) -> usize {
    s.bytes().take_while(|b| *b == b'*').count()
}

fn end_stars(s: &str) -> usize {
    s.bytes().rev().take_while(|b| *b == b'*').count()
}

fn wrap_line(line: &str, kind: Emphasis, on: bool) -> String {
    let w = kind.width();
    let core = line.trim();
    let lead = &line[..line.len() - line.trim_start().len()];
    let tail = &line[line.trim_end().len()..];
    let mark = "*".repeat(w);
    let middle = if on {
        format!("{mark}{core}{mark}")
    } else {
        core.get(w..core.len().saturating_sub(w))
            .unwrap_or_default()
            .to_string()
    };
    format!("{lead}{middle}{tail}")
}

/// `emphasis`: bold or italic on the selection `from..to` of `text`, or off
/// when it's already on (markers selected, or just outside the selection).
pub fn emphasis(text: &str, from: usize, to: usize, kind: Emphasis) -> FormatEdit {
    let picked = &text[from..to];
    let w = kind.width();
    // Across lines each line is wrapped on its own: emphasis can't span a
    // paragraph.
    if picked.contains('\n') {
        let lines: Vec<&str> = picked.split('\n').collect();
        let filled: Vec<&&str> = lines.iter().filter(|l| !l.trim().is_empty()).collect();
        let all_on = !filled.is_empty()
            && filled.iter().all(|l| {
                // A line of only asterisks is text, not markers (studio#168).
                let core = l.trim();
                let run = stars(core).min(end_stars(core));
                core.len() > run * 2 && kind.is_on(run)
            });
        let insert = lines
            .iter()
            .map(|l| {
                if l.trim().is_empty() {
                    l.to_string()
                } else {
                    wrap_line(l, kind, !all_on)
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let end = from + insert.len();
        return FormatEdit {
            from,
            to,
            insert,
            start: from,
            end,
        };
    }
    // Spaces stay outside the markers, or markdown doesn't read emphasis.
    // Only spaces picked: an empty pair after them (studio#168).
    let lead = picked.len() - picked.trim_start().len();
    let tail = picked.len() - picked.trim_end().len();
    let a = from + lead;
    let b = (to - tail).max(a);
    let inner = &text[a..b];
    // Markers selected along with the words.
    let inner_run = stars(inner).min(end_stars(inner));
    if !inner.is_empty() && inner.len() > inner_run * 2 && kind.is_on(inner_run) {
        let bare = inner[w..inner.len() - w].to_string();
        let end = a + bare.len();
        return FormatEdit {
            from: a,
            to: b,
            insert: bare,
            start: a,
            end,
        };
    }
    // Markers just outside the selection, or around the caret.
    let run = end_stars(&text[..a]).min(stars(&text[b..]));
    if kind.is_on(run) {
        return FormatEdit {
            from: a - w,
            to: b + w,
            insert: inner.to_string(),
            start: a - w,
            end: a - w + inner.len(),
        };
    }
    let mark = "*".repeat(w);
    FormatEdit {
        from: a,
        to: b,
        insert: format!("{mark}{inner}{mark}"),
        start: a + w,
        end: a + w + inner.len(),
    }
}

/// The inline marks the row adds to bold and italic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// `~~text~~`
    Strike,
    /// `x^2^`: no spaces inside.
    Superscript,
    /// `H~2~O`: no spaces inside.
    Subscript,
    /// `==text==`
    Highlight,
}

impl Mark {
    pub fn marker(self) -> &'static str {
        match self {
            Mark::Strike => "~~",
            Mark::Superscript => "^",
            Mark::Subscript => "~",
            Mark::Highlight => "==",
        }
    }

    /// The toast when the mark can't hold the selection (studio's words).
    pub fn refused(self) -> Option<&'static str> {
        match self {
            Mark::Superscript => Some("Superscript cannot hold spaces. Select a word or number."),
            Mark::Subscript => Some("Subscript cannot hold spaces. Select a word or number."),
            Mark::Strike | Mark::Highlight => None,
        }
    }
}

/// `inlineMarkEdit`: wrap the selection in `mark`, or take the markers off
/// when they're selected with it or sit just outside it. `None`: a
/// superscript or subscript over whitespace, which markdown can't read
/// (the caller says [`Mark::refused`]). Nothing selected: an empty pair
/// with the caret inside, and pressing again takes it away.
pub fn mark_edit(text: &str, from: usize, to: usize, mark: Mark) -> Option<FormatEdit> {
    let m = mark.marker();
    let n = m.len();
    let picked = &text[from..to];
    if picked.len() > 2 * n && picked.starts_with(m) && picked.ends_with(m) {
        let inner = picked[n..picked.len() - n].to_string();
        let end = from + inner.len();
        return Some(FormatEdit {
            from,
            to,
            insert: inner,
            start: from,
            end,
        });
    }
    let bytes = text.as_bytes();
    let before = from
        .checked_sub(n)
        .and_then(|a| text.get(a..from))
        .is_some_and(|s| s == m);
    let after = text.get(to..to + n).is_some_and(|s| s == m);
    // A subscript's `~` beside a strike's `~~` is the strike's.
    let tilde_run = mark == Mark::Subscript
        && (from
            .checked_sub(n + 1)
            .is_some_and(|i| bytes.get(i) == Some(&b'~'))
            || bytes.get(to + n) == Some(&b'~'));
    if before && after && !tilde_run {
        return Some(FormatEdit {
            from: from - n,
            to: to + n,
            insert: picked.to_string(),
            start: from - n,
            end: to - n,
        });
    }
    if matches!(mark, Mark::Superscript | Mark::Subscript)
        && picked.chars().any(char::is_whitespace)
    {
        return None;
    }
    Some(FormatEdit {
        from,
        to,
        insert: format!("{m}{picked}{m}"),
        start: from + n,
        end: from + n + picked.len(),
    })
}

/// `linkEdit`: a selected address becomes `[](url)` with the caret in the
/// brackets, for the words; selected words become `[words]()` with the
/// caret in the parentheses; nothing selected, `[]()` with the caret in the
/// brackets. Not a toggle: pressing it again links again, as the studio's
/// does.
pub fn link_edit(text: &str, from: usize, to: usize) -> FormatEdit {
    let picked = &text[from..to];
    let is_url = ["http://", "https://"].iter().any(|p| {
        picked
            .strip_prefix(p)
            .is_some_and(|rest| !rest.is_empty() && !rest.chars().any(char::is_whitespace))
    });
    if is_url {
        return FormatEdit {
            from,
            to,
            insert: format!("[]({picked})"),
            start: from + 1,
            end: from + 1,
        };
    }
    let insert = format!("[{picked}]()");
    let at = if picked.is_empty() {
        from + 1
    } else {
        from + insert.len() - 1
    };
    FormatEdit {
        from,
        to,
        insert,
        start: at,
        end: at,
    }
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i)
}

/// A list item's head, as studio's `ITEM` reads it:
/// `(\s*)([-*+]|\d+[.)])( +)(\[[ xX]\] )?`. Answers the length of the
/// indent + marker + spaces, and the box (`"[ ] "`, `"[x] "`, `"[X] "`).
fn list_item(line: &str) -> Option<(usize, Option<&str>)> {
    let indent = line.len() - line.trim_start().len();
    let rest = &line[indent..];
    let marker = match rest.as_bytes().first()? {
        b'-' | b'*' | b'+' => 1,
        b'0'..=b'9' => {
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            match rest.as_bytes().get(digits) {
                Some(b'.' | b')') => digits + 1,
                _ => return None,
            }
        }
        _ => return None,
    };
    let spaces = rest[marker..].bytes().take_while(|b| *b == b' ').count();
    if spaces == 0 {
        return None;
    }
    let head = indent + marker + spaces;
    let tick = ["[ ] ", "[x] ", "[X] "]
        .into_iter()
        .find(|b| line[head..].starts_with(b));
    Some((head, tick))
}

/// What a press of the task button does, read off the first line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStep {
    Add,
    Tick,
    Clear,
}

/// `taskEdit`: the lines the selection touches become a task list, then
/// ticked, then plain list items again: one step per press, chosen from the
/// first line and applied to every line. Blank lines are kept; the caret
/// goes to the end of the lines.
pub fn task_edit(text: &str, from: usize, to: usize) -> FormatEdit {
    let start = line_start(text, from);
    let last = if to > from && text.as_bytes().get(to - 1) == Some(&b'\n') {
        to - 1
    } else {
        to
    };
    let end = line_end(text, last.max(start));
    let lines: Vec<&str> = text[start..end].split('\n').collect();
    let step = match list_item(lines[0]) {
        None | Some((_, None)) => TaskStep::Add,
        Some((_, Some("[ ] "))) => TaskStep::Tick,
        Some(_) => TaskStep::Clear,
    };
    let next = lines
        .iter()
        .map(|line| {
            if line.trim().is_empty() {
                return line.to_string();
            }
            let Some((head, tick)) = list_item(line) else {
                return match step {
                    TaskStep::Add => format!("- [ ] {line}"),
                    _ => line.to_string(),
                };
            };
            let rest = &line[head + tick.map_or(0, str::len)..];
            let head = &line[..head];
            match (step, tick) {
                (TaskStep::Add, _) => format!("{head}[ ] {rest}"),
                (TaskStep::Tick, Some(_)) => format!("{head}[x] {rest}"),
                (TaskStep::Tick, None) => line.to_string(),
                (TaskStep::Clear, _) => format!("{head}{rest}"),
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let caret = start + next.len();
    FormatEdit {
        from: start,
        to: end,
        insert: next,
        start: caret,
        end: caret,
    }
}

/// The table the button writes with nothing tab-separated selected.
pub const TABLE_SKELETON: &str = "| Column | Column |\n| --- | --- |\n|  |  |";

/// `tableEdit`: selected tab-separated lines (a spreadsheet paste) become a
/// table, the first line its header; otherwise a two-column skeleton with
/// its first heading selected. Either way it's a block of its own: blank
/// lines are added before and after only where needed.
pub fn table_edit(text: &str, from: usize, to: usize) -> FormatEdit {
    let picked = &text[from..to];
    let cell = |s: &str| s.trim().replace('|', "\\|");
    let rows: Vec<Vec<String>> = picked
        .split('\n')
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.split('\t').map(cell).collect())
        .collect();
    let (body, select) = if rows.iter().any(|r| r.len() > 1) {
        let width = rows.iter().map(Vec::len).max().unwrap_or(1);
        let line = |r: &Vec<String>| {
            let cells: Vec<&str> = (0..width)
                .map(|i| r.get(i).map_or("", String::as_str))
                .collect();
            format!("| {} |", cells.join(" | "))
        };
        let mut out = vec![line(&rows[0]), format!("|{}", " --- |".repeat(width))];
        out.extend(rows[1..].iter().map(line));
        let body = out.join("\n");
        let n = body.len();
        (body, (n, n))
    } else {
        (TABLE_SKELETON.to_string(), (2, 8))
    };
    let before = if from == 0 || text[..from].ends_with("\n\n") {
        ""
    } else if text[..from].ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let after = if to >= text.len() || text[to..].starts_with("\n\n") {
        ""
    } else if text[to..].starts_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let at = from + before.len();
    FormatEdit {
        from,
        to,
        insert: format!("{before}{body}{after}"),
        start: at + select.0,
        end: at + select.1,
    }
}

/// The image sizes the row offers (studio's menu).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageSize {
    /// A third of the width: `{width=33%}`.
    Small,
    /// Two thirds: `{width=66%}`.
    Medium,
    /// Full width: no suffix.
    Full,
}

impl ImageSize {
    #[cfg(test)]
    pub const ALL: [ImageSize; 3] = [ImageSize::Small, ImageSize::Medium, ImageSize::Full];

    /// The `{width=…}` value; `None` for full width (the suffix goes).
    pub fn width(self) -> Option<&'static str> {
        match self {
            ImageSize::Small => Some("33%"),
            ImageSize::Medium => Some("66%"),
            ImageSize::Full => None,
        }
    }
}

/// The toast with the caret away from an image (studio's words).
pub const NO_IMAGE: &str = "Put the cursor on an image first.";

/// `parseImageSize`'s length: a `{width=N} / {height=N%} …` block right at
/// the start of `s` (`image-size.ts` `FORM`), refused with a key twice or a
/// zero size.
fn size_suffix_len(s: &str) -> Option<usize> {
    let body = s.strip_prefix('{')?;
    let close = body.find('}')?;
    let inner = &body[..close];
    if inner.contains('\n') {
        return None;
    }
    let mut seen: Vec<&str> = Vec::new();
    for pair in inner.split_whitespace() {
        let (key, value) = pair.split_once('=')?;
        if !matches!(key, "width" | "height") || seen.contains(&key) {
            return None;
        }
        seen.push(key);
        let digits = value.strip_suffix('%').unwrap_or(value);
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        if digits.bytes().all(|b| b == b'0') {
            return None;
        }
    }
    (!seen.is_empty()).then_some(close + 2)
}

/// The images on a line, as studio's `IMAGE` finds them,
/// `!\[[^\]\n]*\]\([^)\n]*\)`: each one's start and end in `line`.
fn images_in(line: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(at) = line[i..].find("![").map(|k| i + k) {
        let alt = &line[at + 2..];
        let found = alt.find(']').and_then(|close| {
            let rest = &alt[close + 1..];
            let url = rest.strip_prefix('(')?;
            let end = url.find(')')?;
            Some(at + 2 + close + 1 + 1 + end + 1)
        });
        match found {
            Some(end) => {
                out.push((at, end));
                i = end;
            }
            None => i = at + 2,
        }
    }
    out
}

/// `imageSizeEdit`: give the image under the caret `size`, replacing the
/// size block right after it (or removing it, for full width). Only that
/// block changes; the caret goes after it. `None`: the caret isn't on an
/// image (from its `!` to the end of its size block).
pub fn image_size_edit(text: &str, at: usize, size: ImageSize) -> Option<FormatEdit> {
    let start = line_start(text, at);
    let end = line_end(text, at);
    let line = &text[start..end];
    for (s, e) in images_in(line) {
        let image_end = start + e;
        let size_end = image_end + size_suffix_len(&text[image_end..end]).unwrap_or(0);
        if at < start + s || at > size_end {
            continue;
        }
        let insert = size
            .width()
            .map(|w| format!("{{width={w}}}"))
            .unwrap_or_default();
        let caret = image_end + insert.len();
        return Some(FormatEdit {
            from: image_end,
            to: size_end,
            insert,
            start: caret,
            end: caret,
        });
    }
    None
}
