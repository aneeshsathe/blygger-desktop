//! Studio 0.83.0 (studio#211, decision #125): an `impyrt` scope names the
//! sources its text drew on, after the keyword and an optional model:
//! `[TK]impyrt model ![[id]] [a page](https://…)=text[/TK]`, or the same
//! before `[=]`.
//!
//! The law is the studio's `impyrt-grammar` oracle
//! (`test-oracles/impyrt-grammar.oracle.test.ts` (other repo: blygger-studio)),
//! here walked over every history of its alphabet rather than sampled: for
//! every impyrt scope in either spelling, with or without a model, naming any
//! sequence of items and pages, the scope is imported, carries the model as
//! written, names each item and page once in the order of its first naming,
//! and its output is the pasted text exactly; a word in the slot that is
//! neither a first-place model nor a source leaves an ordinary scope that was
//! never generated.

use blyg_render::{Named, impyrt_scope, parse_scopes};

const IDS: [&str; 3] = [
    "0abcdefghjkmnpqrstvwxyz123",
    "1bcdefghjkmnpqrstvwxyz2345",
    "2cdefghjkmnpqrstvwxyz34567",
];
const PAGES: [&str; 3] = [
    "https://example.net/a",
    "https://example.org/p?q=1&r=two",
    "http://example.com/x_y",
];

