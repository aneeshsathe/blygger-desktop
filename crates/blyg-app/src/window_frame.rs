//! --- window frame --- The main window reopens where it was (HIG
//! *launching* › "restore the previous state"; the HIG plan's `02:T9`, the
//! frame half). Its frame and display go into `state.json`
//! (`AppState::window_frame`) once a move or resize has paused for
//! [`SAVE_AFTER`], and when the app quits; `open_main` opens the next
//! window at [`opening`].
//!
//! The frame goes back through the `WindowOptions` bounds rather than the
//! macOS native blob (`Window::native_window_state`): Windows has no blob,
//! and the restoration oracle (`app/hig_restoration_tests.rs`) sees only
//! bounds. Which screen and post the window shows is not restored here (the
//! HIG plan's Q4).

use std::path::{Path, PathBuf};
use std::time::Duration;

use blyg_core::state::{AppState, WindowFrame};
use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Context, DisplayId, Entity, Global, Pixels,
    Subscription, Task, Window, WindowBounds, point, px, size,
};

/// How long a move or resize must pause before the frame is written: a
/// drag reports every step, and `state.json` is written once it stops.
pub(crate) const SAVE_AFTER: Duration = Duration::from_millis(500);

/// A fresh window's size, centred on the main display.
const FIRST_SIZE: (f32, f32) = (1100., 720.);

/// The main window's least size (`WindowOptions::window_min_size`): a
/// smaller saved frame grows to it.
pub(crate) const MIN_SIZE: (f32, f32) = (640., 360.);

/// How a platform's window bounds are measured. macOS: from the top left of
/// the window's own display (`MacWindowState::bounds` takes the screen's
/// origin off; `MacWindow::open` adds the `display_id` display's back).
/// Windows: in the virtual desktop every monitor shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Coords {
    /// One space across all displays (Windows).
    Global,
    /// Each display has its own, starting at its top left (macOS).
    PerDisplay,
}

/// This platform's [`Coords`].
pub(crate) const COORDS: Coords = if cfg!(target_os = "macos") {
    Coords::PerDisplay
} else {
    Coords::Global
};

/// A connected display as the restore needs it.
#[derive(Debug, Clone)]
pub(crate) struct Screen {
    /// The id `WindowOptions::display_id` opens a window on.
    pub id: DisplayId,
    /// Its stable id (`PlatformDisplay::uuid`), when the platform gives one.
    pub uuid: Option<String>,
    /// Where a window can go: the display less the menu bar, Dock or
    /// taskbar, in the platform's [`Coords`].
    pub visible: Bounds<Pixels>,
}

impl Screen {
    /// A display with no area to place a window in (a platform glitch) is
    /// no place for one, and would make the fit's clamp panic.
    fn has_room(&self) -> bool {
        let size = self.visible.size;
        f32::from(size.width) > 0. && f32::from(size.height) > 0.
    }
}

/// Where and on which display a window opens: `WindowOptions`'
/// `window_bounds` and `display_id`, which go together (macOS reads the
/// bounds against the display; Windows drops bounds off the display).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Opening {
    pub bounds: WindowBounds,
    pub display: Option<DisplayId>,
}

/// The connected displays, the main one first. Called only when a frame
/// was saved, so a first launch never asks the platform for its displays.
fn screens(cx: &App) -> Vec<Screen> {
    let primary = cx.primary_display().map(|d| d.id());
    let mut all = cx.displays();
    all.sort_by_key(|d| Some(d.id()) != primary);
    all.iter()
        .map(|d| Screen {
            id: d.id(),
            uuid: d.uuid().ok().map(|u| u.to_string()),
            visible: d.visible_bounds(),
        })
        .collect()
}

/// What `state.json` keeps of a window's bounds (its restore frame when
/// maximized or full screen) on `display`. `None` for a frame that isn't
/// finite: JSON writes NaN as `null`, which doesn't load, and the whole
/// state would be lost with it.
pub(crate) fn frame_of(bounds: WindowBounds, display: Option<String>) -> Option<WindowFrame> {
    let b = bounds.get_bounds();
    let finite = [b.origin.x, b.origin.y, b.size.width, b.size.height]
        .into_iter()
        .all(|p| f32::from(p).is_finite());
    finite.then(|| WindowFrame {
        x: b.origin.x.into(),
        y: b.origin.y.into(),
        width: b.size.width.into(),
        height: b.size.height.into(),
        display,
        maximized: matches!(bounds, WindowBounds::Maximized(_)),
    })
}

