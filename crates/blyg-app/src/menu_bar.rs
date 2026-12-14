//! The menu bar and the Dock menu, as data: one tree per platform. macOS
//! gives the bar to `cx.set_menus`; Windows has no menu bar, and its Menu
//! button (`windows_menu.rs`) draws the tree it reads back from GPUI.
//!
//! Keeping both trees here, apart from `main.rs`, lets the HIG oracles read
//! each platform's bar on any machine (`hig_menu_structure_tests.rs`,
//! `hig_standard_keys_tests.rs`, `hig_toggle_state_tests.rs`), and lets
//! `blygger +list-menus [mac|windows]` print either without starting the
//! app (`list`). Every item is a row of `keymap::table()`
//! (`menu_bar_tests::menus_match_the_keymap_table`).

use std::rc::Rc;

use gpui_kit::{
    Action, App, Focusable as _, Global, Menu, MenuItem, SystemMenuType, Task, WindowHandle,
};

use crate::platform_text::Platform;
use crate::{about, ai, app, composer, update};

/// What the bar shows that changes while the app runs.
#[derive(Default)]
pub(crate) struct MenuState<'a> {
    /// Edit › Spelling › Check Spelling While Typing.
    pub spellcheck: bool,
    /// Blyg › Switch To: the signed-in blygs.
    pub blygs: &'a [app::switcher::Entry],
    /// The main window is full screen (View › Exit Full Screen; macOS).
    pub full_screen: bool,
}

// The Mac's standard items (the HIG plan's `02:T1`–`T3`).
gpui_kit::actions!(
    blygger,
    [
        HideApp,
        HideOthers,
        ShowAll,
        CloseWindow,
        ToggleFullScreen,
        Minimize,
        Zoom,
        BringAllToFront,
    ]
);

/// The system's Services submenu of the Burrow menu, by its title
/// (`platform::give_appkit_the_services_menu` finds it by this).
pub const SERVICES: &str = "Services";

/// The actions only the Mac's bar and keys have: on Windows the caption
/// buttons and the system own them. `keymap` leaves their rows out of
/// Windows' table.
pub const MAC_ONLY_ACTIONS: &[&str] = &[
    "HideApp",
    "HideOthers",
    "ShowAll",
    "CloseWindow",
    "ToggleFullScreen",
    "Minimize",
    "Zoom",
    "BringAllToFront",
];

/// The Dock menu `p` shows (`02:T13`): a few commands worth reaching with
/// Burrow in the back, each also in the bar (HIG *dock-menus*). None on
/// Windows, where GPUI has no jump list.
pub(crate) fn dock(p: Platform) -> Vec<MenuItem> {
    match p {
        Platform::Mac => vec![
            MenuItem::action("New Post", app::NewDraft),
            MenuItem::action("Quick Capture", app::ShowCapture),
            MenuItem::action("Reading", app::reading::ShowReading),
            MenuItem::action("Check All Feeds Now", app::reading::sources::CheckFeeds),
        ],
        Platform::Windows => Vec::new(),
    }
}

/// The bar `p` shows.
/// The Mac's adds a File menu (Close Window), a Window menu, and the app
/// menu's and View's system items; Windows' is the tree it always had.
pub(crate) fn bar(p: Platform, s: &MenuState) -> Vec<Menu> {
    let mac = p == Platform::Mac;
    let mut bar = vec![burrow(p)];
    if mac {
        bar.push(file());
    }
    bar.extend([
        edit(s.spellcheck),
        post(),
        blyg(s.blygs),
        view(p, s.full_screen),
    ]);
    if mac {
        bar.push(window());
    }
    bar.push(help());
    bar
}

fn menu(name: &str, items: Vec<MenuItem>) -> Menu {
    Menu {
        name: name.to_string().into(),
        items,
        disabled: false,
    }
}

