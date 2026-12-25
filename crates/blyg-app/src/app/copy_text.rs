//! --- writing additions --- Post › Copy + Link and Post › Copy [[id]]
//! (blygger-studio 0.83; the parity audit's WP4).
//!
//! - **Copy + Link** (`authoring.tsx:2602-2604`, other repo:
//!   blygger-studio): your published post's words as plain text, a blank
//!   line, its permalink (`blyg_render::share_text`), "for pasting into
//!   another app". The published words: a post with unpublished changes
//!   copies its published version, read from the blyg. A `[[id]]` of yours
//!   reads as that post's title, as the studio resolves only its own.
//! - **Copy [[id]]** (`reading.tsx:674`): the `[[id | label]]` that links to
//!   the post in front, the label the text such a link shows anyway
//!   (`linkLabel`, from the published words: unpublished changes aren't
//!   what the link shows), for your published post or a post you're
//!   reading. Copy + Link on a post you're reading says it is for yours. A
//!   plain feed's entry has no id (the studio's l0), and a withdrawn post
//!   links only while its pin is held, as the studio's `canLink` says.
//!   Burrow's own rule on top: your private post isn't offered, since a
//!   public post naming it is refused at publish.

use super::*;
use crate::app::reading::vm::Key;

gpui_kit::actions!(blygger, [CopyTextAndLink, CopyIdLink]);

/// Why there is nothing to copy.
const NOT_PUBLISHED: &str = "Open a published post first";

/// Why Copy + Link copies nothing from someone else's post.
const ONLY_YOURS: &str = "Copy + Link is for your own published posts";

/// Where Copy + Link's words come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Words {
    /// The working copy is the published text.
    Here(String),
    /// It has unpublished changes: this published version's words.
    Version(u32),
}

/// The words Copy + Link copies for `item` (the studio's `published?.contentMd
/// ?? contentMd`).
pub(crate) fn words_of(item: &Item) -> Words {
    if item.dirty {
        Words::Version(item.version)
    } else {
        Words::Here(item.content_md.clone())
    }
}

/// `[[id | label]]` for your post, when it can be linked: published and
/// public. The label is the published text's (`own_link_markup_of`): one
/// with unpublished changes is labelled by [`copy_id_link`] once its
/// published words have been read.
///
/// [`copy_id_link`]: MainView::copy_id_link
pub(crate) fn own_link_markup(item: &Item) -> Option<String> {
    own_link_markup_of(item, &item.content_md)
}

/// [`own_link_markup`] labelled from `published_md`, the words the link
/// will show.
pub(crate) fn own_link_markup_of(item: &Item, published_md: &str) -> Option<String> {
    if item.status != blyg_core::Status::Public {
        return None;
    }
    let sid = item.server_id.as_ref()?;
    let label = blyg_core::pick::link_label_md(published_md, item.kind);
    Some(blyg_core::grammar::link_source(&sid.0, Some(&label)))
}

/// `[[id | label]]` for a post you're reading, when it can be linked: not
/// a plain feed's entry (`l0`), and not withdrawn unless its pin is held.
pub(crate) fn reading_link_markup(row: &blyg_core::ReadingItem, l0: bool) -> Option<String> {
    if l0 || (row.state == "tombstone" && row.pinned_version_retained.is_none()) {
        return None;
    }
    let html = if row.content_html.trim().is_empty() {
        blyg_render::render_markdown(&row.content_md)
    } else {
        row.content_html.clone()
    };
    let label = blyg_core::pick::link_label(&html, row.kind);
    Some(blyg_core::grammar::link_source(
        &row.remote_id,
        Some(&label),
    ))
}

/// What your published posts say, for the `[[id]]`s in the copied text:
/// a link reads as the post's title, a quote as its words (the studio's
/// `ownText`; other blygs' posts are unknown, so a link shows the id).
fn resolver(own: Vec<Item>) -> impl Fn(&str, blyg_render::share_text::Form) -> Option<String> {
    move |id: &str, form: blyg_render::share_text::Form| {
        let it = own.iter().find(|i| {
            i.status == blyg_core::Status::Public
                && i.server_id
                    .as_ref()
                    .is_some_and(|s| s.0.eq_ignore_ascii_case(id))
        })?;
        Some(match form {
            blyg_render::share_text::Form::Link => it.title(),
            blyg_render::share_text::Form::Quote => {
                blyg_render::share_text::plain_text(&it.content_md, &|_, _| None)
            }
        })
    }
}

