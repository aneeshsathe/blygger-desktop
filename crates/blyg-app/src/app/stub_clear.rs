//! --- writing additions --- Post › Clear Reply: the studio's "clear stub"
//! (blygger-studio 0.83 `authoring.tsx:2765-2767`, other repo:
//! blygger-studio; the parity audit's WP4). The post stops replying to
//! what it answered (`stub_of` goes, `Backend::clear_stub`); its text, the
//! quote included, stays as it is.
//!
//! Named for Burrow's word: the studio's stub is Burrow's Reply (Post ›
//! Reply makes one; `docs/SPEC.md`: what you read says "reply", never
//! "stub"), and "clear" is the studio's verb. Like the studio's button it
//! asks nothing: the text is untouched, and Reply makes the link again.

use super::*;

gpui_kit::actions!(blygger, [ClearStub]);

impl MainView {
    /// Hook (`menu_actions`): this file's action.
    pub(super) fn stub_clear_actions(
        &self,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        d.on_action(cx.listener(|this, _: &ClearStub, _, cx| this.clear_reply(cx)))
    }

    /// Post › Clear Reply.
    pub(crate) fn clear_reply(&mut self, cx: &mut Context<Self>) {
        let Some(cur) = self.current.as_ref() else {
            return self.show_toast("Open or create a post first", None, cx);
        };
        if cur.stub_of.is_none() {
            return self.show_toast(
                "This post isn't a reply",
                Some("Clear Reply is for a post made with Reply".into()),
                cx,
            );
        }
        let id = cur.local_id.clone();
        let backend = self.backend.clone();
        let id2 = id.clone();
        let task = cx.background_spawn(async move { backend.clear_stub(&id2) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                match r {
                    Ok(()) => {
                        let dirty = v.backend.item(&id).map(|i| i.dirty);
                        if let Some(cur) = v.current.as_mut().filter(|c| c.local_id == id) {
                            cur.stub_of = None;
                            if let Some(d) = dirty {
                                cur.dirty = d;
                            }
                        }
                        v.show_toast(
                            "Reply cleared",
                            Some(
                                "It no longer replies to that post. Its text is unchanged.".into(),
                            ),
                            cx,
                        );
                        v.studio_refresh(true, cx);
                    }
                    Err(e) => v.show_toast(format!("Couldn't clear the reply: {e}"), None, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
