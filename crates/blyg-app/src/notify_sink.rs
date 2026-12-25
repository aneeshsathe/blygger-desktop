//! --- notifications --- The one place Burrow reaches the system's
//! notifications and the Dock badge (HIG plan 04:T5; oracle O3,
//! `blyg-core/tests/it/hig_notifications.rs`, lists this file as the sink).
//!
//! Everything posted comes from `blyg_core::notify::decide`'s effects:
//! GPUI shows whatever it is handed, even while Burrow is in front, so
//! nothing here calls the OS but [`apply`].
//!
//! - **Opt-in.** Settings › Notifications turns them on ([`set_opted_in`]).
//!   That is where macOS asks for permission, never at launch. The choice
//!   is kept in the data folder (`notifications`), per Mac. If macOS
//!   refuses, the setting goes back off and Settings says where to allow
//!   it ([`permission_answered`], [`refused`]).
//! - **Responses.** While opted in, the responses to your posts are read
//!   every few minutes; a verified one Burrow hasn't seen becomes a
//!   `Response` event ([`responses`]). The first read after a launch or a
//!   blyg switch only learns what is already there.
//! - **Editions.** A regenerated agentic edition, slow to come, is an
//!   `EditionReady` event ([`edition_ready`]).
//! - **Read.** Opening Responses reads them ([`read_all`]): their
//!   notifications go and the badge falls.
//! - **A click** opens what the notification is about through the
//!   `blygger://` routes (`deeplink::follow`).
//!
//! Windows (04:T5w): GPUI's toasts need an app identity and a Start-menu
//! shortcut an unpackaged Burrow doesn't have yet, and the taskbar has no
//! badge call here; the policy runs, the badge is a Mac-only effect.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use blyg_core::notify::{self, Effect, Event, Of, Target};
use blyg_core::{Backend, Item, Mention, Status};
use gpui_kit::*;

/// How often responses are read while opted in.
const POLL: Duration = Duration::from_secs(5 * 60);

struct Sink {
    state: notify::State,
    /// The verified responses already known (`None` until the first read
    /// since launch, or since a switch to another blyg)…
    known: Option<HashSet<String>>,
    /// …and the blyg they're from.
    known_for: Option<Option<String>>,
    /// A read is on its way: the next tick waits for it.
    reading: bool,
    /// macOS refused permission the last time it was asked: the setting
    /// went back off, and Settings says where to allow it.
    refused: bool,
}

impl Global for Sink {}

/// Whether the config file turns notifications on (`notifications`).
fn configured(cx: &App) -> bool {
    cx.try_global::<crate::settings::AppConfig>()
        .is_some_and(|c| c.store.config().notifications())
}

/// Start the sink: the kept choice, the click handler, and the reads.
pub fn init(cx: &mut App) {
    let on = configured(cx);
    cx.set_global(Sink {
        state: notify::State::new(),
        known: None,
        known_for: None,
        reading: false,
        refused: false,
    });
    if on {
        step(Event::OptIn(true), cx);
    }
    cx.on_system_notification_response(|response, cx| {
        if let Some(target) = notify::target_of(&response.tag) {
            crate::deeplink::follow(route_for(target), cx);
        }
    });
    cx.spawn(async move |cx| {
        loop {
            cx.update(tick);
            cx.background_executor().timer(POLL).await;
        }
    })
    .detach();
}

/// Where a click on a notification goes.
pub(crate) fn route_for(target: Target) -> crate::deeplink::Route {
    match target {
        Target::Item(id) => crate::deeplink::Route::Open(id),
        Target::Reading => crate::deeplink::Route::Reading,
    }
}

/// Whether notifications are on.
pub fn opted_in(cx: &App) -> bool {
    cx.try_global::<Sink>().is_some_and(|s| s.state.opted_in())
}

/// The Settings toggle. Turning it on asks macOS for permission (the one
/// time it asks), and reads the responses there are now.
pub fn set_opted_in(on: bool, cx: &mut App) -> Result<(), String> {
    if !cx.has_global::<Sink>() {
        return Err("Notifications aren't available here".into());
    }
    let change = blyg_core::config::edit::Change::Set(on.to_string());
    crate::settings::write(&[("notifications", change)], cx)?;
    cx.global_mut::<Sink>().refused = false;
    if on {
        let (tx, rx) = async_channel::bounded(1);
        mac::ask_permission(move |granted| {
            let _ = tx.try_send(granted);
        });
        cx.spawn(async move |cx| {
            if let Ok(granted) = rx.recv().await {
                cx.update(|cx| permission_answered(granted, cx));
            }
        })
        .detach();
    }
    follow(on, cx);
    Ok(())
}

