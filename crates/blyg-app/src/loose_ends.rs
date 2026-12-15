//! --- loose ends --- The muted summary above the Posts list, in words
//! (proposal 10): "2 posts not linked yet · 1 ungenerated TK · 1 draft
//! older than a month". Each part is a one-click `is:orphan` / `has:tk` /
//! `is:stale`, with a tooltip saying what it counts (`Summary::tip`). A
//! post made in the last week isn't counted as not linked yet.
//! It describes your own text, never anyone's attention: no social count.
//! Worked out on a background thread after the list changes.
//!
//! The operators themselves live in `blyg_core::loose`; `Backend::search`
//! reads them. --- quiet --- Quiet writing hides the line and skips the
//! work; the operators still filter.

use crate::a11y::GrowHit as _;
use crate::type_scale::{TextSize, UiText as _, len};
use blyg_core::loose::{Facts, Summary};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::MainView;

#[derive(Default)]
pub(crate) struct LooseEnds {
    pub summary: Summary,
    task: Option<Task<()>>,
}

/// The room a "·" takes between two loose ends, in larger text.
const DOT_W: f32 = 12.;

impl MainView {
    /// Work the summary out again, off this thread.
    pub(crate) fn loose_ends_refresh(&mut self, cx: &mut Context<Self>) {
        if crate::app::quiet::on(cx) {
            self.loose_ends.task = None;
            if !self.loose_ends.summary.parts().is_empty() {
                self.loose_ends.summary = Summary::default();
                cx.notify();
            }
            return;
        }
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move {
            let items = backend.items();
            let facts: Facts = backend.loose_facts();
            Summary::of(&items, &facts)
        });
        self.loose_ends.task = Some(cx.spawn(async move |this, cx| {
            let summary = task.await;
            let _ = this.update(cx, |v, cx| {
                if v.loose_ends.summary != summary {
                    v.loose_ends.summary = summary;
                    cx.notify();
                }
                v.loose_ends.task = None;
            });
        }));
    }

    /// The summary line over the list, when the omnibar is empty and
    /// something is loose.
    pub(crate) fn render_loose_ends(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if crate::app::quiet::on(cx) {
            return None;
        }
        let parts = self.loose_ends.summary.parts();
        if parts.is_empty() || !self.list.trimmed_query().is_empty() {
            return None;
        }
        let p = self.palette.on_side();
        let mut row = div()
            .id("loose-ends")
            .debug_selector(|| "loose-ends".into())
            .flex_none()
            .flex()
            .flex_wrap()
            .gap_x(px(4.))
            // Wrapped rows: their targets grow 2 pt into the gap.
            .gap_y(px(2.))
            .px(px(14.))
            .py(px(6.))
            .ui_text(TextSize::Label)
            .text_color(p.muted)
            .border_b_1()
            .border_color(self.palette.side_line)
            .font_family(self.theme.chrome_font(&self.prefs));
        let large = self.prefs.ui_scale.is_large();
        let mut items = Vec::new();
        for (i, (words, query)) in parts.into_iter().enumerate() {
            let end = crate::a11y::button(
                ElementId::Name(format!("loose.{query}").into()),
                words.clone(),
            )
            .aria_description(Summary::tip(query))
            .debug_selector(move || format!("loose-{query}"))
            // Its words wrap where the list is narrower than they are.
            .max_w_full()
            .cursor_pointer()
            .hit_tall(18.5)
            .hover(|s| s.text_color(p.ink))
            .tooltip(move |_, cx| {
                cx.new(|_| crate::app::reading::Tip(Summary::tip(query).into()))
                    .into()
            })
            .child(words)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.set_query_text(query, window, cx);
                this.omni.update(cx, |s, cx| s.focus(window, cx));
            }));
            if !large {
                row = row.when(i > 0, |d| d.child("·")).child(end);
                continue;
            }
            let dot = format!("loose-dot-{query}");
            items.push(
                div()
                    .flex()
                    .max_w_full()
                    .child(
                        div()
                            .debug_selector(move || dot)
                            .flex_none()
                            .w(len(DOT_W))
                            .flex()
                            .justify_center()
                            .child("·"),
                    )
                    .child(end.min_w_0()),
            );
        }
        if large {
            // Larger text wraps these lines more. Each has its dot before it,
            // and the dots at the start of a line hang out of the row, which
            // clips them: a dot shows only between two on one line.
            row = row.child(
                div()
                    .debug_selector(|| "loose-ends-words".into())
                    .w_full()
                    .overflow_x_hidden()
                    .child(
                        div()
                            .ml(len(-DOT_W))
                            .flex()
                            .flex_wrap()
                            .gap_y(px(2.))
                            .children(items),
                    ),
            );
        }
        Some(row.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use blyg_core::{Backend, ConfigStore, Status};
    use gpui_kit::{Entity, TestAppContext, VisualTestContext};

    use crate::app::MainView;
    use crate::fake::{FakeBackend, Timing};
    use crate::prefs::Prefs;

    fn setup(
        cx: &mut TestAppContext,
    ) -> (Entity<MainView>, Arc<FakeBackend>, &mut VisualTestContext) {
        let config = "blyg-url = https://blyg.example.com\n";
        let prefs = Prefs::from_config(ConfigStore::in_memory(config).config());
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::app::bind_keys(cx);
            crate::settings::init(
                ConfigStore::in_memory(config),
                Arc::new(blyg_core::config::MemoryTokenStore::default()),
                None,
                cx,
            );
        });
        let fake = Arc::new(FakeBackend::with_timing(Timing::instant()).without_media_cache());
        let backend: Arc<dyn Backend> = fake.clone();
        let f2 = fake.clone();
        let (view, cx) = cx.add_window_view(move |window, cx| {
            MainView::new(
                backend,
                Some(f2),
                prefs,
                std::time::Instant::now(),
                window,
                cx,
            )
        });
        cx.run_until_parked();
        (view, fake, cx)
    }

    #[gpui_kit::test]
    fn operators_filter_the_list_and_alone_create_nothing(cx: &mut TestAppContext) {
        let (view, fake, cx) = setup(cx);
        let drafts = fake
            .items()
            .iter()
            .filter(|i| i.status == Status::Draft)
            .count();
        assert!(drafts > 0, "the sample has drafts");
        cx.simulate_input("is:draft");
        cx.run_until_parked();
        view.read_with(cx, |v, _| {
            assert_eq!(v.list.results().len(), drafts);
            assert!(v.list.results().iter().all(|i| i.status == Status::Draft));
        });
        // Nothing matches: ⏎ creates nothing.
        let before = fake.items().len();
        cx.simulate_input(" kind:fragment v:99");
        cx.run_until_parked();
        view.read_with(cx, |v, _| {
            assert!(v.list.results().is_empty());
            assert!(!v.list.wants_create());
            assert_eq!(
                v.list.empty_message().as_deref(),
                Some("Nothing loose here.")
            );
        });
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(fake.items().len(), before);
    }

    #[gpui_kit::test]
    fn the_summary_is_words_and_a_click_filters(cx: &mut TestAppContext) {
        let (view, _fake, cx) = setup(cx);
        view.update(cx, |v, cx| v.loose_ends_refresh(cx));
        cx.run_until_parked();
        let words = view.read_with(cx, |v, _| v.loose_ends.summary.words());
        assert!(!words.is_empty(), "the sample has loose ends");
        assert!(!words.chars().any(|c| c == '%'), "{words}");
        let (_, query) = view.read_with(cx, |v, _| v.loose_ends.summary.parts()[0].clone());
        let sel: &'static str = match query {
            "is:orphan" => "loose-is:orphan",
            "has:tk" => "loose-has:tk",
            _ => "loose-is:stale",
        };
        let at = cx.debug_bounds(sel).expect("the summary is drawn").center();
        cx.simulate_click(at, gpui_kit::Modifiers::none());
        cx.run_until_parked();
        view.read_with(cx, |v, _| assert_eq!(v.list.query(), query));
    }
}
