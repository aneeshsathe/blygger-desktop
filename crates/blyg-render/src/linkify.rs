//! A port of linkify-it 6.1.2 (the link detector markdown-it 15's
//! `linkify: true` uses) as the studio configures it (markdown.ts, 0.80.0):
//! `fuzzyLink: true` and `urlAuth: true` turned back on over linkify-it 6's
//! defaults, `fuzzyEmail: true`, `fuzzyIP: false`, no `---`, the default
//! TLD list, `maxLength: 10000`, and the default schemas `http:`, `https:`,
//! `ftp:`, `//` and `mailto:`.
//!
//! The host and mail-name expressions are linkify-it's `REBuilder`
//! fragments, translated to `fancy-regex` syntax, with uc.micro's `Z`, `P`
//! and `Cc` spelled from [`crate::ucmicro`] (the studio's Unicode version,
//! not Rust's). Negative look-aheads over a single character are folded into
//! negated classes (same language, much faster). The path (`get_path`) is
//! scanned by hand ([`path_len`]): it always ends a pattern, so the greedy
//! loop over its alternatives never backtracks, and its nested pairs
//! (`nestedPairRE`, four deep, 1000 a level) would unroll into a regular
//! expression far too large to build. Offsets are byte offsets into the
//! searched `&str`, where linkify-it's are UTF-16 code units; the caps that
//! count units (a quoted path segment's 100, a pair's 1000, `maxLength`)
//! count them as units here too.

use fancy_regex::{Captures, Regex};
use std::sync::OnceLock;

use crate::ucmicro;

/// One detected link, as linkify-it's `Match` after `normalize()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// Lower-cased schema: `""` for a fuzzy link, `"mailto:"` for a fuzzy email.
    pub schema: String,
    pub index: usize,
    pub last_index: usize,
    /// The matched text, verbatim.
    pub text: String,
    /// The link target: `text`, with `http://` or `mailto:` added when missing.
    pub url: String,
}

/// linkify-it's `maxLength`: a schema link's tail, and a path's steps.
const MAX_LENGTH: usize = 10_000;

struct Re {
    schema_search: Regex,
    schema_at_start: Regex,
    /// `get_fuzzy_link_search` without its path (scanned by [`path_len`]).
    fuzzy_link: Regex,
    fuzzy_mail_host: Regex,
    mail_name: Regex,
    /// `get_http_validator` without its path, anchored.
    http: Regex,
    /// `get_relative_proto_validator` without its path, anchored.
    relative: Regex,
    mailto: Regex,
}

const TLDS_2CH: &str = "a:cdefgilmnoqrstuwxz|b:abdefghijmnorstvwyz|c:acdfghiklmnoruvwxyz|d:ejkmoz|e:cegrstu|f:ijkmor|g:abdefghilmnpqrstuwy|h:kmnrtu|i:delmnoqrst|j:emop|k:eghimnprwyz|l:abcikrstuvy|m:acdeghklmnopqrstuvwxyz|n:acefgilopruz|o:m|p:aefghklmnrstwy|q:a|r:eosuw|s:abcdeghijklmnortuvxyz|t:cdfghjklmnortvwz|u:agksyz|v:aceginu|w:fs|y:et|z:amw";
const TLDS_DEFAULT: &str =
    "biz|com|edu|gov|net|org|pro|web|xxx|aero|asia|coop|info|museum|name|shop|рф";

/// `unpackTlds()`, then `get_tld`'s `[...new Set(tlds)].sort().reverse()`.
fn tld_alternation() -> String {
    let mut all: Vec<String> = TLDS_DEFAULT.split('|').map(str::to_string).collect();
    for item in TLDS_2CH.split('|') {
        let (prefix, rest) = item.split_once(':').expect("prefix:letters");
        all.extend(rest.chars().map(|c| format!("{prefix}{c}")));
    }
    // JavaScript sorts strings by UTF-16 code units.
    all.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    all.dedup();
    all.reverse();
    all.join("|")
}

/// A class body (no brackets) holding every range of `table`.
fn class(table: &[(u32, u32)]) -> String {
    let mut s = String::new();
    for &(a, b) in table {
        if a == b {
            s.push_str(&format!("\\x{{{a:X}}}"));
        } else {
            s.push_str(&format!("\\x{{{a:X}}}-\\x{{{b:X}}}"));
        }
    }
    s
}

