//! TK generation, UI-free: find the scope under the caret, build its prompt
//! (blyg-ai's `prompts`, byte-for-byte parity with the Worker), splice the
//! output back, and work out the provenance array to save with it.
//!
//! Provenance is keyed by scope *position* (docs/SPEC.md § Client-recorded
//! provenance), so every write that changes the scopes goes through
//! `Backend::save_with_provenance` with one entry per scope.

#[cfg(test)]
#[path = "generate_tests.rs"]
mod generate_tests;
#[cfg(test)]
#[path = "proofread_tests.rs"]
mod proofread_tests;

use blyg_ai::AiError;
use blyg_ai::hydrate::{Held, Hydration};
use blyg_ai::prompts::{self, Prompt};
use blyg_core::{
    Backend, Item, PageSource, ProvenanceSource, ReadingItem, ScopeProvenance, Status, tk,
};

/// The editor's text after a server generate: the server's `content_md`
/// (`sent`, the text the server spliced into, with the generated words)
/// merged with what was typed in the editor meanwhile (`editor_now`). The
/// server's text alone when nothing was typed; both when the typing is
/// apart from what the server changed; `None` when the two touch or
/// overlap (a conflict, for the writer) or there's no `content_md` (pull
/// instead).
pub fn server_fill(sent: &str, editor_now: &str, content_md: Option<String>) -> Option<String> {
    let theirs = content_md?;
    // Nothing typed, or the text read already is the server's (a post not
    // open is read from the store, which the generate brought up to it).
    if sent == editor_now || editor_now == theirs {
        return Some(theirs);
    }
    let (mut g, mut g_text) = blyg_core::text::splice(sent, &theirs);
    // What the server changed counts as its whole scope, so a keystroke in
    // that scope's instruction (which the text answered) is a conflict too.
    // Outside `g` the two texts are the same, shifted by `delta` after it.
    let delta = theirs.len() as isize - sent.len() as isize;
    if let Some(s) = tk::parse(sent)
        .unwrap_or_default()
        .into_iter()
        .find(|s| s.start <= g.start && g.end <= s.end)
    {
        g_text = theirs.get(s.start..(s.end as isize + delta) as usize)?;
        g = s.start..s.end;
    }
    let (t, t_text) = blyg_core::text::splice(sent, editor_now);
    // Each edit replaces one range of `sent`, apart from the other: the
    // text between them, and around them, is `sent`'s.
    let (first, first_text, last, last_text) = if t.end < g.start {
        (t, t_text, g, g_text)
    } else if g.end < t.start {
        (g, g_text, t, t_text)
    } else {
        return None;
    };
    let mut out = String::with_capacity(sent.len() + first_text.len() + last_text.len());
    out.push_str(&sent[..first.start]);
    out.push_str(first_text);
    out.push_str(&sent[first.end..last.start]);
    out.push_str(last_text);
    out.push_str(&sent[last.end..]);
    Some(out)
}

/// What's under the caret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Under {
    /// The caret is inside `[TK]…[/TK]` scope `index`.
    Scope(usize),
    /// The TK markup is broken (unterminated or nested): nothing can run.
    Malformed,
    /// No scope here.
    Nothing,
}

/// The TK scope that contains byte offset `caret` (its brackets included).
pub fn under_caret(md: &str, caret: usize) -> Under {
    match tk::parse(md) {
        None => {
            // An open `[TK]` before the caret with no `[/TK]` is "inside" a
            // broken scope; anything else is just text.
            let before = &md[..caret.min(md.len())];
            match (before.rfind("[TK]"), before.rfind("[/TK]")) {
                (Some(o), c) if c.is_none_or(|c| c < o) => Under::Malformed,
                _ => Under::Nothing,
            }
        }
        Some(scopes) => scopes
            .iter()
            .position(|s| s.start <= caret && caret <= s.end)
            .map_or(Under::Nothing, Under::Scope),
    }
}

/// A transcluded id (`![[id]]`) resolved from what's already held locally:
/// your own posts (by server id) and imported reading items. Never fetched.
pub fn resolve_source(
    items: &[Item],
    reading: &[ReadingItem],
    id: &str,
) -> Option<(String, Option<u32>)> {
    items
        .iter()
        .find(|i| i.server_id.as_ref().is_some_and(|s| s.0 == id))
        .map(|i| (i.content_md.clone(), (i.version > 0).then_some(i.version)))
        .or_else(|| {
            reading
                .iter()
                .find(|r| r.remote_id == id)
                .map(|r| (r.content_md.clone(), Some(r.version)))
        })
}

