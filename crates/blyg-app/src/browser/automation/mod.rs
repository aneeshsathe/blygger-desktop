//! --- browser macros --- Running an extension's macro in the browser pane
//! (docs/EXTENSIONS.md § Browser: capture and macros).
//!
//! - `runner`: the run over a [`runner::Page`], with its two sheets; pure of
//!   GPUI and of any one engine (no `cfg(target_os)` here or below).
//! - `insert`: the insert chain (trusted paste, insertText, synthetic paste,
//!   by hand), each checked by reading the box back.
//! - `js`: the in-page operations, run through `BrowserSurface::eval_json`.
//!
//! This file is the app's side: [`start`] (what the ⌃⌘P palette calls),
//! the pane as a `Page` ([`UiPage`]), the Preview and Post sheets, the
//! per-site `min-interval`, the outcome toast and `macro.log`.

pub mod insert;
pub mod js;
pub mod runner;

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

use crate::a11y::GrowHit as _;
use crate::a11y::Scrolls as _;
use crate::theme_ext::Round as _;
use crate::type_scale::{TextSize, UiText as _};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::input::{InputEvent, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

// What the palette (extensions/macros.rs) and the tests use.
pub use runner::{MacroRun, Outcome, PostChoice};

use self::js::{Op, Reply};
use self::runner::{Confirm, Pacing, Page, Preview};
use super::surface::PageState;
use crate::a11y::A11y as _;
use crate::app::MainView;

/// How long one in-page operation may take to answer.
const EVAL_TIMEOUT: Duration = Duration::from_secs(3);

gpui_kit::actions!(
    blygger,
    [
        /// The Preview sheet's Continue (⌘⏎).
        MacroContinue,
        /// The Post sheet's Post (⏎).
        MacroPost,
        /// Cancel either sheet (esc).
        MacroCancel,
    ]
);

/// The Preview and Post sheets' key context (`keymap::MACRO_SHEET`): their
/// keys live in the keymap table and out-rank the main window's (⌘⏎ is
/// Publish there), also while the Preview's text box has focus.
pub const SHEET_CONTEXT: &str = "MacroSheet";

/// The pane's macro state (one run at a time).
#[derive(Default)]
pub struct State {
    running: Option<Running>,
    /// Hosts whose content blocking is off for this run only
    /// (`content-blocking = false` on the site): read by the pane's
    /// `BlockingFor`, never written to `state.json`.
    pub(crate) run_unblocked: Rc<RefCell<BTreeSet<String>>>,
    pacing: Pacing,
    /// --- syndication --- a cross-post's copy, waiting for "＋ Record copy".
    pub(crate) copy: Option<crate::app::syndication::PendingCopy>,
    /// --- syndication --- the link to the new post a run read before `done`.
    pub(crate) captured: Option<String>,
}

struct Running {
    stop: Rc<Cell<bool>>,
    /// The pane before the run: open or folded, and in which mode. When the
    /// run ends it goes back to that (see [`MainView::macro_restore_pane`]).
    before: (bool, super::OpenMode),
    /// The run has opened (or reused) the pane: from its first `open`.
    shown: bool,
    /// The user folded or unfolded the pane during the run: their choice
    /// stands, the pane isn't put back afterwards.
    touched: bool,
    /// --- onboarding --- the tour's sample: nothing runs.
    sample: bool,
}

impl State {
    /// A macro is running (its web view is kept alive, folded or not).
    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    /// A run has the pane, and the user folded it: the status bar says so.
    pub fn folded_run(&self, open: bool) -> bool {
        !open && self.running.as_ref().is_some_and(|r| r.shown)
    }

    /// The user folded or unfolded the pane while a macro runs.
    pub(crate) fn note_user_toggle(&mut self) {
        if let Some(r) = self.running.as_mut() {
            r.touched = true;
        }
    }

    /// The run's `open` showed the pane.
    pub(crate) fn note_shown(&mut self) {
        if let Some(r) = self.running.as_mut() {
            r.shown = true;
        }
    }

    /// --- onboarding --- The tour's cross-post step: a run that has the
    /// pane (its ■ Stop, and the status bar's mark once folded) with
    /// nothing running. `false` ends it; a real run is never touched.
    pub(crate) fn tour_sample(&mut self, on: bool) {
        if on {
            if self.running.is_none() {
                self.running = Some(Running {
                    stop: Rc::new(Cell::new(false)),
                    before: (false, super::OpenMode::Slide),
                    shown: true,
                    touched: false,
                    sample: true,
                });
            }
        } else if self.running.as_ref().is_some_and(|r| r.sample) {
            self.running = None;
        }
    }
}

/// The Preview sheet: the text, editable, before anything happens.
pub struct PreviewSheet {
    pub info: Preview,
    pub editor: Entity<TextareaState>,
    reply: async_channel::Sender<Option<String>>,
}

impl crate::app::sheet::SheetView for PreviewSheet {
    fn render(
        &self,
        v: &crate::app::MainView,
        _: &crate::app::sheet::Kit,
        cx: &mut Context<crate::app::MainView>,
    ) -> crate::app::sheet::Shown {
        v.render_macro_preview(self, cx).into()
    }
}

/// The Post sheet: what the composer holds, before `submit`.
pub struct PostSheet {
    pub info: Confirm,
    pub focus: FocusHandle,
    reply: async_channel::Sender<PostChoice>,
}

impl crate::app::sheet::SheetView for PostSheet {
    fn render(
        &self,
        v: &crate::app::MainView,
        _: &crate::app::sheet::Kit,
        cx: &mut Context<crate::app::MainView>,
    ) -> crate::app::sheet::Shown {
        v.render_macro_post(self, cx).into()
    }

    fn title(&self) -> Option<SharedString> {
        Some(format!("Post this to {}?", self.info.site).into())
    }
}

/// Run `run` in the browser pane: what the ⌃⌘P palette calls for a macro
/// (after `Host::macro_entry` re-checked the grant and
/// `extension/macro.prepare` shaped the text). Shows the Preview sheet
/// first; nothing is loaded or typed before the user continues.
pub fn start(view: &mut MainView, run: MacroRun, window: &mut Window, cx: &mut Context<MainView>) {
    view.macro_start(run, window, cx);
}

/// `<data dir>/extensions/<ext>/macro.log`.
pub fn log_path(data_dir: &Path, ext: &str) -> PathBuf {
    data_dir.join("extensions").join(ext).join("macro.log")
}

/// Append `line` to the extension's `macro.log` (keeping the last
/// [`runner::LOG_LINES`]).
pub fn append_log(data_dir: &Path, ext: &str, line: &str) {
    let path = log_path(data_dir, ext);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let _ = std::fs::write(&path, runner::ring_append(&old, line, runner::LOG_LINES));
}

/// `BLYGGER_DEMO=br-macro` (or `br-macro-ext`) in a debug build: the sheets answer themselves
/// (the smoke test). Never in a release build.
pub(crate) fn demo_auto() -> bool {
    cfg!(debug_assertions)
        && matches!(
            crate::dev_flags::get().demo.scene,
            Some(crate::scenes::Scene::BrMacro | crate::scenes::Scene::BrMacroExt)
        )
}

/// The pane, the sheets and the clipboard, as the runner's [`Page`].
struct UiPage<'a> {
    this: WeakEntity<MainView>,
    cx: &'a mut AsyncWindowContext,
    t0: Instant,
    stop: Rc<Cell<bool>>,
    edit_commands: bool,
    /// The user's clipboard before the run (`Some(None)`: it was empty).
    saved: Option<Option<ClipboardItem>>,
    /// The extension and macro (for trace entries in `macro.log`).
    ext: String,
    macro_id: String,
}

