//! The studio 0.78 formatting in the native block model: what the GPUI
//! stream draws for `^sup^`, `~sub~`, `==mark==`, task items and sized
//! images (docs/RENDER.md, "Native blocks").

use super::*;

fn para(b: &Block) -> &[Span] {
    match b {
        Block::Para(s) => s,
        other => panic!("not a paragraph: {other:?}"),
    }
}

#[test]
fn sup_sub_and_mark_are_span_styles() {
    let b = native_blocks("E = mc^2^, H~2~O and ==this== and ~5", Kind::Fragment);
    let s = para(&b[0]);
    let sup = s.iter().find(|s| s.sup).expect("a sup span");
    assert_eq!(sup.text, "2");
    assert!(!sup.sub && !sup.mark);
    let sub = s.iter().find(|s| s.sub).expect("a sub span");
    assert_eq!(sub.text, "2");
    let mark = s.iter().find(|s| s.mark).expect("a mark span");
    assert_eq!(mark.text, "this");
    assert_eq!(b[0].plain(), "E = mc2, H2O and this and ~5");
}

#[test]
fn styles_nest() {
    let b = native_blocks("==*em* in== and **x^2^**", Kind::Fragment);
    let s = para(&b[0]);
    assert!(s.iter().any(|s| s.mark && s.em && s.text == "em"));
    assert!(s.iter().any(|s| s.sup && s.strong && s.text == "2"));
}

#[test]
fn a_task_item_starts_with_its_box() {
    let b = native_blocks(
        "- [ ] open\n- [x] done *now*\n- plain [ ] not a box",
        Kind::Fragment,
    );
    let Block::List { items, .. } = &b[0] else {
        panic!("{b:?}")
    };
    // The box is its own span, the published page's glyph.
    let first = para(&items[0][0]);
    assert_eq!(first[0].task, Some(false));
    assert_eq!(first[0].text, "☐ ");
    assert_eq!(items[0][0].plain(), "☐ open");
    // A tight item's text is one paragraph, styles and all.
    assert_eq!(items[1].len(), 1, "{:?}", items[1]);
    assert_eq!(items[1][0].plain(), "☑ done now");
    assert!(para(&items[1][0]).iter().any(|s| s.em && s.text == "now"));
    assert!(para(&items[2][0]).iter().all(|s| s.task.is_none()));

    // The app hangs the box where the bullet goes.
    let (done, rest) = split_task(&items[1]).expect("a task item");
    assert!(done);
    assert_eq!(rest[0].plain(), "done now");
    assert!(split_task(&items[2]).is_none());
}

#[test]
fn a_loose_task_item_too() {
    let b = native_blocks("- [x] one\n\n  more\n\n- [ ] two", Kind::Fragment);
    let Block::List { items, .. } = &b[0] else {
        panic!("{b:?}")
    };
    let (done, rest) = split_task(&items[0]).expect("a task item");
    assert!(done);
    assert_eq!(rest.len(), 2);
    assert_eq!(rest[0].plain(), "one");
    assert_eq!(split_task(&items[1]).map(|t| t.0), Some(false));
}

#[test]
fn sized_images_keep_their_size() {
    let b = native_blocks(
        "![a](/a.png){width=33%}\n\n![b](/b.png){height=200 width=40}\n\n![c](/c.png){width=33px}",
        Kind::Fragment,
    );
    assert_eq!(
        b[0],
        Block::Image {
            alt: "a".into(),
            src: "/a.png".into(),
            width: Some("33%".into()),
            height: None,
        }
    );
    assert!(matches!(
        &b[1],
        Block::Image { width: Some(w), height: Some(h), .. } if w == "40" && h == "200"
    ));
    // Not the ruled form: no size, and the braces stay as text.
    assert!(matches!(
        &b[2],
        Block::Image {
            width: None,
            height: None,
            ..
        }
    ));
    assert_eq!(b[3].plain(), "{width=33px}");
}

#[test]
fn scripts_as_unicode_where_every_character_has_one() {
    assert_eq!(scripted("2", true).as_deref(), Some("²"));
    assert_eq!(scripted("n+1", true).as_deref(), Some("ⁿ⁺¹"));
    assert_eq!(scripted("10", false).as_deref(), Some("₁₀"));
    assert_eq!(scripted("(x)", false).as_deref(), Some("₍ₓ₎"));
    // One character without a form: none of it is converted.
    assert_eq!(scripted("é", true), None);
    assert_eq!(scripted("2b", false), None);
    assert_eq!(scripted("", true), None);
}