/// A source's blyg when it is someone else's post (an imported one, not
/// this blyg's own): upstream records remote sources with their origin
/// (studio 0.41+). The same lookup order as `resolve_source`.
fn remote_origin(items: &[Item], reading: &[ReadingItem], id: &str) -> Option<String> {
    if items
        .iter()
        .any(|i| i.server_id.as_ref().is_some_and(|s| s.0 == id))
    {
        return None;
    }
    reading
        .iter()
        .find(|r| r.remote_id == id)
        .map(|r| r.origin.clone())
        .filter(|o| !o.is_empty())
}

/// A fill/regenerate request, built on the UI thread and run elsewhere.
#[derive(Debug, Clone)]
pub struct FillJob {
    pub index: usize,
    pub instruction: String,
    pub prompt: Prompt,
    /// The sources the scope quotes, for provenance.
    pub sources: Vec<ProvenanceSource>,
    /// --- studio 0.71 --- what `prompt` was built from, to add the links
    /// read to ([`with_links`]); the style prompt; and the ids that are
    /// already sources, or are the item being written (not read again).
    pub input: prompts::TkPromptInput,
    pub style: Option<String>,
    pub exclude: Vec<String>,
    /// The pages read for it ([`with_links`]), for provenance.
    pub pages: Vec<PageSource>,
}

pub fn prepare_fill(
    md: &str,
    index: usize,
    items: &[Item],
    reading: &[ReadingItem],
    style: Option<&str>,
) -> Result<FillJob, AiError> {
    let mut versions = Vec::new();
    let (scope, input) = prompts::tk_input(md, index, &mut |id| {
        resolve_source(items, reading, id).map(|(c, _)| c)
    })?;
    let job = prompts::tk_job(
        md,
        index,
        &mut |id| {
            let (content, version) = resolve_source(items, reading, id)?;
            versions.push((id.to_string(), version));
            Some(content)
        },
        style,
    )?;
    let sources = job
        .source_ids
        .iter()
        .map(|id| ProvenanceSource {
            id: id.clone(),
            version: versions.iter().find(|(v, _)| v == id).and_then(|(_, v)| *v),
            origin: remote_origin(items, reading, id),
            cited: None,
            ..Default::default()
        })
        .collect();
    Ok(FillJob {
        index,
        instruction: job.scope.instruction.clone(),
        prompt: job.prompt,
        sources,
        input,
        style: style.map(str::to_string),
        exclude: scope.source_ids,
        pages: vec![],
    })
}

/// --- studio 0.71 --- The blyg a held item lives on, for reading a gap's
/// links (`blyg_ai::hydrate`): `ours` for your own published posts, the
/// post's own blyg for one you read, [`Held::Refused`] for a post of yours
/// that isn't published, and [`Held::No`] when Burrow doesn't hold it.
///
/// The studio resolves the same ids through `resolveTarget`
/// (`src/transclusion.ts`), so [`own_refusal`] refuses what it refuses.
pub fn held_home(items: &[Item], reading: &[ReadingItem], ours: Option<&str>, id: &str) -> Held {
    if let Some(it) = items
        .iter()
        .find(|i| i.server_id.as_ref().is_some_and(|s| s.0 == id))
    {
        return match own_refusal(it) {
            Some(reason) => Held::Refused(reason.into()),
            None => Held::On(ours.unwrap_or_default().to_string()),
        };
    }
    reading
        .iter()
        .find(|r| r.remote_id == id)
        .map_or(Held::No, |r| Held::On(r.origin.clone()))
}