fn burrow(p: Platform) -> Menu {
    let mut items = vec![
        // --- about --- (also in Help)
        MenuItem::action("About Burrow", about::ShowAbout),
        MenuItem::separator(),
        MenuItem::action("Settings…", app::OpenSettings),
        MenuItem::action("Check for Updates…", update::CheckForUpdates), // --- auto-update ---
        MenuItem::action("Open Config File", app::OpenConfigFile),
        MenuItem::action("Reload Config", app::ReloadConfig),
        MenuItem::action("Quick Capture", app::ShowCapture),
        MenuItem::separator(),
        MenuItem::action("Connect…", app::switcher::ConnectBlyg),
        MenuItem::action("Disconnect…", app::Disconnect),
        MenuItem::separator(),
    ];
    if p == Platform::Mac {
        items.extend([
            MenuItem::os_submenu(SERVICES, SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action("Hide Burrow", HideApp),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::action("Show All", ShowAll),
            MenuItem::separator(),
        ]);
    }
    items.push(MenuItem::action("Quit Burrow", app::Quit));
    menu("Burrow", items)
}

fn edit(spellcheck: bool) -> Menu {
    use gpui_kit::base::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
    menu(
        "Edit",
        vec![
            MenuItem::action("Undo", Undo),
            MenuItem::action("Redo", Redo),
            MenuItem::separator(),
            MenuItem::action("Cut", Cut),
            MenuItem::action("Copy", Copy),
            MenuItem::action("Paste", Paste),
            MenuItem::action("Select All", SelectAll),
            // --- format ---
            MenuItem::separator(),
            MenuItem::submenu(Menu {
                name: "Format".into(),
                items: vec![
                    MenuItem::action("Bold", app::format::FormatBold),
                    MenuItem::action("Italic", app::format::FormatItalic),
                    MenuItem::action("Formula", app::format::InsertFormula),
                    // --- format row ---
                    MenuItem::action("Link", app::format::row::FormatLink),
                    MenuItem::action("Strikethrough", app::format::row::FormatStrike),
                    MenuItem::action("Superscript", app::format::row::FormatSuperscript),
                    MenuItem::action("Subscript", app::format::row::FormatSubscript),
                    MenuItem::action("Highlight", app::format::row::FormatHighlight),
                    MenuItem::action("Task List", app::format::row::TaskList),
                    MenuItem::action("Table", app::format::row::InsertTable),
                    MenuItem::action("Blockquote", app::format::row::FormatBlockquote),
                    MenuItem::action("Code Block", app::format::row::InsertCodeBlock),
                    MenuItem::action("Image Small", app::format::row::ImageSmall),
                    MenuItem::action("Image Medium", app::format::row::ImageMedium),
                    MenuItem::action("Image Full Width", app::format::row::ImageFull),
                    MenuItem::separator(),
                    MenuItem::action("Formatting Buttons", app::format::row::ToggleFormatRow),
                ],
                disabled: false,
            }),
            // --- composer ---
            MenuItem::submenu(Menu {
                name: "Spelling".into(),
                items: vec![
                    MenuItem::action("Check Spelling While Typing", composer::ToggleSpellcheck)
                        .checked(spellcheck),
                ],
                disabled: false,
            }),
        ],
    )
}

fn post() -> Menu {
    menu(
        "Post",
        vec![
            MenuItem::action("New Post", app::NewDraft),
            MenuItem::action("Find…", app::FocusSearch),
            MenuItem::separator(),
            MenuItem::action("Publish…", app::Publish),
            MenuItem::action("Draft a Change Note", app::note_ai::DraftChangeNote), // --- access-ai ---
            MenuItem::action("Make Draft", app::scratch::MakeDraft),
            MenuItem::action("Fragment ⇄ Thread", app::ToggleKind),
            MenuItem::action("Open on the Web", app::OpenPermalink),
            MenuItem::action("Copy Link", app::upkeep::CopyLink), // --- upkeep ---
            MenuItem::action("Copies Elsewhere…", app::syndication::ShowCopiesElsewhere), // --- syndication ---
            MenuItem::separator(),
            MenuItem::action("Generate (TK)", ai::AiGenerate),
            MenuItem::action("Shorten to Fit 1000", ai::AiShorten),
            // --- reading & versions ---
            MenuItem::separator(),
            MenuItem::action("Versions…", app::reading::ShowVersions),
            MenuItem::action("Lineage…", app::reading::ShowLineage),
            MenuItem::action("Catch Up…", app::reading::catchup::CatchUp), // --- catch up ---
            MenuItem::action("Quote…", app::reading::QuotePicker),
            // --- own posts ---
            MenuItem::action("Reply", app::reading::own::ReplyToPost),
            MenuItem::action("Quote into a Thread", app::reading::own::QuotePost),
            MenuItem::action("Link Post · New Fragment", app::reading::own::LinkToPost),
            // --- hoppers ---
            MenuItem::action("Put in Hopper…", app::reading::hoppers::HopperPicker),
            // --- contacts ---
            MenuItem::action(
                "Add Author to Contacts…",
                app::reading::contacts::AddAuthorToContacts,
            ),
            // --- shelf ---
            MenuItem::action("Saved…", app::shelf::ShowShelf),
            MenuItem::action("Save / Remove from Saved", app::shelf::ToggleShelf),
            // --- tangles --- the quote tray, split view
            MenuItem::action("Put on Quote Tray", app::tray::AddToTray),
            MenuItem::action("Open Beside", app::split::OpenBeside),
            MenuItem::action("Quote Selection in Draft", app::notes::QuoteToDraft),
            MenuItem::action("Clip Page to Draft", app::browser::ClipPage), // --- capture ---
            // --- extensions ---
            MenuItem::action("Extensions…", app::extensions::ShowExtensions),
            // --- delete & withdraw ---
            MenuItem::separator(),
            MenuItem::action("Discard Changes…", app::discard::DiscardChanges),
            MenuItem::action("Delete Draft…", app::discard::DeleteDraft),
            MenuItem::action("Withdraw…", app::discard::Withdraw),
        ],
    )
}

/// --- reading & versions ---
fn blyg(blygs: &[app::switcher::Entry]) -> Menu {
    menu(
        "Blyg",
        vec![
            // --- blyg switcher ---
            MenuItem::action("Switch Blyg…", app::switcher::ShowBlygSwitcher),
            MenuItem::submenu(Menu {
                name: "Switch To".into(),
                items: app::switcher::menu_items(blygs),
                disabled: false,
            }),
            MenuItem::action("Add a Blyg…", app::switcher::AddBlyg),
            MenuItem::action("Manage Blygs…", app::switcher::ManageBlygs),
            MenuItem::separator(),
            // --- end blyg switcher ---
            MenuItem::action("Reading", app::reading::ShowReading),
            // --- stream ---
            MenuItem::action("Stream", app::reading::stream::StreamMode),
            MenuItem::action("Reader", app::reading::stream::ReaderMode),
            // --- reading compose ---
            MenuItem::action("Compose While Reading", app::reading::compose::FocusCompose),
            // --- reader folders ---
            MenuItem::action("Sources Pane", app::reading::sources::ToggleSources),
            MenuItem::action("New Folder…", app::reading::sources::NewFolder),
            MenuItem::action("New Hopper…", app::reading::hoppers::NewHopper), // --- hoppers ---
            MenuItem::action("Publish Trail…", app::trails::PublishTrail),     // --- trails ---
            MenuItem::action("Check All Feeds Now", app::reading::sources::CheckFeeds),
            MenuItem::action("Mark All Read…", app::reading::sources::MarkAllRead),
            // --- agentic writer ---
            MenuItem::action(
                "Write an Agentic Feed Edition Now",
                app::reading::agentic_writer::WriteAgenticEdition,
            ),
            // --- agentic driver ---
            MenuItem::action(
                "Regenerate the Agentic Feed Now",
                app::reading::agentic::RegenerateAgentic,
            ),
            // --- browse ---
            MenuItem::action("Back", app::reading::browse::ReaderBack),
            MenuItem::action(
                "Browsing History",
                app::reading::browse::ToggleBrowseHistory,
            ),
            MenuItem::action("Responses", app::reading::ShowMentions),
            MenuItem::action("Subscriptions", app::reading::ShowSubscriptions),
            MenuItem::action("Contacts…", app::reading::contacts::ShowContacts), // --- contacts ---
            MenuItem::separator(),
            MenuItem::action("Subscribe…", app::reading::SubscribeTo),
            MenuItem::action(
                "Subscribe to This Blyg…",
                app::reading::agentic::SubscribeToThisBlyg,
            ), // --- agentic driver ---
            // --- OPML ---
            MenuItem::action(
                "Import Subscriptions from OPML…",
                app::reading::opml::ImportOpml,
            ),
            MenuItem::action(
                "Export Subscriptions as OPML…",
                app::reading::opml::ExportOpml,
            ),
            // --- discover ---
            MenuItem::action("Discover Blygs…", app::reading::discover::ShowDiscover),
            // --- studio 0.71 ---
            MenuItem::action("Retry Reads", app::reading::retry_reads::RetryReads),
            MenuItem::action("Site Settings…", app::reading::SiteSettings),
            // --- access-ai ---
            MenuItem::action("Client Access…", app::access::ShowClientAccess),
            MenuItem::action("AI on Your Blyg…", app::server_ai::ShowServerAi),
            // --- dictionary ---
            MenuItem::action("Dictionary…", app::server_ai::dictionary::ShowDictionary),
            MenuItem::action("Site…", app::site::ShowSite), // --- site ---
            // --- upkeep ---
            MenuItem::action("Stale Refs…", app::upkeep::ShowStaleQuotes),
            MenuItem::action("Signals…", app::upkeep::ShowSignals),
            // --- profiles ---
            MenuItem::separator(),
            MenuItem::action("Profile", app::profiles::ShowProfile),
            MenuItem::action("Open Profile…", app::profiles::OpenProfile),
            MenuItem::action("My Profile", app::profiles::MyProfile),
        ],
    )
}

fn view(p: Platform, full_screen: bool) -> Menu {
    let mut items = vec![
        // --- full editor ---
        MenuItem::action("Write", app::studio::ViewWrite),
        MenuItem::action("List + Editor + Preview", app::studio::ViewSplit),
        MenuItem::action("Full Editor", app::studio::ViewStudio),
        MenuItem::action("Preview", app::TogglePreview),
        MenuItem::action("Focus", app::focus::ToggleFocus), // --- focus ---
        MenuItem::action("Quiet Writing", app::quiet::ToggleQuietWriting), // --- quiet ---
        MenuItem::separator(),
        // --- palette ---
        MenuItem::action("Command Palette…", app::command_palette::ShowPalette),
        MenuItem::action("Nearby Thoughts", app::nearby::ToggleNearby), // --- nearby ---
        MenuItem::separator(),
        MenuItem::action("Bigger", app::FontBigger),
        MenuItem::action("Smaller", app::FontSmaller),
        MenuItem::action("Actual Size", app::FontReset),
        // --- split ---
        MenuItem::separator(),
        MenuItem::action("Left Post", app::split::FocusLeftPost),
        MenuItem::action("Right Post", app::split::FocusRightPost),
        // --- browser ---
        MenuItem::separator(),
        MenuItem::action("Open Browser…", app::browser::OpenBrowser),
        MenuItem::action("Show/Hide Browser Pane", app::browser::ToggleBrowser),
        MenuItem::action("Notes", app::notes::ToggleNotes), // --- notes ---
    ];
    if p == Platform::Mac {
        // The HIG's place for it: last in View. Its label says what
        // choosing it does.
        let label = if full_screen {
            "Exit Full Screen"
        } else {
            "Enter Full Screen"
        };
        items.extend([
            MenuItem::separator(),
            MenuItem::action(label, ToggleFullScreen),
        ]);
    }
    menu("View", items)
}

/// --- onboarding ---
fn help() -> Menu {
    menu(
        "Help",
        vec![
            MenuItem::action("Burrow Tutorial", app::onboarding::ShowTutorial),
            // --- about --- (also in the Burrow menu)
            MenuItem::separator(),
            MenuItem::action("About Burrow", about::ShowAbout),
        ],
    )
}

/// `blygger +list-menus [mac|windows]`: `p`'s bar as an indented tree, each
/// item with its key as `p` spells it, then the Dock menu if it has one.
pub fn list(p: Platform) -> String {
    let table = crate::keymap::table_for(p);
    let key = |path: &str| -> Option<String> {
        let k = table
            .iter()
            .find(|k| k.menu == Some(path) && !k.key.is_empty())?;
        let key = k.menu_key.unwrap_or(k.key);
        Some(match p {
            Platform::Mac => crate::keymap::mac_glyphs(key),
            Platform::Windows => crate::keymap::windows_label(key),
        })
    };
    fn walk(
        out: &mut String,
        depth: usize,
        prefix: &str,
        items: &[MenuItem],
        key: &dyn Fn(&str) -> Option<String>,
    ) {
        let pad = "  ".repeat(depth);
        for i in items {
            match i {
                MenuItem::Separator => out.push_str(&format!("{pad}----\n")),
                MenuItem::Submenu(m) => {
                    out.push_str(&format!("{pad}{} ›\n", m.name));
                    let path = format!("{prefix} › {}", m.name);
                    walk(out, depth + 1, &path, &m.items, key);
                }
                MenuItem::SystemMenu(m) => {
                    out.push_str(&format!("{pad}{} (the system's)\n", m.name))
                }
                MenuItem::Action { name, .. } => match key(&format!("{prefix} › {name}")) {
                    Some(k) => out.push_str(&format!("{pad}{name}  {k}\n")),
                    None => out.push_str(&format!("{pad}{name}\n")),
                },
            }
        }
    }
    let mut out = String::new();
    let state = MenuState {
        spellcheck: true,
        ..MenuState::default()
    };
    for m in bar(p, &state) {
        out.push_str(&format!("{}\n", m.name));
        walk(&mut out, 1, &m.name, &m.items, &key);
    }
    let dock = dock(p);
    if !dock.is_empty() {
        out.push_str("\nDock menu\n");
        walk(&mut out, 1, "Dock", &dock, &|_| None);
    }
    out
}

/// The Mac's File menu: for now only Close Window (`02:T2`); New Post,
/// Quick Capture and the OPML items move here with the menu restructure
/// (`02:T7`).
fn file() -> Menu {
    menu("File", vec![MenuItem::action("Close Window", CloseWindow)])
}

/// The Mac's Window menu. GPUI makes a menu called Window the app's
/// `windowsMenu`, so AppKit lists the open windows below these.
fn window() -> Menu {
    menu(
        "Window",
        vec![
            MenuItem::action("Minimize", Minimize),
            MenuItem::action("Zoom", Zoom),
            MenuItem::separator(),
            MenuItem::action("Bring All to Front", BringAllToFront),
        ],
    )
}

/// Registers what the Mac's app-wide items do, and the Dock menu. The
/// window items (Close Window, Minimize, Zoom, full screen) are the main
/// window's own actions (`MainView::window_actions`), so the menu greys them
/// out where the window in front can't take them.
pub(crate) fn init(cx: &mut App) {
    cx.on_action(|_: &HideApp, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(|_: &BringAllToFront, _| crate::platform::bring_all_to_front());
    // The Dock menu's commands, when no window took them: Burrow in the
    // back, or its window closed. macOS only: Windows has no Dock menu,
    // and its handling of these actions stays as it was.
    if Platform::HERE == Platform::Mac {
        to_main::<app::NewDraft>(cx);
        to_main::<app::reading::ShowReading>(cx);
        to_main::<app::reading::sources::CheckFeeds>(cx);
    }
    let dock = dock(Platform::HERE);
    if !dock.is_empty() {
        cx.set_dock_menu(dock);
    }
}

/// Opens the main window again (`open_main`), for the Dock menu's
/// commands after File › Close Window. `main.rs` sets it. The window opens
/// on the event loop's next turn: the task finishes once it has.
pub(crate) struct Reopen(pub OpenMain);

/// Opens the main window; the task finishes once it's open.
pub(crate) type OpenMain = Rc<dyn Fn(&mut App) -> Task<()>>;

impl Global for Reopen {}

/// `A`, when no window took it, goes to the main window: opened again if
/// it was closed, brought forward (out of the Dock if minimized), and run
/// there if the main window takes it. One the main window was offered
/// already (it's in front) stays untaken.
pub(crate) fn to_main<A: Action + Clone>(cx: &mut App) {
    cx.on_action(|a: &A, cx| {
        let main = crate::capture::main_window(cx);
        if let (Some(m), Some(front)) = (main, cx.active_window())
            && m.window_id() == front.window_id()
        {
            return;
        }
        let action = a.boxed_clone();
        cx.defer(move |cx| hand_to_main(action, cx));
    });
}

fn hand_to_main(action: Box<dyn Action>, cx: &mut App) {
    let closed = main_alive(cx).is_none();
    if closed && let Some(r) = cx.try_global::<Reopen>().map(|r| r.0.clone()) {
        // Run it once the window it opens again is open.
        let reopened = r(cx);
        cx.spawn(async move |cx| {
            reopened.await;
            cx.update(|cx| run_in_main(action, cx));
        })
        .detach();
        return;
    }
    run_in_main(action, cx);
}

/// The main window, if it's open.
fn main_alive(cx: &mut App) -> Option<WindowHandle<crate::app::MainView>> {
    crate::capture::main_window(cx).filter(|h| h.update(cx, |_, _, _| ()).is_ok())
}

/// Bring the main window forward and run `action` there, if it takes it.
fn run_in_main(action: Box<dyn Action>, cx: &mut App) {
    let Some(main) = main_alive(cx) else {
        return;
    };
    cx.activate(true);
    let _ = main.update(cx, |view, window, cx| {
        crate::platform::deminiaturize(window);
        window.activate_window();
        // Only an action the main window takes: `dispatch_action` runs
        // later, and one it doesn't take would come back to `to_main`. A
        // window just opened may have its focus on something it hasn't
        // drawn yet, so ask its root, and start the action there.
        if window.is_action_available(&*action, cx) {
            window.dispatch_action(action, cx);
        } else {
            let root = view.focus_handle(cx);
            if window.is_action_available_in(&*action, &root, cx) {
                window.focus(&root, cx);
                window.dispatch_action(action, cx);
            }
        }
    });
}

/// Whether the main window is full screen, as View › Enter/Exit Full Screen
/// last heard.
#[derive(Default)]
struct FullScreen(bool);

impl Global for FullScreen {}

pub(crate) fn full_screen(cx: &App) -> bool {
    cx.try_global::<FullScreen>().is_some_and(|f| f.0)
}

/// How many times the menu bar was built (`crate::refresh_menus`).
#[derive(Default)]
struct Builds(usize);

impl Global for Builds {}

pub(crate) fn built(cx: &mut App) {
    cx.default_global::<Builds>().0 += 1;
}

#[cfg(test)]
pub(crate) fn builds(cx: &App) -> usize {
    cx.try_global::<Builds>().map_or(0, |b| b.0)
}

/// Keep View › Enter/Exit Full Screen in step with the main window: going
/// in or out of full screen resizes it, coming back to it may find it
/// changed, and closing it ends it.
pub(crate) fn follow_full_screen(main: WindowHandle<crate::app::MainView>, cx: &mut App) {
    let _ = main.update(cx, |_, window, cx| {
        heard_full_screen(window.is_fullscreen(), cx);
        cx.observe_window_bounds(window, |_, window, cx| {
            heard_full_screen(window.is_fullscreen(), cx)
        })
        .detach();
        cx.observe_window_activation(window, |_, window, cx| {
            heard_full_screen(window.is_fullscreen(), cx)
        })
        .detach();
        cx.on_release(|_, cx| heard_full_screen(false, cx)).detach();
    });
}

/// The main window is closing (File › Close Window).
pub(crate) fn main_closed(cx: &mut App) {
    heard_full_screen(false, cx);
}

fn heard_full_screen(on: bool, cx: &mut App) {
    if full_screen(cx) != on {
        cx.set_global(FullScreen(on));
        cx.defer(crate::refresh_menus);
    }
}