impl MainView {
    /// Hook (`menu_actions`): this file's actions.
    pub(super) fn copy_text_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        d.on_action(cx.listener(|this, _: &CopyTextAndLink, _, cx| this.copy_text_and_link(cx)))
            .on_action(cx.listener(|this, _: &CopyIdLink, _, cx| this.copy_id_link(cx)))
    }

    /// The reading post in front, when the Reading screen shows.
    fn reading_row_in_front(&self) -> Option<&blyg_core::ReadingItem> {
        if self.reading.view != reading::View::Reading {
            return None;
        }
        let key: Key = self.reading_post_in_front()?;
        self.reading
            .rows
            .iter()
            .find(|r| reading::vm::key(r) == key)
    }

    /// Your post in front: the open one, or on the Reading screen, yours
    /// when it's in front there.
    fn own_post_in_front(&self) -> Option<Item> {
        if self.reading.view == reading::View::Reading {
            let row = self.reading_row_in_front()?;
            if !reading::own::is_own_row(row) {
                return None;
            }
            return self.backend.items().into_iter().find(|i| {
                i.server_id
                    .as_ref()
                    .is_some_and(|s| s.0.eq_ignore_ascii_case(&row.remote_id))
            });
        }
        self.current.clone()
    }

    /// Post › Copy + Link.
    pub(crate) fn copy_text_and_link(&mut self, cx: &mut Context<Self>) {
        let Some((item, url)) = self
            .own_post_in_front()
            .filter(|i| i.status == blyg_core::Status::Public)
            .and_then(|i| {
                let url = crate::app::upkeep::link_of(i.permalink.as_deref())?;
                Some((i, url))
            })
        else {
            // Someone else's post in front: the command is for yours.
            let why = if self.reading_row_in_front().is_some() {
                ONLY_YOURS
            } else {
                NOT_PUBLISHED
            };
            return self.show_toast("Nothing to copy", Some(why.into()), cx);
        };
        let own = self.backend.items();
        match words_of(&item) {
            Words::Here(md) => self.copy_shared(&md, &url, own, cx),
            Words::Version(v) => {
                let backend = self.backend.clone();
                let id = item.local_id.clone();
                let task = cx.background_spawn(async move { backend.version_text(&id, v) });
                cx.spawn(async move |this, cx| {
                    let r = task.await;
                    let _ = this.update(cx, |v, cx| match r {
                        Ok(md) => v.copy_shared(&md, &url, own, cx),
                        Err(e) => v.show_toast(
                            "Couldn't copy the post",
                            Some(format!("Its published words didn't arrive: {e}").into()),
                            cx,
                        ),
                    });
                })
                .detach();
            }
        }
    }

    fn copy_shared(&mut self, md: &str, url: &str, own: Vec<Item>, cx: &mut Context<Self>) {
        let text = blyg_render::share_text::plain_text(md, &resolver(own));
        let copied = blyg_render::share_text::text_with_link(&text, url);
        cx.write_to_clipboard(ClipboardItem::new_string(copied));
        self.show_toast("Copied text + link", Some(url.to_string().into()), cx);
    }

    /// Post › Copy [[id]]. Your post with unpublished changes is labelled
    /// by its published words, read from the blyg, as Copy + Link reads them.
    pub(crate) fn copy_id_link(&mut self, cx: &mut Context<Self>) {
        let own = if self.reading.view == reading::View::Reading {
            match self.reading_row_in_front() {
                Some(row) if reading::own::is_own_row(row) => self.own_post_in_front(),
                Some(row) => {
                    let l0 = reading::feed_vm::is_l0(row, &self.reading.subs);
                    let markup = reading_link_markup(row, l0);
                    return self.copied_id_link(markup, cx);
                }
                None => None,
            }
        } else {
            self.current.clone()
        };
        let Some(item) = own.filter(|i| own_link_markup(i).is_some()) else {
            return self.copied_id_link(None, cx);
        };
        match words_of(&item) {
            Words::Here(md) => self.copied_id_link(own_link_markup_of(&item, &md), cx),
            Words::Version(v) => {
                let backend = self.backend.clone();
                let id = item.local_id.clone();
                let task = cx.background_spawn(async move { backend.version_text(&id, v) });
                cx.spawn(async move |this, cx| {
                    let r = task.await;
                    let _ = this.update(cx, |v, cx| match r {
                        Ok(md) => v.copied_id_link(own_link_markup_of(&item, &md), cx),
                        Err(e) => v.show_toast(
                            "Couldn't copy the link",
                            Some(format!("Its published words didn't arrive: {e}").into()),
                            cx,
                        ),
                    });
                })
                .detach();
            }
        }
    }

    /// Copy [[id]]'s end: the link on the clipboard, or why there's none.
    fn copied_id_link(&mut self, markup: Option<String>, cx: &mut Context<Self>) {
        match markup {
            Some(m) => {
                cx.write_to_clipboard(ClipboardItem::new_string(m.clone()));
                self.show_toast("Copied [[id]]", Some(m.into()), cx);
            }
            None => self.show_toast(
                "Nothing to copy",
                Some("Open a published post, yours or one you're reading".into()),
                cx,
            ),
        }
    }
}