fn re() -> &'static Re {
    static RE: OnceLock<Re> = OnceLock::new();
    RE.get_or_init(build)
}

fn build() -> Re {
    let zpcc = format!(
        "{}{}{}",
        class(ucmicro::Z),
        class(ucmicro::P),
        class(ucmicro::CC)
    );
    let zcc = format!("{}{}", class(ucmicro::Z), class(ucmicro::CC));
    let sep = r"><\x{ff5c}";
    // (?:(?!text_separators|ZPCc)Any)
    let pl = format!("[^{zpcc}{sep}]");
    let ip4 = r"(?:(?:25[0-5]|2[0-4][0-9]|1[0-9]{2}|[1-9][0-9]|[0-9])[.]){3}(?:25[0-5]|2[0-4][0-9]|1[0-9]{2}|[1-9][0-9]|[0-9])";
    let h16 = "[0-9A-Fa-f]{1,4}";
    let ls32 = format!("(?:(?:{h16}:{h16})|{ip4})");
    let ip6 = format!(
        "(?:(?:{h16}:){{6}}{ls32}|\
         ::(?:{h16}:){{5}}{ls32}|\
         (?:{h16})?::(?:{h16}:){{4}}{ls32}|\
         (?:(?:{h16}:){{0,1}}{h16})?::(?:{h16}:){{3}}{ls32}|\
         (?:(?:{h16}:){{0,2}}{h16})?::(?:{h16}:){{2}}{ls32}|\
         (?:(?:{h16}:){{0,3}}{h16})?::{h16}:{ls32}|\
         (?:(?:{h16}:){{0,4}}{h16})?::{ls32}|\
         (?:(?:{h16}:){{0,5}}{h16})?::{h16}|\
         (?:(?:{h16}:){{0,6}}{h16})?::)"
    );
    let ip6_url_host = format!(r"\[{ip6}\]");
    let ip6_mail_host = format!(r"\[IPv6:{ip6}\]");
    // (?:(?:(?!ZCc|[@/\[\]()]).){1,50}@)?   (urlAuth)
    let auth = format!(r"(?:[^{zcc}@/\[\]()]{{1,50}}@)?");
    let port = r"(?::(?:6(?:[0-4]\d{3}|5(?:[0-4]\d{2}|5(?:[0-2]\d|3[0-5])))|[1-5]?\d{1,4}))?";
    let host_terminator = format!(r"(?=$|[{sep}]|[{zpcc}])(?!-|_|:\d|\.-|\.(?!$|[{zpcc}]))");
    let xn = r"xn--[a-z0-9\-]{1,59}";
    let tld = format!("{}|{xn}", tld_alternation());
    let domain_root = format!("(?:{xn}|{pl}{{1,63}})");
    let domain = format!("(?:{xn}|(?:{pl})|(?:{pl}(?:-|{pl}){{0,61}}{pl}))");
    let url_host_port = format!(
        r"(?:{ip6_url_host}|(?:(?:(?:{domain})\.){{0,10}}{domain})){port}{host_terminator}"
    );
    let fuzzy_url_host_port =
        format!(r"(?:(?:(?:(?:{domain})\.){{1,10}}(?:{tld}))){host_terminator}");
    let mail_host =
        format!(r"(?:{ip6_mail_host}|(?:(?:(?:{domain})\.){{0,4}}{domain})){host_terminator}");
    let fuzzy_mail_host = format!(
        r"(?:{ip6_mail_host}|(?:(?:(?:{domain})[.]){{1,4}}{domain_root})){host_terminator}"
    );
    let atom = r"[\-!#$%\&'*+/=?\^_`{|}\~a-zA-Z0-9]";
    let mail_name = format!(r"{atom}(?:{atom}|[.](?={atom})){{0,63}}");
    let schemas = "http:|https:|ftp:|//|mailto:";
    let schema_search = format!(r"(^|(?!_)(?:[{sep}]|[{zpcc}]))({schemas})");

    let ci = |s: &str| Regex::new(&format!("(?i){s}")).expect("linkify regex");
    Re {
        schema_at_start: ci(&format!("^{schema_search}")),
        schema_search: ci(&schema_search),
        fuzzy_link: ci(&format!(
            r"(^|(?![.:/\-_@])(?:[$+<=>^`|\x{{ff5c}}]|[{zpcc}]))(?:(?![$+<=>^`|\x{{ff5c}}]){fuzzy_url_host_port})"
        )),
        fuzzy_mail_host: ci(&format!("@{fuzzy_mail_host}")),
        mail_name: Regex::new(&format!(r#"(?:^|[{sep}]|"|\(|[{zcc}])({mail_name})$"#))
            .expect("linkify regex"),
        http: ci(&format!(r"^//{auth}{url_host_port}")),
        relative: ci(&format!(
            r"^{auth}(?:localhost|{ip6_url_host}|(?:(?:{domain})[.]){{1,10}}{domain_root}){port}{host_terminator}"
        )),
        mailto: ci(&format!("^{mail_name}@{mail_host}")),
    }
}

fn in_table(c: char, table: &[(u32, u32)]) -> bool {
    let c = c as u32;
    table
        .binary_search_by(|&(a, b)| {
            if b < c {
                std::cmp::Ordering::Less
            } else if a > c {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// uc.micro `P`.
pub(crate) fn is_p(c: char) -> bool {
    in_table(c, ucmicro::P)
}

/// uc.micro `S`.
pub(crate) fn is_s(c: char) -> bool {
    in_table(c, ucmicro::S)
}

/// `src_ZCc`: whitespace or a control.
fn is_zcc(c: char) -> bool {
    in_table(c, ucmicro::Z) || in_table(c, ucmicro::CC)
}

/// `text_separators`.
fn is_sep(c: char) -> bool {
    matches!(c, '<' | '>' | '\u{ff5c}')
}

/// `src_pseudo_letter`: anything but a separator, whitespace, punctuation
/// or a control.
fn is_pseudo_letter(c: char) -> bool {
    !(is_sep(c) || is_zcc(c) || is_p(c))
}

/// The byte offset `units` UTF-16 units after `from`, or the end.
fn units_after(text: &str, from: usize, units: usize) -> usize {
    let mut n = 0;
    for (i, c) in text[from..].char_indices() {
        if n >= units {
            return from + i;
        }
        n += c.len_utf16();
    }
    text.len()
}

/// `nestedPairRE(open, close, depth)` at `q` (which holds `open`): the end
/// of the pair, or `None`. Atoms and nested pairs are told apart by their
/// first character, so the expression has one way to match and this is it.
fn pair(s: &str, q: usize, open: char, close: char, depth: u32) -> Option<usize> {
    let mut i = q + open.len_utf8();
    let mut steps = 0;
    loop {
        let c = s[i..].chars().next()?;
        if c == close {
            return Some(i + c.len_utf8());
        }
        if steps >= 1000 {
            return None;
        }
        if c == open {
            if depth <= 1 {
                return None;
            }
            i = pair(s, i, open, close, depth - 1)?;
            steps += 1;
            continue;
        }
        if is_zcc(c) {
            return None;
        }
        i += c.len_utf8();
        steps += c.len_utf16();
    }
}

/// `\"(?:(?!ZCc|["]).){1,100}\"` (and the same with `'`) at `q`.
fn quoted(s: &str, q: usize, mark: char) -> Option<usize> {
    let mut i = q + 1;
    let mut units = 0;
    for c in s[q + 1..].chars() {
        if c == mark {
            return (units >= 1).then_some(i + 1);
        }
        if is_zcc(c) {
            return None;
        }
        units += c.len_utf16();
        if units > 100 {
            return None;
        }
        i += c.len_utf8();
    }
    None
}

fn run_of(s: &str, q: usize, c: u8) -> usize {
    s.as_bytes()[q..].iter().take_while(|&&b| b == c).count()
}

/// One step of `get_path`'s loop at `q`: the first alternative that matches,
/// in linkify-it's order, as (end, steps the expression counts).
fn path_step(s: &str, q: usize) -> Option<(usize, usize)> {
    let mut chars = s[q..].chars();
    let c = chars.next()?;
    let next = chars.next();
    // `(?!ZCc|$)`: a next character that is neither.
    let next_ok = next.is_some_and(|n| !is_zcc(n));
    let pairs = match c {
        '[' => pair(s, q, '[', ']', 4),
        '(' => pair(s, q, '(', ')', 4),
        '{' => pair(s, q, '{', '}', 4),
        _ => None,
    };
    if let Some(e) = pairs {
        return Some((e, 1));
    }
    match c {
        '"' => quoted(s, q, '"').map(|e| (e, 1)),
        '\'' => quoted(s, q, '\'')
            // allow `I'm_king` if no pair found
            // (linkify-it 6.1.2: or `:` and a letter or digit after it)
            .or_else(|| {
                let after = s[q + 1..].chars().nth(1);
                (next.is_some_and(|n| is_pseudo_letter(n) || n == '-')
                    || (next == Some(':') && after.is_some_and(|a| a.is_ascii_alphanumeric())))
                .then_some(q + 1)
            })
            .map(|e| (e, 1)),
        '.' => {
            let run = run_of(s, q, b'.');
            let class = |x: char| x.is_ascii_alphanumeric() || matches!(x, '%' | '/' | '&');
            if (2..=20).contains(&run) {
                let mut after = s[q + run..].chars();
                match after.next() {
                    Some(x) if class(x) => return Some((q + run + 1, 1)),
                    Some(':') if after.next().is_some_and(class) => {
                        return Some((q + run + 2, 1));
                    }
                    _ => {}
                }
            }
            // linkify-it 6.1.2: nor a `.` before `)`.
            (next_ok && !matches!(next, Some('.' | ')'))).then_some((q + 1, 1))
        }
        '-' => Some((q + run_of(s, q, b'-').min(20), 1)),
        ',' | ';' => next_ok.then_some((q + 1, 1)),
        '!' => {
            let run = run_of(s, q, b'!');
            let after = s[q + run..].chars().next();
            (run <= 20 && after.is_some_and(|n| !is_zcc(n))).then_some((q + run, 1))
        }
        '?' => (next_ok && next != Some('?')).then_some((q + 1, 1)),
        '\\' | '/' | ':' | '%' | '@' | '#' | '&' | '=' | '_' | '~' | '*' => Some((q + 1, 1)),
        // anything but a path terminator: one `.` per UTF-16 unit
        c if !(is_sep(c) || is_zcc(c) || is_p(c)) => Some((q + c.len_utf8(), c.len_utf16())),
        _ => None,
    }
}

/// `get_path` at `p` in `s` (whose end is the expression's `$`): the length
/// of the path, possibly 0.
fn path_len(s: &str, p: usize) -> usize {
    let Some(first) = s[p..].chars().next() else {
        return 0;
    };
    if matches!(first, '/' | '?' | '#') {
        let mut q = p + 1;
        let mut steps = 0;
        let mut any = false;
        while steps < MAX_LENGTH {
            let Some((end, n)) = path_step(s, q) else {
                break;
            };
            q = end;
            steps += n;
            any = true;
        }
        if any {
            return q - p;
        }
    }
    usize::from(first == '/')
}

fn match_end(re: &Regex, s: &str) -> Option<usize> {
    re.find(s).ok().flatten().map(|m| m.end())
}

/// `testSchemaAt`: the length of a valid link after the schema at `pos`, or 0.
fn test_schema_at(text: &str, schema: &str, pos: usize) -> usize {
    let r = re();
    // `text.slice(0, pos + maxLength)`
    let s = &text[..units_after(text, pos, MAX_LENGTH)];
    let tail = &s[pos..];
    match schema.to_ascii_lowercase().as_str() {
        "http:" | "https:" | "ftp:" => {
            match_end(&r.http, tail).map_or(0, |host| host + path_len(s, pos + host))
        }
        "//" => {
            let Some(host) = match_end(&r.relative, tail) else {
                return 0;
            };
            if pos >= 3 && matches!(text.as_bytes()[pos - 3], b':' | b'/') {
                return 0;
            }
            host + path_len(s, pos + host)
        }
        "mailto:" => match_end(&r.mailto, tail).unwrap_or(0),
        _ => 0,
    }
}

fn captures_from<'t>(re: &Regex, text: &'t str, from: usize) -> Option<Captures<'t, str>> {
    if from > text.len() {
        return None;
    }
    re.captures_from_pos(text, from).ok().flatten()
}

fn group_len(c: &Captures<'_, str>, i: usize) -> usize {
    c.get(i).map_or(0, |m| m.end() - m.start())
}

/// The mail name ending at `at` (an `@`), as `get_mail_name_validator`
/// reads `text.slice(m.index - 65, m.index)`. A name is at most 64 units,
/// so searching from further back finds the same one.
fn mail_name_before(text: &str, at: usize) -> Option<usize> {
    let back = text[..at]
        .char_indices()
        .rev()
        .nth(65)
        .map_or(0, |(i, _)| i);
    let c = re().mail_name.captures(&text[back..at]).ok().flatten()?;
    Some(group_len(&c, 1))
}

/// A fuzzy link found at a `fuzzy_link` match: (index, last_index).
fn fuzzy_link_at(text: &str, c: &Captures<'_, str>) -> (usize, usize) {
    let whole = c.get(0).expect("group 0");
    let end = whole.end() + path_len(text, whole.end());
    (whole.start() + group_len(c, 1), end)
}

/// `LinkifyIt#test`.
pub fn test(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    let r = re();
    let mut from = 0;
    while let Some(c) = captures_from(&r.schema_search, text, from) {
        let end = c.get(0).expect("group 0").end();
        if test_schema_at(text, c.get(2).map_or("", |m| m.as_str()), end) > 0 {
            return true;
        }
        from = end;
    }
    if captures_from(&r.fuzzy_link, text, 0).is_some() {
        return true;
    }
    if text.contains('@') {
        let mut from = 0;
        while let Some(c) = captures_from(&r.fuzzy_mail_host, text, from) {
            let m = c.get(0).expect("group 0");
            if mail_name_before(text, m.start()).is_some() {
                return true;
            }
            from = m.end();
        }
    }
    false
}

#[derive(Debug, Clone)]
struct Candidate {
    schema: String,
    index: usize,
    last_index: usize,
}

fn make_match(text: &str, schema: &str, index: usize, last_index: usize) -> Match {
    let raw = &text[index..last_index];
    let schema = schema.to_lowercase();
    let mut url = raw.to_string();
    // LinkifyIt#normalize
    if schema.is_empty() {
        url = format!("http://{url}");
    }
    if schema == "mailto:" && !url.to_ascii_lowercase().starts_with("mailto:") {
        url = format!("mailto:{url}");
    }
    Match {
        schema,
        index,
        last_index,
        text: raw.to_string(),
        url,
    }
}

/// `b` wins over `a` when it starts earlier, or at the same place and ends later.
fn beats(b: &Candidate, a: &Candidate) -> bool {
    b.index < a.index || (b.index == a.index && b.last_index > a.last_index)
}

/// `Math.max(pos - 1, 0)` in UTF-16 units. Inside a surrogate pair no
/// expression can start, so that is `pos` itself.
fn scan_from(text: &str, pos: usize) -> usize {
    match text[..pos].chars().next_back() {
        Some(c) if c.len_utf16() == 1 => pos - c.len_utf8(),
        _ => pos,
    }
}

/// `LinkifyIt#match`: every link in `text`, left to right, non-overlapping.
pub fn match_links(text: &str) -> Vec<Match> {
    let mut result = Vec::new();
    if text.is_empty() {
        return result;
    }
    let r = re();
    let mut schema_last = 0usize;
    let mut link_last = 0usize;
    let mut mail_last = 0usize;
    let mut link_cand: Option<Candidate> = None;
    let mut mail_cand: Option<Candidate> = None;
    let mut schema_prefix: Option<Candidate> = None;
    let (mut schema_done, mut link_done, mut mail_done) = (false, false, false);
    let mut pos = 0usize;

    loop {
        let scan = scan_from(text, pos);

        if !mail_done && mail_cand.as_ref().is_none_or(|c| c.index < pos) {
            mail_last = mail_last.max(scan);
            loop {
                let Some(c) = captures_from(&r.fuzzy_mail_host, text, mail_last) else {
                    mail_done = true;
                    mail_cand = None;
                    break;
                };
                let m = c.get(0).expect("group 0");
                mail_last = m.end();
                let Some(name) = mail_name_before(text, m.start()) else {
                    continue;
                };
                let cand = Candidate {
                    schema: "mailto:".into(),
                    index: m.start() - name,
                    last_index: m.end(),
                };
                let found = cand.index >= pos;
                mail_cand = Some(cand);
                if found {
                    break;
                }
                mail_last = mail_last.max(scan);
            }
        }

        if !link_done && link_cand.as_ref().is_none_or(|c| c.index < pos) {
            link_last = link_last.max(scan);
            loop {
                let Some(c) = captures_from(&r.fuzzy_link, text, link_last) else {
                    link_done = true;
                    link_cand = None;
                    break;
                };
                let (index, last_index) = fuzzy_link_at(text, &c);
                link_last = last_index;
                let found = index >= pos;
                link_cand = Some(Candidate {
                    schema: String::new(),
                    index,
                    last_index,
                });
                if found {
                    break;
                }
                link_last = link_last.max(scan);
            }
        }

        let fuzzy = match (&mail_cand, &link_cand) {
            (None, l) => l.clone(),
            (Some(m), Some(l)) if beats(l, m) => Some(l.clone()),
            (m, _) => m.clone(),
        };

        let mut schema_cand: Option<Candidate> = None;
        if !schema_done {
            loop {
                if schema_prefix.is_none() {
                    schema_last = schema_last.max(scan);
                    let Some(c) = captures_from(&r.schema_search, text, schema_last) else {
                        schema_done = true;
                        break;
                    };
                    let whole = c.get(0).expect("group 0");
                    schema_last = whole.end();
                    schema_prefix = Some(Candidate {
                        schema: c.get(2).map_or("", |m| m.as_str()).to_string(),
                        index: whole.start() + group_len(&c, 1),
                        last_index: whole.end(),
                    });
                }
                let prefix = schema_prefix.as_ref().expect("set above");
                if prefix.index < pos {
                    schema_prefix = None;
                    continue;
                }
                if fuzzy.as_ref().is_some_and(|f| prefix.index > f.index) {
                    break;
                }
                let prefix = schema_prefix.take().expect("set above");
                let len = test_schema_at(text, &prefix.schema, prefix.last_index);
                if len > 0 {
                    schema_cand = Some(Candidate {
                        last_index: prefix.last_index + len,
                        ..prefix
                    });
                    break;
                }
            }
        }

        // Which one won: 0 schema, 1 mail, 2 link.
        let mut winner: Option<(u8, Candidate)> = schema_cand.map(|c| (0, c));
        if let Some(m) = &mail_cand
            && winner.as_ref().is_none_or(|(_, w)| beats(m, w))
        {
            winner = Some((1, m.clone()));
        }
        if let Some(l) = &link_cand
            && winner.as_ref().is_none_or(|(_, w)| beats(l, w))
        {
            winner = Some((2, l.clone()));
        }
        let Some((who, cand)) = winner else {
            break;
        };
        match who {
            1 => mail_cand = None,
            2 => link_cand = None,
            _ => {}
        }
        result.push(make_match(text, &cand.schema, cand.index, cand.last_index));
        pos = cand.last_index;
    }
    result
}

/// `LinkifyIt#matchAtStart`: a schema link starting exactly at offset 0.
pub fn match_at_start(text: &str) -> Option<Match> {
    if text.is_empty() {
        return None;
    }
    let c = re().schema_at_start.captures(text).ok()??;
    let whole = c.get(0)?;
    let schema = c.get(2)?.as_str();
    let len = test_schema_at(text, schema, whole.end());
    if len == 0 {
        return None;
    }
    Some(make_match(
        text,
        schema,
        whole.start() + group_len(&c, 1),
        whole.end() + len,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urls(s: &str) -> Vec<String> {
        match_links(s).into_iter().map(|m| m.url).collect()
    }

    #[test]
    fn schema_and_fuzzy() {
        assert_eq!(
            urls("see https://example.org/a. ok"),
            ["https://example.org/a"]
        );
        assert_eq!(
            urls("www.example.org and example.com"),
            ["http://www.example.org", "http://example.com"]
        );
        assert_eq!(urls("mail a@example.com"), ["mailto:a@example.com"]);
        assert!(urls("file.txt v1.2.3").is_empty());
        assert!(test("x https://example.org"));
        assert!(!test("nothing here"));
        assert_eq!(
            match_at_start("https://example.org/x y").unwrap().url,
            "https://example.org/x"
        );
    }

    #[test]
    fn a_search_from_a_position_keeps_the_start_of_text() {
        // `^` is the start of the text, never where a search resumes.
        let r = Regex::new("^a").unwrap();
        assert!(r.captures_from_pos("ba", 1).unwrap().is_none());
    }

    #[test]
    fn paths_nest_four_deep_and_cap_their_runs() {
        assert_eq!(
            urls("https://example.com/((a)(b))/(((((e)))))"),
            ["https://example.com/((a)(b))/"]
        );
        assert_eq!(
            urls("https://example.com/a!!b"),
            ["https://example.com/a!!b"]
        );
        assert_eq!(
            urls(&format!("https://example.com/a{}b", "!".repeat(21))),
            ["https://example.com/a"]
        );
    }
}
