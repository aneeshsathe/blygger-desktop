use super::*;

#[test]
fn operators_come_off_the_query_and_words_stay() {
    let q = Query::parse("tide  is:orphan pools kind:thread");
    assert_eq!(q.ops, [Op::Orphan, Op::Kind(Kind::Thread)]);
    assert_eq!(q.text, "tide pools");
    assert!(!q.is_operator_only());

    let q = Query::parse("is:draft has:tk");
    assert!(q.is_operator_only());
    assert!(is_operator_only(" IS:Stale "));
    assert_eq!(search_words("v:3 gardens"), "gardens");
}

#[test]
fn without_operators_the_query_is_untouched() {
    for q in ["", "  tide  pools ", "is:blue", "a:b c", "links:", "v:x"] {
        let p = Query::parse(q);
        assert!(p.ops.is_empty(), "{q}");
        assert_eq!(p.text, q);
        assert!(!p.is_operator_only());
    }
}

#[test]
fn targets_are_ids_or_hosts() {
    assert_eq!(
        Query::parse("links:01J9QK3").ops,
        [Op::Links(Target::Id("01j9qk3".into()))]
    );
    assert_eq!(
        Query::parse("quotes:https://www.Lin.example.org/t/x").ops,
        [Op::Quotes(Target::Host("lin.example.org".into()))]
    );
    assert_eq!(Query::parse("v:12").ops, [Op::Version(12)]);
    let h = Target::Host("example.org".into());
    assert!(h.host_matches("https://lin.example.org/x"));
    assert!(!h.host_matches("https://notexample.org"));
}

#[test]
fn web_links_are_found_in_text() {
    let md = "see https://a.example.com/x) and [b](http://b.example.net/y) not httpish";
    let v: Vec<_> = web_links(md).collect();
    assert_eq!(v, ["https://a.example.com/x", "http://b.example.net/y"]);
}

fn post(sid: &str, status: Status, version: u32, dirty: bool) -> Item {
    Item {
        local_id: crate::model::LocalId(format!("local-{sid}")),
        server_id: Some(crate::model::ServerId(sid.into())),
        kind: Kind::Fragment,
        status,
        version,
        dirty,
        content_md: format!("Tide note {sid}"),
        created: "2030-01-01T00:00:00Z".into(),
        updated: "2030-01-01T00:00:00Z".into(),
        server_updated: None,
        permalink: None,
        stub_of: None,
        forked_from: None,
        show_responses: false,
        responses_mode: None,
        pending_sync: false,
        conflict: false,
        highlight: false,
        highlight_mode: None,
    }
}

/// --- parity WP6 --- The studio's Writing filters (blygger-studio v0.83.0,
/// other repo: blygger-studio: `src/ui/authoring.tsx:1091-1095`, applied at
/// `:1116-1118`) are operators here: `is:public`, `is:withdrawn` and
/// `is:changed` ("unpublished changes": a public post whose working copy
/// differs). Drafts were `is:draft` already.
#[test]
fn the_studios_filters_are_operators() {
    assert_eq!(
        Query::parse("is:public is:withdrawn IS:Changed tide").ops,
        [Op::Public, Op::Withdrawn, Op::Changed]
    );
    let posts = vec![
        post("d", Status::Draft, 0, true),
        post("p", Status::Public, 2, false),
        post("c", Status::Public, 2, true),
        post("w", Status::Withdrawn, 1, false),
        post("n", Status::Private, 0, true),
    ];
    let run = |q: &str| -> Vec<String> {
        search(q, |_| posts.clone(), Vec::new, Facts::default)
            .into_iter()
            .map(|i| i.server_id.unwrap().0)
            .collect()
    };
    assert_eq!(run("is:public"), ["p", "c"]);
    assert_eq!(run("is:withdrawn"), ["w"]);
    assert_eq!(run("is:changed"), ["c"], "public, with changes not yet out");
    assert_eq!(run("is:draft"), ["d"]);
    assert!(is_operator_only("is:public"));
}

/// W5: the studio's filter names (`authoring.tsx:1093`: drafts, changes,
/// "unpublished changes") are synonyms of Burrow's.
#[test]
fn the_studios_filter_names_are_synonyms() {
    for (studio, burrow) in [
        ("is:drafts", "is:draft"),
        ("is:changes", "is:changed"),
        ("is:unpublished", "is:changed"),
        ("IS:Changes", "is:changed"),
    ] {
        let q = Query::parse(studio);
        assert_eq!(q.ops, Query::parse(burrow).ops, "{studio}");
        assert!(q.is_operator_only(), "{studio}");
    }
}
