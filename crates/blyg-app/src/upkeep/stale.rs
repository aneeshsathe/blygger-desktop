//! --- upkeep --- Blyg › Stale Refs… (*Stale Quotes* before studio 0.79
//! renamed it): Studio's Stale Refs tab and Refresh.
//!
//! The sheet lists your published threads whose quoted posts have newer
//! versions, stalest first (the blyg's order: the versions missed, then
//! the stale quotes). The highlighted thread shows each quote and what
//! changed (`v1 → v3 at its blyg`), asked of the quoted blygs when it's
//! highlighted. ⏎ refreshes it, ⇧⏎ refreshes every thread that can be; a
//! refresh republishes the published words with the quotes brought up to
//! date (a new version, the words unchanged), with the note typed below.
//!
//! Studio's advice stands: refresh in batches, as a thread drifts far
//! enough, rather than a version per alert.
//!
//! When the blyg answers studio 0.77's summary, the sheet reads as its
//! Updates page: a line of counts (every quote of your public threads by
//! status), then **Needs you** (threads a republish would fail on, each
//! saying why), then **Stale now** (the rest, stalest first). Without one
//! (an older studio, or just after a refresh here) it is one list.
//!
//! --- quote refresh --- On a blyg that runs studio 0.79's quote refresh,
//! every row's refresh is one run of it for that thread
//! (`RunScope::Threads`): it republishes the thread with a generated note
//! and says so, or says the thread needs your judgment (a blocked quote
//! puts it on your queue; unpublished edits leave it alone). Refresh All
//! first says what it will do and asks, then runs once for every thread.
//! The latest outcome stays at the top. Below the list: quote refresh's
//! schedule, Run now and its runs, and the editorial queue's flags; the
//! blocked threads take the standard actions (`housekeeping.rs`). A blyg
//! without it keeps the per-thread refresh with a version note.

use std::collections::HashMap;

use blyg_core::upkeep::{QuoteFreshness, Refreshed, StaleSummary, ThreadFreshness};

use super::*;
use crate::a11y::A11y as _;
use crate::a11y::Scrolls as _;
use crate::theme_ext::Round as _;
use crate::theme_ext::Selected;
use crate::type_scale::TextSize;
use blyg_core::quote_refresh::RunScope;
use blyg_core::{RemoteId, ServerId};

/// The note a refresh publishes with, unless you type another (Studio's).
pub const DEFAULT_NOTE: &str = "refreshed quoted snapshots";

/// One thread in the sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Your post, when this Mac holds it.
    pub id: Option<LocalId>,
    pub title: String,
    /// Edits here not yet published.
    pub edited_here: bool,
    pub report: ThreadFreshness,
    /// The quoted posts' titles, by quoted post id, for the ones this Mac
    /// holds (your posts and your reading); the others show their blyg only.
    pub quote_titles: HashMap<String, String>,
}

/// The sheet.
pub(crate) struct StaleSheet {
    pub focus: FocusHandle,
    pub note: Entity<InputState>,
    /// The rows in the order shown: with a summary, needs you, then stale now.
    pub list: Fetch<Vec<Row>>,
    /// The counts that came with the list (studio 0.77 on).
    pub summary: Option<StaleSummary>,
    pub sel: usize,
    /// Each thread's quotes as their blygs answer now, by server id.
    pub probed: HashMap<String, Fetch<ThreadFreshness>>,
    /// What each refresh did (or why it failed), by server id.
    pub done: HashMap<String, Result<Refreshed, String>>,
    /// A refresh is running.
    pub busy: bool,
    /// --- quote refresh --- what the latest refresh did, kept at the top.
    pub outcome: Option<refs::Outcome>,
    /// What each row's own refresh said, by server id (lowercase).
    pub said: HashMap<String, refs::Outcome>,
    /// The question the sheet is asking (⏎ yes, esc no).
    pub confirm: Option<Confirm>,
    /// Quote refresh's runs and the editorial queue.
    pub hk: super::housekeeping::Panel,
}