/// macOS answered the permission request. Refused: the setting goes back
/// off (nothing could be shown) and [`refused`] says so until it's turned
/// on again.
pub(crate) fn permission_answered(granted: bool, cx: &mut App) {
    if granted || !cx.has_global::<Sink>() {
        return;
    }
    let off = blyg_core::config::edit::Change::Set(false.to_string());
    if let Err(e) = crate::settings::write(&[("notifications", off)], cx) {
        eprintln!("blygger: couldn't turn notifications off: {e}");
    }
    if opted_in(cx) {
        follow(false, cx);
    }
    cx.global_mut::<Sink>().refused = true;
    cx.refresh_windows();
}

/// macOS refused permission the last time it was asked.
pub(crate) fn refused(cx: &App) -> bool {
    cx.try_global::<Sink>().is_some_and(|s| s.refused)
}

/// The config file was read again: follow its `notifications` (a change
/// written by hand asks for no permission; macOS asks at the first one).
pub fn config_changed(cx: &mut App) {
    let on = configured(cx);
    if cx
        .try_global::<Sink>()
        .is_some_and(|s| s.state.opted_in() != on)
    {
        follow(on, cx);
    }
}

fn follow(on: bool, cx: &mut App) {
    step(Event::OptIn(on), cx);
    if on {
        tick(cx);
    }
}

/// Responses were opened: what was notified is read.
pub fn read_all(cx: &mut App) {
    let Some(s) = cx.try_global::<Sink>() else {
        return;
    };
    let unseen: Vec<String> = s.state.unseen().map(str::to_string).collect();
    for item in unseen {
        step(Event::Read(item), cx);
    }
}

/// An edition of the agentic feed, `title`, is ready.
pub fn edition_ready(title: &str, cx: &mut App) {
    if cx.try_global::<Sink>().is_none() {
        return;
    }
    note_active(cx);
    step(
        Event::EditionReady {
            title: title.to_string(),
        },
        cx,
    );
}

/// One event through the policy, and its effects applied.
fn step(e: Event, cx: &mut App) {
    let fx = notify::decide(&mut cx.global_mut::<Sink>().state, &e);
    apply(fx, cx);
}

/// Burrow is in front when one of its windows is the key window.
fn note_active(cx: &mut App) {
    let active = cx.active_window().is_some();
    if cx.global::<Sink>().state.active() != active {
        step(Event::Active(active), cx);
    }
}

/// The only calls to the OS: what `notify::decide` said.
fn apply(effects: Vec<Effect>, cx: &mut App) {
    for fx in effects {
        match fx {
            Effect::Post {
                tag, title, body, ..
            } => cx.show_system_notification(SystemNotification {
                tag: tag.into(),
                title: title.into(),
                body: body.into(),
                actions: vec![],
            }),
            Effect::Dismiss { tag } => cx.dismiss_system_notification(&tag).detach(),
            Effect::Badge(n) => mac::badge(n),
        }
    }
}

/// While opted in: read the responses (off the UI thread), and turn the
/// new ones into events.
fn tick(cx: &mut App) {
    let Some(s) = cx.try_global::<Sink>() else {
        return;
    };
    if !s.state.opted_in() || s.reading {
        return;
    }
    let Some(conn) = cx.try_global::<crate::connection::Connection>() else {
        return;
    };
    if conn.switch.mode() == crate::connection::Mode::Disconnected {
        return;
    }
    let source: Arc<dyn Backend> = conn.switch.clone();
    let blyg = crate::settings::blyg_url(cx);
    cx.global_mut::<Sink>().reading = true;
    let read =
        cx.background_spawn(
            async move { crate::guarded(|| Ok((source.mentions()?, source.items()))) },
        );
    cx.spawn(async move |cx| {
        let got = read.await;
        cx.update(|cx| {
            cx.global_mut::<Sink>().reading = false;
            let Ok((mentions, items)) = got else {
                return; // offline, or no responses here: next time
            };
            let events = {
                let s = cx.global_mut::<Sink>();
                if s.known_for.as_ref() != Some(&blyg) {
                    s.known = None;
                    s.known_for = Some(blyg);
                }
                responses(&mut s.known, &mentions, &items)
            };
            if !events.is_empty() {
                note_active(cx);
            }
            for e in events {
                step(e, cx);
            }
        });
    })
    .detach();
}

