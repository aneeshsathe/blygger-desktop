//! Proofread's fixes, disclosed (HIG plan 04:T7) without a scope per word:
//! fixes that touch, or sit within a few characters of each other on one
//! line, are one generated scope with the words between them inside it
//! (user testing before 0.36: a sentence with three slips got three).

use blyg_ai::prompts::Suggestion;
use blyg_core::ScopeProvenance;

use super::{MERGE_GAP, disclosed_fixes};

fn fix(old: &str, from: &str, to: &str) -> Suggestion {
    let start = old.find(from).expect("the slip is in the text");
    Suggestion {
        start,
        end: start + from.len(),
        original: from.into(),
        replacement: to.into(),
        reason: "typo".into(),
    }
}

fn model() -> ScopeProvenance {
    ScopeProvenance {
        model: "m".into(),
        ..Default::default()
    }
}

fn fixed(old: &str, fixes: &[Suggestion]) -> (String, usize) {
    let (text, scopes) = disclosed_fixes(None, old, fixes, model()).expect("fixed");
    assert!(scopes.iter().all(Option::is_some), "{scopes:?}");
    (text, scopes.len())
}

#[test]
fn fixes_a_few_characters_apart_are_one_scope() {
    let old = "Teh cat sat on teh mat.";
    let fixes = [fix(old, "Teh", "The"), fix(old, "teh", "the")];
    assert!(" cat sat on ".chars().count() <= MERGE_GAP);
    assert_eq!(
        fixed(old, &fixes),
        ("[TK]impyrt m[=]The cat sat on the[/TK] mat.".to_string(), 1)
    );
}

#[test]
fn three_slips_in_a_sentence_are_one_scope() {
    let old = "Teh cat sat on teh mat adn slept.";
    let fixes = [
        fix(old, "Teh", "The"),
        fix(old, "teh", "the"),
        fix(old, "adn", "and"),
    ];
    assert_eq!(
        fixed(old, &fixes),
        (
            "[TK]impyrt m[=]The cat sat on the mat and[/TK] slept.".to_string(),
            1
        )
    );
}

#[test]
fn fixes_that_touch_are_one_scope() {
    let old = "a teh hte b";
    let fixes = [fix(old, "teh", "the"), fix(old, "hte", "the")];
    assert_eq!(
        fixed(old, &fixes),
        ("a [TK]impyrt m[=]the the[/TK] b".to_string(), 1)
    );
}

#[test]
fn fixes_far_apart_or_on_other_lines_stay_apart() {
    let old = "Teh harbour was quiet at dawn, and by noon teh nets were drying.";
    let fixes = [fix(old, "Teh", "The"), fix(old, "teh", "the")];
    assert_eq!(fixed(old, &fixes).1, 2, "far apart");
    let old = "Teh\nteh";
    let fixes = [fix(old, "Teh", "The"), fix(old, "teh", "the")];
    assert_eq!(
        fixed(old, &fixes),
        (
            "[TK]impyrt m[=]The[/TK]\n[TK]impyrt m[=]the[/TK]".to_string(),
            2
        ),
        "on another line"
    );
}
