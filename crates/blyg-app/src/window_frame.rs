//! --- window frame --- The main window reopens where it was (HIG
//! *launching* › "restore the previous state"; the HIG plan's `02:T9`, the
//! frame half). Its frame and display go into `state.json`
//! (`AppState::window_frame`) once a move or resize has paused for
//! [`SAVE_AFTER`], and when the app quits; `open_main` opens the next
//! window at [`opening_bounds`].
//!
//! The frame goes back through the `WindowOptions` bounds rather than the
//! macOS native blob (`Window::native_window_state`): Windows has no blob,
//! and the restoration oracle (`app/hig_restoration_tests.rs`) sees only
//! bounds. Which screen and post the window shows is not restored here (the
//! HIG plan's Q4).

use std::path::PathBuf;
use std::time::Duration;

use blyg_core::state::{AppState, WindowFrame};
use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Context, Entity, Global, Pixels, Subscription, Task,
    Window, WindowBounds, point, px, size,
};

/// How long a move or resize must pause before the frame is written: a
/// drag reports every step, and `state.json` is written once it stops.
pub(crate) const SAVE_AFTER: Duration = Duration::from_millis(500);

/// A fresh window's size, centred on the main display.
const FIRST_SIZE: (f32, f32) = (1100., 720.);

/// A connected display as the restore needs it.
#[derive(Debug, Clone)]
pub(crate) struct Screen {
    /// Its stable id (`PlatformDisplay::uuid`), when the platform gives one.
    pub uuid: Option<String>,
    /// Where a window can go: the display less the menu bar, Dock or taskbar.
    pub visible: Bounds<Pixels>,
}

/// The connected displays, the main one first.
fn screens(cx: &App) -> Vec<Screen> {
    let primary = cx.primary_display().map(|d| d.id());
    let mut all = cx.displays();
    all.sort_by_key(|d| Some(d.id()) != primary);
    all.iter()
        .map(|d| Screen {
            uuid: d.uuid().ok().map(|u| u.to_string()),
            visible: d.visible_bounds(),
        })
        .collect()
}

/// What `state.json` keeps of a window's bounds (its restore frame when
/// maximized or full screen) on `display`.
pub(crate) fn frame_of(bounds: WindowBounds, display: Option<String>) -> WindowFrame {
    let b = bounds.get_bounds();
    let n = |p: Pixels| f32::from(p).round() as i32;
    WindowFrame {
        x: n(b.origin.x),
        y: n(b.origin.y),
        width: n(b.size.width),
        height: n(b.size.height),
        display,
        maximized: matches!(bounds, WindowBounds::Maximized(_)),
    }
}

/// Where a saved frame reopens among the connected `screens` (the main one
/// first). It goes back on the display it was on (by id, else the one it
/// overlaps most), moved and shrunk to fit that display's visible area. A
/// frame on no connected display (one unplugged since) keeps its size,
/// shrunk to fit, centred on the main display. `None` for an empty frame:
/// open as a first launch does. A full-screen window reopens windowed.
pub(crate) fn restore_bounds(saved: &WindowFrame, screens: &[Screen]) -> Option<WindowBounds> {
    if saved.width <= 0 || saved.height <= 0 {
        return None;
    }
    let frame = Bounds {
        origin: point(px(saved.x as f32), px(saved.y as f32)),
        size: size(px(saved.width as f32), px(saved.height as f32)),
    };
    let by_id = saved
        .display
        .as_ref()
        .and_then(|id| screens.iter().find(|s| s.uuid.as_ref() == Some(id)));
    let by_place = || {
        screens
            .iter()
            .map(|s| (overlap(frame, s.visible), s))
            .filter(|(area, _)| *area > 0.)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, s)| s)
    };
    let placed = match by_id.or_else(by_place) {
        Some(screen) => fit(frame, screen.visible),
        None => match screens.first() {
            Some(main) => {
                let area = main.visible;
                let fitted = fit(frame, area);
                Bounds::centered_at(area.center(), fitted.size)
            }
            None => frame,
        },
    };
    Some(if saved.maximized {
        WindowBounds::Maximized(placed)
    } else {
        WindowBounds::Windowed(placed)
    })
}

/// The area two rectangles share (0 when they don't meet).
fn overlap(a: Bounds<Pixels>, b: Bounds<Pixels>) -> f32 {
    let w = a.right().min(b.right()) - a.origin.x.max(b.origin.x);
    let h = a.bottom().min(b.bottom()) - a.origin.y.max(b.origin.y);
    f32::from(w).max(0.) * f32::from(h).max(0.)
}

