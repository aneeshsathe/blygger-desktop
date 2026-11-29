//! The studio 0.75.0 render re-sync (docs/RENDER.md, "Studio 0.75.0").
//!
//! Between v0.71.0 and v0.75.0 the only render-pipeline modules the studio
//! touched are `src/tk.ts` and `src/transclusion.ts`; every other file the
//! parity generator drives (`markdown.ts`, `grammar.ts`, `link-label.ts`,
//! `directives.ts`, `code-ranges.ts`, `util.ts`, `pages.ts`, `math-render.ts`,
//! `tangle.ts`, `comments.ts`, `importer/sanitize.ts`) is byte-identical.
//! These are the three behaviours those two files gained.

use blyg_render::{
    Kind, NESTED_SCOPE_REASON, RenderOpts, Resolution, Resolver, UnresolvedReason, mark_imported,
    mark_imported_around, parse_scopes, render_preview, scopes_within,
};

/// A scope with an instruction and output, so the offsets below are easy to
/// read: `[TK]` 4, `do it` 5, `[=]` 3, `done` 4, `[/TK]` 5 — bytes 7..28 of
/// `WITH_SCOPE`.
const WITH_SCOPE: &str = "before [TK]do it[=]done[/TK] after";

#[test]
fn a_nested_scope_says_to_mark_the_text_around_it() {
    // studio `src/tk.ts` NESTED_SCOPE_REASON (0.72.0, studio#184). Scopes do
    // not nest, so the error names the way out rather than only the rule.
    assert_eq!(
        NESTED_SCOPE_REASON,
        "nested TK scopes are not supported: mark the text around the inner scope instead"
    );
    let (_, errors) = parse_scopes("A [TK]outer [TK]inner[/TK] tail[/TK] B");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].reason, NESTED_SCOPE_REASON);
}

#[test]
fn scopes_within_takes_every_scope_a_selection_touches() {
    // `src/tk.ts` scopesWithin: `s.start < end && s.end > start`, so a scope
    // the selection only cuts into counts, and one it merely abuts does not.
    let whole = scopes_within(WITH_SCOPE, 0, WITH_SCOPE.len());
    assert_eq!(whole.len(), 1);
    assert_eq!((whole[0].start, whole[0].end), (7, 28));

    let cut = scopes_within(WITH_SCOPE, 20, WITH_SCOPE.len());
    assert_eq!(cut.len(), 1, "a selection starting inside a scope holds it");

    assert!(
        scopes_within(WITH_SCOPE, 28, WITH_SCOPE.len()).is_empty(),
        "a selection that starts where a scope ends holds none"
    );
    assert!(scopes_within(WITH_SCOPE, 0, 7).is_empty());
}

#[test]
fn marking_a_selection_wraps_it_whole_when_it_holds_no_scope() {
    // `src/tk.ts` markImported, for the plain case.
    assert_eq!(mark_imported("abc", 1, 2), "a[TK]impyrt=b[/TK]c");
    // markImportedAround with nothing inside is markImported over the trimmed
    // body, with the selection's own whitespace left outside the wrapper.
    assert_eq!(
        mark_imported_around(" hello ", 0, 7),
        " [TK]impyrt=hello[/TK] "
    );
}

#[test]
fn marking_a_selection_that_holds_a_scope_wraps_only_around_it() {
    // `src/tk.ts` markImportedAround (studio#184): each stretch outside the
    // scopes is wrapped on its own and the scopes are left as they are.
    assert_eq!(
        mark_imported_around(WITH_SCOPE, 0, WITH_SCOPE.len()),
        "[TK]impyrt=before[/TK] [TK]do it[=]done[/TK] [TK]impyrt=after[/TK]"
    );
    // A selection that starts inside a scope starts at that scope: it is kept
    // whole, never cut in half.
    assert_eq!(
        mark_imported_around(WITH_SCOPE, 20, WITH_SCOPE.len()),
        "before [TK]do it[=]done[/TK] [TK]impyrt=after[/TK]"
    );
    // Whitespace between two scopes stays outside any wrapper.
    let two = "[TK]a[=]b[/TK]  [TK]c[=]d[/TK]";
    assert_eq!(mark_imported_around(two, 0, two.len()), two);
    // The result parses as scopes that do not nest, which is the whole point.
    let marked = mark_imported_around(WITH_SCOPE, 0, WITH_SCOPE.len());
    let (scopes, errors) = parse_scopes(&marked);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(scopes.len(), 3);
    assert_eq!(
        scopes
            .iter()
            .map(|s| s.instruction.as_str())
            .collect::<Vec<_>>(),
        ["impyrt", "do it", "impyrt"]
    );
}

/// Everything is private: the one store state 0.75.0 added a reason for.
struct AllPrivate;

impl Resolver for AllPrivate {
    fn resolve(&self, _id: &str) -> Resolution {
        Resolution::Unavailable(UnresolvedReason::Private)
    }
}

#[test]
fn a_private_target_is_refused_with_the_studios_reason() {
    // `src/transclusion.ts` PRIVATE_REASON (0.73.0, studio#178): an item that
    // is not served publicly and is not a draft. The wording is the studio's
    // exactly, because it is what the unresolved marker shows.
    assert_eq!(UnresolvedReason::Private.to_string(), "item is private");
    assert!(!UnresolvedReason::Private.human().is_empty());
    assert_ne!(
        UnresolvedReason::Private.human(),
        UnresolvedReason::Private.to_string(),
        "human() is a sentence for the status bar, not the wire reason"
    );

    let id = "01j9zq3k4m5n6p7q8r9s0t1v2w";
    let out = render_preview(
        &format!("![[{id}]]"),
        Kind::Thread,
        &AllPrivate,
        &RenderOpts::default(),
    );
    assert!(
        out.html.contains("⚠ unresolvable: item is private"),
        "{}",
        out.html
    );
    assert_eq!(out.stats.unresolved.len(), 1);
    assert_eq!(out.stats.unresolved[0].reason, UnresolvedReason::Private);

    // A link refuses with the same reason (`resolveInternalLinks` asks the
    // same resolveTarget).
    let link = render_preview(
        &format!("see [[{id}]] here"),
        Kind::Fragment,
        &AllPrivate,
        &RenderOpts::default(),
    );
    assert_eq!(link.stats.unresolved.len(), 1);
    assert_eq!(link.stats.unresolved[0].reason, UnresolvedReason::Private);
}