/// `BLYGGER_MACRO_TRACE=1`: `macro.log` gets the page's outline after every
/// step (tags, classes, roles, aria labels, button labels; never the text).
pub(crate) fn tracing() -> bool {
    crate::dev_flags::get().browser.macro_trace
}

impl Page for UiPage<'_> {
    async fn eval(&mut self, op: &Op) -> Option<Reply> {
        let (tx, rx) = async_channel::bounded::<String>(2);
        let js = js::call(op);
        // Typing (or getting ready to type) in the page: never folded.
        let types = matches!(
            op,
            Op::Focus { .. } | Op::Prep { .. } | Op::Exec { .. } | Op::Synth { .. }
        );
        let sent = self
            .this
            .update(self.cx, |v, cx| {
                if types {
                    v.macro_unfold(cx);
                }
                v.browser.with(|s| s.eval_json(&js, tx.clone())).is_some()
            })
            .unwrap_or(false);
        if !sent {
            return None;
        }
        // A page that never answers (it's navigating) mustn't hang the run.
        let timer = self.cx.background_executor().timer(EVAL_TIMEOUT);
        self.cx
            .background_executor()
            .spawn(async move {
                timer.await;
                let _ = tx.try_send("null".into());
            })
            .detach();
        Reply::parse(&rx.recv().await.ok()?)
    }

    fn state(&mut self) -> Option<PageState> {
        self.this
            .update(self.cx, |v, cx| v.browser_run_state(cx))
            .ok()
            .flatten()
    }

    fn load(&mut self, url: &str) {
        let url = url.to_string();
        self.edit_commands = self
            .this
            .update_in(self.cx, |v, window, cx| {
                v.browser_run_open(&url, window, cx);
                v.browser.with(|s| s.has_edit_commands()).unwrap_or(false)
            })
            .unwrap_or(false);
    }

    fn focus_page(&mut self) {
        let _ = self.this.update(self.cx, |v, cx| {
            v.macro_unfold(cx);
            v.browser.with(|s| s.focus_page())
        });
    }

    fn paste(&mut self) {
        let _ = self.this.update(self.cx, |v, cx| {
            v.macro_unfold(cx);
            v.browser.with(|s| s.edit_command("paste:"))
        });
    }

    fn has_edit_commands(&self) -> bool {
        self.edit_commands
    }

    fn now(&self) -> Duration {
        self.t0.elapsed()
    }

    async fn sleep(&mut self, d: Duration) {
        self.cx.background_executor().timer(d).await;
    }

    fn save_clipboard(&mut self) {
        if self.saved.is_none() {
            self.saved = Some(
                self.cx
                    .update(|_, cx| cx.read_from_clipboard())
                    .ok()
                    .flatten(),
            );
        }
    }

    fn set_clipboard(&mut self, text: &str) {
        let item = ClipboardItem::new_string(text.to_string());
        let _ = self.cx.update(|_, cx| cx.write_to_clipboard(item));
    }

    fn restore_clipboard(&mut self) {
        if let Some(prev) = self.saved.take() {
            let item = prev.unwrap_or_else(|| ClipboardItem::new_string(String::new()));
            let _ = self.cx.update(|_, cx| cx.write_to_clipboard(item));
        }
    }

    fn stopped(&self) -> bool {
        self.stop.get()
    }

    async fn preview(&mut self, p: Preview) -> Option<String> {
        let (tx, rx) = async_channel::bounded(1);
        self.this
            .update_in(self.cx, |v, window, cx| {
                v.macro_show_preview(p, tx, window, cx)
            })
            .ok()?;
        rx.recv().await.ok().flatten()
    }

    async fn confirm(&mut self, c: Confirm) -> PostChoice {
        let (tx, rx) = async_channel::bounded(1);
        if self
            .this
            .update_in(self.cx, |v, window, cx| {
                v.macro_show_post(c, tx, window, cx)
            })
            .is_err()
        {
            return PostChoice::Cancel;
        }
        rx.recv().await.unwrap_or(PostChoice::Cancel)
    }

    fn tracing(&self) -> bool {
        tracing()
    }

    fn trace(&mut self, lines: &[String]) {
        let dir = self.this.update(self.cx, |v, _| v.browser_data_dir());
        if let Ok(Some(dir)) = dir {
            let time = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
            append_log(
                &dir,
                &self.ext,
                &runner::trace_entry(&time, &self.macro_id, lines),
            );
        }
    }

    fn captured(&mut self, url: &str) {
        let url = url.to_string();
        let _ = self.this.update(self.cx, |v, _| {
            v.browser.automation.captured = Some(url); // --- syndication ---
        });
    }

    fn progress(&mut self, index: usize, step: &blyg_ext::recipe::Step) {
        if demo_auto() || crate::dev_flags::get().timing {
            println!(
                "macro-step {} {} {}",
                index + 1,
                step.name(),
                step.selector().unwrap_or("")
            );
        }
    }
}