/// `frame` shrunk to fit `area` and moved inside it.
fn fit(frame: Bounds<Pixels>, area: Bounds<Pixels>) -> Bounds<Pixels> {
    let w = frame.size.width.min(area.size.width);
    let h = frame.size.height.min(area.size.height);
    let x = frame.origin.x.clamp(area.origin.x, area.right() - w);
    let y = frame.origin.y.clamp(area.origin.y, area.bottom() - h);
    Bounds {
        origin: point(x, y),
        size: size(w, h),
    }
}

/// Where `open_main` opens the main window: the frame saved in `state.json`
/// (in the app's data dir), placed on a connected display, else centred at
/// the first-launch size.
pub(crate) fn opening_bounds(cx: &App) -> WindowBounds {
    data_dir(cx)
        .and_then(|d| AppState::load(&d).window_frame)
        .and_then(|saved| restore_bounds(&saved, &screens(cx)))
        .unwrap_or_else(|| {
            let (w, h) = FIRST_SIZE;
            WindowBounds::Windowed(Bounds::centered(None, size(px(w), px(h)), cx))
        })
}

/// The app's data dir, `state.json`'s home (the `Connection`'s).
pub(crate) fn data_dir(cx: &App) -> Option<PathBuf> {
    cx.try_global::<crate::connection::Connection>()
        .map(|c| c.data_dir.clone())
}

/// Watches one window's frame and writes it to `state.json`.
pub(crate) struct FrameKeeper {
    data_dir: PathBuf,
    /// The frame as it is now.
    latest: WindowFrame,
    /// The frame `state.json` holds, as this keeper last wrote or found it.
    written: Option<WindowFrame>,
    /// The write waiting for a move or resize to pause.
    pending: Option<Task<()>>,
    /// How many times this keeper wrote `state.json`.
    writes: usize,
    _subs: Vec<Subscription>,
}

/// The main window's keeper, held for as long as the app runs (a window
/// reopened from the Dock replaces it).
struct Kept {
    _keeper: Entity<FrameKeeper>,
}

impl Global for Kept {}

/// Keep `window`'s frame in the `state.json` in `data_dir`: written once a
/// move or resize pauses, and when the app quits.
pub(crate) fn keep(window: AnyWindowHandle, data_dir: PathBuf, cx: &mut App) {
    let keeper = window.update(cx, |_, window, cx| {
        cx.new(|cx| FrameKeeper::new(data_dir, window, cx))
    });
    match keeper {
        Ok(keeper) => cx.set_global(Kept { _keeper: keeper }),
        Err(e) => eprintln!("blygger: can't keep the window's frame: {e}"),
    }
}

/// How many times the kept window's frame was written.
#[cfg(test)]
pub(crate) fn writes(cx: &App) -> usize {
    cx.try_global::<Kept>()
        .map_or(0, |k| k._keeper.read(cx).writes)
}

impl FrameKeeper {
    fn new(data_dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let subs = vec![
            cx.observe_window_bounds(window, |this, window, cx| {
                this.latest = frame_now(window, cx);
                this.pending = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(SAVE_AFTER).await;
                    let _ = this.update(cx, |this, _| this.write());
                }));
            }),
            cx.on_app_quit(|this, _| {
                this.write();
                async {}
            }),
        ];
        let written = AppState::load(&data_dir).window_frame;
        FrameKeeper {
            data_dir,
            latest: frame_now(window, cx),
            written,
            pending: None,
            writes: 0,
            _subs: subs,
        }
    }

    /// Write the frame, unless `state.json` already has it.
    fn write(&mut self) {
        self.pending = None;
        if self.written.as_ref() == Some(&self.latest) {
            return;
        }
        let frame = self.latest.clone();
        self.writes += 1;
        match AppState::update(&self.data_dir, |s| s.window_frame = Some(frame.clone())) {
            Ok(_) => self.written = Some(frame),
            Err(e) => eprintln!("blygger: couldn't save the window's frame: {e}"),
        }
    }
}

/// `window`'s frame and display now.
fn frame_now(window: &Window, cx: &App) -> WindowFrame {
    let display = window
        .display(cx)
        .and_then(|d| d.uuid().ok())
        .map(|u| u.to_string());
    frame_of(window.window_bounds(), display)
}