/// Why a post of your own may not be read for a generation, in the studio's
/// own words, or `None` when it may.
///
/// `resolveTarget` asks `servedPublicly` first (`src/served-publicly.ts`:
/// `PUBLIC_STATUSES = ["public", "withdrawn"]`, with a reason that tells a
/// draft from a private item), then refuses a withdrawn item for the `kind`
/// withdrawal gave it (`model.ts` sets `status = 'withdrawn', kind =
/// 'withdrawn'` together), and finally wants the published version's row.
fn own_refusal(it: &Item) -> Option<&'static str> {
    match (it.status, it.version) {
        (Status::Public, 1..) => None,
        // Published, but the blyg hasn't numbered it: no version row, which
        // is `resolveTarget`'s "unknown item".
        (Status::Public, 0) => Some("unknown item"),
        (Status::Withdrawn, _) => Some("item is withdrawn"),
        // Local-only, never on the blyg at all (docs/SPEC.md § Scratch
        // notes); the studio has no such status to word this for us.
        (Status::Scratch, _) => Some("it is a scratch note, not published"),
        (Status::Draft, _) => Some("item is a draft, not published"),
        // --- private items --- `servedPublicly` refuses it like a draft,
        // but `resolveTarget` words it apart: `transclusion.ts:261` picks
        // the draft's reason only for `status === "draft"` and
        // `PRIVATE_REASON` (`:249`) for everything else it refuses. A
        // generation is hydration, which refuses a private item; an explicit
        // `![[id]]` source is a different path, where the studio allows an
        // own private item to an access holding `owner:private` and marks
        // the output tainted (`tk-generate.ts`).
        (Status::Private, _) => Some("item is private"),
    }
}

/// --- studio 0.71 --- `job` with what reading its links found (`h`), as
/// the studio's `runGenerateScope` adds them: each linked item a source
/// after the scope's own (fed, but not cited: `provenance_with` keeps only
/// the quoted ones, which `tk::validate` asks for), each page after those, given
/// as untrusted material and recorded as a page; and the system prompt's
/// paragraph on web pages.
pub fn with_links(
    mut job: FillJob,
    h: &Hydration,
    items: &[Item],
    reading: &[ReadingItem],
) -> FillJob {
    for id in &h.items {
        let Some((content, version)) = resolve_source(items, reading, id) else {
            continue;
        };
        job.input.sources.push(prompts::Source {
            id: id.clone(),
            content_md: content,
        });
        job.sources.push(ProvenanceSource {
            id: id.clone(),
            version,
            origin: remote_origin(items, reading, id),
            cited: None,
            ..Default::default()
        });
    }
    for p in &h.pages {
        let text = if p.title.is_empty() {
            p.text.clone()
        } else {
            format!("{}\n\n{}", p.title, p.text)
        };
        job.input.pages.push(prompts::WebPage {
            url: p.url.clone(),
            content_md: text,
        });
        job.pages.push(PageSource {
            url: p.url.clone(),
            cited: p.cited.clone(),
            extra: Default::default(),
        });
    }
    let mut system = prompts::SYSTEM_PROMPT.to_string();
    if h.total > 0 {
        system = format!("{system} {}", prompts::WEB_PAGES_PROMPT);
    }
    if let Some(s) = job.style.as_deref().filter(|s| !s.is_empty()) {
        system = format!("{system}\n\n{s}");
    }
    job.prompt = Prompt {
        system,
        user: prompts::tk_user_content(&job.input),
    };
    job
}

/// Model output made safe to put inside a scope: the bracket grammar taken
/// out (generated text is not grammar, studio 0.47 `stripGeneratedGrammar`:
/// an inline `[[id]]` / `![[id]]` becomes its label or nothing, an own-line
/// `![[id]]` stays a quote), TK tokens removed (so it can't close or nest a
/// scope) and whitespace trimmed.
pub fn clean_output(s: &str) -> String {
    blyg_core::grammar::strip_generated_grammar(s)
        .replace("[/TK]", "")
        .replace("[TK]", "")
        .replace("[=]", "")
        .trim()
        .to_string()
}

/// Write `output` into the scope the job was for, in the text as it is
/// *now* (the user may have typed elsewhere meanwhile). The scope is found
/// by its index and instruction; `None` if it's gone or was changed.
pub fn apply_fill(md_now: &str, index: usize, instruction: &str, output: &str) -> Option<String> {
    let (scopes, errors) = prompts::parse_scopes(md_now);
    if !errors.is_empty() {
        return None;
    }
    let scope = scopes
        .get(index)
        .filter(|s| s.instruction == instruction)
        .or_else(|| scopes.iter().find(|s| s.instruction == instruction))?;
    Some(prompts::set_scope_output(
        md_now,
        scope,
        &clean_output(output),
    ))
}

