//! --- impyrt sources --- Text generated in the app, disclosed by its own
//! grammar (studio 0.83, contract 7.10.0; studio#211, decision #125).
//!
//! From contract 7 a blyg records generation provenance itself and takes
//! none from a client, so text Burrow's own AI wrote published with no
//! disclosure. An `impyrt` scope carries its disclosure in the text:
//! `[TK]impyrt <model> ![[id]] [a page](https://…)[=]<text>[/TK]`. Every
//! contract 7 studio reads one that names only a model; from 0.83 the blyg
//! also resolves the sources it names on every save (a name keeps the
//! version first recorded, a removed one is dropped, a page is recorded as
//! named), puts them in the scope's `generated[].sources` at publish, and
//! sends each remote source a `source` mention. A name that resolves to
//! nothing never blocks a save: the answer lists it in `unresolvedSources`.
//!
//! - [`disclose`] writes each scope the app generated in that form, keeping
//!   the provenance Burrow tracks one entry per scope, so a studio before
//!   contract 7 still takes it as before.
//! - [`names_read`] tells from a save's answer whether the blyg read the
//!   names (no version is asked: the answer itself says), and
//!   [`undisclosed`] what publishing would leave undisclosed on it.
//! - [`unresolved_note`] is the writer's quiet note.
//!
//! An `impyrt` scope is never regenerated: the instruction it came from is
//! replaced by the names. Undo brings the instruction back.

use blyg_render::Named;

use crate::api::wire::WireItem;
use crate::model::ScopeProvenance;

/// `meta` key: this blyg read the names in an `impyrt` scope (a save's
/// answer recorded one, or listed one as unresolved). Cleared when an
/// answer shows it didn't.
pub const NAMES_SOURCES: &str = "impyrt_names_sources";

/// `meta` key prefix: the names a save of this item (local id appended)
/// couldn't resolve, as a JSON array.
pub const UNRESOLVED: &str = "impyrt_unresolved:";

/// What a scope's provenance names: its posts, then its pages.
pub fn named(p: &ScopeProvenance) -> Vec<Named> {
    p.sources
        .iter()
        .map(|s| Named::Item(s.id.clone()))
        .chain(p.pages.iter().map(|pg| Named::Page(pg.url.clone())))
        .collect()
}

/// `md` with every scope `scopes` holds provenance for written in the
/// `impyrt` form, naming the provenance's model and sources, its output
/// kept as it is. A scope already in that form, one without provenance
/// (written by hand) and one with no output stay exactly as they are, so
/// doing it twice changes nothing. Malformed TK (mid-typing), or a
/// provenance array that doesn't match the scopes, leaves `md` alone.
pub fn disclose(md: &str, scopes: &[Option<ScopeProvenance>]) -> String {
    let (parsed, errors) = blyg_render::parse_scopes(md);
    if !errors.is_empty() || parsed.len() != scopes.len() {
        return md.to_string();
    }
    let mut out = String::with_capacity(md.len() + 64);
    let mut at = 0;
    for (s, p) in parsed.iter().zip(scopes) {
        let (Some(p), Some(output)) = (p, &s.output) else {
            continue;
        };
        if s.imported.is_some() {
            continue;
        }
        out.push_str(&md[at..s.start]);
        out.push_str(&blyg_render::impyrt_scope(
            Some(&p.model),
            &named(p),
            output,
        ));
        at = s.end;
    }
    out.push_str(&md[at..]);
    out
}

/// Whether publishing `md` would leave text the app generated (a scope
/// `tracked` holds provenance for) undisclosed, on a blyg that takes no
/// provenance from a client: a scope is disclosed by the blyg only as an
/// `impyrt` scope, and one that names sources only where the blyg reads
/// names (`names_sources`, from [`names_read`]). Malformed TK counts as
/// undisclosed when anything is tracked.
pub fn undisclosed(md: &str, tracked: &[Option<ScopeProvenance>], names_sources: bool) -> bool {
    if tracked.iter().all(Option::is_none) {
        return false;
    }
    let (parsed, errors) = blyg_render::parse_scopes(md);
    if !errors.is_empty() || parsed.len() != tracked.len() {
        return true;
    }
    parsed.iter().zip(tracked).any(|(s, p)| {
        p.is_some()
            && s.output.is_some()
            && match &s.imported {
                None => true,
                Some(i) => !i.named.is_empty() && !names_sources,
            }
    })
}

/// Whether the blyg read the names in `md`'s `impyrt` scopes, from the
/// answer `w` to saving it: `Some(true)` when it recorded a source on a
/// naming scope or listed a name as unresolved, `Some(false)` when it did
/// neither (a studio before 0.83 reads such a scope as an ordinary one),
/// `None` when `md` names nothing (or can't be read) and so says nothing.
pub fn names_read(md: &str, w: &WireItem) -> Option<bool> {
    let (parsed, errors) = blyg_render::parse_scopes(md);
    if !errors.is_empty() {
        return None;
    }
    let naming: Vec<usize> = parsed
        .iter()
        .enumerate()
        .filter(|(_, s)| s.imported.as_ref().is_some_and(|i| !i.named.is_empty()))
        .map(|(n, _)| n)
        .collect();
    if naming.is_empty() {
        return None;
    }
    if !w.unresolved_sources.is_empty() {
        return Some(true);
    }
    let recorded = w.provenance.as_ref().is_some_and(|all| {
        naming.iter().any(|&n| {
            all.get(n)
                .and_then(Option::as_ref)
                .and_then(|p| p.get("sources"))
                .and_then(serde_json::Value::as_array)
                .is_some_and(|a| !a.is_empty())
        })
    });
    Some(recorded)
}

/// The writer's note for names a save couldn't resolve: quiet, under the
/// draft, never a refusal (the text was saved). `None` when there are none.
pub fn unresolved_note(names: &[String]) -> Option<String> {
    match names {
        [] => None,
        [one] => Some(format!(
            "1 source named in generated text didn't resolve, so it isn't recorded: {one}"
        )),
        many => Some(format!(
            "{} sources named in generated text didn't resolve, so they aren't recorded: {}",
            many.len(),
            many.join(", ")
        )),
    }
}