/// The responses in `mentions` that are new since `known` (the verified,
/// visible ones), as events about the posts in `items` they answer. With
/// nothing `known` yet, only learns them: what was there before isn't news.
pub(crate) fn responses(
    known: &mut Option<HashSet<String>>,
    mentions: &[Mention],
    items: &[Item],
) -> Vec<Event> {
    let fresh = mentions
        .iter()
        .filter(|m| m.status == "verified" && !m.hidden);
    let Some(k) = known.as_mut() else {
        *known = Some(fresh.map(|m| m.id.clone()).collect());
        return vec![];
    };
    let mut out = Vec::new();
    for m in fresh {
        if !k.insert(m.id.clone()) {
            continue;
        }
        let Some(item) = items.iter().find(|i| {
            i.server_id
                .as_ref()
                .is_some_and(|s| s.0.eq_ignore_ascii_case(&m.target_item_id))
        }) else {
            continue; // not one of yours
        };
        let of = match item.status {
            Status::Public => Of::Published,
            Status::Private => Of::Private,
            _ => Of::Draft,
        };
        let who = m
            .source_author
            .as_ref()
            .and_then(|a| a.name.clone())
            .or_else(|| m.source_origin.as_deref().and_then(crate::vm::url_host))
            .unwrap_or_default();
        out.push(Event::Response {
            item: m.target_item_id.clone(),
            of,
            title: item.title(),
            who,
        });
    }
    out
}

#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "Cocoa FFI: UNUserNotificationCenter's permission request and the Dock tile's badge"
)]
mod mac {
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2::{class, msg_send};
    use objc2_foundation::NSString;

    /// Ask for permission to notify (alerts and the badge); `answered`
    /// gets macOS's answer, on a thread of its own. Outside a bundle the
    /// notification center throws, so a bare `cargo run` asks nothing (and
    /// hears nothing back).
    pub fn ask_permission(answered: impl Fn(bool) + 'static) {
        if crate::platform::main_bundle_id().is_none() {
            return;
        }
        let Some(center_class) = AnyClass::get(c"UNUserNotificationCenter") else {
            return;
        };
        // UNAuthorizationOptionBadge | UNAuthorizationOptionAlert.
        const OPTIONS: usize = 1 | 4;
        let done = block2::RcBlock::new(move |granted: Bool, _error: *mut AnyObject| {
            answered(granted.as_bool());
        });
        // SAFETY: the class exists (checked), we're on the main thread, the
        // center is a shared singleton, and the block is copied by the call.
        unsafe {
            let center: *mut AnyObject = msg_send![center_class, currentNotificationCenter];
            if center.is_null() {
                return;
            }
            let _: () = msg_send![
                center,
                requestAuthorizationWithOptions: OPTIONS,
                completionHandler: &*done
            ];
        }
    }

    /// The Dock badge: `n`, or none for 0.
    pub fn badge(n: u32) {
        let label = (n > 0).then(|| NSString::from_str(&n.to_string()));
        // SAFETY: NSApplication's shared instance and its dock tile, on the
        // main thread (the sink runs in GPUI's foreground), with nil checks.
        unsafe {
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            if app.is_null() {
                return;
            }
            let tile: *mut AnyObject = msg_send![app, dockTile];
            if tile.is_null() {
                return;
            }
            let label: *const NSString = label
                .as_deref()
                .map_or(std::ptr::null(), |s| s as *const NSString);
            let _: () = msg_send![tile, setBadgeLabel: label];
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod mac {
    //! Windows: 04:T5w (an app identity for toasts, the taskbar overlay).
    pub fn ask_permission(_answered: impl Fn(bool) + 'static) {}
    pub fn badge(_n: u32) {}
}