#[derive(Clone, Debug)]
enum Name {
    Item(usize, Option<&'static str>),
    Page(usize, &'static str),
}

impl Name {
    fn written(&self) -> String {
        match self {
            Name::Item(i, None) => format!("![[{}]]", IDS[*i]),
            Name::Item(i, Some(l)) => format!("![[{} | {l}]]", IDS[*i]),
            Name::Page(i, l) => format!("[{l}]({})", PAGES[*i]),
        }
    }
    fn named(&self) -> Named {
        match self {
            Name::Item(i, _) => Named::Item(IDS[*i].to_string()),
            Name::Page(i, _) => Named::Page(PAGES[*i].to_string()),
        }
    }
}

fn all_names() -> Vec<Name> {
    vec![
        Name::Item(0, None),
        Name::Item(1, Some("again")),
        Name::Item(2, Some("a = b")),
        Name::Item(0, Some("that one")),
        Name::Page(0, "a page"),
        Name::Page(1, "the = source"),
        Name::Page(2, "p"),
    ]
}

/// Every sequence of up to `n` names from the alphabet.
fn sequences(n: usize) -> Vec<Vec<Name>> {
    let mut out = vec![vec![]];
    let mut last = vec![vec![]];
    for _ in 0..n {
        let mut next = Vec::new();
        for s in &last {
            for name in all_names() {
                let mut t: Vec<Name> = s.clone();
                t.push(name);
                next.push(t);
            }
        }
        out.extend(next.iter().cloned());
        last = next;
    }
    out
}

#[test]
fn an_impyrt_scope_names_each_source_once_in_order() {
    let texts = ["abc = xyz", "a\n![[x", "plain", "=", "(=!/:."];
    let mut checked = 0;
    for inline in [true, false] {
        for model in [
            None,
            Some("claude"),
            Some("gpt-5.1"),
            Some("llama3.1-8b"),
            Some("q"),
        ] {
            for names in sequences(3) {
                for gap in [" ", "\t"] {
                    for stray in [false, true] {
                        let strays = stray && (model.is_some() || !names.is_empty());
                        for text in texts {
                            let mut words: Vec<String> =
                                model.iter().map(|m| m.to_string()).collect();
                            words.extend(names.iter().map(Name::written));
                            if strays {
                                words.insert(1, "stray".into());
                            }
                            let slot = std::iter::once("impyrt".to_string())
                                .chain(words)
                                .collect::<Vec<_>>()
                                .join(gap);
                            let sep = if inline { "=" } else { "[=]" };
                            let md = format!("[TK]{slot}{sep}{text}[/TK]");
                            let (scopes, errors) = parse_scopes(&md);
                            assert!(errors.is_empty(), "{md:?}: {errors:?}");
                            assert_eq!(scopes.len(), 1, "{md:?}");
                            let s = &scopes[0];
                            let text_at = md.len() - "[/TK]".len() - text.len();
                            if strays {
                                assert!(s.imported.is_none(), "a stray word: {md:?}");
                                if inline {
                                    assert_eq!(s.output, None, "{md:?}");
                                } else {
                                    assert_eq!(s.output.as_deref(), Some(text), "{md:?}");
                                    assert_eq!(s.instruction, slot, "{md:?}");
                                }
                                continue;
                            }
                            let imported = s
                                .imported
                                .as_ref()
                                .unwrap_or_else(|| panic!("imported: {md:?}"));
                            assert_eq!(s.instruction, "impyrt", "{md:?}");
                            assert_eq!(imported.model.as_deref(), model, "{md:?}");
                            let mut want: Vec<Named> = Vec::new();
                            for n in &names {
                                if !want.contains(&n.named()) {
                                    want.push(n.named());
                                }
                            }
                            assert_eq!(imported.named, want, "{md:?}");
                            assert_eq!(s.output.as_deref(), Some(text), "{md:?}");
                            assert_eq!(s.output_start, Some(text_at), "{md:?}");
                            assert!(s.source_ids.is_empty(), "{md:?}");
                            checked += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 10_000, "the walk covered {checked}");
}

#[test]
fn the_oracles_examples_read_as_the_studio_reads_them() {
    let id = IDS[0];
    let (s, _) = parse_scopes("[TK]impyrt=pasted[/TK]");
    let i = s[0].imported.as_ref().unwrap();
    assert_eq!((i.model.as_deref(), i.named.len()), (None, 0));
    assert_eq!(s[0].output.as_deref(), Some("pasted"));

    let md = format!("[TK]impyrt claude ![[{id}]] [a page](https://x/?q=1)=t[/TK]");
    let (s, _) = parse_scopes(&md);
    let i = s[0].imported.as_ref().unwrap();
    assert_eq!(i.model.as_deref(), Some("claude"));
    assert_eq!(
        i.named,
        vec![Named::Item(id.into()), Named::Page("https://x/?q=1".into())]
    );
    assert_eq!(s[0].output.as_deref(), Some("t"));

    let md = format!("[TK]impyrt ![[{id}]] ![[{id} | again]][=]t[/TK]");
    let (s, _) = parse_scopes(&md);
    let i = s[0].imported.as_ref().unwrap();
    assert_eq!(i.model, None, "a source in the model's place is a source");
    assert_eq!(i.named, vec![Named::Item(id.into())]);

    let (s, _) = parse_scopes("[TK]impyrt claude stray=t[/TK]");
    assert!(s[0].imported.is_none());
    assert_eq!(s[0].output, None, "never generated");
}

/// Burrow's writers build the scope with [`impyrt_scope`]: whatever the
/// model's name or a page's label holds, it reads back as written, with
/// what the grammar can't carry taken out.
#[test]
fn a_written_impyrt_scope_reads_back() {
    let id = IDS[1];
    let named = vec![
        Named::Item(id.into()),
        Named::Page("https://example.org/a(b)?q=1".into()),
        Named::Item(id.into()),
    ];
    for model in [
        None,
        Some("claude-opus-5"),
        Some("@cf/google/gemma-4-26b-a4b-it"),
        Some("my model [beta]"),
        Some("   "),
    ] {
        for output in ["Some text.", "x = y\n\nmore", "a [=] b"] {
            let md = impyrt_scope(model, &named, output);
            let (s, e) = parse_scopes(&md);
            assert!(e.is_empty(), "{md:?}");
            assert_eq!(s.len(), 1, "{md:?}");
            let i = s[0].imported.as_ref().unwrap_or_else(|| panic!("{md:?}"));
            assert_eq!(
                i.named,
                vec![
                    Named::Item(id.into()),
                    Named::Page("https://example.org/a%28b%29?q=1".into())
                ],
                "{md:?}"
            );
            let want = model
                .map(|m| m.split_whitespace().collect::<Vec<_>>().join("-"))
                .map(|m| m.replace(['[', ']'], ""))
                .filter(|m| !m.is_empty());
            assert_eq!(i.model, want, "{md:?}");
            // The pasted text is the output, but for TK tokens it can't hold.
            assert_eq!(
                s[0].output.as_deref(),
                Some(output.replace("[=]", "").as_str())
            );
        }
    }
}
