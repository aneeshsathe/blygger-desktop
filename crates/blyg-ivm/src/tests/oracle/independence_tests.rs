//! The model's independence, enforced rather than asserted in a comment.
//!
//! The oracle is only worth anything if the right answer was computed
//! without the engine's help. A model that reached for the engine's
//! ordered index to decide what order means would agree with a wrong one
//! and say nothing at all. TanStack DB states that independence in a code
//! comment and nothing enforces it; in this repo every rule has an
//! enforcer, so this reads `model.rs`'s own source and fails if an
//! operator type is named in it.
//!
//! The source comes from `include_str!`, not from a path read at run time:
//! a scan that reads a file by path quietly passes when the file moves,
//! and this one fails to compile instead.
//!
//! There are two authorities, and both are scanned: `model.rs` for the
//! world functions and `replay.rs` for the history ones. The second is the
//! one that would be easiest to get wrong — a replay of `keep_order` or of
//! the pace order written by calling `crate::history` would agree with a
//! wrong operator exactly — so the operator types and the module they live
//! in are on the list too.

/// The models' sources, named at compile time.
const MODELS: [(&str, &str); 2] = [
    ("model.rs", include_str!("model.rs")),
    ("replay.rs", include_str!("replay.rs")),
];

/// What a model may not name. The operator types, and the modules they
/// live in — `std::ops::Range` is a different `ops` and is fine, so the
/// module is matched with its path prefix.
const FORBIDDEN: [&str; 20] = [
    "Filter",
    "MapValue",
    "FlatMapKeys",
    "CountBy",
    "Ordered",
    "OrderChange",
    "Join",
    "LeftJoin",
    "Union",
    "ArgMax",
    "ParamFilter",
    "Side",
    "Which",
    "KeepOrder",
    "PaceLayered",
    "OrderStep",
    "crate::ops",
    "super::ops",
    "crate::history",
    "super::history",
];

/// Every forbidden name in `source`, with the line it is on.
///
/// Comments are cut first: the module docs explain *why* the model must
/// not reach for the ordered index, and saying so is not reaching for it.
fn names_an_operator(source: &str) -> Vec<(usize, &'static str)> {
    let mut found = Vec::new();
    for (n, line) in source.lines().enumerate() {
        let code = match line.find("//") {
            Some(at) => &line[..at],
            None => line,
        };
        for name in FORBIDDEN {
            if code.contains(name) {
                found.push((n + 1, name));
            }
        }
    }
    found
}

#[test]
fn the_model_names_no_operator() {
    for (what, source) in MODELS {
        let found = names_an_operator(source);
        assert!(
            found.is_empty(),
            "{what} is an oracle authority and must not consult the engine, \
             and it names {found:?}"
        );
    }
}

/// The scan, shown catching something. Without this the test above passes
/// just as well with an empty list of names or a broken matcher.
#[test]
fn the_scan_catches_a_planted_operator() {
    let planted = "fn ordered(world: &World) -> Vec<Row> {\n    \
                   let mut index = Ordered::new(slot_of);\n}\n";
    assert_eq!(names_an_operator(planted), vec![(2, "Ordered")]);

    let imported = "use crate::ops::CountBy;\n";
    assert_eq!(
        names_an_operator(imported),
        vec![(1, "CountBy"), (1, "crate::ops")]
    );

    let relational = "let pairs = Join::new(left_key, right_key).step(&l, &r);\n";
    assert_eq!(names_an_operator(relational), vec![(1, "Join")]);

    // The model has its own name for a side of a join and its own tag for
    // a side of a union, and the operators' `Side` and `Which` are what it
    // may not borrow: a model that took the engine's tag would agree with
    // an engine that put a row on the wrong side.
    assert_eq!(
        names_an_operator("fn tag(s: Side<Key, Key>) -> Which {}\n"),
        vec![(1, "Side"), (1, "Which")]
    );

    // And a mention in prose is not a use.
    assert!(names_an_operator("//! a model that reached for `Ordered`\n").is_empty());

    // The history operators are on the list too, which is the planting
    // that would be hardest to notice: a replay written by calling the
    // operator agrees with a wrong one exactly.
    let replayed = "fn replay(worlds: &[World]) -> Vec<Row> {\n    \
                    let mut keep = KeepOrder::new(ident_of, slot_of);\n}\n";
    assert_eq!(names_an_operator(replayed), vec![(2, "KeepOrder")]);
    assert_eq!(
        names_an_operator("use crate::history::PaceLayered;\n"),
        vec![(1, "PaceLayered"), (1, "crate::history")]
    );
}