/// Insert a generated scope (`[TK]instruction[=]output[/TK]`) at byte
/// offset `at`. Returns the new text and the new scope's index.
pub fn insert_scope(md: &str, at: usize, insert: &str) -> Option<(String, usize)> {
    let mut at = at.min(md.len());
    while !md.is_char_boundary(at) {
        at -= 1;
    }
    let before = &md[..at];
    let sep = if before.is_empty() || before.ends_with(char::is_whitespace) {
        ""
    } else {
        " "
    };
    let new = format!("{before}{sep}{insert}{}", &md[at..]);
    let start = at + sep.len();
    let index = tk::parse(&new)?.iter().position(|s| s.start == start)?;
    Some((new, index))
}

pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// The provenance array for `new_md`: whatever was tracked (carried over
/// to the new text), with scope `index` set to `p`. `None` if `new_md` has
/// broken TK markup.
pub fn provenance_with(
    tracked: Option<(String, Vec<Option<ScopeProvenance>>)>,
    new_md: &str,
    index: usize,
    p: ScopeProvenance,
) -> Option<Vec<Option<ScopeProvenance>>> {
    let scopes = tk::parse(new_md)?;
    let n = scopes.len();
    let mut v = tracked
        .and_then(|(k, s)| tk::remap(&k, &s, new_md))
        .filter(|v| v.len() == n)
        .unwrap_or_else(|| vec![None; n]);
    if let Some(slot) = v.get_mut(index) {
        // Cite only what the scope still quotes (`tk::validate` refuses
        // others): an item a gap only links (`with_links`) is fed, not cited.
        let quoted = &scopes[index].source_ids;
        *slot = Some(ScopeProvenance {
            sources: p
                .sources
                .into_iter()
                .filter(|s| quoted.contains(&s.id))
                .collect(),
            ..p
        });
    }
    Some(v)
}

/// Publishing this item would drop its AI disclosure: it has app-generated
/// scopes the blyg neither takes provenance for nor discloses by their
/// `impyrt` form (`Backend::publish_would_hide_generated`).
pub fn publish_needs_warning(backend: &dyn Backend, item: &Item) -> bool {
    backend.publish_would_hide_generated(item)
}

/// A plain edit that changed the set of TK scopes: the provenance array to
/// push with it (so the server's position-keyed disclosure can't slide
/// onto the wrong span). `None` when a plain save is enough: nothing
/// tracked, the scopes didn't change, or the markup is mid-typing.
pub fn edit_provenance(
    backend: &dyn Backend,
    item: &Item,
    old_md: &str,
    new_md: &str,
) -> Option<Vec<Option<ScopeProvenance>>> {
    if !tk::structure_changed(old_md, new_md) {
        return None;
    }
    let (k, s) = backend.tracked_tk_provenance(&item.local_id)?;
    if !s.iter().any(Option::is_some) {
        return None;
    }
    let v = tk::remap(&k, &s, new_md)?;
    tk::validate(new_md, &v).ok()?;
    Some(v)
}

