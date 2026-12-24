//! --- video clips --- Settings › VIDEO CLIPS (studio 0.81-0.82): the
//! largest clip the blyg takes (`videoClipMb`) and how many it holds
//! (`videoClipsMax`, 0 turning uploads off), each saved alone (a partial
//! `PATCH /api/settings`); the blyg's own bound on the size
//! (`videoClipMbCeiling`) is shown, never written. No row on a blyg that
//! takes no clips. The composer's side is `app/upload.rs`.

use blyg_core::video_clips::ClipSettings;

use super::*;
use crate::app::reading::Load;

/// The sizes offered, in MB (those over the blyg's ceiling are left out;
/// a size set elsewhere is shown as well).
const SIZES: [u32; 5] = [7, 15, 25, 49, 100];
/// The counts offered (0: off).
const COUNTS: [u32; 4] = [0, 100, 1000, 10_000];

impl MainView {
    /// Read the blyg's clip settings (Settings opening asks).
    pub(crate) fn clips_refresh(&mut self, cx: &mut Context<Self>) {
        if matches!(self.upkeep.clips, Load::Loading) {
            return;
        }
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move { backend.video_clip_settings() });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                v.upkeep.clips = match r {
                    Ok(Some(s)) => Load::Ready(s),
                    Ok(None) => Load::Unavailable,
                    Err(e) => match std::mem::take(&mut v.upkeep.clips) {
                        Load::Ready(s) => Load::Ready(s),
                        _ => Load::Failed(e.to_string()),
                    },
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// *Largest clip*: saves `videoClipMb` only.
    pub(crate) fn clips_choose_mb(&mut self, mb: u32, cx: &mut Context<Self>) {
        self.clips_save(
            ClipSettings {
                mb: Some(mb),
                ..Default::default()
            },
            cx,
        );
    }

    /// *How many*: saves `videoClipsMax` only.
    pub(crate) fn clips_choose_max(&mut self, max: u32, cx: &mut Context<Self>) {
        self.clips_save(
            ClipSettings {
                max: Some(max),
                ..Default::default()
            },
            cx,
        );
    }

    /// A partial write: shown at once, and the blyg's answer kept.
    fn clips_save(&mut self, patch: ClipSettings, cx: &mut Context<Self>) {
        let Load::Ready(cur) = &mut self.upkeep.clips else {
            return;
        };
        if patch.mb.is_some_and(|n| cur.mb == Some(n))
            || patch.max.is_some_and(|n| cur.max == Some(n))
        {
            return;
        }
        cur.mb = patch.mb.or(cur.mb);
        cur.max = patch.max.or(cur.max);
        cx.notify();
        let backend = self.backend.clone();
        let task = cx.background_spawn(async move { backend.save_video_clip_settings(&patch) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let _ = this.update(cx, |v, cx| {
                match r {
                    Ok(s) => v.upkeep.clips = Load::Ready(s),
                    Err(e) => {
                        v.show_toast(
                            "Couldn't save the video clip setting",
                            Some(e.to_string().into()),
                            cx,
                        );
                        v.clips_refresh(cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The row's note: the blyg's ceiling, and what 0 means.
    pub(crate) fn render_clip_note(&self) -> Option<String> {
        let Load::Ready(cur) = &self.upkeep.clips else {
            return None;
        };
        Some(format!(
            "Your blyg takes clips of up to {} MB (what one upload can carry). \
             Off keeps the clips you have and takes no more.",
            cur.ceiling_mb()
        ))
    }

    /// Settings › VIDEO CLIPS: `None` (no row) when the blyg takes none.
    pub(crate) fn render_clip_settings(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use crate::app::settings_page::{note, radios};
        let p = self.palette;
        let theme = &*self.theme;
        let chip = |id: String, label: String, on: bool| {
            let sel = id.clone();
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
        let heading = |s: &'static str| div().ui_text(TextSize::Small).text_color(p.muted).child(s);
        Some(match &self.upkeep.clips {
            Load::Unavailable | Load::Idle => return None,
            Load::Loading => muted("Reading your blyg's settings…".into()),
            Load::Failed(e) => muted(format!(
                "Couldn't read your blyg's video clip settings: {e}"
            )),
            Load::Ready(cur) => {
                let ceiling = cur.ceiling_mb();
                let mut sizes: Vec<u32> = SIZES.iter().copied().filter(|n| *n <= ceiling).collect();
                sizes.extend(cur.mb.filter(|n| !sizes.contains(n)));
                sizes.sort_unstable();
                let mut counts = COUNTS.to_vec();
                counts.extend(cur.max.filter(|n| !counts.contains(n)));
                counts.sort_unstable();
                let size = radios("settings.clips-mb", "Largest clip")
                    .child(heading("Largest clip"))
                    .children(sizes.into_iter().map(|n| {
                        chip(
                            format!("clips-mb-{n}"),
                            format!("{n} MB"),
                            cur.mb == Some(n),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.clips_choose_mb(n, cx)))
                    }));
                let count = radios("settings.clips-max", "Clips this blyg holds")
                    .child(heading("Clips this blyg holds"))
                    .children(counts.into_iter().map(|n| {
                        let label = if n == 0 {
                            "Off".to_string()
                        } else {
                            format!("{n}")
                        };
                        chip(format!("clips-max-{n}"), label, cur.max == Some(n)).on_click(
                            cx.listener(move |this, _, _, cx| this.clips_choose_max(n, cx)),
                        )
                    }));
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(size)
                    .child(count)
                    .children(self.render_clip_note().map(|n| note(&p, n)))
                    .into_any_element()
            }
        })
    }
}
