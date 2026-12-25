//! --- quote refresh --- Studio 0.79's housekeeping, in Burrow:
//!
//! - **Settings › HOUSEKEEPING**: how often quote refresh runs and how many
//!   threads a run may re-bake (`Settings.quoteRefresh`,
//!   `quoteRefreshLimit`), saved on the blyg one key at a time; hidden on a
//!   blyg that doesn't run it.
//! - In **Blyg › Stale Refs…** (`stale.rs`): the quote refresh part (the
//!   schedule, Run now, the last 30 runs) and the editorial queue (the
//!   flags a run left, each with its word diff; the standard actions on
//!   blocked threads: replace with a notice, mark for editing, withdraw),
//!   each shown only where the blyg lists its operations.
//!
//! Nothing here polls: the runs and the queue are read when the sheet
//! opens and after each action (studio reads them on open and on focus).

use crate::a11y::GrowHit as _;
use crate::theme_ext::Round as _;
use crate::type_scale::TextSize;
use std::collections::{BTreeSet, HashMap};

use blyg_core::ServerId;
use blyg_core::editorial::{EditorialAction, EditorialEntry};
use blyg_core::quote_refresh::{LIMITS, QuoteRefreshSettings, RefreshRun, Schedule};

use super::stale::{Confirm, StaleSheet};
use super::*;
use crate::app::reading::Load;

/// Studio's *How often* choices with their hints (Settings → Housekeeping).
pub const SCHEDULES: [(Schedule, &str); 5] = [
    (Schedule::Manual, "stale quotes wait on Stale Refs"),
    (Schedule::Hourly, "on the hour, in your timezone"),
    (Schedule::Every6Hours, "at 01:00, 07:00, 13:00 and 19:00"),
    (Schedule::Daily, "in your timezone"),
    (Schedule::Weekly, "in your timezone"),
];

/// Under the row (studio's).
pub const SETTINGS_NOTE: &str = "When a post you quoted gets a new version, quote refresh \
     republishes your thread with the new words, as an ordinary version with a generated \
     note, and flags each change in Blyg › Stale Refs… for a second look. A thread with \
     unpublished edits, or whose source was withdrawn, is left for you.";

/// Under the per-run limit (studio's).
pub const LIMIT_NOTE: &str = "About 0.3 quotes a day go stale on a blyg of 330 threads; 25 \
     re-bakes a day keeps up with that and clears a backlog of a few hundred within two weeks.";

/// The sheet's quote refresh and editorial parts. `None`: not offered.
#[derive(Default)]
pub(crate) struct Panel {
    /// The last 30 runs, newest first.
    pub runs: Option<Fetch<Vec<RefreshRun>>>,
    /// The open entries, newest first.
    pub queue: Option<Fetch<Vec<EditorialEntry>>>,
    /// Blocked threads picked for a bulk action (server ids).
    pub picked: BTreeSet<String>,
    /// What the last action did to each thread, by server id.
    pub acted: HashMap<String, String>,
    /// A run or an action is under way.
    pub busy: bool,
    /// The whole run list is open (else the last run's line).
    pub runs_open: bool,
}

impl MainView {
    fn refs_sheet(&mut self) -> Option<&mut StaleSheet> {
        self.sheet.get_mut::<StaleSheet>()
    }