/// --- impyrt sources --- Proofread's fixes applied to `old`, each one
/// that writes new words disclosed as generated text (HIG plan 04:T7): a
/// scope in the `impyrt` form naming `p`'s model, with `p` as its
/// provenance. A fix that only deletes, or that falls inside a scope (or
/// where a scope can't stand, as in code), is applied plainly: there is
/// nothing new to disclose, or it is already disclosed. The tracked
/// provenance is carried to the result. Fixes that touch, or sit within
/// [`MERGE_GAP`] characters of each other on one line, are one scope, the
/// words between them inside it: a sentence with three slips gets one
/// disclosure, not three. `None` when `old` has broken TK markup.
pub fn disclosed_fixes(
    tracked: Option<(String, Vec<Option<ScopeProvenance>>)>,
    old: &str,
    fixes: &[prompts::Suggestion],
    p: ScopeProvenance,
) -> Option<(String, Vec<Option<ScopeProvenance>>)> {
    let (scopes, errors) = blyg_render::parse_scopes(old);
    if !errors.is_empty() {
        return None;
    }
    let carried = tracked
        .and_then(|(k, s)| tk::remap(&k, &s, old))
        .filter(|v| v.len() == scopes.len())
        .unwrap_or_else(|| vec![None; scopes.len()]);
    let mut fixes: Vec<&prompts::Suggestion> = fixes
        .iter()
        .filter(|f| {
            f.start <= f.end
                && f.end <= old.len()
                && old.is_char_boundary(f.start)
                && old.is_char_boundary(f.end)
        })
        .collect();
    fixes.sort_by_key(|f| f.start);
    let in_scope =
        |f: &prompts::Suggestion| scopes.iter().any(|s| f.start < s.end && s.start < f.end);
    let wrap: Vec<bool> = fixes
        .iter()
        .map(|f| !in_scope(f) && !only_deletes(&old[f.start..f.end], &f.replacement))
        .collect();
    let (fixes, mut wrap) = merge_close(old, &scopes, &fixes, &wrap);
    for _ in 0..2 {
        let mut out = String::with_capacity(old.len() + 64 * fixes.len());
        let mut at = 0;
        let mut inserted = Vec::new();
        for (f, w) in fixes.iter().zip(&wrap) {
            if f.start < at {
                continue; // overlaps the one before: dropped
            }
            out.push_str(&old[at..f.start]);
            if *w {
                inserted.push(out.len());
                out.push_str(&blyg_render::impyrt_scope(
                    Some(&p.model),
                    &[],
                    &f.replacement,
                ));
            } else {
                out.push_str(&f.replacement);
            }
            at = f.end;
        }
        out.push_str(&old[at..]);
        let (new_scopes, errors) = blyg_render::parse_scopes(&out);
        let starts: Vec<usize> = new_scopes.iter().map(|s| s.start).collect();
        let stray: Vec<usize> = inserted
            .iter()
            .filter(|i| !starts.contains(i))
            .copied()
            .collect();
        if errors.is_empty()
            && stray.is_empty()
            && new_scopes.len() == scopes.len() + inserted.len()
        {
            let mut old_ones = carried.into_iter();
            let v = new_scopes
                .iter()
                .map(|s| {
                    if inserted.contains(&s.start) {
                        Some(p.clone())
                    } else {
                        old_ones.next().flatten()
                    }
                })
                .collect();
            return Some((out, v));
        }
        // A fix wrapped where a scope can't stand (in code): applied plainly.
        wrap = vec![false; fixes.len()];
    }
    None
}

/// How far apart, in characters, two fixes may be and still be disclosed
/// as one scope.
pub const MERGE_GAP: usize = 12;

/// `fixes` (sorted, with whether each is wrapped in a scope), each run of
/// wrapped ones that touch or sit within [`MERGE_GAP`] characters of each
/// other on one line, with no scope between, made one fix over the run.
fn merge_close(
    old: &str,
    scopes: &[blyg_render::TkScope],
    fixes: &[&prompts::Suggestion],
    wrap: &[bool],
) -> (Vec<prompts::Suggestion>, Vec<bool>) {
    let mut out: Vec<prompts::Suggestion> = Vec::new();
    let mut out_wrap: Vec<bool> = Vec::new();
    for (f, w) in fixes.iter().zip(wrap) {
        if let (Some(prev), Some(true), true) = (out.last_mut(), out_wrap.last(), *w)
            && f.start >= prev.end
        {
            let gap = &old[prev.end..f.start];
            let near = gap.chars().count() <= MERGE_GAP && !gap.contains('\n');
            let scope_between = scopes.iter().any(|s| s.start < f.start && prev.end < s.end);
            if near && !scope_between {
                prev.replacement = format!("{}{gap}{}", prev.replacement, f.replacement);
                prev.end = f.end;
                prev.original = old[prev.start..prev.end].to_string();
                continue;
            }
        }
        out.push((*f).clone());
        out_wrap.push(*w);
    }
    (out, out_wrap)
}