/// --- quote refresh --- What the sheet asks before it does it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Confirm {
    /// Refresh All: what it will do, from the counts on the sheet.
    RefreshAll { title: String, body: String },
    /// Replace the blocked quotes in these threads with notices.
    Notice(Vec<ServerId>),
    /// Withdraw this thread (permanent).
    Withdraw(ServerId),
}

impl Confirm {
    /// The question and what saying yes does.
    pub fn words(&self) -> (String, String, &'static str) {
        match self {
            Confirm::RefreshAll { title, body } => (title.clone(), body.clone(), "Refresh All"),
            Confirm::Notice(t) => {
                let (title, body) = refs::notice_prompt(t.len());
                (title, body, "Replace and republish")
            }
            Confirm::Withdraw(_) => (
                refs::WITHDRAW_TITLE.into(),
                refs::WITHDRAW_BODY.into(),
                "Withdraw",
            ),
        }
    }
}

impl crate::app::sheet::SheetView for StaleSheet {
    fn render(
        &self,
        v: &crate::app::MainView,
        _: &crate::app::sheet::Kit,
        cx: &mut Context<crate::app::MainView>,
    ) -> crate::app::sheet::Shown {
        v.render_stale_sheet(self, cx).into()
    }

    fn title(&self) -> Option<SharedString> {
        Some(refs::TITLE.into())
    }
}

/// The rows for `list`: `own(sid)` finds your post by its server id, and
/// `title_of(quote)` names a quoted post when it's held here.
pub fn rows(
    list: Vec<ThreadFreshness>,
    own: impl Fn(&str) -> Option<Item>,
    title_of: impl Fn(&QuoteFreshness) -> Option<String>,
) -> Vec<Row> {
    list.into_iter()
        .map(|report| {
            let item = own(&report.id);
            let quote_titles = report
                .quotes
                .iter()
                .filter_map(|q| Some((q.id.clone(), title_of(q)?)))
                .collect();
            Row {
                quote_titles,
                id: item.as_ref().map(|i| i.local_id.clone()),
                title: item.as_ref().map(vm::item_title).unwrap_or_else(|| {
                    format!("Thread {}", report.id.chars().take(8).collect::<String>())
                }),
                edited_here: item.as_ref().is_some_and(vm::has_unpublished_edits),
                report,
            }
        })
        .collect()
}

/// The rows in the order the sheet shows them: with the blyg's summary,
/// needs you, then stale now (studio 0.77's `splitStale`); without one,
/// the list's own order.
pub fn shown(rows: Vec<Row>, summary: Option<&StaleSummary>) -> Vec<Row> {
    if summary.is_none() {
        return rows;
    }
    let (mut needs_you, stale_now) = blyg_core::upkeep::split_stale(rows, |r| &r.report);
    needs_you.extend(stale_now);
    needs_you
}

/// The hint under "Needs you" (studio 0.77's).
pub const NEEDS_YOU_HINT: &str = "A republish of these would fail until the thread is edited.";

/// Why `row` can't be refreshed now, if it can't.
pub fn why_not(row: &Row) -> Option<&'static str> {
    if row.id.is_none() {
        return Some(crate::keymap::hint("This thread isn't on this Mac yet"));
    }
    if row.report.blocking > 0 {
        return Some("A quote no longer matches its post: edit the thread first");
    }
    if row.report.dirty || row.edited_here {
        return Some("It has unpublished edits: publish or discard them first");
    }
    if row.report.stale == 0 {
        return Some("Nothing in it is stale");
    }
    None
}

