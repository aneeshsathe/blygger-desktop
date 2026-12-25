//! HIG 03:M-D, M-E, M-H: the system's display settings, read in one place:
//! Reduce Transparency, Increase Contrast, Differentiate Without Colour,
//! Reduce Motion, and the accent colour (`system_accent` says how).
//!
//! - **macOS**: NSWorkspace's `accessibilityDisplayShould…` flags through
//!   objc2-app-kit's typed binding, read once and again on
//!   `NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification`; the
//!   accent again on `NSSystemColorsDidChangeNotification`.
//! - **Windows**: "Transparency effects" (the registry's
//!   `Personalize\EnableTransparency`) and high contrast
//!   (`SPI_GETHIGHCONTRAST`, which counts as Increase Contrast), and the
//!   accent, re-read every two seconds while the app runs. Windows has no Differentiate
//!   Without Colour, and its animation setting isn't read (Reduce Motion
//!   stays off there, as before).
//! - **Dev flags** win over the system: `BLYGGER_REDUCE_TRANSPARENCY`,
//!   `BLYGGER_INCREASE_CONTRAST`, `BLYGGER_REDUCE_MOTION`,
//!   `BLYGGER_SYSTEM_ACCENT` ([`with_flags`]).
//! - **Tests** read no machine's settings: everything is off (and
//!   there is no system accent) unless a test
//!   [`force`]s it on its thread.
//!
//! When a setting changes, [`watch`] sets the [`Changed`] global (the main
//! window observes it and takes its theme again) and redraws every window.
//!
//! What each setting changes: Reduce Transparency makes floating chrome
//! opaque ([`surface`], used by `theme_ext`'s grounds; veils stay
//! translucent dims, as no text sits on them); Increase
//! Contrast draws with `Theme::increased()` (`theme::resolve`);
//! Differentiate Without Colour gives unread marks shapes
//! (`ax_marks::unread_shape`); Reduce Motion is `delight::reduce_motion`'s.
//! What it doesn't do: map Windows high contrast's own system colours in
//! (high contrast takes the increased palette of the chosen theme instead).

use std::sync::Mutex;

use gpui_kit::{App, Global, Hsla};

use crate::dev_flags::DevFlags;
use crate::system_accent::SystemAccent;

/// The display settings, as the app draws by them.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Display {
    pub reduce_transparency: bool,
    pub increase_contrast: bool,
    pub differentiate_without_color: bool,
    pub reduce_motion: bool,
    /// The accent the user chose for the system; `None` while it is
    /// Multicolour (each app's own) or can't be read.
    pub accent: Option<SystemAccent>,
}

/// A GPUI global set again whenever the settings change: the main window
/// observes it to take its theme again ([`get`] says what they are).
#[derive(Debug, Default, Clone, Copy)]
pub struct Changed;

impl Global for Changed {}

/// The system's settings as last read (`None`: not read yet).
static SYSTEM: Mutex<Option<Display>> = Mutex::new(None);

/// The system's settings, read on first use and kept until [`watch`]
/// sees them change.
pub fn system() -> Display {
    let mut s = SYSTEM.lock().unwrap_or_else(|e| e.into_inner());
    *s.get_or_insert_with(|| read_system(None))
}

/// `sys` with the dev flags over it: a flag set wins, either way.
pub fn with_flags(sys: Display, f: &DevFlags) -> Display {
    Display {
        reduce_transparency: f.reduce_transparency.unwrap_or(sys.reduce_transparency),
        increase_contrast: f.increase_contrast.unwrap_or(sys.increase_contrast),
        differentiate_without_color: sys.differentiate_without_color,
        reduce_motion: f.reduce_motion.unwrap_or(sys.reduce_motion),
        accent: f.system_accent.unwrap_or(sys.accent),
    }
}

/// The settings the app draws by now.
pub fn get() -> Display {
    #[cfg(test)]
    if let Some(d) = FORCED.with(std::cell::Cell::get) {
        return d;
    }
    with_flags(system(), crate::dev_flags::get())
}