/// Whether replacing `original` with `replacement` only takes words out:
/// what's left of the replacement, once the two have shed what they share
/// at each end, is nothing.
fn only_deletes(original: &str, replacement: &str) -> bool {
    let pre = original
        .chars()
        .zip(replacement.chars())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum::<usize>();
    let (o, r) = (&original[pre..], &replacement[pre..]);
    let suf = o
        .chars()
        .rev()
        .zip(r.chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum::<usize>();
    r.len() == suf.min(r.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789abcdefghjkmnpqrs";

    fn prov(model: &str) -> ScopeProvenance {
        ScopeProvenance {
            model: model.into(),
            sources: vec![],
            pages: vec![],
            at: None,
            ..Default::default()
        }
    }

    #[test]
    fn finds_the_scope_under_the_caret() {
        let md = "a [TK]one[/TK] b [TK]two[=]x[/TK] c";
        assert_eq!(under_caret(md, 0), Under::Nothing);
        assert_eq!(under_caret(md, 4), Under::Scope(0));
        assert_eq!(under_caret(md, md.find("two").unwrap()), Under::Scope(1));
        assert_eq!(under_caret(md, md.len()), Under::Nothing);
        assert_eq!(under_caret("x [TK]open", 8), Under::Malformed);
        assert_eq!(under_caret("[TK]a[/TK] [TK]open", 2), Under::Nothing);
    }

    #[test]
    fn fills_and_regenerates_in_place() {
        let md = "Intro. [TK]say hi[/TK] End.";
        let job = prepare_fill(md, 0, &[], &[], Some("Plain words.")).unwrap();
        assert_eq!(job.instruction, "say hi");
        assert!(job.prompt.system.ends_with("\n\nPlain words."));
        assert!(job.prompt.user.contains("<<<TK-SCOPE>>>"));
        let out = apply_fill(md, 0, "say hi", " Hello [/TK] there. ").unwrap();
        assert_eq!(out, "Intro. [TK]say hi[=]Hello  there.[/TK] End.");
        let again = apply_fill(&out, 0, "say hi", "Hi.").unwrap();
        assert_eq!(again, "Intro. [TK]say hi[=]Hi.[/TK] End.");
        // The scope was edited away meanwhile: nothing is written.
        assert_eq!(apply_fill("Intro. End.", 0, "say hi", "Hi"), None);
    }

    #[test]
    fn generated_text_loses_inline_grammar() {
        let md = format!("[TK]summarize ![[{ID}]][/TK]");
        let out = apply_fill(
            &md,
            0,
            &format!("summarize ![[{ID}]]"),
            &format!("A fine summary, see ![[{ID}]]"),
        )
        .unwrap();
        assert_eq!(
            out,
            format!("[TK]summarize ![[{ID}]][=]A fine summary, see[/TK]")
        );
        assert_eq!(
            clean_output(&format!("As argued in [[{ID} | the earlier post]], yes.")),
            "As argued in the earlier post, yes."
        );
        // An own-line directive in the output is a real quote and stays.
        assert_eq!(
            clean_output(&format!("Above.\n\n![[{ID}]]\n\nBelow.")),
            format!("Above.\n\n![[{ID}]]\n\nBelow.")
        );
    }

    #[test]
    fn unresolvable_sources_are_an_error() {
        let md = format!("[TK]quote ![[{ID}]][/TK]");
        let e = prepare_fill(&md, 0, &[], &[], None).unwrap_err();
        assert!(e.to_string().contains("unresolvable source"));
    }

    #[test]
    fn provenance_keeps_other_scopes_and_cites_quoted_sources() {
        let md = format!("[TK]a[=]x[/TK] [TK]b ![[{ID}]][=]y[/TK]");
        let tracked = Some((md.clone(), vec![Some(prov("m1")), None]));
        let p = ScopeProvenance {
            sources: vec![
                ProvenanceSource {
                    id: ID.into(),
                    version: Some(2),
                    origin: None,
                    cited: None,
                    ..Default::default()
                },
                ProvenanceSource {
                    id: "zzzzzzzzzzzzzzzzzzzzzzzzzz".into(),
                    version: None,
                    origin: None,
                    cited: None,
                    ..Default::default()
                },
            ],
            ..prov("m2")
        };
        let v = provenance_with(tracked, &md, 1, p).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].as_ref().unwrap().model, "m1");
        let s = v[1].as_ref().unwrap();
        assert_eq!(s.model, "m2");
        assert_eq!(s.sources.len(), 1);
        assert!(tk::validate(&md, &v).is_ok());
    }

    #[test]
    fn inserts_a_scope_at_the_caret() {
        let (md, i) = insert_scope("One. [TK]a[=]b[/TK] Two.", 24, "[TK]go[=]on[/TK]").unwrap();
        assert_eq!(md, "One. [TK]a[=]b[/TK] Two. [TK]go[=]on[/TK]");
        assert_eq!(i, 1);
        let (md, i) = insert_scope("", 0, "[TK]go[=]on[/TK]").unwrap();
        assert_eq!((md.as_str(), i), ("[TK]go[=]on[/TK]", 0));
    }
}