    /// Read the runs and the queue, where the blyg offers them.
    pub(crate) fn refs_load(&mut self, cx: &mut Context<Self>) {
        let runs = self.backend.quote_refresh_served();
        let queue = self.backend.editorial_served();
        let Some(s) = self.refs_sheet() else { return };
        if runs && s.hk.runs.is_none() {
            s.hk.runs = Some(Fetch::Loading);
        }
        if queue && s.hk.queue.is_none() {
            s.hk.queue = Some(Fetch::Loading);
        }
        if !runs && !queue {
            return;
        }
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move {
            let r = runs.then(|| backend.refresh_runs());
            let q = queue.then(|| backend.editorial_queue());
            (r, q)
        });
        cx.spawn(async move |this, cx| {
            let (r, q) = task.await;
            let _ = this.update(cx, |v, cx| {
                let Some(s) = v.refs_sheet() else { return };
                // `Ok(None)`: not offered after all; a failure keeps what
                // was shown.
                match r {
                    Some(Ok(Some(l))) => s.hk.runs = Some(Fetch::Ready(l)),
                    Some(Ok(None)) => s.hk.runs = None,
                    Some(Err(e)) if s.hk.runs.as_ref().and_then(Fetch::ready).is_none() => {
                        s.hk.runs = Some(Fetch::Failed(e.to_string()))
                    }
                    _ => {}
                }
                match q {
                    Some(Ok(Some(l))) => s.hk.queue = Some(Fetch::Ready(l)),
                    Some(Ok(None)) => s.hk.queue = None,
                    Some(Err(e)) if s.hk.queue.as_ref().and_then(Fetch::ready).is_none() => {
                        s.hk.queue = Some(Fetch::Failed(e.to_string()))
                    }
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Run now: one run, as the schedule would.
    pub(crate) fn refs_run_now(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.refs_sheet() else { return };
        if s.hk.busy {
            return;
        }
        s.hk.busy = true;
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move {
            backend.run_quote_refresh(&blyg_core::quote_refresh::RunScope::Scheduled)
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                if let Some(s) = v.refs_sheet() {
                    s.hk.busy = false;
                }
                match r {
                    Ok(run) => v.show_toast(refs::run_now_words(&run), None, cx),
                    Err(e) => {
                        v.show_toast("Couldn't run quote refresh", Some(e.to_string().into()), cx)
                    }
                }
                v.refs_after_change(cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// After a run or an action: the list, the runs and the queue again.
    pub(crate) fn refs_after_change(&mut self, cx: &mut Context<Self>) {
        self.refs_load(cx);
        self.reload_stale_sheet(cx);
        cx.notify();
    }

    /// "Fine": dismiss a flag.
    pub(crate) fn refs_dismiss(&mut self, id: String, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        let id2 = id.clone();
        let task = cx.background_spawn(async move { backend.dismiss_editorial_entry(&id2) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                if let Err(e) = r {
                    v.show_toast("Couldn't dismiss it", Some(e.to_string().into()), cx);
                } else if let Some(Fetch::Ready(q)) =
                    v.refs_sheet().and_then(|s| s.hk.queue.as_mut())
                {
                    q.retain(|e| e.id != id);
                }
                v.refs_load(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// A blocked thread picked for a bulk action, or let go.
    pub(crate) fn refs_toggle_pick(&mut self, sid: String, cx: &mut Context<Self>) {
        let Some(s) = self.refs_sheet() else { return };
        if !s.hk.picked.remove(&sid) {
            s.hk.picked.insert(sid);
        }
        cx.notify();
    }

    /// A standard action on blocked threads: a notice and a withdrawal ask
    /// first (the sheet's question), a mark goes at once.
    pub(crate) fn refs_act(
        &mut self,
        action: EditorialAction,
        threads: Vec<ServerId>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !action.takes(threads.len()) {
            return self.show_toast("Withdraw one thread at a time", None, cx);
        }
        let Some(s) = self.refs_sheet() else { return };
        match action {
            EditorialAction::Notice => s.confirm = Some(Confirm::Notice(threads)),
            EditorialAction::Withdraw => {
                s.confirm = threads.into_iter().next().map(Confirm::Withdraw)
            }
            EditorialAction::Mark => return self.refs_do_act(action, threads, cx),
        }
        cx.notify();
    }

    /// Send the action: one result per thread, said beside each.
    pub(crate) fn refs_do_act(
        &mut self,
        action: EditorialAction,
        threads: Vec<ServerId>,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.refs_sheet() else { return };
        if s.hk.busy {
            return;
        }
        s.hk.busy = true;
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move { backend.editorial_action(action, &threads) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                let Some(s) = v.refs_sheet() else { return };
                s.hk.busy = false;
                match r {
                    Ok(results) => {
                        s.hk.picked.clear();
                        let failed = results.iter().filter(|r| r.outcome.is_err()).count();
                        for r in &results {
                            s.hk.acted
                                .insert(r.thread.0.clone(), refs::action_words(action, &r.outcome));
                        }
                        let n = results.len();
                        let what = action.label();
                        let toast = if failed == 0 {
                            format!("Done: {what}, {n} thread{}", if n == 1 { "" } else { "s" })
                        } else {
                            format!("{} of {n} done: {what}", n - failed)
                        };
                        v.show_toast(toast, None, cx);
                    }
                    Err(e) => {
                        v.show_toast(
                            format!("Couldn't {}", action.label()),
                            Some(e.to_string().into()),
                            cx,
                        );
                    }
                }
                v.refs_after_change(cx);
            });
        })
        .detach();
        cx.notify();
    }

    // ------------------------------------------------------------ Settings

    /// Read the blyg's two settings (Settings opening asks, and the sheet).
    pub(crate) fn housekeeping_refresh(&mut self, cx: &mut Context<Self>) {
        if !self.backend.quote_refresh_served() {
            self.upkeep.housekeeping = Load::Unavailable;
            return;
        }
        if matches!(self.upkeep.housekeeping, Load::Loading) {
            return;
        }
        if !matches!(self.upkeep.housekeeping, Load::Ready(_)) {
            self.upkeep.housekeeping = Load::Loading;
        }
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move { backend.quote_refresh_settings() });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                v.upkeep.housekeeping = match r {
                    Ok(Some(s)) => Load::Ready(s),
                    Ok(None) => Load::Unavailable,
                    Err(e) => match std::mem::take(&mut v.upkeep.housekeeping) {
                        Load::Ready(s) => Load::Ready(s),
                        _ => Load::Failed(e.to_string()),
                    },
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// *How often*: saves `quoteRefresh` only.
    pub(crate) fn housekeeping_choose_schedule(&mut self, s: Schedule, cx: &mut Context<Self>) {
        self.housekeeping_save(
            QuoteRefreshSettings {
                schedule: Some(s),
                limit: None,
            },
            cx,
        );
    }

    /// *Re-bakes per run*: saves `quoteRefreshLimit` only.
    pub(crate) fn housekeeping_choose_limit(&mut self, n: u32, cx: &mut Context<Self>) {
        self.housekeeping_save(
            QuoteRefreshSettings {
                schedule: None,
                limit: Some(n),
            },
            cx,
        );
    }

    /// A partial write: the keys that are `Some`; shown at once, and the
    /// blyg's answer kept.
    fn housekeeping_save(&mut self, patch: QuoteRefreshSettings, cx: &mut Context<Self>) {
        let Load::Ready(cur) = &mut self.upkeep.housekeeping else {
            return;
        };
        if patch.schedule.is_some_and(|s| cur.schedule == Some(s))
            || patch.limit.is_some_and(|n| cur.limit == Some(n))
        {
            return;
        }
        if let Some(s) = patch.schedule {
            cur.schedule = Some(s);
        }
        if let Some(n) = patch.limit {
            cur.limit = Some(n);
        }
        cx.notify();
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move { backend.save_quote_refresh_settings(&patch) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                match r {
                    Ok(s) => v.upkeep.housekeeping = Load::Ready(s),
                    Err(e) => {
                        v.show_toast(
                            "Couldn't save the housekeeping setting",
                            Some(e.to_string().into()),
                            cx,
                        );
                        v.housekeeping_refresh(cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Settings › HOUSEKEEPING: `None` (no row) when the blyg doesn't run
    /// quote refresh.
    pub(crate) fn render_housekeeping_settings(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        use crate::app::settings_page::{note, radios};
        let p = self.palette;
        let theme = &*self.theme;
        let chip = |id: String, label: String, on: bool| {
            let sel = id.clone();
            // --- a11y --- each row is one choice: a radio in its group.
            crate::a11y::radio(
                SharedString::from(id.replacen('-', ".", 1)),
                label.clone(),
                on,
            )
            .debug_selector(move || sel.clone())
            .px(px(10.))
            .py(px(3.))
            .map(|d| crate::theme_ext::chip(d, theme, on))
            .cursor_pointer()
            .hover(|s| s.border_color(p.accent).bg(p.hover()))
            .child(label)
        };
        let muted = |s: String| {
            div()
                .pt(px(4.))
                .ui_text(TextSize::Label)
                .text_color(p.muted)
                .child(s)
                .into_any_element()
        };
        Some(match &self.upkeep.housekeeping {
            Load::Unavailable | Load::Idle => return None,
            Load::Loading => muted("Reading your blyg's settings…".into()),
            Load::Failed(e) => muted(format!(
                "Couldn't read your blyg's housekeeping settings: {e}"
            )),
            Load::Ready(cur) => {
                let how = radios("settings.qr-schedule", "How often quote refresh runs")
                    .child(
                        div()
                            .ui_text(TextSize::Small)
                            .text_color(p.muted)
                            .child("How often"),
                    )
                    .children(SCHEDULES.iter().map(|&(s, hint)| {
                        chip(
                            format!("qr-schedule-{}", s.as_str()),
                            s.label().to_string(),
                            cur.schedule == Some(s),
                        )
                        .tooltip(move |_, cx| cx.new(|_| reading::Tip(hint.into())).into())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.housekeeping_choose_schedule(s, cx)
                        }))
                    }));
                let per_run =
                    radios("settings.qr-limit", "Re-bakes per run")
                        .child(
                            div()
                                .ui_text(TextSize::Small)
                                .text_color(p.muted)
                                .child("Re-bakes per run"),
                        )
                        .children(LIMITS.iter().map(|&n| {
                            chip(
                                format!("qr-limit-{n}"),
                                format!("{n} threads"),
                                cur.limit == Some(n),
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| this.housekeeping_choose_limit(n, cx),
                            ))
                        }));
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(how)
                    .child(per_run)
                    .child(note(&p, SETTINGS_NOTE))
                    .child(note(&p, LIMIT_NOTE))
                    .into_any_element()
            }
        })
    }

    /// Scenes: Settings scrolled so HOUSEKEEPING shows (the end of the
    /// page, then back up past the rows below it).
    pub(crate) fn housekeeping_scroll_into_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::app::settings_page::SettingsSheet;
        if let Some(SettingsSheet { scroll, .. }) = self.settings.as_ref() {
            scroll.scroll_to_bottom();
        }
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(300))
                .await;
            let _ = cx.update(|window, cx| window.draw(cx).clear(cx));
            let _ = this.update(cx, |v, cx| {
                if let Some(SettingsSheet { scroll, .. }) = v.settings.as_ref() {
                    let o = scroll.offset();
                    scroll.set_offset(point(o.x, (o.y + px(220.)).min(px(0.))));
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ------------------------------------------------------------ the sheet

    /// The quote refresh part: the schedule, Refresh All, Run now, and the
    /// runs (the last one's line, or all 30 when opened).
    pub(crate) fn render_refs_quote_refresh(
        &self,
        s: &StaleSheet,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let runs = s.hk.runs.as_ref()?;
        let p = self.palette;
        let schedule = self
            .upkeep
            .housekeeping
            .ready()
            .map(refs::schedule_line)
            .unwrap_or_else(|| "Reading the schedule…".into());
        let any = s
            .list
            .ready()
            .is_some_and(|l| l.iter().any(|r| r.report.blocking == 0));
        let mut el = div()
            .id("refs-quote-refresh")
            .debug_selector(|| "refs-quote-refresh".into())
            .mt(px(10.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(heading(p, "Quote refresh"))
            .child(
                div()
                    .ui_text(TextSize::Label)
                    .text_color(p.muted)
                    .child(format!("{schedule} · Settings › Housekeeping changes it")),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .child(
                        crate::a11y::button("refs.refresh-all", "Refresh All")
                            .map(|d| {
                                self.upkeep_chip_style(
                                    d,
                                    if s.busy || s.hk.busy {
                                        "Refreshing…"
                                    } else {
                                        "Refresh All"
                                    },
                                    any && !s.busy && !s.hk.busy,
                                )
                            })
                            .debug_selector(|| "refs-refresh-all".into())
                            .on_click(
                                cx.listener(|this, _, window, cx| this.refresh_all(window, cx)),
                            ),
                    )
                    .child(
                        crate::a11y::button("refs.run-now", "Run now")
                            .map(|d| self.upkeep_chip_style(d, "Run now", !s.hk.busy))
                            .debug_selector(|| "refs-run-now".into())
                            .tooltip(|_, cx| {
                                cx.new(|_| {
                                    reading::Tip(
                                        "One run as the schedule would: up to the per-run limit"
                                            .into(),
                                    )
                                })
                                .into()
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.refs_run_now(cx))),
                    ),
            );
        match runs {
            Fetch::Loading => el = el.child(self.upkeep_note("Reading the runs…")),
            Fetch::Failed(e) => {
                el = el.child(self.upkeep_note(format!("Couldn't read the runs: {e}")))
            }
            Fetch::Ready(l) if l.is_empty() => el = el.child(self.upkeep_note("No runs yet.")),
            Fetch::Ready(l) => {
                let open = s.hk.runs_open;
                el = el.child(
                    crate::a11y::disclosure(
                        "refs.last-run",
                        crate::a11y::spoken(format!("Last run: {}", refs::run_line(&l[0]))),
                        open,
                    )
                    .debug_selector(|| "refs-last-run".into())
                    .cursor_pointer()
                    .hit_tall(18.5)
                    .ui_text(TextSize::Label)
                    .text_color(p.ink)
                    .hover(|d| d.text_color(p.accent_text()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(s) = this.refs_sheet() {
                            s.hk.runs_open = !s.hk.runs_open;
                        }
                        cx.notify();
                    }))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(crate::app::toolbar::chevron(open, 10., p.ink))
                    .child(format!("Last run: {}", refs::run_line(&l[0]))),
                );
                if open {
                    el = el.child(
                        div()
                            .id("refs-runs")
                            .debug_selector(|| "refs-runs".into())
                            .pl(px(12.))
                            .flex()
                            .flex_col()
                            .ui_text(TextSize::Small)
                            .text_color(p.muted)
                            .children(l.iter().skip(1).map(|r| div().child(refs::run_line(r)))),
                    );
                }
            }
        }
        Some(el.into_any_element())
    }

    /// The flags: each re-baked quote with its word diff, "Fine" and "Open".
    pub(crate) fn render_refs_flags(
        &self,
        s: &StaleSheet,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let queue = s.hk.queue.as_ref()?.ready()?;
        let flags = refs::flags(queue);
        if flags.is_empty() {
            return None;
        }
        let p = self.palette;
        let mut el = div()
            .id("refs-flags")
            .mt(px(10.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(heading(p, refs::FLAGS_TITLE))
            .child(
                div()
                    .ui_text(TextSize::Label)
                    .text_color(p.muted)
                    .child(refs::FLAGS_HINT),
            );
        for (i, e) in flags.into_iter().enumerate() {
            let title = if e.title.trim().is_empty() {
                format!("Thread {}", e.thread.0.chars().take(8).collect::<String>())
            } else {
                e.title.clone()
            };
            let judged = e
                .quote
                .as_ref()
                .map(|q| refs::judgement(&q.label))
                .unwrap_or_else(|| refs::judgement("not-judged"));
            let id = e.id.clone();
            let sid = e.thread.0.clone();
            let diff = e.quote.as_ref().map(|q| {
                let runs = vm::word_diff(&q.old_text, &q.new_text).1;
                div()
                    .debug_selector(move || format!("refs-flag-diff-{i}"))
                    .pl(px(8.))
                    .border_l_2()
                    .border_color(p.quote_rule)
                    .ui_text(TextSize::Callout)
                    .line_height(relative(1.45))
                    .child(super::diff::diff_text(&runs, p))
            });
            el = el.child(
                div()
                    .id(SharedString::from(format!("refs-flag-{i}")))
                    .debug_selector(move || format!("refs-flag-{i}"))
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .px(px(8.))
                    .py(px(6.))
                    .corner(self.theme.radii().control)
                    .bg(p.page_sel())
                    .child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(title.clone()),
                            )
                            .child(editorial_chip(p, self.theme.radii().chip, judged)),
                    )
                    .children(diff)
                    .child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .child(
                                crate::a11y::button(
                                    SharedString::from(format!("refs.flag-fine-{i}")),
                                    format!("Fine: {title}"),
                                )
                                .map(|d| self.upkeep_chip_style(d, "Fine", true))
                                .on_click(cx.listener(
                                    move |this, _, _, cx| this.refs_dismiss(id.clone(), cx),
                                )),
                            )
                            .child(
                                crate::a11y::button(
                                    SharedString::from(format!("refs.flag-open-{i}")),
                                    format!("Open the thread: {title}"),
                                )
                                .map(|d| self.upkeep_chip_style(d, "Open the thread", true))
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.refs_open_thread(&sid, window, cx)
                                    },
                                )),
                            ),
                    ),
            );
        }
        Some(el.into_any_element())
    }

    /// A blocked row's classes (warn colour: editorial work), its backlog
    /// mark, what the last action said, and its actions, in the row's palette.
    pub(crate) fn render_refs_blocked(
        &self,
        s: &StaleSheet,
        i: usize,
        row: &super::stale::Row,
        p: &crate::theme::Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sid = row.report.id.clone();
        let queue = s.hk.queue.as_ref().and_then(Fetch::ready);
        let marked = queue.is_some_and(|q| refs::on_backlog(q, &sid));
        let classes: Vec<&'static str> = row
            .report
            .quotes
            .iter()
            .filter_map(|q| q.class())
            .map(|c| c.words())
            .collect();
        let mut el = div().flex().flex_col().gap(px(3.)).child(
            div()
                .debug_selector(move || format!("refs-classes-{i}"))
                .flex()
                .flex_wrap()
                .gap(px(4.))
                .children(
                    classes
                        .into_iter()
                        .map(|c| editorial_chip(*p, self.theme.radii().chip, c.to_string())),
                )
                .when(marked, |d| {
                    d.child(
                        div()
                            .px(px(6.))
                            .corner(self.theme.radii().chip)
                            .ui_text(TextSize::CaptionLarge)
                            .text_color(p.muted)
                            .border_1()
                            .border_color(p.line)
                            .child("on the editing backlog"),
                    )
                }),
        );
        if let Some(said) = s.hk.acted.get(&sid) {
            el = el.child(
                div()
                    .ui_text(TextSize::Label)
                    .text_color(p.warn_text())
                    .child(said.clone()),
            );
        }
        if queue.is_none() {
            return el.into_any_element();
        }
        let picked = s.hk.picked.contains(&sid);
        let thread = ServerId(sid.clone());
        let (t1, t2, t3) = (thread.clone(), thread.clone(), thread);
        let pick_sid = sid.clone();
        // Each button names its row's thread: a screen reader moving
        // through the buttons alone hears whose they are.
        let title = &row.title;
        el.child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .child(
                    crate::a11y::checkbox(
                        SharedString::from(format!("refs.pick-{i}")),
                        format!("Pick: {title}"),
                        picked,
                    )
                    .map(|d| {
                        self.upkeep_chip_in(p, d, if picked { "☑ picked" } else { "☐ pick" }, true)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.refs_toggle_pick(pick_sid.clone(), cx)
                    })),
                )
                .child(
                    crate::a11y::button(
                        SharedString::from(format!("refs.notice-{i}")),
                        format!("Notice: {title}"),
                    )
                    .map(|d| self.upkeep_chip_in(p, d, "Notice", !s.hk.busy))
                    .tooltip(|_, cx| {
                        cx.new(|_| {
                            reading::Tip(
                                "Replace each blocked quote with a notice, and republish".into(),
                            )
                        })
                        .into()
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.refs_act(EditorialAction::Notice, vec![t1.clone()], window, cx)
                    })),
                )
                .when(!marked, |d| {
                    d.child(
                        crate::a11y::button(
                            SharedString::from(format!("refs.mark-{i}")),
                            format!("Mark: {title}"),
                        )
                        .map(|d| self.upkeep_chip_in(p, d, "Mark", !s.hk.busy))
                        .tooltip(|_, cx| cx.new(|_| reading::Tip("Mark for editing".into())).into())
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.refs_act(EditorialAction::Mark, vec![t2.clone()], window, cx)
                            },
                        )),
                    )
                })
                .child(
                    crate::a11y::button(
                        SharedString::from(format!("refs.withdraw-{i}")),
                        format!("Withdraw: {title}…"),
                    )
                    .map(|d| self.upkeep_chip_in(p, d, "Withdraw…", !s.hk.busy))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.refs_act(EditorialAction::Withdraw, vec![t3.clone()], window, cx)
                    })),
                ),
        )
        .into_any_element()
    }

    /// The bulk bar over the blocked threads, when some are picked.
    pub(crate) fn render_refs_bulk(
        &self,
        s: &StaleSheet,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if s.hk.picked.is_empty() || s.hk.queue.is_none() {
            return None;
        }
        let p = self.palette;
        let threads: Vec<ServerId> = s.hk.picked.iter().cloned().map(ServerId).collect();
        let t2 = threads.clone();
        Some(
            div()
                .id("refs-bulk")
                .debug_selector(|| "refs-bulk".into())
                .px(px(8.))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .ui_text(TextSize::Label)
                .text_color(p.muted)
                .child(format!("{} picked", threads.len()))
                .child(
                    crate::a11y::button("refs.bulk-notice", "Replace with notices")
                        .map(|d| self.upkeep_chip_style(d, "Replace with notices", !s.hk.busy))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.refs_act(EditorialAction::Notice, threads.clone(), window, cx)
                        })),
                )
                .child(
                    crate::a11y::button("refs.bulk-mark", "Mark for editing")
                        .map(|d| self.upkeep_chip_style(d, "Mark for editing", !s.hk.busy))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.refs_act(EditorialAction::Mark, t2.clone(), window, cx)
                        })),
                )
                .into_any_element(),
        )
    }

    /// The sheet's question (Refresh All, a notice, a withdrawal): what it
    /// will do, and yes (⏎) or no (esc).
    pub(crate) fn render_refs_confirm(&self, c: &Confirm, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette;
        let (title, body, yes) = c.words();
        let danger = matches!(c, Confirm::Withdraw(_));
        div()
            .id("refs-confirm")
            .debug_selector(|| "refs-confirm".into())
            .mb(px(8.))
            .px(px(10.))
            .py(px(8.))
            .corner(self.theme.radii().control)
            .border_1()
            .border_color(if danger { p.over } else { p.accent })
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
            .child(
                div()
                    .ui_text(TextSize::Callout)
                    .line_height(relative(1.45))
                    .text_color(p.muted)
                    .child(body),
            )
            .child(
                div()
                    .mt(px(2.))
                    .flex()
                    .gap(px(6.))
                    .child(
                        crate::a11y::button("refs.confirm-yes", yes)
                            .map(|d| {
                                self.upkeep_chip_style(
                                    d,
                                    crate::keymap::hint_owned(format!("{yes} ⏎")),
                                    true,
                                )
                            })
                            .debug_selector(|| "refs-confirm-yes".into())
                            .on_click(cx.listener(|this, _, _, cx| this.stale_confirm(cx))),
                    )
                    .child(
                        crate::a11y::button("refs.confirm-no", "Cancel")
                            .map(|d| self.upkeep_chip_style(d, "Cancel esc", true))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(s) = this.refs_sheet() {
                                    s.confirm = None;
                                }
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }

    /// Open a thread named by its server id.
    pub(crate) fn refs_open_thread(
        &mut self,
        sid: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.backend.own_item(sid) else {
            return self.show_toast(
                crate::keymap::hint("This thread isn't on this Mac yet"),
                None,
                cx,
            );
        };
        self.sheet.close();
        self.leave_reading();
        if !self
            .list
            .results()
            .iter()
            .any(|i| i.local_id == item.local_id)
        {
            self.set_query_text("", window, cx);
        }
        self.open(&item.local_id, window, cx);
    }
}

/// A section's heading in the sheet.
pub(crate) fn heading(p: crate::theme::Palette, title: &'static str) -> Div {
    div()
        .ui_text(TextSize::Label)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.muted)
        .child(title)
}

/// A chip in the warn colour: editorial work, never a failure.
pub(crate) fn editorial_chip(
    p: crate::theme::Palette,
    chip: crate::theme::Radius,
    label: String,
) -> Div {
    div()
        .px(px(6.))
        .corner(chip)
        .ui_text(TextSize::CaptionLarge)
        .text_color(p.warn_text())
        .border_1()
        .border_color(p.warn.opacity(0.5))
        .child(label)
}
