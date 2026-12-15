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

/// The bundle-ID suffix of `scripts/verify/burrow-verify.sh --bundle`'s
/// throwaway app.
const VERIFY_SUFFIX: &str = ".verify";

/// Why a `.verify` bundle may not start, if it may not. That bundle is a
/// debug build LaunchServices can start by itself (a Services pick, a Dock
/// recent, reopen at login), without the script's environment, and the data
/// dir, config and Keychain service would then be the real app's. Its
/// Info.plist's `LSEnvironment` sets fake mode and its own data dir; this is
/// the check behind it. The real app and a bare binary are never refused.
#[cfg_attr(
    all(not(target_os = "macos"), not(test)),
    expect(dead_code, reason = "the macOS app uses it, and tests")
)]
pub fn verify_bundle_refusal(
    bundle_id: Option<&str>,
    fake: bool,
    own_data_dir: bool,
    own_config: bool,
) -> Option<String> {
    let id = bundle_id.filter(|id| id.ends_with(VERIFY_SUFFIX))?;
    let mut missing = Vec::new();
    if !fake {
        missing.push("BLYGGER_FAKE=1");
    }
    if !own_data_dir {
        missing.push("its own BLYGGER_DATA_DIR");
    }
    if !own_config {
        missing.push("its own BLYGGER_CONFIG");
    }
    (!missing.is_empty()).then(|| {
        format!(
            "refusing to start: {id} is a verification bundle, and it runs only with {} \
             (scripts/verify/burrow-verify.sh sets them), never on the real data",
            missing.join(" and ")
        )
    })
}

/// The `+actions` a `.verify` bundle runs even without fake mode: they read
/// no config, data or Keychain. `+ext <name>` serves a bundled extension:
/// the app starts it as this executable with every `BLYGGER_*` scrubbed, so
/// it never has them. An extension opens only what the app that started it
/// hands over (markdown-notes: the folders in its settings, if granted).
const VERIFY_HARMLESS_ACTIONS: &[&str] = &["+version", "+help", "+scenes", "+ext"];

/// [`verify_bundle_refusal`] for a whole command line: `action` is the
/// `+action` it routes to (`--version` is `+version`), or `None` for an app
/// start. An action reads the real config and data as an app start does, so
/// from a `.verify` bundle without fake mode and its own data dir and config
/// only the harmless ones run.
#[cfg_attr(
    all(not(target_os = "macos"), not(test)),
    expect(dead_code, reason = "the macOS app uses it, and tests")
)]
pub fn verify_bundle_refusal_for(
    action: Option<&str>,
    bundle_id: Option<&str>,
    fake: bool,
    own_data_dir: bool,
    own_config: bool,
) -> Option<String> {
    if action.is_some_and(|a| VERIFY_HARMLESS_ACTIONS.contains(&a)) {
        return None;
    }
    let why = verify_bundle_refusal(bundle_id, fake, own_data_dir, own_config)?;
    Some(match action {
        Some(a) => format!("{a}: {why}"),
        None => why,
    })
}