impl MainView {
    /// See [`start`].
    pub(crate) fn macro_start(
        &mut self,
        run: MacroRun,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.browser.automation.running() {
            return self.show_toast(
                "A macro is already running in the browser pane",
                Some("Stop it in the pane's bar first".into()),
                cx,
            );
        }
        if let Err(e) = blyg_ext::recipe::check_macro(&run.spec, std::slice::from_ref(&run.site)) {
            return self.show_toast(format!("{}: {e}", run.site.title), None, cx);
        }
        let key = run.pace_key();
        let min = run.site.min_interval();
        if let Some(left) = self
            .browser
            .automation
            .pacing
            .wait_left(&key, min, Instant::now())
        {
            if demo_auto() {
                println!("macro-too-soon wait_s={}", left.as_secs().max(1));
            }
            return self.show_toast(
                format!(
                    "{}: wait {} s before posting there again",
                    run.site.title,
                    left.as_secs().max(1)
                ),
                Some("min-interval in the extension's site settings".into()),
                cx,
            );
        }
        // The site's shield off for this run only.
        if !run.site.content_blocking
            && let Some(host) = super::host_of(&run.site.origin)
        {
            self.browser
                .automation
                .run_unblocked
                .borrow_mut()
                .insert(host);
            self.browser.with(|s| s.refresh_blocking());
        }
        let stop = Rc::new(Cell::new(false));
        self.browser.automation.running = Some(Running {
            stop: stop.clone(),
            before: (self.browser.open, self.browser.mode),
            shown: false,
            touched: false,
            sample: false,
        });
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let mut page = UiPage {
                this: this.clone(),
                cx,
                t0: Instant::now(),
                stop,
                edit_commands: false,
                saved: None,
                ext: run.ext.clone(),
                macro_id: run.spec.id.clone(),
            };
            let out = runner::run(&mut page, &run).await;
            let _ = this.update_in(cx, |v, window, cx| v.macro_finished(&run, out, window, cx));
        })
        .detach();
    }

    /// Stop the running macro (the pane's ■ Stop): nothing more is typed or
    /// clicked.
    pub(crate) fn macro_stop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(r) = &self.browser.automation.running {
            r.stop.set(true);
        }
        self.browser.automation.tour_sample(false); // --- onboarding ---
        if self.macro_sheet_open() {
            self.close_sheet(window, cx);
        }
    }

    fn macro_finished(
        &mut self,
        run: &MacroRun,
        out: Outcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ran = self.browser.automation.running.take();
        if self.macro_sheet_open() {
            self.close_sheet(window, cx);
        }
        if let Some(host) = super::host_of(&run.site.origin)
            && self
                .browser
                .automation
                .run_unblocked
                .borrow_mut()
                .remove(&host)
        {
            self.browser.with(|s| s.refresh_blocking());
        }
        if out.counts_as_post() {
            self.browser
                .automation
                .pacing
                .record(&run.pace_key(), Instant::now());
        }
        // --- syndication --- a post went out (or may have): offer to list
        // the copy once it's on screen.
        let copy =
            run.copy_of
                .as_ref()
                .filter(|_| out.counts_as_post())
                .map(
                    |(id, version, title)| crate::app::syndication::PendingCopy {
                        id: id.clone(),
                        version: *version,
                        title: title.clone(),
                        ext: run.ext.clone(),
                        site_title: run.site.title.clone(),
                        origin: run.site.origin.clone(),
                        home: run.site.home.clone(),
                    },
                );
        let captured = self.browser.automation.captured.take();
        let offer_copy = copy.is_some();
        let listed = self.syndication_after_macro(copy, captured);
        let was_listed = listed.is_some(); // --- auto cross-post ---
        if let Some(dir) = self.browser_data_dir() {
            let time = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
            append_log(&dir, &run.ext, &runner::log_line(&time, run, &out));
        }
        if demo_auto() || crate::dev_flags::get().timing {
            match &out {
                Outcome::Posted { message, via } => {
                    println!("macro-posted via={} {message:?}", via.name())
                }
                o => println!("macro-outcome {}", o.log_text()),
            }
        }
        let site = &run.site.title;
        let (text, sub): (String, Option<String>) = match &out {
            Outcome::Posted { message, .. } => (message.clone(), None),
            Outcome::Handed { manual: false } => (
                format!("The text is in the {site} box"),
                Some("Click Post in the pane when you're ready".into()),
            ),
            Outcome::Handed { manual: true } => (
                format!("{site}: the box didn't take the text"),
                Some(
                    crate::keymap::hint(
                        "It's on the clipboard: paste it (⌘V), then click Post yourself",
                    )
                    .into(),
                ),
            ),
            Outcome::Cancelled {
                after_submit: false,
            } => ("Cancelled. Nothing was posted.".into(), None),
            Outcome::Cancelled { after_submit: true } => (
                format!("{site}: stopped after Post was clicked"),
                Some("It may have been posted: check the pane".into()),
            ),
            Outcome::Failed(e) => {
                let step = run.spec.steps.get(e.step.saturating_sub(1));
                (
                    e.headline(&run.site, step),
                    Some(e.detail(&run.spec.tested)),
                )
            }
        };
        // --- syndication ---
        let sub = match sub {
            None if listed.is_some() => listed
                .map(|host| format!("Listed on your post as its copy on {host} · no new version")),
            None if offer_copy => Some(
                "Open the copy in the pane, then ＋ Record copy lists it on your post".to_string(),
            ),
            s => s,
        };
        // --- auto cross-post --- the next chosen site, or why the rest stopped.
        let sub = match (
            self.auto_crosspost_after_run(
                crate::app::extensions::auto_crosspost::Ran {
                    post: run.copy_of.as_ref().map(|c| &c.0),
                    ext: &run.ext,
                    macro_id: &run.spec.id,
                },
                &out,
                was_listed,
                window,
                cx,
            ),
            sub,
        ) {
            (Some(rest), Some(s)) => Some(format!("{s} · {rest}")),
            (Some(rest), None) => Some(rest),
            (None, s) => s,
        };
        self.show_toast(text, sub.map(Into::into), cx);
        if let Some(r) = ran {
            self.macro_restore_pane(&r, &out, window, cx);
        }
        cx.notify();
    }

    /// The run is over: the pane goes back to how the user had it (folded
    /// again if it was folded), unless they folded or unfolded it during the
    /// run, or the outcome needs the page: the text is waiting for them to
    /// click Post themselves, the run failed (signed out, a step missed), or
    /// it stopped after Post was clicked (check whether it posted).
    fn macro_restore_pane(
        &mut self,
        r: &Running,
        out: &Outcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (was_open, mode) = r.before;
        let needs_page = matches!(
            out,
            Outcome::Handed { .. } | Outcome::Failed(_) | Outcome::Cancelled { after_submit: true }
        );
        // --- syndication --- the copy is recorded from the pane.
        let needs_page = needs_page || self.browser.automation.copy.is_some();
        if r.touched || needs_page || was_open || !self.browser.open {
            return;
        }
        self.close_browser(window, cx);
        self.browser.mode = mode;
    }

    /// The run is about to type in the page, or asks the user to check it
    /// (the Post sheet): a folded pane comes back, because a macro only
    /// fills in the pane the user watches. Navigating and waiting go on
    /// folded.
    pub(crate) fn macro_unfold(&mut self, cx: &mut Context<Self>) {
        if self.browser.automation.folded_run(self.browser.open) {
            self.browser_reveal(cx);
        }
    }

    fn macro_show_preview(
        &mut self,
        info: Preview,
        reply: async_channel::Sender<Option<String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = info.payload.clone();
        let editor = cx.new(|cx| {
            let mut s = TextareaState::new(window, cx).soft_wrap(true);
            s.set_value(text, window, cx);
            crate::a11y::text_field(&mut s, "macro.text", "Text to post");
            s
        });
        self._subs.push(cx.subscribe_in(
            &editor,
            window,
            |this, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter {
                    secondary: true, ..
                } = ev
                {
                    this.macro_preview_answer(true, window, cx);
                }
            },
        ));
        // The sheet's keys, not the page's (it may sit beside the pane).
        self.browser.with(|s| s.focus_parent());
        editor.update(cx, |s, cx| s.focus(window, cx));
        self.sheet.open(PreviewSheet {
            info,
            editor,
            reply,
        });
        cx.notify();
        if demo_auto() {
            self.macro_demo_answer("preview", window, cx);
        }
    }

    /// Continue (`true`) or Cancel on the Preview sheet.
    pub(crate) fn macro_preview_answer(
        &mut self,
        go: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.sheet.take::<PreviewSheet>() else {
            return;
        };
        let text = s.editor.read(cx).value().to_string();
        let _ = s.reply.try_send(go.then_some(text));
        self.focus_after_sheet(window, cx);
        cx.notify();
    }

    pub(crate) fn macro_show_post(
        &mut self,
        info: Confirm,
        reply: async_channel::Sender<PostChoice>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The user checks the page beside this sheet: a folded pane comes
        // back. ⏎ and esc are the sheet's, not the composer's.
        self.macro_unfold(cx);
        self.browser.with(|s| s.focus_parent());
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.sheet.open(PostSheet { info, focus, reply });
        cx.notify();
        if demo_auto() {
            self.macro_demo_answer("post", window, cx);
        }
    }

    /// The Post sheet's answer.
    pub(crate) fn macro_post_answer(
        &mut self,
        choice: PostChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.sheet.take::<PostSheet>() else {
            return;
        };
        let _ = s.reply.try_send(choice);
        if choice != PostChoice::Post {
            self.focus_after_sheet(window, cx);
        }
        cx.notify();
    }

    /// `BLYGGER_DEMO=br-macro`: answer the sheet on screen after a moment
    /// (saving a frame of it first when `BLYGGER_SNAPSHOT_DIR` is set, in
    /// a snapshot build).
    fn macro_demo_answer(
        &mut self,
        which: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dir = crate::dev_flags::get().snapshot.dir.clone();
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(700))
                .await;
            // `BLYGGER_DEMO_HOLD_MS`: the sheet stays up longer (a window
            // screenshot); with `BLYGGER_DEMO_FOLD=1`, the Post sheet's pane
            // is folded for that time and unfolded again (⇧⌘B both ways).
            let hold = crate::dev_flags::get().demo.hold_ms;
            let fold = which == "post" && crate::dev_flags::get().demo.fold;
            if hold > 0 {
                println!("macro-hold {which}");
                cx.background_executor()
                    .timer(Duration::from_millis(hold))
                    .await;
            }
            if fold {
                let _ = this.update_in(cx, |v, window, cx| {
                    v.toggle_browser(&super::ToggleBrowser, window, cx);
                    println!(
                        "macro-folded open={} running={} alive={}",
                        v.browser.open,
                        v.browser.automation.running(),
                        v.browser.alive()
                    );
                });
                cx.background_executor()
                    .timer(Duration::from_millis(hold.max(500)))
                    .await;
                let _ = this.update_in(cx, |v, window, cx| {
                    v.toggle_browser(&super::ToggleBrowser, window, cx);
                    println!("macro-unfolded open={}", v.browser.open);
                });
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
            }
            if let Some(dir) = dir {
                for _ in 0..2 {
                    let _ = cx.update(|window, cx| window.draw(cx).clear(cx));
                    cx.background_executor()
                        .timer(Duration::from_millis(300))
                        .await;
                }
                let _ = cx.update(|window, cx| {
                    window.draw(cx).clear(cx);
                    let path = format!("{dir}/macro-{which}.png");
                    crate::app::reading::demo::snap::save_frame(window, &path);
                });
            }
            let _ = this.update_in(cx, |v, window, cx| {
                println!("macro-sheet {which}");
                match (
                    which,
                    v.sheet.is::<PreviewSheet>(),
                    v.sheet.get::<PostSheet>(),
                ) {
                    ("preview", true, _) => v.macro_preview_answer(true, window, cx),
                    ("post", _, Some(s)) => {
                        println!(
                            "macro-readback differs={} {:?}",
                            s.info.differs, s.info.read_back
                        );
                        v.macro_post_answer(PostChoice::Post, window, cx)
                    }
                    _ => {}
                }
            });
        })
        .detach();
    }

    // ------------------------------------------------------------ sheets

    /// The Preview sheet's body (its width and content).
    pub(crate) fn render_macro_preview(
        &self,
        s: &PreviewSheet,
        cx: &mut Context<Self>,
    ) -> (f32, AnyElement) {
        let p = self.palette;
        let theme = &*self.theme;
        let info = &s.info;
        let unverified = info.tested.trim().eq_ignore_ascii_case("unverified");
        let chars = s.editor.read(cx).value().chars().count();
        let host = info
            .origin
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .to_string();
        let body = crate::a11y::sheet_body("macro.preview")
            .key_context(SHEET_CONTEXT)
            .on_action(cx.listener(|this, _: &MacroContinue, window, cx| {
                this.macro_preview_answer(true, window, cx)
            }))
            .on_action(cx.listener(|this, _: &MacroCancel, window, cx| {
                this.macro_preview_answer(false, window, cx)
            }))
            .child(
                div()
                    .mb(px(6.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .ui_text(TextSize::Body)
                    .child(info.title.clone()),
            )
            .child(
                div()
                    .mb(px(8.))
                    .text_color(p.muted)
                    .line_height(relative(1.45))
                    .child(format!(
                        "Burrow opens {host} in the browser pane, puts this text in the \
                         box, and asks you again before it clicks Post. Edit it here."
                    )),
            )
            .child(
                div()
                    .id("macro-tested")
                    .debug_selector(|| "macro-tested".into())
                    .mb(px(10.))
                    .px(px(10.))
                    .py(px(6.))
                    .corner(theme.radii().control)
                    .border_1()
                    .when(unverified, |d| {
                        d.border_color(p.amber)
                            .bg(p.amber.opacity(0.14))
                            .text_color(p.ink)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!(
                                "⚠ Unverified recipe: its selectors for {} haven't been \
                                 checked by hand. Watch the pane.",
                                info.site
                            ))
                    })
                    .when(!unverified, |d| {
                        d.border_color(p.line).text_color(p.muted).child(format!(
                            "Recipe last checked {} (tested in extension.toml)",
                            info.tested.trim()
                        ))
                    }),
            )
            .when_some(info.note.clone(), |d, n| {
                d.child(div().mb(px(6.)).text_color(p.muted).child(n))
            })
            .child(
                crate::theme_ext::field_box(div(), theme)
                    .h(px(150.))
                    .px(px(10.))
                    .py(px(8.))
                    .ui_text(TextSize::Emphasis)
                    .child(crate::theme_ext::area(&s.editor, &p)),
            )
            .child(
                div()
                    .mt(px(4.))
                    .ui_text(TextSize::Label)
                    .text_color(p.muted)
                    .child(format!("{chars} characters")),
            )
            .child(
                div()
                    .mt(px(12.))
                    .flex()
                    .gap(px(14.))
                    .text_color(p.muted)
                    .child(
                        crate::a11y::button("macro.continue", "Continue")
                            .map(|d| sheet_key_in(d, theme, crate::keymap::hint("⌘⏎"), "continue"))
                            .debug_selector(|| "macro-continue".into())
                            .cursor_pointer()
                            .text_color(p.over_text())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.macro_preview_answer(true, window, cx)
                            })),
                    )
                    .child(
                        crate::a11y::button("macro.cancel", "Cancel")
                            .map(|d| sheet_key_in(d, theme, "esc", "cancel"))
                            .debug_selector(|| "macro-cancel".into())
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.macro_preview_answer(false, window, cx)
                            })),
                    ),
            );
        (500., body.into_any_element())
    }

    /// The Post sheet's body.
    pub(crate) fn render_macro_post(
        &self,
        s: &PostSheet,
        cx: &mut Context<Self>,
    ) -> (f32, AnyElement) {
        let p = self.palette;
        let theme = &*self.theme;
        let info = &s.info;
        let shown = if info.read_back.trim().is_empty() {
            "(the box is empty)".to_string()
        } else {
            info.read_back.clone()
        };
        let body = crate::a11y::sheet_body("macro.post-sheet")
            .key_context(SHEET_CONTEXT)
            .track_focus(&s.focus)
            .on_action(cx.listener(|this, _: &MacroPost, window, cx| {
                this.macro_post_answer(PostChoice::Post, window, cx)
            }))
            .on_action(cx.listener(|this, _: &MacroCancel, window, cx| {
                this.macro_post_answer(PostChoice::Cancel, window, cx)
            }))
            .child(
                div()
                    .mb(px(6.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .ui_text(TextSize::Body)
                    .child(format!("Post this to {}?", info.site)),
            )
            .child(
                div()
                    .mb(px(8.))
                    .text_color(if info.differs { p.warn_text() } else { p.muted })
                    .line_height(relative(1.45))
                    .child(if info.differs {
                        "The box holds something other than the text you previewed. Check it \
                         in the pane before posting."
                    } else {
                        "This is what the box on the page holds now."
                    }),
            )
            .child(
                div()
                    .id("macro-readback")
                    .debug_selector(|| "macro-readback".into())
                    .max_h(px(180.))
                    .scrolls_y()
                    .px(px(10.))
                    .py(px(8.))
                    .corner(theme.radii().control)
                    .border_1()
                    .border_color(if info.differs { p.warn } else { p.line })
                    .bg(if info.differs {
                        p.warn.opacity(0.08)
                    } else {
                        p.panel()
                    })
                    .text_color(if info.differs { p.warn_text() } else { p.ink })
                    .whitespace_normal()
                    .line_height(relative(1.45))
                    .child(shown),
            )
            .child(
                div()
                    .mt(px(12.))
                    .flex()
                    .flex_wrap()
                    .gap(px(14.))
                    .text_color(p.muted)
                    .child(
                        crate::a11y::button("macro.post", "Post")
                            .map(|d| sheet_key_in(d, theme, "⏎", "post"))
                            .debug_selector(|| "macro-post".into())
                            .cursor_pointer()
                            .text_color(p.over_text())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.macro_post_answer(PostChoice::Post, window, cx)
                            })),
                    )
                    .child(
                        crate::a11y::button("macro.myself", "I'll click Post myself")
                            .debug_selector(|| "macro-myself".into())
                            .cursor_pointer()
                            .child("I'll click Post myself")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.macro_post_answer(PostChoice::Myself, window, cx)
                            })),
                    )
                    .child(
                        crate::a11y::button("macro.post-cancel", "Cancel")
                            .map(|d| sheet_key_in(d, theme, "esc", "cancel"))
                            .debug_selector(|| "macro-post-cancel".into())
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.macro_post_answer(PostChoice::Cancel, window, cx)
                            })),
                    ),
            );
        (500., body.into_any_element())
    }
}

