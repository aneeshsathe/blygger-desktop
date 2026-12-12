//! What may be a generation source: a post of your own only once it is
//! published.
//!
//! `held_home` answers "does Burrow hold this id, and on which blyg?" for
//! `blyg_ai::hydrate`, which reads the links a `[TK]` gap names. It used to
//! answer by id alone, with no look at the item's status, so a URL or a
//! `[[id]]` naming your own private post (or a draft, or a withdrawal)
//! routed to `h.items`, and `with_links` read its working copy and fed it
//! to the configured provider — possibly a remote one. The studio resolves
//! the same ids through `resolveTarget`, which refuses all three.

use blyg_ai::hydrate::Held;
use blyg_core::{Item, Kind, LocalId, ResponsesMode, ServerId, Status};

use super::held_home;

const OURS: &str = "https://blyg.example.com/";
const SID: &str = "7c9wk2n4h6q1x8v0z3m5rjy2ke";

fn own(status: Status, version: u32) -> Item {
    Item {
        local_id: LocalId("L1".into()),
        server_id: Some(ServerId(SID.into())),
        kind: Kind::Fragment,
        status,
        version,
        dirty: false,
        content_md: "Harbour notes, a sample".into(),
        created: "2024-10-01T00:00:00Z".into(),
        updated: "2024-10-01T00:00:00Z".into(),
        server_updated: None,
        permalink: Some(format!("{OURS}f/{SID}")),
        stub_of: None,
        forked_from: None,
        show_responses: true,
        responses_mode: Some(ResponsesMode::Default),
        pending_sync: false,
        conflict: false,
        highlight: false,
        highlight_mode: None,
    }
}

/// The studio's `resolveTarget` (`src/transclusion.ts`) asks
/// `servedPublicly` first — `src/served-publicly.ts`'s `PUBLIC_STATUSES =
/// ["public", "withdrawn"]`, so a draft and a private item are refused
/// there — and then refuses a withdrawn item by the `kind` withdrawal gave
/// it (`model.ts` sets `status = 'withdrawn', kind = 'withdrawn'`). So all
/// three are refused, each with its own reason.
#[test]
fn a_post_of_your_own_is_a_source_only_once_it_is_published() {
    let cases = [
        (Status::Public, 3, Held::On(OURS.to_string())),
        (
            Status::Draft,
            0,
            Held::Refused("item is a draft, not published".into()),
        ),
        (
            Status::Withdrawn,
            4,
            Held::Refused("item is withdrawn".into()),
        ),
        (
            Status::Scratch,
            0,
            Held::Refused("it is a scratch note, not published".into()),
        ),
        (Status::Public, 0, Held::Refused("unknown item".into())),
    ];
    for (status, version, want) in cases {
        let items = [own(status, version)];
        assert_eq!(
            held_home(&items, &[], Some(OURS), SID),
            want,
            "{status:?} at v{version}"
        );
    }
}

/// --- private items --- The reason the studio gives a private item is its
/// own, not the draft's: `src/transclusion.ts:261` picks
/// `"item is a draft, not published"` only for `status === "draft"` and
/// `PRIVATE_REASON` (`:249`, `"item is private"`) for every other status
/// `servedPublicly` refuses. Burrow could not say it until `Status::Private`
/// existed, so a private post of yours heard the draft's reason.
#[test]
fn a_private_post_of_your_own_is_refused_as_private_not_as_a_draft() {
    let items = [own(Status::Private, 0)];
    assert_eq!(
        held_home(&items, &[], Some(OURS), SID),
        Held::Refused("item is private".into()),
        "the studio's PRIVATE_REASON, not the draft's"
    );
}

/// An id Burrow doesn't hold at all is not a refusal: the reader is told to
/// sync or follow its blyg, which is a different thing from "your own post
/// isn't published".
#[test]
fn an_id_nothing_holds_is_not_held_rather_than_refused() {
    assert_eq!(held_home(&[], &[], Some(OURS), SID), Held::No);
    // A post of someone else's that Burrow has read is a source, on its
    // own blyg (the studio's imported branch of `resolveTarget`).
    let reading =
        [blyg_core::own::row(&own(Status::Public, 2), "https://other.example.com").unwrap()];
    assert_eq!(
        held_home(&[], &reading, Some(OURS), SID),
        Held::On("https://other.example.com/".into())
    );
}
