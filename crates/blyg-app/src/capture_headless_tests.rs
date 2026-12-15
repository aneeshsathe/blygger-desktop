//! Quick capture's global, without the global hotkey: for tests that open
//! the main window the way the app does (`open_main` hands it the window,
//! through `set_main`), and must never grab a real system hotkey.

use std::sync::Arc;

use blyg_core::Backend;
use gpui_kit::App;

use super::CaptureGlobal;
use crate::prefs::Prefs;

/// `init` without the hotkey or its listener.
pub(crate) fn init_without_hotkey(backend: Arc<dyn Backend>, prefs: &Prefs, cx: &mut App) {
    cx.set_global(CaptureGlobal {
        manager: None,
        hotkey: None,
        window: None,
        backend,
        prefs: prefs.clone(),
        main: None,
        opening: None,
    });
}

/// The interface's size a panel opened now would have, in percent.
pub(crate) fn next_ui_size(cx: &App) -> u16 {
    cx.global::<CaptureGlobal>().prefs.ui_scale.percent()
}
