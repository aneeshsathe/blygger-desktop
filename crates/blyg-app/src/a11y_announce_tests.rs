//! HIG plan 01:A7, announcements: what [`a11y::announce`] says, at which
//! priority, that the same words aren't said twice, and that a
//! field-driven list's count waits for typing to pause. Every test reads a
//! [`Recorder`] installed as the sink; the window tests (`app/
//! announce_tests.rs`) use it too.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{App, TestAppContext};

use crate::a11y::{self, COALESCE, COUNT_PAUSE, FieldList, LiveRegion, Priority, Said, Sink};

/// The sink a test reads: every announcement, in order.
#[derive(Clone, Default)]
pub(crate) struct Recorder(Rc<RefCell<Vec<Said>>>);

impl Sink for Recorder {
    fn say(&mut self, said: &Said) {
        self.0.borrow_mut().push(said.clone());
    }
}

impl Recorder {
    /// Install a recorder as the app's sink, and keep a handle to read it.
    pub(crate) fn install(cx: &mut App) -> Self {
        let r = Recorder::default();
        a11y::set_sink(r.clone(), cx);
        r
    }

    pub(crate) fn said(&self) -> Vec<Said> {
        self.0.borrow().clone()
    }

    pub(crate) fn texts(&self) -> Vec<String> {
        self.0.borrow().iter().map(|s| s.text.clone()).collect()
    }

