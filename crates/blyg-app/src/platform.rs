//! Small platform touches GPUI doesn't cover. Most are macOS-only; on
//! Windows the icon comes from the executable's resources (`build.rs`).

/// `packaging/icon.svg` rendered at 512 px (`scripts/make-icon.sh`).
#[cfg_attr(
    all(not(target_os = "macos"), not(test)),
    expect(dead_code, reason = "the macOS app uses it, and tests")
)]
static ICON_PNG: &[u8] = include_bytes!("../../../packaging/icon-512.png");

/// Whether this process runs from inside an `.app` bundle.
#[cfg_attr(
    all(not(target_os = "macos"), not(test)),
    expect(dead_code, reason = "the macOS app uses it, and tests")
)]
pub fn is_bundled(exe: &std::path::Path) -> bool {
    exe.to_string_lossy().contains(".app/Contents/MacOS/")
}

/// A bare `cargo run` binary has no bundle, so the Dock shows a generic
/// icon. Give it ours. Launched from Burrow.app, the bundle's .icns is
/// already in use and this does nothing.
#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "Cocoa FFI: NSApplication's dock icon")]
pub fn set_dock_icon_unless_bundled() {
    if std::env::current_exe().is_ok_and(|p| is_bundled(&p)) {
        return;
    }
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    // SAFETY: plain AppKit calls on the main thread (GPUI's run callback),
    // with nil checks; the NSData copies the static bytes.
    unsafe {
        let data: *mut AnyObject = msg_send![
            class!(NSData),
            dataWithBytes: ICON_PNG.as_ptr() as *const std::ffi::c_void,
            length: ICON_PNG.len()
        ];
        if data.is_null() {
            return;
        }
        let image: *mut AnyObject = msg_send![class!(NSImage), alloc];
        let image: *mut AnyObject = msg_send![image, initWithData: data];
        if image.is_null() {
            return;
        }
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        if !app.is_null() {
            let _: () = msg_send![app, setApplicationIconImage: image];
        }
    }
}

/// Windows has no menu bar: a "Menu" button in the title strip instead
/// (`windows_menu`). Nothing elsewhere.
pub fn menu_button(p: crate::theme::Palette, cx: &gpui_kit::App) -> Option<gpui_kit::AnyElement> {
    #[cfg(target_os = "windows")]
    return Some(crate::windows_menu::button(p, cx));
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (p, cx);
        None
    }
}

/// What the platform's own chrome needs at startup: on Windows, Esc for the
/// Menu panel (`windows_menu::init`). Nothing elsewhere.
pub fn init(cx: &mut gpui_kit::App) {
    #[cfg(target_os = "windows")]
    crate::windows_menu::init(cx);
    #[cfg(not(target_os = "windows"))]
    let _ = cx;
}

/// The open Windows menu, if any.
pub fn menu_panel(
    p: crate::theme::Palette,
    window: &gpui_kit::Window,
    cx: &gpui_kit::App,
) -> Option<gpui_kit::AnyElement> {
    #[cfg(target_os = "windows")]
    return crate::windows_menu::panel(p, window, cx);
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (p, window, cx);
        None
    }
}

/// A sheet's key hint (`⏎ connect`, `esc cancel`) that is also a button on
/// Windows, where people reach for the mouse in a sheet. On macOS the keys
/// alone drive sheets, so it renders and behaves as the plain hint.
pub fn key_button(
    hint: gpui_kit::Div,
    id: impl Into<gpui_kit::ElementId>,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    use gpui_kit::prelude::FluentBuilder as _;
    use gpui_kit::{InteractiveElement as _, StatefulInteractiveElement as _, Styled as _};
    hint.id(id).when(cfg!(target_os = "windows"), |d| {
        d.cursor_pointer().on_click(on_click)
    })
}

/// --- browser --- (link modifier, alt) held right now, for a link just
/// followed in a post: Windows only (Ctrl+click opens the pane over the
/// whole reading area, Alt+click goes to the default browser). WebView2
/// doesn't say which keys a click carried, and GPUI's own modifier state
/// misses keys pressed while the page has the keyboard, so this reads the
/// keyboard itself, as macOS reads `NSEvent.modifierFlags`. `None` on
/// macOS, where the reader's navigation delegate records them, and in
/// tests, which hold keys through GPUI's events, not the real keyboard.
pub fn held_link_modifiers() -> Option<(bool, bool)> {
    #[cfg(all(target_os = "windows", not(test)))]
    #[expect(unsafe_code, reason = "Win32 FFI: GetAsyncKeyState")]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetAsyncKeyState(vkey: i32) -> i16;
        }
        const VK_CONTROL: i32 = 0x11;
        const VK_MENU: i32 = 0x12;
        // SAFETY: a plain query of the keyboard's state; no pointers.
        let down = |vk| unsafe { GetAsyncKeyState(vk) } < 0;
        Some((down(VK_CONTROL), down(VK_MENU)))
    }
    #[cfg(any(not(target_os = "windows"), test))]
    None
}

/// Whether the Windows Menu button's panel is open (never, elsewhere): a
/// native view under it (the browser pane) is hidden meanwhile, since a
/// child window paints above everything GPUI draws.
pub fn menu_open(cx: &gpui_kit::App) -> bool {
    #[cfg(target_os = "windows")]
    return crate::windows_menu::is_open(cx);
    #[cfg(not(target_os = "windows"))]
    {
        let _ = cx;
        false
    }
}

/// Off macOS the taskbar and window icon is embedded in the executable.
#[cfg(not(target_os = "macos"))]
pub fn set_dock_icon_unless_bundled() {}

#[cfg(test)]
mod tests {
    #[test]
    fn icon_is_an_embedded_png() {
        assert!(super::ICON_PNG.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(super::is_bundled(std::path::Path::new(
            "/Applications/Burrow.app/Contents/MacOS/blygger"
        )));
        assert!(!super::is_bundled(std::path::Path::new(
            "/tmp/target/release/blygger"
        )));
    }
}

#[cfg(test)]
#[path = "verify_bundle_tests.rs"]
mod verify_bundle_tests;