/// Where a saved frame reopens among the connected `screens` (the main one
/// first), measured in `coords`. It goes back on the display it was on, by
/// id, grown to [`MIN_SIZE`] and then moved and shrunk to fit that
/// display's visible area. An id no display has (unplugged, or renamed
/// across a reboot): with [`Coords::Global`] the display the frame overlaps
/// most, else centred on the main display; with [`Coords::PerDisplay`] the
/// frame says nothing about which display, so it is fitted onto the main
/// one where it was on its own. `None` for an empty frame: open as a first
/// launch does. A full-screen window reopens windowed.
pub(crate) fn restore_bounds(
    saved: &WindowFrame,
    screens: &[Screen],
    coords: Coords,
) -> Option<Opening> {
    if !(saved.width > 0. && saved.height > 0.) {
        return None;
    }
    let (min_w, min_h) = MIN_SIZE;
    let frame = Bounds {
        origin: point(px(saved.x), px(saved.y)),
        size: size(px(saved.width.max(min_w)), px(saved.height.max(min_h))),
    };
    let screens: Vec<&Screen> = screens.iter().filter(|s| s.has_room()).collect();
    let by_id = saved.display.as_ref().and_then(|id| {
        screens
            .iter()
            .copied()
            .find(|s| s.uuid.as_ref() == Some(id))
    });
    let by_place = || match coords {
        Coords::PerDisplay => None,
        Coords::Global => screens
            .iter()
            .map(|s| (overlap(frame, s.visible), *s))
            .filter(|(area, _)| *area > 0.)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, s)| s),
    };
    let (placed, display) = match (by_id.or_else(by_place), screens.first()) {
        (Some(screen), _) => (fit(frame, screen.visible), Some(screen.id)),
        (None, Some(main)) => {
            let fitted = fit(frame, main.visible);
            let placed = match coords {
                Coords::Global => Bounds::centered_at(main.visible.center(), fitted.size),
                Coords::PerDisplay => fitted,
            };
            (placed, Some(main.id))
        }
        (None, None) => (frame, None),
    };
    let bounds = if saved.maximized {
        WindowBounds::Maximized(placed)
    } else {
        WindowBounds::Windowed(placed)
    };
    Some(Opening { bounds, display })
}

/// The area two rectangles share (0 when they don't meet).
fn overlap(a: Bounds<Pixels>, b: Bounds<Pixels>) -> f32 {
    let w = a.right().min(b.right()) - a.origin.x.max(b.origin.x);
    let h = a.bottom().min(b.bottom()) - a.origin.y.max(b.origin.y);
    f32::from(w).max(0.) * f32::from(h).max(0.)
}

/// `frame` shrunk to fit `area` (which has room) and moved inside it.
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
/// the first-launch size on the main display.
pub(crate) fn opening(cx: &mut App) -> Opening {
    let dir = data_dir(cx);
    opening_from(dir.as_deref(), cx)
}

/// [`opening`] with the data dir given. A keeper still watching a closed
/// window writes its last frame first, so a window reopened from the Dock
/// within [`SAVE_AFTER`] opens where the old one was left.
pub(crate) fn opening_from(dir: Option<&Path>, cx: &mut App) -> Opening {
    flush(cx);
    dir.and_then(|d| AppState::load(d).window_frame)
        .and_then(|saved| restore_bounds(&saved, &screens(cx), COORDS))
        .unwrap_or_else(|| {
            let (w, h) = FIRST_SIZE;
            Opening {
                bounds: WindowBounds::Windowed(Bounds::centered(None, size(px(w), px(h)), cx)),
                display: None,
            }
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
    /// The frame as it is now (none while the window is on no display).
    latest: Option<WindowFrame>,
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
    keeper: Entity<FrameKeeper>,
}

impl Global for Kept {}

/// Keep `window`'s frame in the `state.json` in `data_dir`: written once a
/// move or resize pauses, and when the app quits. A keeper already
/// watching a window (one closed and reopened from the Dock) writes its
/// last frame first, so a pause it was waiting out isn't lost.
pub(crate) fn keep(window: AnyWindowHandle, data_dir: PathBuf, cx: &mut App) {
    flush(cx);
    let keeper = window.update(cx, |_, window, cx| {
        cx.new(|cx| FrameKeeper::new(data_dir, window, cx))
    });
    match keeper {
        Ok(keeper) => cx.set_global(Kept { keeper }),
        Err(e) => eprintln!("blygger: can't keep the window's frame: {e}"),
    }
}

/// Write the kept window's frame now, if it has one `state.json` lacks.
fn flush(cx: &mut App) {
    if let Some(keeper) = cx.try_global::<Kept>().map(|k| k.keeper.clone()) {
        keeper.update(cx, |keeper, _| keeper.write());
    }
}

/// How many times the kept window's frame was written.
#[cfg(test)]
pub(crate) fn writes(cx: &App) -> usize {
    cx.try_global::<Kept>()
        .map_or(0, |k| k.keeper.read(cx).writes)
}

impl FrameKeeper {
    fn new(data_dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let subs = vec![
            cx.observe_window_bounds(window, |this, window, cx| {
                // No display (macOS gives a made-up frame then): keep the
                // last real frame.
                let Some(frame) = frame_now(window, cx) else {
                    return;
                };
                this.latest = Some(frame);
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
        let Some(frame) = self.latest.clone() else {
            return;
        };
        if self.written.as_ref() == Some(&frame) {
            return;
        }
        self.writes += 1;
        match AppState::update(&self.data_dir, |s| s.window_frame = Some(frame.clone())) {
            Ok(_) => self.written = Some(frame),
            Err(e) => eprintln!("blygger: couldn't save the window's frame: {e}"),
        }
    }
}

/// `window`'s frame and display now, or `None` while it's on no display
/// (or its frame isn't finite).
fn frame_now(window: &Window, cx: &App) -> Option<WindowFrame> {
    let display = window.display(cx)?;
    let uuid = display.uuid().ok().map(|u| u.to_string());
    frame_of(window.window_bounds(), uuid)
}
