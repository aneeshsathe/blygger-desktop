//! The main window's AI UI: ⌃⌘G / ⌃⇧⌘G, the helper palette, the shorten and
//! proofread proposals, the publish-without-disclosure warning, the
//! "generating… (codex)" status, and Settings › AI.
//!
//! This file is a child module of `app` (declared there with `#[path]`) so
//! it can use the window's state; `app.rs` only carries small hooks into it.
//! The UI-free logic is in `crate::ai`.
//!
//! Providers run on their own thread (they block: HTTP streams, CLI
//! children). esc sets the shared cancel flag, which kills a CLI child; a
//! result that arrives after esc or the timeout is thrown away.

use std::sync::Arc;

use blyg_ai::prompts::{self, Suggestion};
use blyg_ai::{AccountRow, CancelFlag, Provider, ProviderKind, ProviderStatus};
use blyg_core::{Item, Kind, LocalId, ReadingItem, ScopeProvenance};
use gpui_kit::base::input::{Escape, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::MainView;
use crate::a11y::A11y as _;
use crate::a11y::Scrolls as _;
use crate::ai::generate::{self, Under};
use crate::ai::palette::{self, Action};
use crate::ai::settings as ais;
use crate::ai::{self, AiGenerate, AiShorten, Failure, Picked};
use crate::theme::Rule;
use crate::theme_ext::Round as _;
use crate::type_scale::{TextSize, UiText as _, len}; // --- themes --- dividers

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
// --- studio 0.71 --- ⌃⌘G with Burrow's own provider reads the links first.
#[cfg(test)]
#[path = "hydrate_tests.rs"]
mod hydrate_tests;
// --- studio 0.71 --- ⌃⌘G on the blyg, its checkpoint and what it read.
#[path = "checkpoint.rs"]
pub(crate) mod checkpoint;
use crate::scenes::Scene;
use crate::theme_ext::Selected;

/// Per-window AI state (a field of `MainView`).
#[derive(Default)]
pub struct AiView {
    job: Option<Job>,
    job_seq: usize,
    overlay: Option<Overlay>,
    /// The next `after_edit` save of exactly this text carries this
    /// provenance (set just before a generated splice into the editor).
    pending: Option<(String, Vec<Option<ScopeProvenance>>)>,
    /// One-shot: the user chose "publish anyway" on the disclosure warning.
    publish_anyway: bool,
    /// --- ux 0.29 --- The sheet's scroll, for its "more below" cue.
    scroll: ScrollHandle,
}

struct Job {
    id: usize,
    provider: ProviderKind,
    cancel: CancelFlag,
    /// "generating", "shortening", …
    verb: &'static str,
}

enum Overlay {
    Palette {
        entries: Vec<palette::Entry>,
        selected: usize,
        focus: FocusHandle,
    },
    Shorten {
        item: LocalId,
        before: String,
        after: String,
        model: String,
        len: usize,
        fits: bool,
        focus: FocusHandle,
    },
    Proofread {
        item: LocalId,
        text: String,
        suggestions: Vec<Suggestion>,
        /// The model that made them, named in each fix's scope.
        model: String,
        focus: FocusHandle,
        /// Which fixes the writer keeps, one per suggestion (all, to start).
        chosen: Vec<bool>,
        /// The fix ↑/↓ are on.
        cursor: usize,
        /// The list's scroll: every fix is shown, the cursor's in view.
        scroll: ScrollHandle,
    },
    PublishWarning {
        focus: FocusHandle,
    },
    Settings(Box<SettingsPanel>),
}

struct SettingsPanel {
    focus: FocusHandle,
    rows: Vec<AccountRow>,
    anthropic_key: Entity<InputState>,
    openai_key: Entity<InputState>,
    cf_account: Entity<InputState>,
    cf_token: Entity<InputState>,
    model: Entity<InputState>,
    /// (text, is_error). Never contains a secret.
    message: Option<(String, bool)>,
    /// The "unofficial" note is showing, waiting for "Continue".
    chatgpt_notice: bool,
    /// A ChatGPT browser sign-in is running.
    chatgpt_running: Option<CancelFlag>,
}

/// What finished, carried from the provider thread back to the UI.
enum Done {
    Fill {
        item: LocalId,
        index: usize,
        instruction: String,
        sources: Vec<blyg_core::ProvenanceSource>,
        /// --- studio 0.71 --- the pages read for it (`hydrate`).
        pages: Vec<blyg_core::PageSource>,
        text: String,
        model: String,
    },
    /// The blyg generated and recorded provenance itself. `content_md` is
    /// the working copy it saved (studio 0.27.2), applied to the editor
    /// when it still holds `sent`; without it the item was re-pulled.
    Server {
        item: LocalId,
        sent: String,
        content_md: Option<String>,
        /// The revision the blyg answered with (it goes with `content_md`).
        revision: u64,
    },
    /// --- studio 0.71 --- the blyg couldn't read some links and saved
    /// nothing: ask (`checkpoint.rs`).
    Checkpoint {
        item: LocalId,
        index: usize,
        checkpoint: blyg_core::generate::Checkpoint,
    },
    Shorten {
        item: LocalId,
        before: String,
        outcome: prompts::ShortenOutcome,
    },
    Continue {
        item: LocalId,
        before: String,
        at: usize,
        out: prompts::HelperOutput,
    },
    Outline {
        out: prompts::HelperOutput,
    },
    /// The reply helper's text for the stub thread `item`.
    Reply {
        item: LocalId,
        out: prompts::HelperOutput,
    },
    Proofread {
        item: LocalId,
        text: String,
        suggestions: Vec<Suggestion>,
        model: String,
    },
}

/// How often the UI checks on a provider thread.
const POLL: std::time::Duration = std::time::Duration::from_millis(30);

fn prov(model: &str, sources: Vec<blyg_core::ProvenanceSource>) -> ScopeProvenance {
    ScopeProvenance {
        model: model.to_string(),
        sources,
        pages: vec![],
        at: Some(generate::now_iso()),
        ..Default::default()
    }
}

impl MainView {
    // ------------------------------------------------------------ hooks

    /// esc: cancel a running generation (or close an AI overlay). True if
    /// esc was used.
    pub(super) fn ai_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(job) = self.ai.job.take() {
            job.cancel.cancel();
            self.show_toast(
                "Generation cancelled",
                Some("Nothing was written".into()),
                cx,
            );
            cx.notify();
            return true;
        }
        if self.ai.overlay.is_some() {
            self.ai_close(window, cx);
            return true;
        }
        false
    }

    /// Save an edit from the editor. A generated splice carries its
    /// provenance; an edit that changes the set of TK scopes pushes the
    /// carried-over provenance with it (never a plain save that would let
    /// the server's position-keyed disclosure slide).
    pub(super) fn ai_save_edit(&mut self, id: &LocalId, text: &str) -> blyg_core::Result<()> {
        if let Some((t, scopes)) = self.ai.pending.take()
            && t == text
        {
            return self.backend.save_with_provenance(id, text, &scopes);
        }
        if let Some(item) = self.current.as_ref().filter(|c| &c.local_id == id)
            && let Some(scopes) =
                generate::edit_provenance(&*self.backend, item, &item.content_md, text)
        {
            return self.backend.save_with_provenance(id, text, &scopes);
        }
        // A keystroke: written off the UI thread (`Backend::save_typing`).
        self.backend.save_typing(id, text)
    }

    /// Before the publish sheet: warn if this would publish generated text
    /// without disclosure. True = stop (the warning is showing).
    pub(super) fn ai_publish_guard(
        &mut self,
        item: &Item,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if std::mem::take(&mut self.ai.publish_anyway) {
            return false;
        }
        if !generate::publish_needs_warning(&*self.backend, item) {
            return false;
        }
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.ai.overlay = Some(Overlay::PublishWarning { focus });
        cx.notify();
        true
    }

    pub(super) fn ai_generate(
        &mut self,
        _: &AiGenerate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.ai.overlay, Some(Overlay::Palette { .. })) {
            self.ai_close(window, cx);
            return;
        }
        if self.ai_busy(cx) {
            return;
        }
        let Some(item) = self.current.clone() else {
            self.show_toast(
                crate::keymap::hint("Open a post first, then ⌃⌘G inside [TK]…[/TK]"),
                None,
                cx,
            );
            return;
        };
        let text = self.editor.read(cx).value().to_string();
        let caret = self.editor.read(cx).cursor();
        match generate::under_caret(&text, caret) {
            Under::Scope(index) => self.ai_fill(item, text, index, false, window, cx),
            Under::Malformed => self.show_toast(
                "This TK isn't closed yet",
                Some(crate::keymap::hint("End it with [/TK], then ⌃⌘G again").into()),
                cx,
            ),
            Under::Nothing => self.ai_open_palette(&item, &text, window, cx),
        }
    }

    pub(super) fn ai_shorten(
        &mut self,
        _: &AiShorten,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ai_run(Action::Shorten, window, cx);
    }

    /// The status bar's "generating… (codex) · esc cancels".
    pub(super) fn render_ai_status(&self) -> Option<AnyElement> {
        let job = self.ai.job.as_ref()?;
        let p = self.palette;
        Some(
            div()
                .id("ai-status")
                .flex()
                .items_center()
                .gap(px(6.))
                // --- themes --- on the status bar's own ground.
                .text_color(p.on_status_text(p.accent))
                .child({
                    let dot = div().size(px(7.)).capsule().bg(crate::theme_ext::readable(
                        p.accent,
                        p.status,
                        crate::theme_ext::MARK,
                    ));
                    match crate::app::delight::motion("ai-pulse") {
                        // Under Reduce Motion the dot holds still; the
                        // words beside it say the job is running.
                        crate::app::delight::Motion::Still => dot.into_any_element(),
                        crate::app::delight::Motion::Moving => dot
                            .with_animation(
                                "ai-pulse",
                                Animation::new(std::time::Duration::from_millis(1100)).repeat(),
                                |d, t| d.opacity(1.0 - 0.75 * (1.0 - (2.0 * t - 1.0).abs())),
                            )
                            .into_any_element(),
                    }
                })
                .child(format!(
                    "{}… ({}) · esc cancels",
                    job.verb,
                    job.provider.config_name()
                ))
                .into_any_element(),
        )
    }

    /// --- impyrt sources --- The status bar's quiet note when the open
    /// post's last save named sources in generated text that the blyg
    /// couldn't resolve (studio 0.83's `unresolvedSources`). Only a note:
    /// the text was saved, and the names are left for the writer to fix.
    pub(super) fn render_ai_unresolved(&self) -> Option<AnyElement> {
        if self.ai.job.is_some() {
            return None;
        }
        let id = &self.current.as_ref()?.local_id;
        let note = blyg_core::impyrt::unresolved_note(&self.backend.unresolved_sources(id))?;
        Some(
            div()
                .id("ai-unresolved")
                .min_w_0()
                .text_color(self.palette.muted)
                .child(note)
                .into_any_element(),
        )
    }

    /// "AI reply" (the reading screen's current version, and the ⌃⌘G
    /// palette row): a stub thread that transcludes `item` (stubs are the
    /// reply shape), then the reply helper fills a TK scope under the quote.
    /// The draft opens for review; nothing publishes until ⌘⏎. `item` is
    /// the reading row, i.e. the current version: an unpinned past version
    /// of someone else's post never reaches the prompt.
    pub(super) fn ai_reply_to(
        &mut self,
        item: ReadingItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if item.state == "tombstone" {
            self.show_toast("This post was withdrawn", None, cx);
            return;
        }
        if self.ai_busy(cx) {
            return;
        }
        // Pick the provider first: no empty stub when AI isn't set up.
        let Some(picked) = self.ai_pick(cx) else {
            return;
        };
        let of = blyg_core::RemoteRef {
            origin: item.origin.clone(),
            id: item.remote_id.to_string(),
            version: item.version,
            cited: None,
        };
        let body = super::reading::vm::stub_body(&item.remote_id);
        let stub = match self.backend.create_stub(&of, &body) {
            Ok(id) => id,
            Err(e) => {
                self.show_toast(format!("Couldn't start a reply: {e}"), None, cx);
                return;
            }
        };
        if self.ai.overlay.is_some() {
            self.ai_close(window, cx);
        }
        self.open_new_draft(&stub, window, cx);
        let style = ai::style_prompt(cx);
        self.ai_spawn(
            picked,
            "drafting a reply",
            move |p, cancel| {
                prompts::reply_draft(p, &item, style.as_deref(), cancel, &mut |_| {})
                    .map(|out| Done::Reply { item: stub, out })
            },
            window,
            cx,
        );
    }

    /// The reading item the palette's "Reply to a reading item" answers:
    /// the one open in Reading (its current version), unless withdrawn.
    fn ai_reply_target(&self) -> Option<ReadingItem> {
        self.reading
            .opened
            .as_ref()
            .map(|o| o.item.clone())
            .filter(|i| i.state != "tombstone")
    }

    /// `BLYGGER_DEMO=ai-…` steps (see demo.rs): the same calls a keystroke
    /// makes, for screenshots and smoke tests without synthetic OS input.
    pub(super) fn ai_demo_step(
        &mut self,
        scenario: Scene,
        n: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (scenario, n) {
            (Scene::AiFill | Scene::AiPalette | Scene::AiShorten, 0) => {
                self.open(&LocalId("01J9QK3".into()), window, cx);
                let old = self.editor.read(cx).value().to_string();
                let new = if scenario == Scene::AiFill {
                    format!("{old} [TK]one short sentence about fog, in my voice[/TK]")
                } else if scenario == Scene::AiShorten {
                    format!(
                        "{old} {}",
                        "The log records wind, swell and visibility, hour after hour. ".repeat(18)
                    )
                } else {
                    old.clone()
                };
                let caret = if scenario == Scene::AiFill {
                    new.len() - 5
                } else {
                    new.len()
                };
                self.splice_editor(&old, &new, Some(caret), window, cx);
            }
            (Scene::AiFill | Scene::AiPalette, 1) => self.ai_generate(&AiGenerate, window, cx),
            (Scene::AiShorten, 1) => self.ai_shorten(&AiShorten, window, cx),
            (Scene::AiSettings, 0) => self.ai_open_settings(window, cx),
            // --- studio 0.71 --- ⌃⌘G on the (fake) blyg, once the draft
            // has synced (step 2).
            (
                Scene::AiCheckpoint
                | Scene::AiCheckpointDetails
                | Scene::AiTkRead
                | Scene::AiTkReadPreview,
                n,
            ) => self.checkpoint_demo(scenario, n, window, cx),
            _ => {}
        }
    }

    // ------------------------------------------------------------ running

    fn ai_busy(&mut self, cx: &mut Context<Self>) -> bool {
        if let Some(job) = &self.ai.job {
            let who = job.provider.config_name();
            self.show_toast(
                format!("Still {}… ({who})", job.verb),
                Some("esc cancels it".into()),
                cx,
            );
            return true;
        }
        false
    }

    fn ai_pick(&mut self, cx: &mut Context<Self>) -> Option<Picked> {
        match ai::pick(cx) {
            Ok(p) => Some(p),
            Err((e, kind)) => {
                self.ai_fail(Failure::Ai(e), kind, cx);
                None
            }
        }
    }

    fn ai_fail(&mut self, f: Failure, kind: Option<ProviderKind>, cx: &mut Context<Self>) {
        let (head, sub) = ai::failure_toast(&f, kind);
        if timing() {
            println!("ai failed: {head} · {sub}");
        }
        self.show_toast(head, Some(sub.into()), cx);
    }

    /// Run `work` on its own thread with the picked provider; `Done` comes
    /// back to the UI unless esc or the timeout got there first.
    fn ai_spawn(
        &mut self,
        picked: Picked,
        verb: &'static str,
        work: impl FnOnce(&dyn Provider, &CancelFlag) -> blyg_ai::Result<Done> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ai.job_seq += 1;
        let id = self.ai.job_seq;
        let cancel = CancelFlag::new();
        let kind = picked.kind;
        self.ai.job = Some(Job {
            id,
            provider: kind,
            cancel: cancel.clone(),
            verb,
        });
        cx.notify();

        let (tx, rx) = async_channel::bounded(1);
        let provider: Arc<dyn Provider> = picked.provider;
        // --- studio 0.71 --- the blyg's own generation is a Backend call
        // (`generate_on_blyg`), which may tell the UI the item changed: it
        // runs where every other Backend call does.
        if kind == ProviderKind::BlygServer {
            cx.background_spawn(async move {
                let r = work(provider.as_ref(), &cancel);
                let _ = tx.try_send(r);
            })
            .detach();
            return self.ai_watch(id, kind, rx, window, cx);
        }
        let spawned = std::thread::Builder::new()
            .name("blygger-ai".into())
            .spawn(move || {
                let r = work(provider.as_ref(), &cancel);
                let _ = tx.try_send(r);
            });
        if let Err(e) = spawned {
            self.ai.job = None;
            self.show_toast(format!("Couldn't start the AI helper: {e}"), None, cx);
            return;
        }
        self.ai_watch(id, kind, rx, window, cx);
    }

    /// Wait for job `id`'s answer on `rx`, and time it out.
    fn ai_watch(
        &mut self,
        id: usize,
        kind: ProviderKind,
        rx: async_channel::Receiver<blyg_ai::Result<Done>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Poll rather than await the channel: the provider thread never has
        // to wake the UI executor (which GPUI's deterministic test
        // scheduler forbids), and a cancelled job just stops polling.
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL).await;
                let result = rx.try_recv();
                let alive = this.update_in(cx, |v, window, cx| {
                    if v.ai.job.as_ref().map(|j| j.id) != Some(id) {
                        return false; // cancelled or timed out: drop it
                    }
                    let Ok(result) = result else {
                        return true;
                    };
                    v.ai.job = None;
                    match result {
                        Ok(done) => v.ai_done(done, kind, window, cx),
                        Err(blyg_ai::AiError::Cancelled) => {}
                        Err(e) => v.ai_fail(Failure::Ai(e), Some(kind), cx),
                    }
                    cx.notify();
                    false
                });
                if !matches!(alive, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
        let limit = ai::timeout(cx);
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(limit).await;
            let _ = this.update_in(cx, |v, _, cx| {
                if v.ai.job.as_ref().map(|j| j.id) == Some(id)
                    && let Some(job) = v.ai.job.take()
                {
                    job.cancel.cancel();
                    v.ai_fail(Failure::TimedOut(limit), Some(kind), cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// ⌃⌘G on scope `index`. With Burrow's own provider, the links the
    /// author placed are read first (studio 0.71, `blyg_ai::hydrate`), off
    /// the UI thread; one that can't be read stops at the checkpoint
    /// (`checkpoint.rs`) unless `proceed`.
    pub(crate) fn ai_fill(
        &mut self,
        item: Item,
        text: String,
        index: usize,
        proceed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(picked) = self.ai_pick(cx) else {
            return;
        };
        if picked.kind == ProviderKind::BlygServer {
            return self.ai_fill_on_server(picked, item, index, proceed, window, cx);
        }
        let style = ai::style_prompt(cx);
        let items = self.backend.items();
        let reading = self.backend.reading();
        let job = match generate::prepare_fill(&text, index, &items, &reading, style.as_deref()) {
            Ok(j) => j,
            Err(e) => return self.ai_fail(Failure::Ai(e), Some(picked.kind), cx),
        };
        let id = item.local_id.clone();
        let ours = self.backend.base_url();
        let mut exclude = job.exclude.clone();
        exclude.extend(item.server_id.as_ref().map(|s| s.0.clone()));
        self.ai_spawn(
            picked,
            "generating",
            move |p, cancel| {
                // --- studio 0.71 --- read the links first.
                let h = blyg_ai::hydrate::hydrate(
                    &[&job.instruction, &text],
                    &exclude,
                    &mut |id| generate::held_home(&items, &reading, ours.as_deref(), id),
                    &blyg_ai::hydrate::Web,
                    &generate::now_iso(),
                );
                if cancel.is_cancelled() {
                    return Err(blyg_ai::AiError::Cancelled);
                }
                if !h.failed.is_empty() && !proceed {
                    return Ok(Done::Checkpoint {
                        item: id,
                        index: job.index,
                        checkpoint: checkpoint::of_hydration(&h),
                    });
                }
                let job = generate::with_links(job, &h, &items, &reading);
                let r = p.generate(job.prompt.request(cancel), &mut |_| {})?;
                Ok(Done::Fill {
                    item: id,
                    index: job.index,
                    instruction: job.instruction,
                    sources: job.sources,
                    pages: job.pages,
                    text: r.text,
                    model: r.model,
                })
            },
            window,
            cx,
        );
    }

    /// The blyg builds the prompt, splices and records provenance itself
    /// (`Backend::generate_on_blyg`, `POST /api/items/:id/generate`); the
    /// item here is brought up to what it stored. Studio 0.70+ may stop at
    /// a checkpoint first (links it couldn't read): the sheet asks, and
    /// `proceed` goes on without them.
    fn ai_fill_on_server(
        &mut self,
        picked: Picked,
        item: Item,
        index: usize,
        proceed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // What the store holds now: the editor's last keystroke may have
        // synced since `item` was read.
        let item = self.backend.item(&item.local_id).unwrap_or(item);
        if item.server_id.is_none() || item.pending_sync {
            self.show_toast(
                "The blyg doesn't have this version yet",
                Some(crate::keymap::hint("Wait for it to sync, then ⌃⌘G again").into()),
                cx,
            );
            return;
        }
        let backend = self.backend.clone();
        let sent = item.content_md.clone();
        let local = item.local_id.clone();
        self.ai_spawn(
            picked,
            "generating on the blyg",
            move |_, _| {
                use blyg_core::generate::GenerateOutcome;
                match backend
                    .generate_on_blyg(&local, index as u32, proceed)
                    .map_err(checkpoint::on_blyg_error)?
                {
                    GenerateOutcome::Generated(g) => Ok(Done::Server {
                        item: local,
                        sent,
                        content_md: g.content_md,
                        revision: g.revision,
                    }),
                    GenerateOutcome::Checkpoint(c) => Ok(Done::Checkpoint {
                        item: local,
                        index,
                        checkpoint: c,
                    }),
                }
            },
            window,
            cx,
        );
    }

    /// Go on with ⌃⌘G on the blyg for `item` (the checkpoint's ⏎).
    pub(crate) fn ai_on_blyg(
        &mut self,
        kind: ProviderKind,
        item: LocalId,
        index: usize,
        proceed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(it) = self.backend.item(&item) else {
            return;
        };
        // The blyg generates: no provider of Burrow's runs.
        let picked = Picked {
            kind,
            provider: Arc::new(checkpoint::OnBlyg),
        };
        self.ai_fill_on_server(picked, it, index, proceed, window, cx);
    }

    fn ai_run(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        if action == Action::Reply {
            match self.ai_reply_target() {
                Some(r) => self.ai_reply_to(r, window, cx),
                None => self.show_toast(palette::REPLY_NEEDS_READING, None, cx),
            }
            return;
        }
        let Some(item) = self.current.clone() else {
            self.show_toast("Open a post first", None, cx);
            return;
        };
        let text = self.editor.read(cx).value().to_string();
        let caret = self.editor.read(cx).cursor();
        if action == Action::NewGap {
            let at = caret.min(text.len());
            let new = format!("{}[TK][/TK]{}", &text[..at], &text[at..]);
            self.ai_close(window, cx);
            self.splice_editor(&text, &new, Some(at + 4), window, cx);
            return;
        }
        if let Some(why) = palette::entries(item.kind, text.trim().is_empty(), false)
            .into_iter()
            .find(|e| e.action == action)
            .and_then(|e| e.disabled)
        {
            self.show_toast(why, None, cx);
            return;
        }
        // Already short enough: no model asked to rewrite it no shorter.
        if action == Action::Shorten
            && blyg_core::model::published_len(&text) <= blyg_core::model::FRAGMENT_LIMIT
        {
            let limit = blyg_core::model::FRAGMENT_LIMIT;
            self.show_toast(format!("Already within {limit} characters"), None, cx);
            return;
        }
        if self.ai_busy(cx) {
            return;
        }
        self.ai_close(window, cx);
        let Some(picked) = self.ai_pick(cx) else {
            return;
        };
        let style = ai::style_prompt(cx);
        let id = item.local_id.clone();
        match action {
            Action::Shorten => self.ai_spawn(
                picked,
                "shortening",
                move |p, cancel| {
                    let outcome =
                        prompts::shorten_to_fit(p, &text, style.as_deref(), cancel, &mut |_| {})?;
                    Ok(Done::Shorten {
                        item: id,
                        before: text,
                        outcome,
                    })
                },
                window,
                cx,
            ),
            Action::Continue => self.ai_spawn(
                picked,
                "continuing",
                move |p, cancel| {
                    let out = prompts::continue_thought(
                        p,
                        &text,
                        caret,
                        style.as_deref(),
                        cancel,
                        &mut |_| {},
                    )?;
                    Ok(Done::Continue {
                        item: id,
                        before: text,
                        at: caret,
                        out,
                    })
                },
                window,
                cx,
            ),
            Action::Outline => self.ai_spawn(
                picked,
                "outlining",
                move |p, cancel| {
                    prompts::outline_thread(p, &text, style.as_deref(), cancel, &mut |_| {})
                        .map(|out| Done::Outline { out })
                },
                window,
                cx,
            ),
            Action::Proofread => self.ai_spawn(
                picked,
                "proofreading",
                move |p, cancel| {
                    let (suggestions, model) = prompts::proofread_by(p, &text, cancel)?;
                    Ok(Done::Proofread {
                        item: id,
                        text,
                        suggestions,
                        model,
                    })
                },
                window,
                cx,
            ),
            Action::Reply | Action::NewGap => {}
        }
    }

    /// The text of `id` right now: the editor's if it's open, else stored.
    fn ai_text_of(&self, id: &LocalId, cx: &App) -> Option<String> {
        if self.current.as_ref().is_some_and(|c| &c.local_id == id) {
            Some(self.editor.read(cx).value().to_string())
        } else {
            self.backend.item(id).map(|i| i.content_md)
        }
    }

    /// Write generated text with its provenance: through the editor (one
    /// undoable splice) when the item is open, else straight to the backend.
    #[expect(
        clippy::too_many_arguments,
        reason = "one argument per field it fills; a struct would only rename them"
    )]
    fn ai_write(
        &mut self,
        id: &LocalId,
        old: &str,
        new: String,
        scopes: Vec<Option<ScopeProvenance>>,
        caret: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Written in the `impyrt` form, naming its model and sources (studio
        // 0.83): the text carries its own disclosure on a blyg that takes no
        // provenance from a client. A caret after the rewritten head moves
        // with it.
        let disclosed = blyg_core::impyrt::disclose(&new, &scopes);
        let caret = caret.map(|c| {
            let at = c as isize + disclosed.len() as isize - new.len() as isize;
            let at = usize::try_from(at.max(0)).unwrap_or(0).min(disclosed.len());
            if disclosed.is_char_boundary(at) {
                at
            } else {
                disclosed.len()
            }
        });
        let new = disclosed;
        if self.current.as_ref().is_some_and(|c| &c.local_id == id) {
            self.ai.pending = Some((new.clone(), scopes));
            self.splice_editor(old, &new, caret, window, cx);
            self.ai.pending = None;
        } else if let Err(e) = self.backend.save_with_provenance(id, &new, &scopes) {
            self.show_toast(format!("Couldn't save the generated text: {e}"), None, cx);
        } else {
            self.requery(window, cx);
        }
    }

    fn ai_done(
        &mut self,
        done: Done,
        kind: ProviderKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if timing()
            && let Done::Fill { text, model, .. } = &done
        {
            println!(
                "ai fill ok provider={} model={model} chars={}",
                kind.config_name(),
                text.chars().count()
            );
        }
        let changed = |cx: &mut Context<Self>, v: &mut MainView| {
            v.show_toast(
                "The post changed while the AI was working",
                Some("Nothing was written; try again".into()),
                cx,
            );
        };
        match done {
            Done::Fill {
                item,
                index,
                instruction,
                sources,
                pages,
                text,
                model,
            } => {
                let Some(old) = self.ai_text_of(&item, cx) else {
                    return;
                };
                let Some(new) = generate::apply_fill(&old, index, &instruction, &text) else {
                    return changed(cx, self);
                };
                let tracked = self.backend.tracked_tk_provenance(&item);
                let p = ScopeProvenance {
                    pages,
                    ..prov(&model, sources)
                };
                let Some(scopes) = generate::provenance_with(tracked, &new, index, p) else {
                    return changed(cx, self);
                };
                self.ai_write(&item, &old, new, scopes, None, window, cx);
                self.show_toast(
                    format!("Generated with {model}"),
                    Some(format!("{} · disclosed when published", kind.label()).into()),
                    cx,
                );
            }
            Done::Server {
                item,
                sent,
                content_md,
                revision,
            } => {
                let now = self.ai_text_of(&item, cx).unwrap_or_default();
                let open = self.current.as_ref().is_some_and(|c| c.local_id == item);
                let generated = content_md.clone().unwrap_or_default();
                let fill = generate::server_fill(&sent, &now, content_md);
                // --- studio 0.71 --- typed meanwhile: the merge is the edit
                // that goes, over the blyg's text and revision, whether the
                // post is open or was left. Refused (the typed edit's push
                // came back first), the conflict stands.
                // Nothing typed (`now` is what was sent, or already the
                // blyg's text, read from the store for a post not open): the
                // store holds the answer, and there's nothing to keep.
                let kept = fill.as_ref().is_some_and(|new| {
                    now == sent
                        || now == generated
                        || self
                            .backend
                            .keep_generated(&item, &generated, revision, new)
                            .unwrap_or(false)
                });
                match fill {
                    // The server's copy, straight into the editor as one
                    // undoable edit (its provenance is the server's own),
                    // with anything typed while it generated.
                    Some(new) if kept && open => self.splice_editor(&now, &new, None, window, cx),
                    // Otherwise the pulled copy (pulled in the background
                    // when the reply had no content_md).
                    _ => {
                        self.requery(window, cx);
                        if let Some(cur) = self.current.clone() {
                            self.current = self.backend.item(&cur.local_id);
                            self.load_current_into_editor(window, cx);
                        }
                    }
                }
                if now != sent && !kept {
                    // The typed edit couldn't join the generated text: sync
                    // now, so the conflict comes at once, not after the
                    // push's hold (`keep_generated`).
                    let backend = self.backend.clone();
                    cx.background_spawn(async move { backend.sync_now() })
                        .detach();
                    self.show_toast(
                        "Generated on your blyg; your edit overlaps it",
                        Some("Both are kept: choose one when the conflict opens".into()),
                        cx,
                    );
                } else {
                    self.show_toast(
                        "Generated on your blyg",
                        Some(checkpoint::DONE_ON_BLYG.into()),
                        cx,
                    );
                }
            }
            Done::Checkpoint {
                item,
                index,
                checkpoint,
            } => self.tk_checkpoint_open(item, index, kind, checkpoint, window, cx),
            Done::Shorten {
                item,
                before,
                outcome,
            } => {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                self.ai.overlay = Some(Overlay::Shorten {
                    item,
                    before,
                    after: outcome.result.insert,
                    model: outcome.result.model,
                    len: outcome.len,
                    fits: outcome.fits,
                    focus,
                });
            }
            Done::Continue {
                item,
                before,
                at,
                out,
            } => {
                let Some(old) = self.ai_text_of(&item, cx).filter(|t| *t == before) else {
                    return changed(cx, self);
                };
                let Some((new, index)) = generate::insert_scope(&old, at, &out.insert) else {
                    return changed(cx, self);
                };
                let tracked = self.backend.tracked_tk_provenance(&item);
                let Some(scopes) =
                    generate::provenance_with(tracked, &new, index, prov(&out.model, vec![]))
                else {
                    return changed(cx, self);
                };
                let end = new.len() - (old.len() - at.min(old.len()));
                self.ai_write(&item, &old, new, scopes, Some(end), window, cx);
                // No toast: the text appears at the caret, which a screen
                // reader doesn't read out (HIG 01:A7).
                crate::a11y::announce(
                    format!("Continued with {}", out.model),
                    crate::a11y::Priority::Polite,
                    cx,
                );
            }
            Done::Outline { out } => self.ai_new_draft(
                Kind::Thread,
                out,
                "Outline drafted as a new thread",
                window,
                cx,
            ),
            Done::Reply { item, out } => {
                // Under the quote, after whatever was typed meanwhile.
                let Some(old) = self.ai_text_of(&item, cx) else {
                    return;
                };
                let Some((new, index)) = generate::insert_scope(&old, old.len(), &out.insert)
                else {
                    return changed(cx, self);
                };
                let tracked = self.backend.tracked_tk_provenance(&item);
                let Some(mut scopes) =
                    generate::provenance_with(tracked, &new, index, prov(&out.model, vec![]))
                else {
                    return changed(cx, self);
                };
                // The post it answers is its source: named in the `impyrt`
                // head `ai_write` gives it, which is what lets it be cited.
                if let Some(Some(p)) = scopes.get_mut(index)
                    && let Some(r) = self.backend.item(&item).and_then(|i| i.stub_of)
                {
                    p.sources = vec![blyg_core::ProvenanceSource {
                        id: r.id,
                        version: Some(r.version),
                        origin: Some(r.origin),
                        ..Default::default()
                    }];
                }
                let end = new.len();
                self.ai_write(&item, &old, new, scopes, Some(end), window, cx);
                self.show_toast(
                    crate::keymap::hint("Reply drafted · review it, then ⌘⏎ publishes"),
                    Some("Generated text is disclosed when published".into()),
                    cx,
                );
            }
            Done::Proofread {
                item,
                text,
                suggestions,
                model,
            } => {
                if suggestions.is_empty() {
                    self.show_toast("No typos or grammar slips found", None, cx);
                    return;
                }
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                let chosen = vec![true; suggestions.len()];
                self.ai.overlay = Some(Overlay::Proofread {
                    item,
                    text,
                    suggestions,
                    model,
                    focus,
                    chosen,
                    cursor: 0,
                    scroll: ScrollHandle::new(),
                });
            }
        }
        cx.notify();
    }

    fn ai_new_draft(
        &mut self,
        kind: Kind,
        out: prompts::HelperOutput,
        toast: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let saved = self.backend.create_draft(kind, "").and_then(|id| {
            let scopes = generate::provenance_with(None, &out.insert, 0, prov(&out.model, vec![]))
                .unwrap_or_default();
            let text = blyg_core::impyrt::disclose(&out.insert, &scopes);
            self.backend
                .save_with_provenance(&id, &text, &scopes)
                .map(|()| id)
        });
        match saved {
            Ok(id) => {
                let results = self.backend.search("");
                self.set_query_text("", window, cx);
                self.list.set_query("", results);
                self.open(&id, window, cx);
                self.show_toast(
                    toast,
                    Some("Generated text is disclosed when published".into()),
                    cx,
                );
            }
            Err(e) => self.show_toast(format!("Couldn't create the draft: {e}"), None, cx),
        }
    }

    // ------------------------------------------------------------ overlays

    fn ai_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Overlay::Settings(s)) = &self.ai.overlay
            && let Some(c) = &s.chatgpt_running
        {
            c.cancel();
        }
        self.ai.overlay = None;
        self.focus_after_sheet(window, cx);
        cx.notify();
    }

    fn ai_open_palette(
        &mut self,
        item: &Item,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let reading_open = self.ai_reply_target().is_some();
        let entries = palette::entries(item.kind, text.trim().is_empty(), reading_open);
        let selected = palette::first_enabled(&entries);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.ai.overlay = Some(Overlay::Palette {
            entries,
            selected,
            focus,
        });
        cx.notify();
    }

    fn ai_palette_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(Overlay::Palette {
            entries, selected, ..
        }) = self.ai.overlay.as_mut()
        else {
            return false;
        };
        match key {
            "down" => *selected = palette::step(entries, *selected, 1),
            "up" => *selected = palette::step(entries, *selected, -1),
            "enter" => {
                let e = entries[*selected].clone();
                if e.enabled() {
                    self.ai_run(e.action, window, cx);
                }
            }
            "escape" => self.ai_close(window, cx),
            "h" => {
                if let Some(next) = self.highlight_state().map(|(m, _)| next_highlight(m)) {
                    self.ai_set_highlight(next, cx);
                }
            }
            k => {
                let Some(n) = k
                    .parse::<usize>()
                    .ok()
                    .filter(|n| (1..=entries.len()).contains(n))
                else {
                    return false;
                };
                let e = entries[n - 1].clone();
                match e.disabled {
                    None => self.ai_run(e.action, window, cx),
                    Some(why) => self.show_toast(why, None, cx),
                }
            }
        }
        cx.notify();
        true
    }

    /// The open post's generated-text highlight (studio 0.27): (its own
    /// choice, whether the page highlights now). `None` for a post the
    /// blyg doesn't have yet, or a server that doesn't report it.
    fn highlight_state(&self) -> Option<(blyg_core::HighlightMode, bool)> {
        let it = self.current.as_ref()?;
        it.server_id.as_ref()?;
        Some((it.highlight_mode?, it.highlight))
    }

    /// Set the open post's highlight. It changes the public page at once
    /// (the blyg wants `owner:publish` for it), so it goes straight to the
    /// server, off the UI thread.
    pub(super) fn ai_set_highlight(
        &mut self,
        mode: blyg_core::HighlightMode,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.current.as_ref().map(|c| c.local_id.clone()) else {
            return;
        };
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move { backend.set_highlight(&id, mode) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                match r {
                    Ok(on) => {
                        if let Some(cur) = v.current.as_mut() {
                            cur.highlight = on;
                            cur.highlight_mode = Some(mode);
                        }
                        let what = if on { "highlighted" } else { "not highlighted" };
                        v.show_toast(
                            format!("Generated text {what} on this post"),
                            Some(
                                match mode {
                                    blyg_core::HighlightMode::Default => {
                                        "Following your blyg's default"
                                    }
                                    _ => "Its page shows it now",
                                }
                                .into(),
                            ),
                            cx,
                        );
                        v.studio_refresh(true, cx);
                    }
                    Err(e) => v.show_toast(format!("Couldn't change the highlight: {e}"), None, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn render_highlight_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use blyg_core::HighlightMode as M;
        let (mode, on) = self.highlight_state()?;
        let large = self.prefs.ui_scale.is_large();
        let p = self.palette;
        // What `default` means now: with the post on default, the effective
        // state is the blyg's default.
        let default_label = match (mode, on) {
            (M::Default, true) => "default (on)",
            (M::Default, false) => "default (off)",
            _ => "default",
        };
        let opt = |m: M, label: &'static str| {
            crate::a11y::radio(
                SharedString::from(format!("ai.hl-{}", m.as_str())),
                label,
                m == mode,
            )
            .px(px(9.))
            .py(px(2.))
            .map(|d| crate::theme_ext::chip(d, &self.theme, m == mode))
            .cursor_pointer()
            .ui_text(TextSize::Callout)
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| this.ai_set_highlight(m, cx)))
        };
        Some(
            div()
                .mt(px(10.))
                .pt(px(8.))
                .border_t_1()
                .border_color(p.edge())
                .flex()
                .when(large, |d| d.flex_wrap())
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .flex_1()
                        .when(large, |d| d.flex_basis(len(240.)))
                        .ui_text(TextSize::Callout)
                        .text_color(p.muted)
                        .child("Highlight generated text on its page"),
                )
                .child(
                    crate::a11y::radio_group("ai.hl", "Highlight generated text on its page")
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(opt(M::Default, default_label))
                        .child(opt(M::Show, "on"))
                        .child(opt(M::Hide, "off")),
                )
                .into_any_element(),
        )
    }

    fn ai_accept_shorten(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Overlay::Shorten {
            item,
            before,
            after,
            model,
            ..
        }) = self.ai.overlay.take()
        else {
            return;
        };
        self.focus_after_sheet(window, cx);
        let Some(old) = self.ai_text_of(&item, cx).filter(|t| *t == before) else {
            self.show_toast("The post changed since; shorten it again", None, cx);
            return;
        };
        let Some(scopes) = generate::provenance_with(None, &after, 0, prov(&model, vec![])) else {
            return;
        };
        self.ai_write(&item, &old, after, scopes, None, window, cx);
        self.show_toast(
            "Shortened",
            Some("Disclosed as generated when published".into()),
            cx,
        );
    }

    fn ai_accept_proofread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Overlay::Proofread {
            item,
            text,
            suggestions,
            model,
            chosen,
            ..
        }) = self.ai.overlay.take()
        else {
            return;
        };
        self.focus_after_sheet(window, cx);
        // Only the fixes the writer kept, each of which was shown.
        let suggestions: Vec<Suggestion> = suggestions
            .into_iter()
            .zip(chosen)
            .filter_map(|(s, keep)| keep.then_some(s))
            .collect();
        if suggestions.is_empty() {
            self.show_toast("No fixes applied", None, cx);
            return;
        }
        let Some(old) = self.ai_text_of(&item, cx).filter(|t| *t == text) else {
            self.show_toast("The post changed since; proofread it again", None, cx);
            return;
        };
        // Disclosed like every other helper (HIG plan 04:T7): each fix is a
        // generated span, written as a scope naming the model.
        let tracked = self.backend.tracked_tk_provenance(&item);
        let Some((new, scopes)) =
            generate::disclosed_fixes(tracked, &old, &suggestions, prov(&model, vec![]))
        else {
            self.show_toast("The post changed since; proofread it again", None, cx);
            return;
        };
        self.ai_write(&item, &old, new, scopes, None, window, cx);
        let n = suggestions.len();
        self.show_toast(
            format!("{n} fix{} applied", if n == 1 { "" } else { "es" }),
            Some("Disclosed as generated when published".into()),
            cx,
        );
    }

    /// A key on the proofread list: ↑/↓ move, space keeps or skips the fix
    /// it's on, ⏎ applies the kept ones, esc applies none. Whether it was
    /// taken.
    fn ai_proofread_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match key {
            "enter" => self.ai_accept_proofread(window, cx),
            "escape" => self.ai_close(window, cx),
            "up" | "down" | "space" => {
                let Some(Overlay::Proofread {
                    chosen,
                    cursor,
                    scroll,
                    ..
                }) = self.ai.overlay.as_mut()
                else {
                    return false;
                };
                let last = chosen.len().saturating_sub(1);
                match key {
                    "up" => *cursor = cursor.saturating_sub(1),
                    "down" => *cursor = (*cursor + 1).min(last),
                    _ => {
                        if let Some(c) = chosen.get_mut(*cursor) {
                            *c = !*c;
                        }
                    }
                }
                scroll.scroll_to_item(*cursor);
                cx.notify();
            }
            _ => return false,
        }
        true
    }

    /// A click on a fix: keep or skip it, the cursor on it.
    fn ai_proofread_toggle(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(Overlay::Proofread { chosen, cursor, .. }) = self.ai.overlay.as_mut()
            && let Some(c) = chosen.get_mut(i)
        {
            *c = !*c;
            *cursor = i;
            cx.notify();
        }
    }

    fn ai_publish_anyway(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ai.overlay = None;
        self.ai.publish_anyway = true;
        self.focus_after_sheet(window, cx);
        self.publish(window, cx);
    }

    // ------------------------------------------------------------ Settings › AI

    /// The "AI" row on the Settings page: a summary and the way in.
    pub(super) fn render_ai_settings_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette;
        let enabled = crate::settings::get(cx).store.config().ai_enabled();
        let summary = if enabled.is_empty() {
            "Off · nothing is enabled or signed in".to_string()
        } else {
            format!("On: {}", enabled.join(", "))
        };
        crate::app::settings_page::row(
            self.prefs.ui_scale,
            &p,
            "AI",
            crate::app::settings_page::chips()
                .child(
                    chip(&self.theme, "ai-open-settings", "AI accounts…", false)
                        .debug_selector(|| "ai-open-settings".into())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.ai_open_settings(window, cx)),
                        ),
                )
                .child(crate::app::settings_page::side_note(&p, summary).ui_text(TextSize::Label)),
        )
        .into_any_element()
    }

    pub(super) fn ai_open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sheet.close();
        let input = |masked: bool,
                     ph: &'static str,
                     (id, label): (&'static str, &'static str),
                     window: &mut Window,
                     cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut s = InputState::new(window, cx).masked(masked).placeholder(ph);
                crate::a11y::text_field(&mut s, id, label);
                s
            })
        };
        let anthropic_key = input(
            true,
            crate::keymap::hint("Paste an Anthropic API key, then ⏎"),
            ("ai.key-anthropic", "Anthropic API key"),
            window,
            cx,
        );
        let openai_key = input(
            true,
            crate::keymap::hint("Paste an OpenAI API key, then ⏎"),
            ("ai.key-openai", "OpenAI API key"),
            window,
            cx,
        );
        let cf_account = input(
            false,
            "Cloudflare account ID",
            ("ai.cf-account", "Cloudflare account ID"),
            window,
            cx,
        );
        let cf_token = input(
            true,
            crate::keymap::hint("Workers AI API token, then ⏎"),
            ("ai.cf-token", "Workers AI API token"),
            window,
            cx,
        );
        let model = input(
            false,
            "the provider's default",
            ("ai.model", "Model"),
            window,
            cx,
        );
        let subscribe = |e: &Entity<InputState>,
                         f: fn(&mut MainView, &mut Window, &mut Context<MainView>),
                         window: &mut Window,
                         cx: &mut Context<Self>| {
            cx.subscribe_in(e, window, move |this, _, ev, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    f(this, window, cx);
                }
            })
        };
        let subs = vec![
            subscribe(
                &anthropic_key,
                |v, w, cx| v.ai_save_key(ProviderKind::AnthropicApi, w, cx),
                window,
                cx,
            ),
            subscribe(
                &openai_key,
                |v, w, cx| v.ai_save_key(ProviderKind::OpenaiApi, w, cx),
                window,
                cx,
            ),
            subscribe(
                &cf_account,
                |v, w, cx| v.ai_save_cloudflare(w, cx),
                window,
                cx,
            ),
            subscribe(
                &cf_token,
                |v, w, cx| v.ai_save_cloudflare(w, cx),
                window,
                cx,
            ),
            subscribe(&model, |v, w, cx| v.ai_save_model(w, cx), window, cx),
        ];
        self._subs.extend(subs);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let rows = ais::rows(cx);
        let current_model = rows
            .iter()
            .find(|r| r.is_default)
            .and_then(|r| r.model.clone())
            .unwrap_or_default();
        model.update(cx, |s, cx| s.set_value(current_model, window, cx));
        self.ai.overlay = Some(Overlay::Settings(Box::new(SettingsPanel {
            focus,
            rows,
            anthropic_key,
            openai_key,
            cf_account,
            cf_token,
            model,
            message: None,
            chatgpt_notice: false,
            chatgpt_running: None,
        })));
        cx.notify();
    }

    fn ai_settings_result(&mut self, r: Result<(), String>, ok: String, cx: &mut Context<Self>) {
        let rows = ais::rows(cx);
        if let Some(Overlay::Settings(s)) = self.ai.overlay.as_mut() {
            s.rows = rows;
            s.message = Some(match r {
                Ok(()) => (ok, false),
                Err(e) => (e, true),
            });
        }
        cx.notify();
    }

    /// Save a pasted API key to the Keychain. The field is cleared at once
    /// whatever happens, and the key is never shown, logged or echoed.
    fn ai_save_key(&mut self, kind: ProviderKind, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Overlay::Settings(s)) = self.ai.overlay.as_ref() else {
            return;
        };
        let input = match kind {
            ProviderKind::AnthropicApi => s.anthropic_key.clone(),
            ProviderKind::OpenaiApi => s.openai_key.clone(),
            _ => return,
        };
        let key = input.read(cx).value().to_string();
        input.update(cx, |s, cx| s.set_value("", window, cx));
        let r = ais::save_api_key(kind, &key, cx);
        drop(key);
        self.ai_settings_result(
            r,
            crate::keymap::hint_owned(format!("{} saved in your Keychain", kind.label())),
            cx,
        );
    }

    fn ai_save_cloudflare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Overlay::Settings(s)) = self.ai.overlay.as_ref() else {
            return;
        };
        let (acct_in, token_in) = (s.cf_account.clone(), s.cf_token.clone());
        let account = acct_in.read(cx).value().to_string();
        let token = token_in.read(cx).value().to_string();
        if account.trim().is_empty() || token.trim().is_empty() {
            // Wait for both; ⏎ in the first field moves on.
            if account.trim().is_empty() {
                acct_in.update(cx, |s, cx| s.focus(window, cx));
            } else {
                token_in.update(cx, |s, cx| s.focus(window, cx));
            }
            return;
        }
        token_in.update(cx, |s, cx| s.set_value("", window, cx));
        let r = ais::save_cloudflare(&account, &token, cx);
        if r.is_ok() {
            acct_in.update(cx, |s, cx| s.set_value("", window, cx));
        }
        self.ai_settings_result(
            r,
            crate::keymap::hint("Cloudflare Workers AI saved (token in your Keychain)").into(),
            cx,
        );
    }

    fn ai_save_model(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(Overlay::Settings(s)) = self.ai.overlay.as_ref() else {
            return;
        };
        let Some(kind) = s.rows.iter().find(|r| r.is_default).map(|r| r.kind) else {
            self.ai_settings_result(Err("Pick a provider first".into()), String::new(), cx);
            return;
        };
        let model = s.model.read(cx).value().to_string();
        let r = ais::set_model(kind, &model, cx);
        let ok = if model.trim().is_empty() {
            format!("{} uses its default model", kind.label())
        } else {
            format!("{} now uses {}", kind.label(), model.trim())
        };
        self.ai_settings_result(r, ok, cx);
    }

    fn ai_toggle(&mut self, kind: ProviderKind, on: bool, cx: &mut Context<Self>) {
        let r = ais::set_enabled(kind, on, cx);
        let ok = format!(
            "{} switched {}",
            kind.label(),
            if on { "on" } else { "off" }
        );
        self.ai_settings_result(r, ok, cx);
    }

    fn ai_use(&mut self, kind: ProviderKind, window: &mut Window, cx: &mut Context<Self>) {
        let r = ais::set_default(kind, cx);
        let ok = crate::keymap::hint_owned(format!("⌃⌘G now uses {}", kind.label()));
        self.ai_settings_result(r, ok, cx);
        let model = crate::ai::with_accounts(cx, |a| blyg_ai::accounts::model_in(a.config(), kind))
            .unwrap_or_default();
        if let Some(Overlay::Settings(s)) = self.ai.overlay.as_ref() {
            let m = s.model.clone();
            m.update(cx, |s, cx| s.set_value(model, window, cx));
        }
    }

    fn ai_remove(&mut self, kind: ProviderKind, cx: &mut Context<Self>) {
        let r = ais::remove(kind, cx);
        self.ai_settings_result(r, format!("{} removed", kind.label()), cx);
    }

    fn ai_data_dir(cx: &App) -> Option<std::path::PathBuf> {
        cx.try_global::<crate::connection::Connection>()
            .map(|c| c.data_dir.clone())
    }

    fn ai_chatgpt_sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let data_dir = Self::ai_data_dir(cx);
        let Some(Overlay::Settings(s)) = self.ai.overlay.as_mut() else {
            return;
        };
        if s.chatgpt_running.is_some() {
            return;
        }
        if !s.chatgpt_notice && !ais::notice_shown(data_dir.as_deref()) {
            s.chatgpt_notice = true;
            cx.notify();
            return;
        }
        s.chatgpt_notice = false;
        ais::mark_notice_shown(data_dir.as_deref());
        let oauth = crate::ai::with_accounts(cx, |a| a.endpoints().chatgpt_oauth.clone());
        let login = match oauth.start_browser_login() {
            Ok(l) => l,
            Err(e) => {
                self.ai_settings_result(Err(ai::redact(&e.to_string())), String::new(), cx);
                return;
            }
        };
        if let Err(e) = blyg_ai::open_in_browser(&login.url) {
            self.ai_settings_result(Err(e.to_string()), String::new(), cx);
            return;
        }
        let cancel = CancelFlag::new();
        if let Some(Overlay::Settings(s)) = self.ai.overlay.as_mut() {
            s.chatgpt_running = Some(cancel.clone());
            s.message = Some((
                "Approve Burrow in the browser window that opened…".into(),
                false,
            ));
        }
        cx.notify();
        let (tx, rx) = async_channel::bounded(1);
        let _ = std::thread::Builder::new()
            .name("blygger-chatgpt-sign-in".into())
            .spawn(move || {
                let r = oauth.finish_browser_login(
                    &login,
                    &cancel,
                    std::time::Duration::from_secs(300),
                );
                let _ = tx.try_send(r);
            });
        cx.spawn_in(window, async move |this, cx| {
            let r = loop {
                cx.background_executor().timer(POLL).await;
                match rx.try_recv() {
                    Ok(r) => break r,
                    Err(async_channel::TryRecvError::Empty) => continue,
                    Err(async_channel::TryRecvError::Closed) => return,
                }
            };
            let _ = this.update_in(cx, |v, _, cx| {
                if let Some(Overlay::Settings(s)) = v.ai.overlay.as_mut() {
                    s.chatgpt_running = None;
                }
                let r = match r {
                    Ok(creds) => {
                        crate::ai::with_accounts(cx, |a| a.store_chatgpt_credentials(creds))
                            .map_err(|e| ai::redact(&e.to_string()))
                    }
                    Err(blyg_ai::AiError::Cancelled) => Err("Sign-in cancelled".into()),
                    Err(e) => Err(ai::redact(&e.to_string())),
                };
                v.ai_settings_result(r, "Signed in with ChatGPT".into(), cx);
            });
        })
        .detach();
    }

    // ------------------------------------------------------------ rendering

    /// Every AI overlay (palette, proposals, warning, Settings › AI).
    pub(super) fn render_ai_overlay(
        &self,
        ui_font: &SharedString,
        body_font: &SharedString,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let overlay = self.ai.overlay.as_ref()?;
        let p = self.palette;
        let title: SharedString = match overlay {
            Overlay::Palette { .. } => "AI helpers".into(),
            Overlay::Shorten { .. } => "Shorten".into(),
            Overlay::Proofread { .. } => "Proofread".into(),
            Overlay::PublishWarning { .. } => "This will publish without AI disclosure".into(),
            Overlay::Settings(_) => "Settings › AI".into(),
        };
        let (width, content): (f32, AnyElement) = match overlay {
            Overlay::Palette {
                entries,
                selected,
                focus,
            } => (440., self.render_palette(entries, *selected, focus, cx)),
            Overlay::Shorten {
                before,
                after,
                len,
                fits,
                focus,
                ..
            } => {
                let (mine, theirs) =
                    crate::vm::word_diff(&blyg_core::strip_tk(before), &blyg_core::strip_tk(after));
                let head = if *fits {
                    format!("Shortened to {len} characters")
                } else {
                    format!("Still {len} characters: over 1000 after two tries")
                };
                (
                    620.,
                    // The focus holder is in the dialog, named: the
                    // accessibility focus stays inside it.
                    crate::a11y::group("ai.shorten", head.clone())
                        .track_focus(focus)
                        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                            match ev.keystroke.key.as_str() {
                                "enter" => this.ai_accept_shorten(window, cx),
                                "escape" => this.ai_close(window, cx),
                                _ => return,
                            }
                            cx.stop_propagation();
                        }))
                        .child(heading(head))
                        .child(
                            div()
                                .flex()
                                .gap(px(10.))
                                .my(px(8.))
                                .child(diff_col(p, self.theme.radii(), body_font, "NOW", &mine))
                                .child(diff_col(
                                    p,
                                    self.theme.radii(),
                                    body_font,
                                    "SHORTENED (GENERATED)",
                                    &theirs,
                                )),
                        )
                        .child(keys(
                            p,
                            self.theme.radii(),
                            &[("⏎", "accept"), ("esc", "keep mine")],
                        ))
                        .into_any_element(),
                )
            }
            Overlay::Proofread {
                suggestions,
                focus,
                chosen,
                cursor,
                scroll,
                ..
            } => {
                // Every fix, each kept or skipped: ⏎ applies only what
                // was shown and kept.
                let list = suggestions.iter().enumerate().map(|(i, s)| {
                    let on = chosen.get(i).copied().unwrap_or(false);
                    let here = i == *cursor;
                    let name = format!("Fix {}: {} to {}", i + 1, s.original, s.replacement);
                    crate::a11y::checkbox(("proofread.fix", i), name, on)
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .px(px(6.))
                        .py(px(3.))
                        .corner(self.theme.radii().small)
                        .cursor_pointer()
                        .when(here, |d| d.bg(p.hover()))
                        .child(
                            div()
                                .w(len(14.))
                                .flex_none()
                                .text_color(p.accent_text())
                                .child(if on { "✓" } else { "" }),
                        )
                        .child(
                            div()
                                .text_color(p.over_text())
                                .line_through()
                                .when(!on, |d| d.text_color(p.muted))
                                .child(s.original.clone()),
                        )
                        .child("→")
                        .child(
                            div()
                                .text_color(if on { p.green_text() } else { p.muted })
                                .child(s.replacement.clone()),
                        )
                        .child(div().text_color(p.muted).child(s.reason.clone()))
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.ai_proofread_toggle(i, cx)),
                        )
                });
                let kept = chosen.iter().filter(|c| **c).count();
                let apply = if kept == 1 {
                    "apply 1 fix".to_string()
                } else {
                    format!("apply {kept} fixes")
                };
                (
                    520.,
                    crate::a11y::group("ai.proofread", "Suggestions")
                        .track_focus(focus)
                        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                            if this.ai_proofread_key(&ev.keystroke.key, window, cx) {
                                cx.stop_propagation();
                            }
                        }))
                        .child(heading(format!(
                            "{} suggestion{} · typos and grammar only",
                            suggestions.len(),
                            if suggestions.len() == 1 { "" } else { "s" }
                        )))
                        .child(
                            div()
                                .id("proofread-list")
                                .scrolls_y()
                                .track_scroll(scroll)
                                .max_h(len(280.))
                                .font_family(body_font.clone())
                                .children(list),
                        )
                        .child(
                            div()
                                .mt(px(6.))
                                .ui_text(TextSize::Label)
                                .text_color(p.muted)
                                .child("Each fix is disclosed as generated text when published."),
                        )
                        .child(keys_owned(
                            p,
                            self.theme.radii(),
                            &[
                                ("↑↓", "move".to_string()),
                                ("space", "keep or skip".to_string()),
                                ("⏎", apply),
                                ("esc", "ignore".to_string()),
                            ],
                        ))
                        .into_any_element(),
                )
            }
            Overlay::PublishWarning { focus } => (
                460.,
                crate::a11y::group("ai.publish-warning", "Generated text without disclosure")
                    .track_focus(focus)
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        match ev.keystroke.key.as_str() {
                            // Cancel is the default: ⏎ and esc both cancel.
                            "enter" | "escape" => this.ai_close(window, cx),
                            "p" => this.ai_publish_anyway(window, cx),
                            _ => return,
                        }
                        cx.stop_propagation();
                    }))
                    .child(heading("This will publish without AI disclosure".into()))
                    .child(div().text_color(p.muted).line_height(relative(1.45)).child(
                        "This post has text generated in Burrow, but your blyg doesn't have the \
                         provenance extension (it answered 404), so readers won't see that it \
                         was generated. See docs/SERVER.md.",
                    ))
                    .child(
                        div()
                            .mt(px(12.))
                            .flex()
                            .gap(px(8.))
                            .child(
                                named_chip(
                                    &self.theme,
                                    "ai-warn-cancel",
                                    "Cancel",
                                    crate::keymap::hint("Cancel  ⏎"),
                                    true,
                                )
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.ai_close(window, cx)),
                                ),
                            )
                            .child(
                                named_chip(
                                    &self.theme,
                                    "ai-warn-publish",
                                    "Publish anyway",
                                    "Publish anyway  P",
                                    false,
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| this.ai_publish_anyway(window, cx),
                                )),
                            ),
                    )
                    .into_any_element(),
            ),
            Overlay::Settings(s) => (560., self.render_ai_settings(s, ui_font, cx)),
        };
        Some(
            div()
                .absolute()
                .top(px(self.titlebar_h()))
                .bottom_0() // --- themes --- so `max_h` (86%) has a height to measure
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .items_start()
                .child(
                    div()
                        .relative()
                        .w(len(width))
                        .max_w(relative(0.92))
                        .max_h(relative(0.86))
                        .flex()
                        .flex_col()
                        .child(
                            crate::a11y::dialog("ai.sheet", crate::a11y::spoken(title))
                                .map(|d| crate::a11y::keeps_tab(d, &self.tab.ai)) // --- tab order ---
                                .occlude()
                                .min_h_0()
                                .scrolls_y()
                                .track_scroll(&self.ai.scroll)
                                // --- themes --- the theme's sheet box.
                                .map(|d| crate::theme_ext::sheet(d, &self.theme))
                                .px(px(18.))
                                .py(px(16.))
                                .font_family(ui_font.clone())
                                .ui_text(TextSize::Body)
                                .text_color(p.ink)
                                .child(content),
                        )
                        // --- ux 0.29 --- the list under the fold said
                        // nothing (Settings › AI's last provider was cut).
                        .children(crate::theme_ext::more_below(
                            &self.ai.scroll,
                            &p,
                            self.theme.radii().chip,
                        )),
                )
                .into_any_element(),
        )
    }

    fn render_palette(
        &self,
        entries: &[palette::Entry],
        selected: usize,
        focus: &FocusHandle,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette;
        let n = entries.len();
        let rows = entries.iter().enumerate().map(|(i, e)| {
            let on = i == selected;
            let action = e.action;
            let enabled = e.enabled();
            crate::a11y::row(("ai.palette-row", i), e.label, on)
                .in_set(i, n)
                .keyboard_cursor(on)
                .ax_disabled(!enabled)
                .when_some(e.disabled, |d, why| d.aria_description(why))
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(8.))
                .py(px(5.))
                .corner(self.theme.radii().control)
                .when(on, |d| d.selected_on(&p, p.pick()))
                .when(!enabled, |d| d.opacity(0.45))
                .when(enabled, |d| d.cursor_pointer())
                .on_click(cx.listener(move |this, _, window, cx| {
                    if enabled {
                        this.ai_run(action, window, cx);
                    }
                }))
                .child(
                    div()
                        .w(crate::type_scale::len(14.))
                        .text_color(p.muted)
                        .child(format!("{}", i + 1)),
                )
                .child(
                    div().flex_1().min_w_0().child(div().child(e.label)).child(
                        div()
                            .ui_text(TextSize::Label)
                            .text_color(p.muted)
                            .truncate()
                            .child(e.disabled.unwrap_or(e.detail)),
                    ),
                )
                .children(e.key.map(|k| div().text_color(p.muted).child(k)))
        });
        // The group holds the keyboard: the list's cursor row is the
        // accessibility focus (`A11y::keyboard_cursor`).
        crate::a11y::group("ai.palette", "Helper palette")
            .track_focus(focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if this.ai_palette_key(ev.keystroke.key.as_str(), window, cx) {
                    cx.stop_propagation();
                }
            }))
            .child(heading("AI helpers".into()))
            .child(
                crate::a11y::list("ai.palette-list", "Helpers")
                    .flex()
                    .flex_col()
                    .children(rows),
            )
            .child(div().mt(px(8.)).ui_text(TextSize::Label).text_color(p.muted).child(
                crate::keymap::hint("Inside [TK]instruction[/TK], ⌃⌘G fills it. Generated text is disclosed when published."),
            ))
            .children(self.render_highlight_row(cx))
            .child(keys(
                p,
                self.theme.radii(),
                if self.highlight_state().is_some() {
                    &[("↑↓", "choose"), ("⏎", "run"), ("H", "highlight"), ("esc", "close")]
                } else {
                    &[("↑↓", "choose"), ("⏎", "run"), ("esc", "close")]
                },
            ))
            .into_any_element()
    }

    fn render_ai_settings(
        &self,
        s: &SettingsPanel,
        ui_font: &SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette;
        let input_box = |id: &'static str, e: &Entity<InputState>| {
            crate::theme_ext::field_box(div(), &self.theme)
                .id(id)
                .flex_1()
                .min_w_0()
                .px(px(9.))
                .py(px(4.))
                .font_family(ui_font.clone())
                .ui_text(TextSize::CalloutLarge)
                .child(crate::theme_ext::input(e, &p))
        };
        let rows = s.rows.iter().map(|row| {
            let kind = row.kind;
            let (word, tone) = ais::status_label(row);
            let tone_color = match tone {
                ais::Tone::Good => p.green_text(),
                ais::Tone::Neutral => p.muted,
                ais::Tone::Bad => p.over_text(),
            };
            let signed_in = matches!(
                row.status,
                ProviderStatus::SignedIn | ProviderStatus::TokenExpired
            );
            let ready = row.enabled && row.status.is_ready();
            let name: SharedString = kind.config_name().into();
            let mut controls = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .mt(px(4.));
            if ais::toggles_freely(kind) {
                let installed = !matches!(row.status, ProviderStatus::CliNotFound);
                let on = row.enabled;
                controls = controls.when(installed || on, |d| {
                    d.child(
                        named_chip(
                            &self.theme,
                            format!("ai-toggle-{name}"),
                            format!("Switch {} {}", if on { "off" } else { "on" }, kind.label()),
                            if on { "Switch off" } else { "Switch on" },
                            false,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.ai_toggle(kind, !on, cx))),
                    )
                });
            } else if signed_in {
                controls =
                    controls
                        .child(div().ui_text(TextSize::Label).text_color(p.muted).child(
                            match kind {
                                ProviderKind::ChatgptAccount => "signed in",
                                ProviderKind::CloudflareWorkersAi => "token saved",
                                _ => "key saved",
                            },
                        ))
                        .child(
                            named_chip(
                                &self.theme,
                                format!("ai-remove-{name}"),
                                if kind == ProviderKind::ChatgptAccount {
                                    "Sign out of ChatGPT".to_string()
                                } else {
                                    format!("Remove {}", kind.label())
                                },
                                if kind == ProviderKind::ChatgptAccount {
                                    "Sign out"
                                } else {
                                    "Remove"
                                },
                                false,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| this.ai_remove(kind, cx))),
                        );
            } else {
                controls = match kind {
                    ProviderKind::AnthropicApi => controls
                        .child(input_box("ai-key-anthropic", &s.anthropic_key))
                        .children(save_chip(
                            &self.theme,
                            "ai-save-anthropic",
                            "Save the Anthropic key",
                            cx.listener(|this, _, window, cx| {
                                this.ai_save_key(ProviderKind::AnthropicApi, window, cx)
                            }),
                        )),
                    ProviderKind::OpenaiApi => controls
                        .child(input_box("ai-key-openai", &s.openai_key))
                        .children(save_chip(
                            &self.theme,
                            "ai-save-openai",
                            "Save the OpenAI key",
                            cx.listener(|this, _, window, cx| {
                                this.ai_save_key(ProviderKind::OpenaiApi, window, cx)
                            }),
                        )),
                    ProviderKind::CloudflareWorkersAi => controls
                        .child(input_box("ai-cf-account", &s.cf_account))
                        .child(input_box("ai-cf-token", &s.cf_token))
                        .children(save_chip(
                            &self.theme,
                            "ai-save-cloudflare",
                            "Save the Cloudflare account",
                            cx.listener(|this, _, window, cx| this.ai_save_cloudflare(window, cx)),
                        )),
                    ProviderKind::ChatgptAccount => {
                        if s.chatgpt_running.is_some() {
                            controls
                                .child(
                                    div()
                                        .ui_text(TextSize::Label)
                                        .text_color(p.muted)
                                        .child("Waiting for the browser…"),
                                )
                                .child(
                                    chip(&self.theme, "ai-chatgpt-cancel", "Cancel", false)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if let Some(Overlay::Settings(s)) =
                                                this.ai.overlay.as_mut()
                                                && let Some(c) = s.chatgpt_running.take()
                                            {
                                                c.cancel();
                                            }
                                            cx.notify();
                                        })),
                                )
                        } else {
                            controls.child(
                                chip(
                                    &self.theme,
                                    "ai-chatgpt",
                                    if s.chatgpt_notice {
                                        "Continue to the browser"
                                    } else {
                                        "Sign in with ChatGPT"
                                    },
                                    false,
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| this.ai_chatgpt_sign_in(window, cx),
                                )),
                            )
                        }
                    }
                    _ => controls,
                };
            }
            if ready && !row.is_default {
                controls = controls.child(
                    named_chip(
                        &self.theme,
                        format!("ai-use-{name}"),
                        format!("Use {} for generating", kind.label()),
                        crate::keymap::hint("Use for ⌃⌘G"),
                        false,
                    )
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.ai_use(kind, window, cx)),
                    ),
                );
            }
            div()
                .id(SharedString::from(format!("ai-row-{name}")))
                .py(px(7.))
                .rule_b(&p)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(div().font_weight(FontWeight::MEDIUM).child(kind.label()))
                        .child(
                            div()
                                .ui_text(TextSize::Small)
                                .text_color(tone_color)
                                .child(word),
                        )
                        .when(row.is_default && ready, |d| {
                            d.child(
                                div()
                                    .ui_text(TextSize::Small)
                                    .px(px(6.))
                                    .corner(self.theme.radii().chip)
                                    .border_1()
                                    .border_color(p.accent)
                                    .text_color(p.accent_text())
                                    .child(crate::keymap::hint("⌃⌘G uses this")),
                            )
                        }),
                )
                .child(
                    div()
                        .ui_text(TextSize::Label)
                        .text_color(p.muted)
                        .child(ais::how(kind)),
                )
                .when(
                    kind == ProviderKind::ChatgptAccount && s.chatgpt_notice,
                    |d| {
                        d.child(
                            div()
                                .mt(px(4.))
                                .p(px(8.))
                                .corner(self.theme.radii().control)
                                .border_1()
                                .border_color(p.warn)
                                .ui_text(TextSize::Label)
                                .line_height(relative(1.4))
                                .child(ais::CHATGPT_NOTICE),
                        )
                    },
                )
                .child(controls)
        });
        let default = s.rows.iter().find(|r| r.is_default).map(|r| r.kind);
        crate::a11y::group("ai.settings", "AI providers")
            .track_focus(&s.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" {
                    cx.stop_propagation();
                    this.ai_close(window, cx);
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                cx.stop_propagation();
                this.ai_close(window, cx);
            }))
            .child(heading("Settings › AI".into()))
            .child(div().text_color(p.muted).ui_text(TextSize::Callout).line_height(relative(1.45)).child(
                crate::keymap::hint("AI stays off until you switch a provider on or sign in to one. Then ⌃⌘G inside \
                 [TK]instruction[/TK] writes the gap, and the text is disclosed as generated when \
                 you publish. Keys go straight to your macOS Keychain and are never shown again. \
                 There's no claude.ai login: to use a Claude plan, switch on Claude Code."),
            ))
            .child(div().flex().flex_col().mt(px(6.)).children(rows))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .mt(px(10.))
                    .child(
                        div()
                            .w(crate::type_scale::len(150.))
                            .flex_none()
                            .ui_text(TextSize::CaptionLarge)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.muted)
                            .child(match default {
                                Some(k) => format!("MODEL · {}", k.config_name().to_uppercase()),
                                None => "MODEL".to_string(),
                            }),
                    )
                    .child(input_box("ai-model", &s.model))
                    .children(save_chip(
                        &self.theme,
                        "ai-save-model",
                        "Save the model",
                        cx.listener(|this, _, window, cx| this.ai_save_model(window, cx)),
                    )),
            )
            .when_some(s.message.clone(), |d, (m, is_err)| {
                d.child(
                    div()
                        .id("ai-settings-message")
                        .mt(px(8.))
                        .ui_text(TextSize::Callout)
                        .text_color(if is_err { p.over_text() } else { p.green_text() })
                        .child(m),
                )
            })
            .child(keys(p, self.theme.radii(), &[("⏎", "save a field"), ("esc", "close")]))
            // Windows: a way out for the mouse, too.
            .when(cfg!(target_os = "windows"), |d| {
                d.child(
                    div().mt(px(10.)).flex().justify_end().child(
                        chip(&self.theme, "ai-settings-done", "Done", true).on_click(
                            cx.listener(|this, _, window, cx| this.ai_close(window, cx)),
                        ),
                    ),
                )
            })
            .into_any_element()
    }
}