pub fn reduce_transparency() -> bool {
    get().reduce_transparency
}

pub fn differentiate_without_color() -> bool {
    get().differentiate_without_color
}

/// A chrome surface's fill (`fill`, drawn over `under`): as it is, or under
/// Reduce Transparency laid over `under` and drawn opaque, so nothing shows
/// through it. Every translucent chrome ground goes through here, but for
/// the material (`theme_ext`, HIG plan L-C), which is its tint made solid.
pub fn surface(fill: Hsla, under: Hsla) -> Hsla {
    if fill.a >= 1.0 || !reduce_transparency() {
        return fill;
    }
    let under = Hsla { a: 1.0, ..under };
    crate::theme::mix(under, Hsla { a: 1.0, ..fill }, fill.a)
}

/// Re-read the system's settings and, when they changed, tell the windows.
fn refresh(cx: &mut App) {
    let before = *SYSTEM.lock().unwrap_or_else(|e| e.into_inner());
    let fresh = read_system(before.and_then(|d| d.accent));
    *SYSTEM.lock().unwrap_or_else(|e| e.into_inner()) = Some(fresh);
    if before != Some(fresh) {
        cx.set_global(Changed);
        cx.refresh_windows();
    }
}

/// Follow the system's settings while the app runs (first thing after
/// GPUI starts): macOS tells us when they change; Windows is asked every
/// two seconds.
pub fn watch(cx: &mut App) {
    // Read here, on the main thread, before another can be the first to ask:
    // the accent can only be read on it.
    system();
    cx.set_global(Changed);
    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = async_channel::unbounded::<()>();
        mac::observe(tx);
        cx.spawn(async move |cx| {
            while rx.recv().await.is_ok() {
                cx.update(refresh);
            }
        })
        .detach();
    }
    #[cfg(target_os = "windows")]
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(2))
                .await;
            cx.update(refresh);
        }
    })
    .detach();
}

/// The system's settings now (all off in tests, which read no machine's).
/// `accent` is the last one read, kept when this read of it fails.
#[cfg_attr(
    not(any(target_os = "macos", target_os = "windows")),
    expect(unused_variables, reason = "no system accent to read here")
)]
fn read_system(accent: Option<SystemAccent>) -> Display {
    if cfg!(test) {
        return Display::default();
    }
    #[cfg(target_os = "macos")]
    return mac::read(accent);
    #[cfg(target_os = "windows")]
    return win::read(accent);
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    Display::default()
}

#[cfg(target_os = "macos")]
mod mac {
    use super::{Display, SystemAccent};
    use crate::system_accent;

    /// NSWorkspace's four display flags (typed, safe calls).
    pub(super) fn read(accent: Option<SystemAccent>) -> Display {
        let ws = objc2_app_kit::NSWorkspace::sharedWorkspace();
        Display {
            reduce_transparency: ws.accessibilityDisplayShouldReduceTransparency(),
            increase_contrast: ws.accessibilityDisplayShouldIncreaseContrast(),
            differentiate_without_color: ws.accessibilityDisplayShouldDifferentiateWithoutColor(),
            reduce_motion: ws.accessibilityDisplayShouldReduceMotion(),
            accent: system_accent::after_read(accent, system_accent::read()),
        }
    }