/// The main bundle's `CFBundleIdentifier`, if this process runs from a
/// bundle that has one.
#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "Cocoa FFI: NSBundle's identifier")]
pub fn main_bundle_id() -> Option<String> {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    // SAFETY: NSBundle.mainBundle and its bundleIdentifier (an NSString or
    // nil) are thread-safe reads; the NSString is only borrowed for the copy.
    unsafe {
        let bundle: *mut AnyObject = msg_send![class!(NSBundle), mainBundle];
        if bundle.is_null() {
            return None;
        }
        let id: *const objc2_foundation::NSString = msg_send![bundle, bundleIdentifier];
        id.as_ref().map(|s| s.to_string())
    }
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
pub fn menu_button(
    p: crate::theme::Palette,
    window: &gpui_kit::Window,
    cx: &gpui_kit::App,
) -> Option<gpui_kit::AnyElement> {
    #[cfg(target_os = "windows")]
    return Some(crate::windows_menu::button(p, window, cx));
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (p, window, cx);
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

/// A sheet's key hint (`⏎ connect`, `esc cancel`) that is also a button
/// named for what it does (HIG 01:A6; `id` is its `area.thing`). On
/// Windows, where people reach for the mouse in a sheet, a click runs it;
/// on macOS the keys alone drive sheets, so it renders and behaves as the
/// plain hint, and only a screen reader's press runs it.
pub fn key_button(
    hint: gpui_kit::Div,
    id: impl Into<gpui_kit::ElementId>,
    name: impl Into<gpui_kit::SharedString>,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    use gpui_kit::{ParentElement as _, StatefulInteractiveElement as _, Styled as _};
    if cfg!(target_os = "windows") {
        crate::a11y::button(id, name)
            .cursor_pointer()
            .child(hint)
            .on_click(on_click)
    } else {
        crate::a11y::button(id, name)
            .child(hint)
            .on_a11y_action(gpui_kit::accesskit::Action::Click, move |_, window, cx| {
                on_click(&gpui_kit::ClickEvent::default(), window, cx)
            })
    }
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

/// Whether a menu of the title row is open, one of its own (`title_menu`)
/// or the Windows Menu button's panel: a native view under it (the browser pane)
/// is hidden meanwhile, since a child window paints above everything GPUI
/// draws.
pub fn menu_open(cx: &gpui_kit::App) -> bool {
    #[cfg(target_os = "windows")]
    if crate::windows_menu::is_open(cx) {
        return true;
    }
    crate::app::toolbar::title_menu::is_open(cx)
}

/// Window › Bring All to Front: AppKit's `arrangeInFront:`, which GPUI has
/// no call for. Nothing elsewhere (Windows has no such item).
#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "Cocoa FFI: NSApplication's arrangeInFront:")]
pub fn bring_all_to_front() {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    // SAFETY: plain AppKit calls on the main thread (a GPUI action), with a
    // nil check; arrangeInFront: takes any sender, nil included.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        if !app.is_null() {
            let _: () = msg_send![app, arrangeInFront: std::ptr::null_mut::<AnyObject>()];
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn bring_all_to_front() {}

/// AppKit adds an Enter Full Screen item of its own to a menu called View,
/// and ours (View › Enter Full Screen, `menu_bar`) would show twice. The
/// default `NSFullScreenMenuItemEverywhere = NO` stops it. It's registered,
/// not saved, so a `defaults write` still wins. Before the app starts.
#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "Cocoa FFI: NSUserDefaults' registerDefaults:")]
pub fn one_full_screen_item() {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    // SAFETY: Foundation calls with nil checks; the C string is static and
    // NUL-terminated, and the objects are autoreleased by their makers.
    unsafe {
        let key: *mut AnyObject = msg_send![
            class!(NSString),
            stringWithUTF8String: c"NSFullScreenMenuItemEverywhere".as_ptr()
        ];
        let no: *mut AnyObject = msg_send![class!(NSNumber), numberWithBool: false];
        if key.is_null() || no.is_null() {
            return;
        }
        let dict: *mut AnyObject =
            msg_send![class!(NSDictionary), dictionaryWithObject: no, forKey: key];
        let defaults: *mut AnyObject = msg_send![class!(NSUserDefaults), standardUserDefaults];
        if !dict.is_null() && !defaults.is_null() {
            let _: () = msg_send![defaults, registerDefaults: dict];
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn one_full_screen_item() {}

/// Burrow › Services: GPUI hands `setServicesMenu:` the Services *item*
/// (gpui-pre-macos `create_menu_item`, `SystemMenuType::Services`), where
/// AppKit wants the menu it fills. Give AppKit that item's submenu, after
/// each `set_menus`. Nothing elsewhere.
#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "Cocoa FFI: NSApplication's setServicesMenu: with the right object"
)]
pub fn give_appkit_the_services_menu() {
    // Tests run off the main thread, where AppKit mustn't be touched.
    if cfg!(test) {
        return;
    }
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    // SAFETY: AppKit calls on the main thread, each result nil-checked, and
    // the index checked against the count (itemAtIndex: raises past it).
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        if app.is_null() {
            return;
        }
        let bar: *mut AnyObject = msg_send![app, mainMenu];
        if bar.is_null() {
            return;
        }
        let count: isize = msg_send![bar, numberOfItems];
        if count < 1 {
            return;
        }
        let app_item: *mut AnyObject = msg_send![bar, itemAtIndex: 0isize];
        let app_menu: *mut AnyObject = if app_item.is_null() {
            return;
        } else {
            msg_send![app_item, submenu]
        };
        let Ok(name) = std::ffi::CString::new(crate::menu_bar::SERVICES) else {
            return;
        };
        let title: *mut AnyObject =
            msg_send![class!(NSString), stringWithUTF8String: name.as_ptr()];
        if app_menu.is_null() || title.is_null() {
            return;
        }
        let item: *mut AnyObject = msg_send![app_menu, itemWithTitle: title];
        if item.is_null() {
            return;
        }
        let services: *mut AnyObject = msg_send![item, submenu];
        if !services.is_null() {
            let _: () = msg_send![app, setServicesMenu: services];
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn give_appkit_the_services_menu() {}

/// Take `window` out of the Dock if it's minimized (a Dock menu command
/// for it). GPUI's `activate_window` only orders it front.
#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "Cocoa FFI: NSWindow's deminiaturize:")]
pub fn deminiaturize(window: &gpui_kit::Window) {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if cfg!(test) {
        return;
    }
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    if let RawWindowHandle::AppKit(h) = handle.as_raw() {
        let view = h.ns_view.as_ptr() as *mut AnyObject;
        // SAFETY: ns_view is a live NSView owned by this window; we're on
        // the main thread (GPUI's foreground executor); nil-checked.
        unsafe {
            let ns_window: *mut AnyObject = msg_send![view, window];
            if ns_window.is_null() {
                return;
            }
            let minimized: bool = msg_send![ns_window, isMiniaturized];
            if minimized {
                let _: () = msg_send![ns_window, deminiaturize: std::ptr::null_mut::<AnyObject>()];
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn deminiaturize(_window: &gpui_kit::Window) {}

/// Say `text` to VoiceOver (HIG 01:A7, `a11y::announce`): AppKit's
/// announcement request, at high priority when `urgent`, else medium (what
/// accesskit_macos uses for an assertive and a polite live region). Posted
/// on the main window, else the key window (the capture panel alone up),
/// else the frontmost visible window (the app inactive), else the app.
/// Which of these VoiceOver speaks for is unchecked: it needs a live
/// VoiceOver run. Tests never reach AppKit: their announcements go to a
/// recorder. `_on_main` is the proof it runs on the main thread.
#[cfg(all(target_os = "macos", not(test)))]
#[expect(
    unsafe_code,
    reason = "Cocoa FFI: NSAccessibilityPostNotificationWithUserInfo"
)]
pub fn announce(_on_main: objc2::MainThreadMarker, text: &str, urgent: bool) {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_app_kit::{
        NSAccessibilityAnnouncementKey, NSAccessibilityAnnouncementRequestedNotification,
        NSAccessibilityPostNotificationWithUserInfo, NSAccessibilityPriorityKey,
        NSAccessibilityPriorityLevel,
    };
    use objc2_foundation::{NSDictionary, NSNumber, NSString};
    let level = if urgent {
        NSAccessibilityPriorityLevel::High
    } else {
        NSAccessibilityPriorityLevel::Medium
    };
    let text = NSString::from_str(text);
    let level = NSNumber::new_isize(level.0);
    // SAFETY: AppKit calls on the main thread (`_on_main`), each result
    // nil-checked, the window index checked against the count; the keys are AppKit's own constant
    // strings, and the values an NSString and an NSNumber, as the
    // notification's user info expects.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        if app.is_null() {
            return;
        }
        let mut element: *mut AnyObject = msg_send![app, mainWindow];
        if element.is_null() {
            element = msg_send![app, keyWindow];
        }
        if element.is_null() {
            let windows: *mut AnyObject = msg_send![app, orderedWindows];
            let count: usize = if windows.is_null() {
                0
            } else {
                msg_send![windows, count]
            };
            for i in 0..count {
                let w: *mut AnyObject = msg_send![windows, objectAtIndex: i];
                let visible: bool = !w.is_null() && msg_send![w, isVisible];
                if visible {
                    element = w;
                    break;
                }
            }
        }
        if element.is_null() {
            element = app;
        }
        let objects: [&AnyObject; 2] = [&text, &level];
        let info = NSDictionary::<NSString, AnyObject>::from_slices(
            &[NSAccessibilityAnnouncementKey, NSAccessibilityPriorityKey],
            &objects,
        );
        NSAccessibilityPostNotificationWithUserInfo(
            &*element,
            NSAccessibilityAnnouncementRequestedNotification,
            Some(&info),
        );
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