impl MainView {
    /// Blyg › Stale Quotes…: open the sheet (and ask the blyg), or close it.
    pub(crate) fn toggle_stale_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sheet.is::<StaleSheet>() {
            return self.close_sheet(window, cx);
        }
        let note = cx.new(|cx| {
            let mut s = InputState::new(window, cx)
                .default_value(DEFAULT_NOTE)
                .placeholder("version note");
            crate::a11y::text_field(&mut s, "stale.note", "Version note");
            s
        });
        let sub = cx.subscribe_in(&note, window, |this, _, ev, window, cx| {
            if let InputEvent::PressEnter { .. } = ev {
                this.refresh_selected(window, cx);
            }
        });
        self._subs.push(sub);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        // What the list already knows, while the blyg is asked again.
        let cached = self.backend.cached_stale_quotes();
        let summary = self.backend.cached_stale_summary();
        let list = if cached.is_empty() {
            Fetch::Loading
        } else {
            Fetch::Ready(shown(self.stale_rows(cached), summary.as_ref()))
        };
        self.sheet.open(StaleSheet {
            focus,
            note,
            list,
            summary,
            sel: 0,
            probed: HashMap::new(),
            done: HashMap::new(),
            busy: false,
            outcome: None,
            said: HashMap::new(),
            confirm: None,
            hk: Default::default(),
        });
        self.reload_stale_sheet(cx);
        // --- quote refresh --- the runs, the queue and the schedule.
        self.refs_load(cx);
        self.housekeeping_refresh(cx);
        cx.notify();
    }

    fn stale_rows(&self, list: Vec<ThreadFreshness>) -> Vec<Row> {
        rows(
            list,
            |sid| self.backend.own_item(sid),
            |q| self.quoted_title(q),
        )
    }

    /// A quoted post's title: yours by its server id, someone else's from
    /// the reading list (matching its blyg when the quote names one).
    fn quoted_title(&self, q: &QuoteFreshness) -> Option<String> {
        match q.origin.as_deref() {
            None => self.backend.own_item(&q.id).map(|i| vm::item_title(&i)),
            Some(origin) => self
                .backend
                .reading_with_id(&RemoteId::from(&q.id))
                .into_iter()
                .find(|r| blyg_core::profile::same_origin(&r.origin, origin))
                .and_then(|r| blyg_core::plain_title(&r.content_md)),
        }
        .filter(|t| !t.trim().is_empty())
    }

    fn stale_sheet(&mut self) -> Option<&mut StaleSheet> {
        self.sheet.get_mut::<StaleSheet>()
    }

    /// Ask the blyg for the list again (`GET /freshness`).
    pub(crate) fn reload_stale_sheet(&mut self, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        // The summary is kept with the list, by the same ask.
        let task = cx.background_spawn(async move {
            backend
                .stale_quotes()
                .map(|l| (l, backend.cached_stale_summary()))
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                let rows =
                    r.map(|(l, summary)| (shown(v.stale_rows(l), summary.as_ref()), summary));
                let Some(s) = v.stale_sheet() else { return };
                match rows {
                    Ok((rows, summary)) => {
                        s.sel = s.sel.min(rows.len().saturating_sub(1));
                        s.list = Fetch::Ready(rows);
                        s.summary = summary;
                    }
                    // A failed check keeps what was shown, if anything.
                    Err(e) if s.list.ready().is_none() => s.list = Fetch::Failed(e.to_string()),
                    Err(_) => {}
                }
                v.upkeep_reload_stale();
                v.probe_selected(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Ask the highlighted thread's quoted blygs for their newest versions.
    pub(crate) fn probe_selected(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.stale_sheet() else { return };
        let Some(row) = s.list.ready().and_then(|l| l.get(s.sel)).cloned() else {
            return;
        };
        let Some(id) = row.id.clone() else { return };
        let sid = row.report.id.clone();
        if s.probed.contains_key(&sid) {
            return;
        }
        s.probed.insert(sid.clone(), Fetch::Loading);
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move { backend.quote_freshness(&id) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                if let Some(s) = v.stale_sheet() {
                    s.probed.insert(sid, Fetch::of(r));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn stale_note(&self, cx: &App) -> Option<String> {
        let s = self.sheet.get::<StaleSheet>()?;
        let n = s.note.read(cx).value().trim().to_string();
        Some(if n.is_empty() { DEFAULT_NOTE.into() } else { n })
    }

    /// ⏎: refresh the highlighted thread.
    pub(crate) fn refresh_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.stale_sheet() else { return };
        let Some(row) = s.list.ready().and_then(|l| l.get(s.sel)).cloned() else {
            return;
        };
        self.refresh_row(row, window, cx);
    }

    /// A row's own refresh: one run of quote refresh for that thread where
    /// the blyg runs it (it says what happened, blocked or not), else the
    /// per-thread refresh with the version note.
    fn refresh_row(&mut self, row: Row, window: &mut Window, cx: &mut Context<Self>) {
        if self.backend.quote_refresh_runnable() {
            return self.run_refresh(
                RunScope::Threads(vec![ServerId(row.report.id.clone())]),
                Some(row.title.clone()),
                cx,
            );
        }
        if let Some(why) = why_not(&row) {
            return self.show_toast("Can't refresh this one", Some(why.into()), cx);
        }
        self.run_refreshes(vec![row], window, cx);
    }

    /// ⇧⏎: Refresh All. Where the blyg runs quote refresh, it says what it
    /// will do and asks (⏎ runs it once for every thread); else it
    /// refreshes every thread that can be, one after another.
    pub(crate) fn refresh_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.backend.quote_refresh_runnable() {
            let Some(s) = self.stale_sheet() else { return };
            let Some(list) = s.list.ready() else { return };
            if !list.iter().any(|r| r.report.blocking == 0) {
                return self.show_toast("Nothing here can be refreshed now", None, cx);
            }
            let reports: Vec<&ThreadFreshness> = list.iter().map(|r| &r.report).collect();
            let (title, body) = refs::refresh_all_prompt(&reports);
            s.confirm = Some(Confirm::RefreshAll { title, body });
            return cx.notify();
        }
        let Some(s) = self.stale_sheet() else { return };
        let rows: Vec<Row> = s
            .list
            .ready()
            .map(|l| l.iter().filter(|r| why_not(r).is_none()).cloned().collect())
            .unwrap_or_default();
        if rows.is_empty() {
            return self.show_toast("Nothing here can be refreshed now", None, cx);
        }
        self.run_refreshes(rows, window, cx);
    }

    fn run_refreshes(&mut self, rows: Vec<Row>, window: &mut Window, cx: &mut Context<Self>) {
        let note = self.stale_note(cx);
        let Some(s) = self.stale_sheet() else { return };
        if s.busy {
            return;
        }
        s.busy = true;
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move {
            rows.into_iter()
                .filter_map(|r| {
                    let id = r.id?;
                    let out = backend
                        .refresh_quotes(&id, note.as_deref())
                        .map_err(|e| e.to_string());
                    Some((r.report.id, r.title, out))
                })
                .collect::<Vec<_>>()
        });
        cx.spawn_in(window, async move |this, cx| {
            let results = task.await;
            let _ = this.update_in(cx, |v, window, cx| {
                let ok = results.iter().filter(|r| r.2.is_ok()).count();
                let failed = results.len() - ok;
                let toast = match (results.as_slice(), failed) {
                    ([(_, title, Ok(r))], _) => {
                        (format!("Refreshed “{title}”"), Some(r.words().into()))
                    }
                    ([(_, _, Err(e))], _) => {
                        ("Couldn't refresh".to_string(), Some(e.clone().into()))
                    }
                    (_, 0) => (format!("Refreshed {ok} threads"), None),
                    _ => (
                        format!("Refreshed {ok} of {} threads", results.len()),
                        Some("The sheet says what went wrong".into()),
                    ),
                };
                if let Some(s) = v.stale_sheet() {
                    s.busy = false;
                    for (sid, _, r) in results {
                        s.probed.remove(&sid);
                        s.done.insert(sid, r);
                    }
                }
                v.show_toast(toast.0, toast.1, cx);
                v.requery(window, cx);
                v.reload_stale_sheet(cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// --- quote refresh --- One run now: a row's (`title` names it) or
    /// Refresh All's. Its outcome goes to the top of the sheet (and a
    /// row's beside the row); the list, runs and queue are read again.
    fn run_refresh(&mut self, scope: RunScope, title: Option<String>, cx: &mut Context<Self>) {
        let Some(s) = self.stale_sheet() else { return };
        if s.busy {
            return;
        }
        s.busy = true;
        let row_sid = match &scope {
            RunScope::Threads(t) => t.first().map(|t| t.0.to_ascii_lowercase()),
            _ => None,
        };
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move { backend.run_quote_refresh(&scope) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                let out = match (&r, &title) {
                    (Ok(run), Some(t)) => refs::row_outcome(t, run),
                    (Ok(run), None) => refs::all_outcome(run),
                    (Err(e), t) => refs::Outcome {
                        title: t.clone().unwrap_or_else(|| "Refresh All".into()),
                        text: format!("Could not refresh: {e}"),
                        judgment: false,
                    },
                };
                if let Some(s) = v.stale_sheet() {
                    s.busy = false;
                    if let Some(sid) = row_sid {
                        s.said.insert(sid, out.clone());
                    }
                    s.outcome = Some(out);
                }
                v.refs_after_change(cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// ⏎ on the sheet's question: do what it asked about.
    pub(crate) fn stale_confirm(&mut self, cx: &mut Context<Self>) {
        let Some(c) = self.stale_sheet().and_then(|s| s.confirm.take()) else {
            return;
        };
        match c {
            Confirm::RefreshAll { .. } => self.run_refresh(RunScope::All, None, cx),
            Confirm::Notice(t) => {
                self.refs_do_act(blyg_core::editorial::EditorialAction::Notice, t, cx)
            }
            Confirm::Withdraw(t) => {
                self.refs_do_act(blyg_core::editorial::EditorialAction::Withdraw, vec![t], cx)
            }
        }
        cx.notify();
    }

    /// Open the highlighted thread in the editor.
    fn open_stale(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.stale_sheet() else { return };
        let Some(id) = s
            .list
            .ready()
            .and_then(|l| l.get(s.sel))
            .and_then(|r| r.id.clone())
        else {
            return;
        };
        self.sheet.close();
        self.leave_reading();
        if !self.list.results().iter().any(|i| i.local_id == id) {
            self.set_query_text("", window, cx);
        }
        self.open(&id, window, cx);
    }

    fn stale_sheet_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.stale_sheet() else { return };
        let n = s.list.ready().map_or(0, Vec::len);
        // --- quote refresh --- a question up: ⏎ yes, esc no.
        if s.confirm.is_some() {
            match ev.keystroke.key.as_str() {
                "escape" => {
                    s.confirm = None;
                    cx.notify();
                }
                "enter" => self.stale_confirm(cx),
                _ => return,
            }
            return cx.stop_propagation();
        }
        match ev.keystroke.key.as_str() {
            "escape" => self.close_sheet(window, cx),
            "up" => {
                s.sel = s.sel.saturating_sub(1);
                self.probe_selected(cx);
                cx.notify();
            }
            "down" => {
                s.sel = (s.sel + 1).min(n.saturating_sub(1));
                self.probe_selected(cx);
                cx.notify();
            }
            "enter" if ev.keystroke.modifiers.shift => self.refresh_all(window, cx),
            "enter" => self.refresh_selected(window, cx),
            "o" => self.open_stale(window, cx),
            "r" => {
                self.reload_stale_sheet(cx);
                self.show_toast("Checking quotes…", None, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    pub(crate) fn render_stale_sheet(
        &self,
        s: &StaleSheet,
        cx: &mut Context<Self>,
    ) -> (f32, AnyElement) {
        let p = self.palette;
        // --- quote refresh --- the blyg runs it: rows refresh through it.
        let daemon = self.backend.quote_refresh_runnable();
        // The group holds the keyboard: the list's cursor row is the
        // accessibility focus (`A11y::keyboard_cursor`).
        let mut body = crate::a11y::sheet_body("stale.sheet")
            .track_focus(&s.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                this.stale_sheet_key(ev, window, cx)
            }))
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .mb(px(4.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .ui_text(TextSize::Body)
                            .child(format!("{} {}", super::STALE_GLYPH, refs::TITLE)),
                    )
                    .child(
                        crate::a11y::button("stale.check", "Check again")
                            .map(|d| self.upkeep_chip_style(d, "Check again", true))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.reload_stale_sheet(cx);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .mb(px(8.))
                    .ui_text(TextSize::Callout)
                    .line_height(relative(1.45))
                    .text_color(p.muted)
                    .child(if daemon {
                        refs::NOTE
                    } else {
                        "Your threads whose quoted posts have newer versions, stalest first. \
                         A refresh republishes the same words with the quotes brought up to \
                         date: a new version. Let small drift wait and refresh in batches."
                    }),
            );
        // Studio 0.77's counts: every quote of your public threads, by status.
        if let Some(summary) = &s.summary {
            body = body.child(
                div()
                    .id("stale-summary")
                    .debug_selector(|| "stale-summary".into())
                    .mb(px(6.))
                    .ui_text(TextSize::Callout)
                    .text_color(p.ink)
                    .child(summary.line()),
            );
        }
        // --- quote refresh --- the latest outcome, kept at the top.
        if let Some(o) = &s.outcome {
            body = body.child(
                div()
                    .id("refs-outcome")
                    .debug_selector(|| "refs-outcome".into())
                    .mb(px(6.))
                    .px(px(8.))
                    .py(px(5.))
                    .corner(self.theme.radii().control)
                    .bg(p.page_sel())
                    .ui_text(TextSize::Callout)
                    .line_height(relative(1.45))
                    .text_color(if o.judgment { p.warn_text() } else { p.ink })
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            // A title that ends in its own stop takes no second one.
                            .child(format!("{}:", o.title.trim_end_matches(['.', ':']))),
                    )
                    .child(o.text.clone()),
            );
        }
        if let Some(c) = &s.confirm {
            body = body.child(self.render_refs_confirm(c, cx));
        }
        let list = match &s.list {
            Fetch::Loading => self.upkeep_note("Checking quotes…"),
            Fetch::Failed(e) => self.upkeep_note(format!("Couldn't check quotes: {e}")),
            Fetch::Ready(rows) if rows.is_empty() => {
                self.upkeep_note("Nothing is stale right now.")
            }
            Fetch::Ready(rows) => {
                let mut list = crate::a11y::list("stale.list", "Threads")
                    .max_h(px(380.))
                    .scrolls_y()
                    .flex()
                    .flex_col()
                    .gap(px(2.));
                let sections = s.summary.is_some();
                for (i, row) in rows.iter().enumerate() {
                    let needs_you = row.report.needs_you();
                    let first = i == 0 || rows[i - 1].report.needs_you() != needs_you;
                    if sections && first {
                        list = list.child(self.render_stale_heading(needs_you, daemon, s));
                        if needs_you {
                            list = list.children(self.render_refs_bulk(s, cx));
                        }
                    }
                    list = list.child(self.render_stale_row(s, i, row, daemon, cx));
                }
                list.into_any_element()
            }
        };
        body = body.child(list);
        // --- quote refresh --- the daemon's part, then the flags.
        body = body
            .children(self.render_refs_quote_refresh(s, cx))
            .children(self.render_refs_flags(s, cx));
        let any = s
            .list
            .ready()
            .is_some_and(|l| l.iter().any(|r| why_not(r).is_none()));
        body = body
            .child(div().my(px(8.)).h(px(1.)).bg(p.line))
            // A run writes its own note: the field is for the per-thread
            // refresh of a blyg without quote refresh.
            .when(!daemon, |d| d.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_none()
                            .ui_text(TextSize::Callout)
                            .text_color(p.muted)
                            .child("Version note"),
                    )
                    .child(
                        crate::theme_ext::field_box(div(), &self.theme)
                            .flex_1()
                            .px(px(8.))
                            .py(px(4.))
                            .ui_text(TextSize::CalloutLarge)
                            .child(crate::theme_ext::input(&s.note, &p)),
                    )
                    .when(any, |d| {
                        d.child(
                            crate::a11y::button("stale.refresh-all", "Refresh all").map(|d| self.upkeep_chip_style(d, "Refresh all", !s.busy))
                                .debug_selector(|| "stale-refresh-all".into())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.refresh_all(window, cx)
                                })),
                        )
                    }),
            ))
            .child(
                div()
                    .mt(px(8.))
                    .ui_text(TextSize::Small)
                    .text_color(p.muted)
                    .child(if s.busy {
                        "Refreshing…"
                    } else if s.confirm.is_some() {
                        crate::keymap::hint("⏎ yes · esc no")
                    } else {
                        crate::keymap::hint(
                            "↑/↓ choose · ⏎ refresh · ⇧⏎ refresh all · o open · r check again · esc",
                        )
                    }),
            );
        (520., body.into_any_element())
    }

    /// "Needs you" (with why it matters) or "Stale now", over its rows.
    fn render_stale_heading(&self, needs_you: bool, daemon: bool, s: &StaleSheet) -> AnyElement {
        let editorial = s.hk.queue.is_some();
        let p = self.palette;
        let (id, title) = if needs_you {
            ("stale-needs-you", "Needs you")
        } else {
            ("stale-now", "Stale now")
        };
        div()
            .id(id)
            .debug_selector(move || id.into())
            .mt(px(6.))
            .px(px(8.))
            .flex()
            .flex_col()
            .child(
                div()
                    .ui_text(TextSize::Label)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .child(title),
            )
            .child(div().ui_text(TextSize::Label).text_color(p.muted).child(
                match (needs_you, editorial, daemon) {
                    (true, true, _) => refs::NEEDS_YOU_EDITORIAL,
                    (true, false, _) => NEEDS_YOU_HINT,
                    (false, _, true) => refs::STALE_NOW_HINT,
                    (false, _, false) => "",
                },
            ))
            .into_any_element()
    }

    fn render_stale_row(
        &self,
        s: &StaleSheet,
        i: usize,
        row: &Row,
        daemon: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette;
        let selected = i == s.sel;
        let r = p.in_row(selected);
        let (ink, muted) = (r.ink, r.muted);
        let sid = row.report.id.clone();
        let done = s.done.get(&sid);
        let count = s.list.ready().map_or(i + 1, |l| l.len());
        let mut el = crate::a11y::row(
            SharedString::from(format!("stale.row-{}", row.report.id)),
            row.title.clone(),
            selected,
        )
        .in_set(i, count)
        .keyboard_cursor(selected)
        .debug_selector(move || format!("stale-row-{i}"))
        .flex()
        .flex_col()
        .gap(px(2.))
        .px(px(8.))
        .py(px(6.))
        .corner(self.theme.radii().control)
        .cursor_pointer()
        .when(selected, |d| d.selected_on(&p, p.sel))
        .when(!selected, |d| d.hover(|d| d.bg(p.hover())))
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(s) = this.stale_sheet() {
                s.sel = i;
            }
            this.probe_selected(cx);
            cx.notify();
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink)
                        .child(row.title.clone()),
                )
                // --- quote refresh --- every row has its own refresh.
                .when(daemon, |d| {
                    let post = row.clone();
                    d.child(
                        crate::a11y::button(
                            SharedString::from(format!("stale.row-refresh-{i}")),
                            format!("Refresh: {}", post.title),
                        )
                        .map(|d| self.upkeep_chip_in(&r, d, "refresh", !s.busy))
                        .debug_selector(move || format!("stale-row-refresh-{i}"))
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                cx.stop_propagation();
                                if let Some(s) = this.stale_sheet() {
                                    s.sel = i;
                                }
                                this.refresh_row(post.clone(), window, cx)
                            },
                        )),
                    )
                }),
        )
        .child(
            div()
                .ui_text(TextSize::Label)
                .text_color(muted)
                .child(format!(
                    "v{} · {}",
                    row.report.version,
                    // Under needs you, why a republish would fail (studio 0.77).
                    if s.summary.is_some() && row.report.needs_you() {
                        row.report.blockers()
                    } else {
                        row.report.line()
                    }
                )),
        );
        if let Some(r) = done {
            el = el.child(
                div()
                    .ui_text(TextSize::Label)
                    .text_color(muted)
                    .child(match r {
                        Ok(r) => format!("Refreshed: {}", r.words()),
                        Err(e) => format!("Couldn't refresh: {e}"),
                    }),
            );
        }
        // --- quote refresh --- what this row's refresh said, and a blocked
        // thread's classes and actions (editorial work, the warn colour).
        if let Some(o) = s.said.get(&sid.to_ascii_lowercase()) {
            el = el.child(
                div()
                    .ui_text(TextSize::Label)
                    .text_color(if o.judgment { r.warn_text() } else { muted })
                    .child(o.text.clone()),
            );
        }
        if row.report.needs_you() && (daemon || s.hk.queue.is_some()) {
            el = el.child(self.render_refs_blocked(s, i, row, &r, cx));
        }
        if !selected {
            return el.into_any_element();
        }
        // The highlighted thread: each quote and what changed.
        let quotes = match s.probed.get(&sid) {
            Some(Fetch::Ready(t)) => t.quotes.clone(),
            _ => row.report.quotes.clone(),
        };
        let checking = matches!(s.probed.get(&sid), Some(Fetch::Loading));
        let mut detail = div().mt(px(4.)).flex().flex_col().gap(px(2.));
        for q in quotes {
            let source = q
                .origin
                .as_deref()
                .map(blyg_core::upkeep::host)
                .unwrap_or_else(|| "your blyg".into());
            // The quoted post by its title when this Mac holds it; never a
            // bare id prefix.
            let what = match row.quote_titles.get(&q.id) {
                // Short, so what changed still fits on the line.
                Some(t) if t.chars().count() > 40 => {
                    let short: String = t.chars().take(39).collect();
                    format!("“{}…” · {source}", short.trim_end())
                }
                Some(t) => format!("“{t}” · {source}"),
                None => source,
            };
            detail = detail.child(
                div()
                    .flex()
                    .gap(px(6.))
                    .ui_text(TextSize::Label)
                    .text_color(if q.status.is_stale() || q.status.is_blocking() {
                        ink
                    } else {
                        muted
                    })
                    .child(div().flex_none().child(if q.status.is_stale() {
                        super::STALE_GLYPH
                    } else if q.status.is_blocking() {
                        "!"
                    } else {
                        "·"
                    }))
                    .child(div().flex_1().min_w_0().truncate().child(format!(
                        "{what}{} · {}",
                        if q.partial { " · excerpt" } else { "" },
                        q.words()
                    ))),
            );
        }
        if checking {
            detail = detail.child(
                div()
                    .ui_text(TextSize::Small)
                    .text_color(muted)
                    .child("Asking the quoted blygs…"),
            );
        }
        let actions = div()
            .mt(px(6.))
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .child(match why_not(row).filter(|_| !daemon) {
                None if daemon => div().into_any_element(),
                None => crate::a11y::button(
                    "stale.refresh",
                    format!("Refresh → v{}", row.report.version + 1),
                )
                .map(|d| {
                    self.upkeep_chip_in(
                        &r,
                        d,
                        format!("Refresh → v{}", row.report.version + 1),
                        !s.busy,
                    )
                })
                .debug_selector(|| "stale-refresh".into())
                .on_click(cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.refresh_selected(window, cx)
                }))
                .into_any_element(),
                Some(why) => div()
                    .ui_text(TextSize::Label)
                    .text_color(muted)
                    .child(why)
                    .into_any_element(),
            })
            .when(row.id.is_some(), |d| {
                d.child(
                    crate::a11y::button("stale.open", "Open")
                        .map(|d| self.upkeep_chip_in(&r, d, "Open", true))
                        .on_click(cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.open_stale(window, cx)
                        })),
                )
            });
        el.child(detail).child(actions).into_any_element()
    }
}
