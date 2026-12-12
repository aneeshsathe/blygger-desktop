//! Where a generated scope's disclosure would land after an edit.
//!
//! The blyg keeps each `[TK]` scope's generation record by **position**: entry
//! `i` of its cache describes the `i`-th scope of the working copy, as of the
//! last generate (blygger-studio `model.ts`, `getTkProvenance`; issue #226).
//! A text edit never realigns it, and since contract 7 a client can't send
//! the records to put it right. So an edit that puts a scope in front of a
//! generated one, removes one, or reorders them, hands a disclosure to the
//! wrong scope: hand-written text publishes marked as generated, and the
//! model's words publish as plain text.
//!
//! [`position_shift`] says when that happens, so the editor can warn before
//! the text is saved. Scopes are matched across the edit as [`crate::tk::remap`]
//! matches them: in order, by instruction.

use crate::tk;

/// What an edit would mislabel. Indexes are 0-based positions of scopes in
/// the new text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shift {
    /// Scopes that would take a generated scope's disclosure that isn't theirs.
    pub mislabelled: Vec<usize>,
    /// Generated scopes whose disclosure would stay at their old position.
    pub unlabelled: Vec<usize>,
}

/// Compare `old_md`, whose scopes `generated` marks (one flag per scope, as
/// the blyg holds the records), with `new_md`. `None` when every generated
/// scope keeps its position (or nothing was generated), and when either
/// text's scopes don't parse: there is nothing to say yet.
pub fn position_shift(old_md: &str, generated: &[bool], new_md: &str) -> Option<Shift> {
    let old = tk::parse(old_md)?;
    let new = tk::parse(new_md)?;
    if !generated.iter().any(|g| *g) {
        return None;
    }
    // `moved_to[i]`: where old scope `i` is now.
    let mut moved_to: Vec<Option<usize>> = vec![None; old.len()];
    for (j, ns) in new.iter().enumerate() {
        if let Some(i) =
            (0..old.len()).find(|&i| moved_to[i].is_none() && old[i].instruction == ns.instruction)
        {
            moved_to[i] = Some(j);
        }
    }
    let mut shift = Shift::default();
    for (i, to) in moved_to.iter().enumerate() {
        if !generated.get(i).copied().unwrap_or(false) || *to == Some(i) {
            continue;
        }
        if let Some(j) = to {
            shift.unlabelled.push(*j);
        }
        if i < new.len() {
            shift.mislabelled.push(i);
        }
    }
    shift.mislabelled.sort_unstable();
    shift.unlabelled.sort_unstable();
    (!shift.mislabelled.is_empty() || !shift.unlabelled.is_empty()).then_some(shift)
}

/// "TK 1", "TK 1 and TK 3", "TK 1, TK 2 and TK 3" (1-based, as a writer
/// counts them).
fn names(scopes: &[usize]) -> String {
    let n: Vec<String> = scopes.iter().map(|i| format!("TK {}", i + 1)).collect();
    match n.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The editor's warning for `shift` (desktop and web): what would publish
/// labelled wrongly, and what to do instead. It blocks nothing.
pub fn warning_text(shift: &Shift) -> String {
    let mut out = String::from(
        "⚠ Your blyg keeps each generated TK's AI label by its place among the post's TK scopes, \
         and this edit moves them. ",
    );
    let wrong = names(&shift.mislabelled);
    let lost = names(&shift.unlabelled);
    match (wrong.is_empty(), lost.is_empty()) {
        (false, false) => out.push_str(&format!(
            "As it stands, {wrong} would publish labelled as generated, and {lost} without its label. "
        )),
        (false, true) => out.push_str(&format!(
            "As it stands, {wrong} would publish labelled as generated. "
        )),
        (true, false) => {
            out.push_str(&format!("As it stands, {lost} would publish without its label. "))
        }
        (true, true) => {}
    }
    out.push_str("Add new TK scopes after the generated ones instead.");
    out
}

/// Which scopes of `text` the blyg holds a generation record for, as far
/// as Burrow knows: `tracked` (`Backend::tracked_tk_provenance`, keyed by
/// the text it was tracked for, remapped onto `text`), or, with nothing
/// tracked, every scope with an output: the blyg may hold a record for any
/// of them.
pub fn generated_flags(
    tracked: Option<(String, Vec<Option<crate::ScopeProvenance>>)>,
    text: &str,
) -> Vec<bool> {
    let from_tracking = tracked.and_then(|(keyed, scopes)| {
        let scopes = if keyed == text {
            scopes
        } else {
            tk::remap(&keyed, &scopes, text)?
        };
        Some(scopes.iter().map(Option::is_some).collect::<Vec<_>>())
    });
    from_tracking.unwrap_or_else(|| {
        tk::parse(text)
            .unwrap_or_default()
            .iter()
            .map(|s| s.output.is_some())
            .collect()
    })
}