/// Windows: a Save button beside a field, which macOS saves with ⏎ alone.
fn save_chip(
    t: &crate::theme::Theme,
    id: &'static str,
    // What it saves: each field has one.
    name: &'static str,
    save: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Option<Stateful<Div>> {
    cfg!(target_os = "windows").then(|| {
        crate::a11y::button(ax_id(id), name)
            .map(|d| chip_style(d, t, "Save", false))
            .on_click(save)
    })
}

/// `BLYGGER_TIMING`: print what AI did (automation; never any secret).
fn timing() -> bool {
    crate::dev_flags::get().timing
}

/// `H` in the palette: default → on → off → default.
fn next_highlight(m: blyg_core::HighlightMode) -> blyg_core::HighlightMode {
    use blyg_core::HighlightMode as M;
    match m {
        M::Default => M::Show,
        M::Show => M::Hide,
        M::Hide => M::Default,
    }
}

fn heading(s: String) -> Div {
    div()
        .mb(px(8.))
        .font_weight(FontWeight::SEMIBOLD)
        .ui_text(TextSize::Body)
        .child(s)
}

/// A chip's AX id: `ai-save-model` reads `ai.save-model`.
fn ax_id(id: impl Into<SharedString>) -> SharedString {
    id.into().replacen('-', ".", 1).into()
}

/// A button chip named by its label.
fn chip(
    t: &crate::theme::Theme,
    id: impl Into<SharedString>,
    label: &'static str,
    primary: bool,
) -> Stateful<Div> {
    crate::a11y::button(ax_id(id), label).map(|d| chip_style(d, t, label, primary))
}

/// A button chip named more fully than it's drawn: without the key its
/// label says, or with which of its kind it is.
fn named_chip(
    t: &crate::theme::Theme,
    id: impl Into<SharedString>,
    name: impl Into<SharedString>,
    label: &'static str,
    primary: bool,
) -> Stateful<Div> {
    crate::a11y::button(ax_id(id), name).map(|d| chip_style(d, t, label, primary))
}

fn chip_style(
    d: Stateful<Div>,
    t: &crate::theme::Theme,
    label: &'static str,
    primary: bool,
) -> Stateful<Div> {
    let p = t.palette;
    d.px(px(10.))
        .py(px(3.))
        .map(|d| crate::theme_ext::chip(d, t, primary))
        .cursor_pointer()
        .ui_text(TextSize::Callout)
        .hover(|s| s.border_color(p.accent).bg(p.hover()))
        .child(label)
}

fn keys(
    p: crate::theme::Palette,
    radii: crate::theme::Radii,
    items: &[(&'static str, &'static str)],
) -> Div {
    let owned: Vec<(&'static str, String)> =
        items.iter().map(|(k, l)| (*k, l.to_string())).collect();
    keys_owned(p, radii, &owned)
}

/// [`keys`], with words made as it's drawn ("apply 3 fixes").
fn keys_owned(
    p: crate::theme::Palette,
    radii: crate::theme::Radii,
    items: &[(&'static str, String)],
) -> Div {
    div()
        .mt(px(12.))
        .flex()
        .gap(px(14.))
        .text_color(p.muted)
        .ui_text(TextSize::Label)
        .children(items.iter().map(|(k, label)| {
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .child(
                    div()
                        .px(px(6.))
                        .py(px(1.))
                        .corner(radii.kbd)
                        .border_1()
                        .border_b_2()
                        .border_color(p.edge())
                        .text_color(p.ink)
                        .child(*k),
                )
                .child(label.clone())
        }))
}

fn diff_col(
    p: crate::theme::Palette,
    radii: crate::theme::Radii,
    body_font: &SharedString,
    label: &'static str,
    runs: &[(crate::vm::DiffOp, String)],
) -> impl IntoElement {
    use crate::vm::DiffOp;
    let text: String = runs.iter().map(|(_, s)| s.as_str()).collect();
    let mut hl = Vec::new();
    let mut at = 0;
    for (op, s) in runs {
        let r = at..at + s.len();
        at += s.len();
        match op {
            DiffOp::Insert => hl.push((
                r,
                HighlightStyle {
                    background_color: Some(p.ins_bg),
                    ..Default::default()
                },
            )),
            DiffOp::Delete => hl.push((
                r,
                HighlightStyle {
                    background_color: Some(p.del_bg),
                    strikethrough: Some(StrikethroughStyle {
                        thickness: px(1.),
                        color: Some(p.over),
                    }),
                    ..Default::default()
                },
            )),
            DiffOp::Same => {}
        }
    }
    div()
        .id(label)
        .flex_1()
        .min_w_0()
        .max_h(px(300.))
        .scrolls_y()
        .p(px(8.))
        .corner(radii.control)
        .border_1()
        .border_color(p.edge())
        .child(
            div()
                .mb(px(4.))
                .font_weight(FontWeight::SEMIBOLD)
                .ui_text(TextSize::CaptionLarge)
                .text_color(p.muted)
                .child(label),
        )
        .child(
            div()
                .font_family(body_font.clone())
                .ui_text(TextSize::Body)
                .line_height(relative(1.45))
                .child(StyledText::new(text).with_highlights(hl)),
        )
}

impl AiView {
    /// An AI sheet or palette is showing (the preview webview must hide:
    /// a native view would sit on top of it).
    pub fn has_overlay(&self) -> bool {
        self.overlay.is_some()
    }
}