/// The narrowest room left of the pane that a macro sheet sits in; with
/// less, it drops over the pane as other sheets do.
pub const SHEET_ROOM_MIN: f32 = 360.;

impl MainView {
    /// The Preview or the Post sheet is up.
    pub(crate) fn macro_sheet_open(&self) -> bool {
        self.sheet.is::<PreviewSheet>() || self.sheet.is::<PostSheet>()
    }

    /// Where the Preview or Post sheet sits: beside the open side pane, over
    /// the app's content, so the page stays in view (`Some(the pane's
    /// width)`, the sheet's right margin). `None`: centred over the window
    /// as other sheets are (the pane full width, folded, or the window too
    /// narrow); the web view then hides under it.
    pub(crate) fn macro_sheet_right(&self) -> Option<Pixels> {
        if !self.macro_sheet_open() {
            return None;
        }
        let b = &self.browser;
        if !b.open || b.mode != super::OpenMode::Slide {
            return None;
        }
        let width = b.viewport_width();
        let left = b.left_edge(width - self.side_room());
        (f32::from(left) >= SHEET_ROOM_MIN).then(|| width - left)
    }

    /// The status bar's "macro running" mark while the user has the pane
    /// folded: a click (or ⇧⌘B) unfolds it.
    pub(crate) fn render_macro_status(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.browser.automation.folded_run(self.browser.open) {
            return None;
        }
        let p = self.palette.on_status();
        Some(
            crate::a11y::button("macro.folded", "A macro is running: show the browser pane")
                .shortcut_of("ToggleBrowser")
                .debug_selector(|| "macro-folded".into())
                .flex()
                .items_center()
                .gap(px(5.))
                .cursor_pointer()
                .hit_tall(18.5)
                .text_color(self.palette.on_status_text(p.accent))
                .hover(|s| s.text_color(p.ink))
                .tooltip(|_, cx| {
                    cx.new(|_| {
                        crate::app::reading::Tip(
                            crate::keymap::hint(
                                "A macro is running in the folded browser pane: show it  ⇧⌘B",
                            )
                            .into(),
                        )
                    })
                    .into()
                })
                .on_click(cx.listener(|this, _, window, cx| {
                    this.toggle_browser(&super::ToggleBrowser, window, cx)
                }))
                .child(div().size(px(6.)).capsule().bg(p.accent))
                .child("macro running · show pane")
                .into_any_element(),
        )
    }
}

