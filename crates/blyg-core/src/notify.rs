//! --- notifications --- What Burrow tells the system's notifications
//! (HIG plan 04:T5): one pure step, [`decide`], from an [`Event`] to the
//! [`Effect`]s the app's one sink applies (`blyg-app/src/notify_sink.rs`).
//!
//! The laws (HIG `notifications` › Best practices, `managing-notifications`;
//! the HIG plan's Decisions, 2026-12-13), held by `tests/it/hig_notifications.rs`
//! over any history of events:
//!
//! - **opt-in:** nothing is posted until the user turns notifications on in
//!   Settings (which is where the system asks for permission, not at launch);
//! - **timely only:** a post comes only in the step a response to one of
//!   your *published* posts arrives, so a draft's or a private item's title
//!   never leaves the app; and when an edition of the agentic feed you asked
//!   for is ready;
//! - **never in front:** nothing is posted while Burrow is the active app
//!   (GPUI presents whatever it is handed, even in front);
//! - **one live per item:** each post's notification has one tag, so a
//!   second response replaces the first rather than stacking;
//! - **the badge** counts the posts notified about and not yet read.
//!
//! Why this is in blyg-core: it is the part with no platform in it, and
//! the oracle drives it as is (`blyg_core::notify::decide`).

use std::collections::BTreeSet;

/// What a response is to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Of {
    /// A published post of yours: the one thing a response notifies about.
    Published,
    Draft,
    Private,
}

/// Something that happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A response to `item` (its remote id) arrived. `title` is the post's,
    /// `who` the responder's; neither is shown unless `of` is
    /// [`Of::Published`].
    Response {
        item: String,
        of: Of,
        title: String,
        who: String,
    },
    /// The user read `item`'s responses in Burrow.
    Read(String),
    /// Burrow became the active app (`true`) or went behind.
    Active(bool),
    /// The Settings toggle: notifications on or off.
    OptIn(bool),
    /// An edition of the agentic feed, asked for and slow to come, is
    /// ready. `title` is the feed's name.
    EditionReady { title: String },
}

/// What a click on a notification opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Your post, by its remote id.
    Item(String),
    /// The reading screen (an edition).
    Reading,
}

/// What the sink does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Post, or replace under the same tag, a notification.
    Post {
        tag: String,
        target: Target,
        title: String,
        body: String,
    },
    /// Take the notification with this tag away.
    Dismiss { tag: String },
    /// Set the Dock badge (0 clears it).
    Badge(u32),
}

/// The policy's memory. Burrow starts in front, opted out, badge clear.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    active: bool,
    opted_in: bool,
    /// Posts notified about and not read since.
    unseen: BTreeSet<String>,
}

impl Default for State {
    fn default() -> Self {
        State {
            active: true,
            opted_in: false,
            unseen: BTreeSet::new(),
        }
    }
}

impl State {
    pub fn new() -> Self {
        Self::default()
    }

    /// The posts notified about and not yet read.
    pub fn unseen(&self) -> impl Iterator<Item = &str> {
        self.unseen.iter().map(String::as_str)
    }

    pub fn opted_in(&self) -> bool {
        self.opted_in
    }

    pub fn active(&self) -> bool {
        self.active
    }
}

/// The tag of `item`'s notification: one per post.
pub fn tag_for_item(item: &str) -> String {
    format!("{ITEM_TAG}{item}")
}

const ITEM_TAG: &str = "response:";
/// The edition's notification: one at a time.
pub const EDITION_TAG: &str = "edition";

/// What a notification's tag opens (a click on it), or `None` for a tag
/// Burrow didn't post.
pub fn target_of(tag: &str) -> Option<Target> {
    if tag == EDITION_TAG {
        return Some(Target::Reading);
    }
    let item = tag.strip_prefix(ITEM_TAG)?;
    (!item.is_empty()).then(|| Target::Item(item.to_string()))
}

/// One step: `e` happened; what to post, take away or badge.
pub fn decide(state: &mut State, e: &Event) -> Vec<Effect> {
    match e {
        Event::Active(a) => {
            state.active = *a;
            vec![]
        }
        Event::OptIn(o) => {
            state.opted_in = *o;
            vec![]
        }
        Event::Response {
            item,
            of,
            title,
            who,
        } => {
            if state.active || !state.opted_in || *of != Of::Published {
                return vec![];
            }
            state.unseen.insert(item.clone());
            vec![
                Effect::Post {
                    tag: tag_for_item(item),
                    target: Target::Item(item.clone()),
                    title: response_title(title),
                    body: response_body(who),
                },
                badge(state),
            ]
        }
        Event::Read(item) => {
            if !state.unseen.remove(item) {
                return vec![];
            }
            vec![
                Effect::Dismiss {
                    tag: tag_for_item(item),
                },
                badge(state),
            ]
        }
        Event::EditionReady { title } => {
            if state.active || !state.opted_in {
                return vec![];
            }
            vec![Effect::Post {
                tag: EDITION_TAG.to_string(),
                target: Target::Reading,
                title: format!("{} is ready", one_line(title, "Your agentic feed")),
                body: "A new edition to read".to_string(),
            }]
        }
    }
}

fn badge(state: &State) -> Effect {
    Effect::Badge(u32::try_from(state.unseen.len()).unwrap_or(u32::MAX))
}

/// The headline: which post was answered.
fn response_title(title: &str) -> String {
    format!("New response to “{}”", one_line(title, "your post"))
}

fn response_body(who: &str) -> String {
    format!("{} responded", one_line(who, "Someone"))
}

/// `s` on one line and not too long for a banner, or `empty` for nothing.
fn one_line(s: &str, empty: &str) -> String {
    let s: String = s
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    if s.is_empty() {
        return empty.to_string();
    }
    const MAX: usize = 80;
    if s.chars().count() <= MAX {
        s
    } else {
        let cut: String = s.chars().take(MAX - 1).collect();
        format!("{}…", cut.trim_end())
    }
}

#[cfg(test)]
#[path = "notify_tests.rs"]
mod tests;
