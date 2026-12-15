//! --- in response to --- What a reply in Reading answers (studio 0.79,
//! ROADMAP row 183): a stub (spec §10.6) names the one item it answers and
//! may quote none of it, so a one-line reply read on its own looks like a
//! non sequitur. Its card and its full view lead with "↩ in response to
//! …": the target's heading, or a quoted excerpt, when a copy is held here
//! (another subscription's post, or one of yours), else its id and blyg. A
//! reply that quotes nothing also shows about two lines of the target's
//! opening, drawn as written (`crate::excerpt`); one that quotes its target
//! keeps just the link. The label opens the held copy, or fetches the post
//! from its blyg (a peek, nothing stored).
//!
//! The answer is `Backend::in_response_to` (`blyg_core::in_response_to`,
//! two indexed lookups). Reading stays cheap: only a stub asks, only when
//! its card is drawn (the stream is a virtual list), and once per version
//! until the rows change (`Cache`). `in_response_tests.rs` counts the
//! asks where the backend answers them.
//!
//! Not done here: an unheld target's opening read live from its blyg, as
//! studio does when the card shows (a network read per card).

use crate::a11y::GrowHit as _;
use crate::type_scale::{TextSize, UiText as _};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use blyg_core::ReadingItem;
use blyg_core::in_response_to::{InResponseTo, OWN_SUB};
use blyg_render::Block;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::vm::{self, Key};
use crate::app::MainView;

/// One reply's answer, with its excerpt parsed once.
#[derive(Debug)]
pub struct Shown {
    pub answer: InResponseTo,
    /// The target's opening as written; empty when the reply quotes it,
    /// or no copy is held.
    pub blocks: Vec<Block>,
}

/// One reply's answer, or none (asked, and it answers nothing held).
type Answer = Option<Rc<Shown>>;

/// Answers by (reply, version); cleared when the rows change.
#[derive(Default)]
pub struct Cache(RefCell<HashMap<(Key, u32), Answer>>);

impl Cache {
    pub fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

/// "↩ in response to …": the label (or the id and blyg when no copy is
/// held), then where it is.
pub fn line(a: &InResponseTo) -> Option<String> {
    if let Some(url) = &a.url {
        return Some(format!("↩ in response to {} ↗", vm::host(url)));
    }
    let id = a.id.as_deref()?;
    let label = a
        .label
        .clone()
        .unwrap_or_else(|| format!("{}…", id.chars().take(8).collect::<String>()));
    Some(format!("↩ in response to {label} · {}", source(a)))
}

/// Where the target is: your blyg, or its blyg's host.
fn source(a: &InResponseTo) -> String {
    let own = a.sub.as_ref().is_some_and(|s| s.as_str() == OWN_SUB);
    match a.origin.as_deref() {
        Some(o) if !own => vm::host(o),
        _ => "your blyg".into(),
    }
}

impl MainView {
    /// What `r` answers, asked once per version while its card is drawn.
    fn in_response_of(&self, r: &ReadingItem) -> Option<Rc<Shown>> {
        r.stub_of.as_ref()?;
        let key = (vm::key(r), r.version);
        let cache = &self.reading.stream.irt;
        if let Some(hit) = cache.0.borrow().get(&key) {
            return hit.clone();
        }
        let shown = self
            .backend
            .in_response_to(&r.subscription_id, &r.remote_id)
            .map(|answer| {
                let blocks = match (&answer.excerpt_md, &answer.excerpt) {
                    _ if answer.quoted => Vec::new(),
                    (Some(md), _) if !md.trim().is_empty() => {
                        crate::excerpt::blocks(md, "", blyg_core::Kind::Fragment)
                    }
                    (_, Some(plain)) if !plain.trim().is_empty() => {
                        vec![Block::Para(vec![blyg_render::Span {
                            text: plain.clone(),
                            ..Default::default()
                        }])]
                    }
                    _ => Vec::new(),
                };
                Rc::new(Shown { answer, blocks })
            });
        cache.0.borrow_mut().insert(key, shown.clone());
        shown
    }

    /// Tests: the line a reply leads with, as the card shows it.
    #[cfg(test)]
    pub(crate) fn in_response_line(&self, r: &ReadingItem) -> Option<String> {
        self.in_response_of(r).and_then(|s| line(&s.answer))
    }

    /// Whether `r`'s card leads with "in response to" (its "↳ reply to"
    /// lineage line then says it no more).
    pub(crate) fn has_in_response(&self, r: &ReadingItem) -> bool {
        self.in_response_of(r)
            .is_some_and(|s| line(&s.answer).is_some())
    }

    /// The card's (or, `full`, the full view's) "↩ in response to …" and,
    /// when the reply quotes nothing, the target's opening.
    pub(crate) fn render_in_response(
        &self,
        r: &ReadingItem,
        full: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let shown = self.in_response_of(r)?;
        let text = line(&shown.answer)?;
        let p = self.palette.on_page();
        let rid = r.remote_id.to_string();
        let a = &shown.answer;
        let open: Option<(String, String, Option<u32>)> = a.id.clone().map(|id| {
            (
                a.origin.clone().unwrap_or_else(|| r.origin.clone()),
                id,
                a.version,
            )
        });
        let url = a.url.clone();
        let sel = if full {
            format!("irt-full-{rid}")
        } else {
            format!("irt-{rid}")
        };
        let ex_sel = format!("irt-excerpt-{rid}");
        let look = crate::excerpt::look(p, 12.5, 2.0, p.muted);
        let excerpt = crate::excerpt::view_if(&shown.blocks, &look).map(|d| {
            d.debug_selector(move || ex_sel.clone())
                .pl(px(8.))
                .border_l_2()
                .border_color(p.quote_rule)
        });
        let link_sel = sel.clone();
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    // --- a11y --- a link to what it answers.
                    crate::a11y::link(
                        SharedString::from(format!("reading.{}", link_sel.clone())),
                        crate::a11y::spoken(text.clone()),
                    )
                    .aria_description("Open what this answers")
                    .debug_selector(move || link_sel.clone())
                    .font_family(self.chrome())
                    .ui_text(TextSize::Label)
                    .text_color(p.muted)
                    .cursor_pointer()
                    .hit_tall(18.5)
                    .hover(|s| s.text_color(p.accent_text()))
                    .tooltip(|_, cx| {
                        cx.new(|_| super::Tip("Open what this answers".into()))
                            .into()
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        if let Some(u) = &url {
                            cx.open_url(u);
                        } else if let Some((o, id, v)) = open.clone() {
                            this.open_original(o, id, v, window, cx);
                        }
                    }))
                    .child(text),
                )
                .children(excerpt)
                .when(full, |d| d.mb(px(10.)))
                .into_any_element(),
        )
    }
}