/// A key and what it does, as the other sheets show them, drawn in `d`
/// (a button the call site built).
fn sheet_key_in<E: Styled + ParentElement>(
    d: E,
    theme: &crate::theme::Theme,
    k: &'static str,
    label: &'static str,
) -> E {
    d.flex()
        .items_center()
        .gap(px(5.))
        .child(
            crate::theme_ext::kbd(div(), theme)
                .px(px(6.))
                .py(px(1.))
                .min_w(px(20.))
                .flex()
                .justify_center()
                .font_weight(FontWeight::MEDIUM)
                .ui_text(TextSize::Label)
                .child(k),
        )
        .child(label)
}

impl MainView {
    /// The publish toast's " · ⌃⌘P to cross-post": a running extension has
    /// a granted macro for a published post.
    pub(crate) fn macro_cross_post_hint(&self) -> bool {
        self.ext.host.as_ref().is_some_and(|h| {
            h.macros()
                .iter()
                .any(|m| m.spec.when == blyg_ext::protocol::When::Published)
        })
    }

    /// `BLYGGER_DEMO=br-macro` (debug builds; `scripts/browser-macro-check.sh`):
    /// built-in test macros against the fixture site at `BLYGGER_DEMO_URL`
    /// (served on 127.0.0.1, never a real site), the sheets answering
    /// themselves. Signed out first, then signed in by the fixture's own
    /// button, then posted; again at once (min-interval); the feed shape
    /// (a prompt opening a modal composer, home.html); `/notes`, which
    /// redirects to the page the pane is already on; a password field
    /// (refused); a page that goes to another origin (off-origin).
    pub(crate) fn macro_demo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !demo_auto() {
            return;
        }
        let Some(base) = crate::dev_flags::get().demo.url.clone() else {
            eprintln!("br-macro: set BLYGGER_DEMO_URL to the fixture site");
            return;
        };
        let base = base.trim_end_matches('/').to_string();
        let Some(origin) = blyg_core::config::parse::url_origin(&base) else {
            eprintln!("br-macro: {base} isn't an http(s) URL");
            return;
        };
        let runs = demo_runs(&base, &origin);
        cx.spawn_in(window, async move |this, cx| {
            let exec = cx.background_executor().clone();
            let pause = |ms| exec.timer(Duration::from_millis(ms));
            pause(300).await;
            for (label, run) in runs {
                if label == "sign-in" {
                    // The fixture's own sign-in button (a session cookie).
                    let url = format!("{base}/login.html");
                    let _ = this.update_in(cx, |v, window, cx| {
                        v.open_url_in_app(&url, super::OpenMode::Slide, window, cx)
                    });
                    pause(1500).await;
                    let _ = this.update(cx, |v, _| {
                        v.browser.with(|s| {
                            s.probe(
                                "(document.getElementById('sign-in').click(), 'signed-in')",
                                "macro-demo",
                            )
                        })
                    });
                    pause(1500).await;
                    continue;
                }
                println!("macro-run {label}");
                let _ = this.update_in(cx, |v, window, cx| v.macro_start(run, window, cx));
                for _ in 0..600 {
                    pause(100).await;
                    let busy = this
                        .update(cx, |v, _| v.browser.automation.running())
                        .unwrap_or(false);
                    if !busy {
                        break;
                    }
                }
                if matches!(label, "post" | "feed" | "redirect") {
                    pause(500).await;
                    println!("macro-dom-of {label}");
                    let _ = this.update(cx, |v, _| {
                        v.browser.with(|s| {
                            s.probe(
                                "JSON.stringify([...document.querySelectorAll('#posted li')]\
                                 .map(li => li.innerText))",
                                "macro-dom-posted",
                            )
                        })
                    });
                }
                pause(800).await;
            }
            let _ = this.update(cx, |v, _| {
                v.browser.with(|s| {
                    s.probe(
                        "(document.cookie = 'fixture_session=; max-age=0; path=/', 'signed-out')",
                        "macro-demo",
                    )
                })
            });
            pause(500).await;
            println!("macro-demo-done");
            let _ = this.update(cx, |_, cx| cx.quit());
        })
        .detach();
    }
}