    /// Send on `tx` each time the display options or the system's colours
    /// (the accent among them) change. The observers live as long as the app
    /// (they are never removed).
    #[expect(
        unsafe_code,
        reason = "Cocoa FFI: the display-options and system-colours notifications"
    )]
    pub(super) fn observe(tx: async_channel::Sender<()>) {
        use objc2_app_kit::{
            NSSystemColorsDidChangeNotification, NSWorkspace,
            NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
        };
        use objc2_foundation::{NSNotification, NSNotificationCenter, NSOperationQueue};
        let block = block2::RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| {
            let _ = tx.try_send(());
        });
        let queue = NSOperationQueue::mainQueue();
        // SAFETY: AppKit's own constants, set before any code of ours runs.
        let (options, colours) = unsafe {
            (
                NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
                NSSystemColorsDidChangeNotification,
            )
        };
        // Workspace notifications have a centre of their own.
        for (center, name) in [
            (NSWorkspace::sharedWorkspace().notificationCenter(), options),
            (NSNotificationCenter::defaultCenter(), colours),
        ] {
            // SAFETY: no sender object is filtered on; the block only sends
            // on a channel (Send), and runs on the main queue. The returned
            // observer token is kept for the life of the app, as the
            // notification centre expects of a block observer.
            let token = unsafe {
                center.addObserverForName_object_queue_usingBlock(
                    Some(name),
                    None,
                    Some(&queue),
                    &block,
                )
            };
            std::mem::forget(token);
        }
    }
}

#[cfg(target_os = "windows")]
mod win {
    use super::{Display, SystemAccent};
    use crate::system_accent;

    /// Transparency effects off is Reduce Transparency; high contrast on is
    /// Increase Contrast.
    pub(super) fn read(accent: Option<SystemAccent>) -> Display {
        Display {
            reduce_transparency: transparency_effects() == Some(false),
            increase_contrast: high_contrast(),
            differentiate_without_color: false,
            reduce_motion: false,
            accent: system_accent::after_read(accent, system_accent::read()),
        }
    }

    /// `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`
    /// `EnableTransparency` (a DWORD, 0 = off). `None` when it's absent.
    #[expect(unsafe_code, reason = "Win32 FFI: RegGetValueW")]
    fn transparency_effects() -> Option<bool> {
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::System::Registry::{
            HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW,
        };
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
        let name = wide("EnableTransparency");
        let mut value: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        // SAFETY: both strings are NUL-terminated UTF-16 that outlive the
        // call; the data buffer is a u32 whose size is passed, and the call
        // asks for a DWORD only (RRF_RT_REG_DWORD), so it writes at most 4
        // bytes; the type out-pointer may be null.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&mut value as *mut u32).cast(),
                &mut size,
            )
        };
        (status == ERROR_SUCCESS).then_some(value != 0)
    }

    /// `SystemParametersInfoW(SPI_GETHIGHCONTRAST)`'s `HCF_HIGHCONTRASTON`.
    #[expect(unsafe_code, reason = "Win32 FFI: SystemParametersInfoW")]
    fn high_contrast() -> bool {
        use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SPI_GETHIGHCONTRAST, SystemParametersInfoW,
        };
        let mut hc = HIGHCONTRASTW {
            cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
            dwFlags: 0,
            lpszDefaultScheme: std::ptr::null_mut(),
        };
        // SAFETY: SPI_GETHIGHCONTRAST fills a HIGHCONTRASTW whose cbSize is
        // set and whose size is passed as uiParam; no ini update is asked.
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETHIGHCONTRAST,
                hc.cbSize,
                (&mut hc as *mut HIGHCONTRASTW).cast(),
                0,
            )
        };
        ok != 0 && hc.dwFlags & HCF_HIGHCONTRASTON != 0
    }
}

#[cfg(test)]
thread_local! {
    /// The settings a test set on this thread ([`force`]).
    static FORCED: std::cell::Cell<Option<Display>> = const { std::cell::Cell::new(None) };
}

/// Tests: draw by `d` on this thread, whatever the system or the dev flags
/// say, until the guard drops (which puts back what was forced before).
#[cfg(test)]
#[must_use]
pub(crate) fn force(d: Display) -> Forced {
    Forced {
        before: FORCED.with(|f| f.replace(Some(d))),
    }
}

/// Holds [`force`]'s settings while it lives.
#[cfg(test)]
pub(crate) struct Forced {
    before: Option<Display>,
}

#[cfg(test)]
impl Drop for Forced {
    fn drop(&mut self) {
        FORCED.with(|f| f.set(self.before));
    }
}
