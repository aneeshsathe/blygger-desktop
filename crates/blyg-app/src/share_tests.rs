//! HIG plan 04 O6 (share payload): `share::items_for` gives the public
//! address and title of a published post, and nothing for anything else,
//! so Share… is dimmed there.

use blyg_core::{Backend, Item, Status};
use proptest::prelude::*;

use crate::fake::{FakeBackend, Timing};
use crate::share::{Selection, ShareItems, items_for};

/// A published post of the sample blyg, with its permalink.
fn published() -> Item {
    let fake = FakeBackend::with_timing(Timing::instant()).without_media_cache();
    fake.items()
        .into_iter()
        .find(|i| i.status == Status::Public && i.permalink.is_some())
        .expect("the sample blyg has a published post")
}

#[test]
fn a_published_post_shares_its_address_and_title() {
    let item = published();
    let got = items_for(Selection::Own(&item)).expect("published: shareable");
    assert_eq!(got.url, item.permalink.clone().unwrap());
    assert_eq!(got.title, item.title());
}

#[test]
fn nothing_unpublished_is_shared() {
    let item = published();
    for status in [
        Status::Draft,
        Status::Scratch,
        Status::Private,
        Status::Withdrawn,
    ] {
        let mut i = item.clone();
        i.status = status;
        assert_eq!(items_for(Selection::Own(&i)), None, "{status:?}");
    }
    // Published, but no address yet (not synced back).
    let mut i = item.clone();
    i.permalink = None;
    assert_eq!(items_for(Selection::Own(&i)), None);
    // An address that isn't a web one.
    i.permalink = Some("javascript:alert(1)".into());
    assert_eq!(items_for(Selection::Own(&i)), None);
}

#[test]
fn a_reading_post_shares_its_page() {
    assert_eq!(
        items_for(Selection::Reading {
            page: Some("https://blyg.example.com/t/01tides/"),
            title: "On  tides\n",
        }),
        Some(ShareItems {
            url: "https://blyg.example.com/t/01tides/".into(),
            title: "On tides".into(),
        })
    );
    assert_eq!(
        items_for(Selection::Reading {
            page: None,
            title: "x"
        }),
        None
    );
    assert_eq!(
        items_for(Selection::Reading {
            page: Some("https://a.example/x y"),
            title: "x"
        }),
        None
    );
}

fn status() -> impl Strategy<Value = Status> {
    prop_oneof![
        Just(Status::Draft),
        Just(Status::Public),
        Just(Status::Withdrawn),
        Just(Status::Scratch),
        Just(Status::Private),
    ]
}

proptest! {
    /// O6: whatever the post's state and address, something is shared only
    /// for a public post with a web address, and it is that address.
    #[test]
    fn only_a_public_web_address_is_shared(
        st in status(),
        link in prop::option::of(prop_oneof![
            Just("https://blyg.example.com/t/a/".to_string()),
            Just("http://blyg.example.com/f/b".to_string()),
            Just("file:///x".to_string()),
            any::<String>(),
        ]),
    ) {
        let mut i = published();
        i.status = st;
        i.permalink = link.clone();
        let got = items_for(Selection::Own(&i));
        let web = link.as_deref().is_some_and(|l| {
            let l = l.trim();
            (l.starts_with("https://") || l.starts_with("http://"))
                && !l.chars().any(|c| c.is_whitespace() || c.is_control())
        });
        prop_assert_eq!(got.is_some(), st == Status::Public && web);
        if let Some(g) = got {
            prop_assert_eq!(g.url, link.unwrap().trim().to_string());
        }
    }
}

/// A reading row's `page` is origin-relative (`reading/vm.rs`, as the
/// studio sends it): Share… makes it absolute against the row's origin.
/// Only an absolute page was tested, so a reading row's Share… never
/// appeared.
#[test]
fn a_reading_posts_relative_page_is_shared_at_its_address() {
    let fake = FakeBackend::with_timing(Timing::instant()).without_media_cache();
    let mut row = fake
        .reading()
        .into_iter()
        .next()
        .expect("the sample has reading posts");
    row.origin = "https://blyg.example.com".into();
    row.page = Some("t/01tides/".into());
    let got = crate::share::reading_items(&row).expect("a relative page is shareable");
    assert_eq!(got.url, "https://blyg.example.com/t/01tides/");
    row.page = Some("/f/01tides".into());
    assert_eq!(
        crate::share::reading_items(&row).map(|i| i.url),
        Some("https://blyg.example.com/f/01tides".into())
    );
    row.page = Some("https://other.example.com/t/x/".into());
    assert_eq!(
        crate::share::reading_items(&row).map(|i| i.url),
        Some("https://other.example.com/t/x/".into())
    );
    row.page = None;
    assert_eq!(crate::share::reading_items(&row), None);
}

/// The share sheet opens at the window's centre, not wherever the pointer
/// happens to be (a menu or the palette chose Share…).
#[test]
fn the_share_sheet_opens_at_the_windows_centre() {
    use gpui_kit::{point, px, size};
    assert_eq!(
        crate::share::anchor(size(px(800.), px(600.))),
        point(px(400.), px(300.))
    );
}