/// The demo's runs, in order (`sign-in` is the demo's own step, not a run).
fn demo_runs(base: &str, origin: &str) -> Vec<(&'static str, MacroRun)> {
    use blyg_ext::protocol::{MacroSpec, SiteSpec, When};
    use blyg_ext::recipe::{self, Step};
    let site = |id: &str, min: Option<&str>| SiteSpec {
        id: id.into(),
        title: "Fixture Notes".into(),
        origin: origin.into(),
        home: format!("{base}/login.html"),
        signed_out: Some("a.sign-in".into()),
        content_blocking: false,
        min_interval: min.map(String::from),
    };
    let pm = "div.pm[contenteditable='true']".to_string();
    let spec = |id: &str, site: &str, steps: Vec<Step>| MacroSpec {
        id: id.into(),
        title: "Cross-post to Fixture Notes…".into(),
        detail: String::new(),
        site: site.into(),
        when: When::Published,
        template: recipe::DEFAULT_TEMPLATE.into(),
        tested: "unverified".into(),
        steps,
    };
    let note_steps = |url: String| {
        vec![
            Step::Open { url },
            Step::WaitFor {
                selector: pm.clone(),
                text: None,
                empty: false,
                absent: false,
                timeout: Some("10s".into()),
            },
            Step::Focus {
                selector: pm.clone(),
            },
            Step::Insert {
                selector: pm.clone(),
            },
            Step::Submit {
                selector: "button".into(),
                text: Some("Post".into()),
            },
            Step::WaitFor {
                selector: pm.clone(),
                text: None,
                empty: true,
                absent: false,
                timeout: Some("10s".into()),
            },
            Step::Done {
                text: "Posted to Fixture Notes".into(),
            },
        ]
    };
    let payload = recipe::expand(
        recipe::DEFAULT_TEMPLATE,
        &recipe::Vars {
            title: "Tide pools".into(),
            excerpt: "Tide pools are small oceans that forget, twice a day, that they \
                      belong to a larger one."
                .into(),
            permalink: "https://blyg.example.com/f/tide-pools/".into(),
        },
    );
    let notes = MacroRun::new(
        "demo",
        site("fixture", Some("60s")),
        spec(
            "fixture-note",
            "fixture",
            note_steps(format!("{base}/notes.html")),
        ),
        payload.clone(),
    );
    let login = MacroRun::new(
        "demo",
        site("fixture-login", None),
        spec(
            "fixture-password",
            "fixture-login",
            vec![
                Step::Open {
                    url: format!("{base}/login.html"),
                },
                Step::Insert {
                    selector: "input[type=password]".into(),
                },
                Step::Submit {
                    selector: "#sign-in".into(),
                    text: None,
                },
                Step::Done {
                    text: "never".into(),
                },
            ],
        ),
        payload.clone(),
    );
    let away = MacroRun::new(
        "demo",
        site("fixture-away", None),
        spec(
            "fixture-away",
            "fixture-away",
            note_steps(format!("{base}/notes.html?away=1")),
        ),
        payload.clone(),
    );
    // The bundled cross-post's shape: a home feed whose prompt opens a modal
    // composer (home.html). Then /notes, which the fixture server
    // redirects to home.html: the page the pane is already on.
    let feed_steps = |url: String| {
        let prompt = "[role='button'], button, div".to_string();
        let editor = blyg_ext_crosspost::EDITOR.to_string();
        let wait = |selector: String, text: Option<&str>, absent: bool| Step::WaitFor {
            selector,
            text: text.map(String::from),
            empty: false,
            absent,
            timeout: Some("10s".into()),
        };
        let mind = "What's on your mind?";
        vec![
            Step::Open { url },
            wait(prompt.clone(), Some(mind), false),
            Step::Click {
                selector: prompt,
                text: Some(mind.into()),
            },
            wait(editor.clone(), None, false),
            Step::Focus {
                selector: editor.clone(),
            },
            Step::Insert {
                selector: editor.clone(),
            },
            Step::Submit {
                selector: "[role='dialog'] button, [aria-modal='true'] button".into(),
                text: Some("Post".into()),
            },
            wait(editor, None, true),
            Step::Done {
                text: "Posted to Fixture Notes".into(),
            },
        ]
    };
    let feed = MacroRun::new(
        "demo",
        site("fixture-feed", None),
        spec(
            "fixture-feed",
            "fixture-feed",
            feed_steps(format!("{base}/home.html")),
        ),
        payload.clone(),
    );
    let redirect = MacroRun::new(
        "demo",
        site("fixture-redirect", None),
        spec(
            "fixture-redirect",
            "fixture-redirect",
            feed_steps(format!("{base}/notes")),
        ),
        payload,
    );
    vec![
        ("signed-out", notes.clone()),
        ("sign-in", notes.clone()),
        ("post", notes.clone()),
        ("too-soon", notes),
        ("feed", feed),
        ("redirect", redirect),
        ("refused", login),
        ("off-origin", away),
    ]
}