    pub(crate) fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

pub(crate) fn polite(text: &str) -> Said {
    Said {
        text: text.into(),
        priority: Priority::Polite,
    }
}

pub(crate) fn assertive(text: &str) -> Said {
    Said {
        text: text.into(),
        priority: Priority::Assertive,
    }
}

fn wait(cx: &mut TestAppContext, d: Duration) {
    cx.executor().advance_clock(d);
    cx.run_until_parked();
}

/// What's said is the text, trimmed, at the priority asked for.
#[gpui_kit::test]
fn an_announcement_is_said_at_its_priority(cx: &mut TestAppContext) {
    let r = cx.update(Recorder::install);
    cx.update(|cx| {
        a11y::announce("Published v3", Priority::Polite, cx);
        a11y::announce("  Publish failed: not found ", Priority::Assertive, cx);
    });
    assert_eq!(
        r.said(),
        [
            polite("Published v3"),
            assertive("Publish failed: not found")
        ]
    );
}

/// The same words again soon are dropped (a toast shown twice, a row
/// reached twice); after [`COALESCE`] they're news again.
#[gpui_kit::test]
fn the_same_words_are_said_once_within_the_coalesce_window(cx: &mut TestAppContext) {
    let r = cx.update(Recorder::install);
    cx.update(|cx| {
        a11y::announce("Saved", Priority::Polite, cx);
        a11y::announce("Saved", Priority::Polite, cx);
    });
    assert_eq!(r.said(), [polite("Saved")]);
    wait(cx, COALESCE - Duration::from_millis(1));
    cx.update(|cx| a11y::announce("Saved", Priority::Polite, cx));
    assert_eq!(r.said().len(), 1, "still within the window");
    wait(cx, COALESCE);
    cx.update(|cx| a11y::announce("Saved", Priority::Polite, cx));
    assert_eq!(r.said(), [polite("Saved"), polite("Saved")]);
    // Other words in between aren't held back.
    cx.update(|cx| {
        a11y::announce("Removed", Priority::Polite, cx);
        a11y::announce("Saved", Priority::Polite, cx);
    });
    assert_eq!(r.texts(), ["Saved", "Saved", "Removed", "Saved"]);
}

/// A blank, or a glyph alone, says nothing.
#[gpui_kit::test]
fn nothing_is_said_for_a_blank_or_a_glyph(cx: &mut TestAppContext) {
    let r = cx.update(Recorder::install);
    cx.update(|cx| {
        a11y::announce("", Priority::Polite, cx);
        a11y::announce("   ", Priority::Assertive, cx);
        a11y::announce("×", Priority::Polite, cx);
    });
    assert!(r.said().is_empty(), "{:?}", r.said());
}

/// Typing changes a list's count at every keystroke: only the count it
/// settles on is said, once typing has paused for [`COUNT_PAUSE`], and
/// only when it differs from the count last said.
#[gpui_kit::test]
fn a_lists_count_is_said_once_typing_pauses(cx: &mut TestAppContext) {
    let r = cx.update(Recorder::install);
    let posts = FieldList::POSTS;
    cx.update(|cx| posts.count(40, cx));
    wait(cx, Duration::from_millis(200));
    cx.update(|cx| posts.count(12, cx));
    wait(cx, Duration::from_millis(200));
    cx.update(|cx| posts.count(3, cx));
    wait(cx, COUNT_PAUSE - Duration::from_millis(1));
    assert!(r.said().is_empty(), "said while typing: {:?}", r.said());
    wait(cx, Duration::from_millis(1));
    assert_eq!(r.said(), [polite("3 posts")]);
    // The same count again (another letter that matches as much) is no news.
    cx.update(|cx| posts.count(3, cx));
    wait(cx, COUNT_PAUSE * 2);
    assert_eq!(r.said().len(), 1);
    cx.update(|cx| posts.count(1, cx));
    wait(cx, COUNT_PAUSE);
    cx.update(|cx| posts.count(0, cx));
    wait(cx, COUNT_PAUSE);
    assert_eq!(r.texts(), ["3 posts", "1 post", "No posts"]);
    // Typed away and back before the pause: the count last said stands.
    cx.update(|cx| {
        posts.count(7, cx);
        posts.count(0, cx);
    });
    wait(cx, COUNT_PAUSE * 2);
    assert_eq!(r.said().len(), 3, "{:?}", r.texts());
}

/// ↑/↓ say the row the cursor reached and where it is, politely, at once;
/// a count still waiting is dropped (the row says the count).
#[gpui_kit::test]
fn a_cursor_move_says_the_row_and_drops_a_waiting_count(cx: &mut TestAppContext) {
    let r = cx.update(Recorder::install);
    let palette = FieldList::PALETTE;
    cx.update(|cx| {
        palette.count(5, cx);
        palette.cursor("Publish", 1, 5, cx);
    });
    assert_eq!(r.said(), [polite("Publish, 2 of 5")]);
    wait(cx, COUNT_PAUSE * 2);
    assert_eq!(r.said(), [polite("Publish, 2 of 5")], "no count after it");
    // A row named by nothing reads as untitled.
    cx.update(|cx| palette.cursor("  ", 0, 5, cx));
    assert_eq!(r.texts().last().unwrap(), "Untitled, 1 of 5");
}

/// A list says what it holds as it opens; typing that leaves the count
/// where it was says nothing, and a closed list's waiting count is dropped.
#[gpui_kit::test]
fn an_opened_list_speaks_only_when_typing_changes_its_count(cx: &mut TestAppContext) {
    let r = cx.update(Recorder::install);
    let mentions = FieldList::MENTIONS;
    cx.update(|cx| {
        mentions.opened(12, cx);
        mentions.count(12, cx);
    });
    wait(cx, COUNT_PAUSE * 2);
    assert!(r.said().is_empty(), "{:?}", r.texts());
    cx.update(|cx| mentions.count(1, cx));
    wait(cx, COUNT_PAUSE);
    assert_eq!(r.said(), [polite("1 match")]);
    cx.update(|cx| {
        mentions.count(4, cx);
        mentions.closed(cx);
    });
    wait(cx, COUNT_PAUSE * 2);
    assert_eq!(
        r.said().len(),
        1,
        "closed before the pause: {:?}",
        r.texts()
    );
}

/// The four lists share one helper, each with its own noun and its own
/// pause: one list's typing doesn't cancel another's count.
#[gpui_kit::test]
fn each_list_says_its_own_count(cx: &mut TestAppContext) {
    let r = cx.update(Recorder::install);
    assert_eq!(FieldList::PICKER.count_text(2), "2 matches");
    assert_eq!(FieldList::PALETTE.count_text(1), "1 command");
    cx.update(|cx| {
        FieldList::POSTS.count(9, cx);
        FieldList::PICKER.count(2, cx);
    });
    wait(cx, COUNT_PAUSE);
    let mut texts = r.texts();
    texts.sort();
    assert_eq!(texts, ["2 matches", "9 posts"]);
}

/// An urgent message is never dropped as a repeat: a second failure is
/// news even in the same words.
#[gpui_kit::test]
fn an_urgent_message_is_said_even_as_a_repeat(cx: &mut TestAppContext) {
    let r = cx.update(Recorder::install);
    cx.update(|cx| {
        a11y::announce("Publish failed: offline", Priority::Assertive, cx);
        a11y::announce("Publish failed: offline", Priority::Assertive, cx);
    });
    assert_eq!(
        r.said(),
        [
            assertive("Publish failed: offline"),
            assertive("Publish failed: offline")
        ]
    );
}

/// Off macOS the words go to live nodes, one per message, each numbered,
/// kept until it's expired (two in one frame are both drawn).
#[test]
fn the_live_region_keeps_each_message_until_it_expires() {
    let mut region = LiveRegion::default();
    assert!(region.regions().is_empty());
    region.say(&polite("Saved"));
    region.say(&assertive("Publish failed: offline"));
    assert_eq!(
        region.regions(),
        [
            (0, polite("Saved")),
            (1, assertive("Publish failed: offline"))
        ]
    );
    region.expire(0);
    assert_eq!(
        region.regions(),
        [(1, assertive("Publish failed: offline"))]
    );
    region.say(&polite("Saved"));
    assert_eq!(region.regions()[1].0, 2, "numbers aren't reused");
    assert_eq!(Priority::Polite.live(), gpui_kit::accesskit::Live::Polite);
    assert_eq!(
        Priority::Assertive.live(),
        gpui_kit::accesskit::Live::Assertive
    );
}
