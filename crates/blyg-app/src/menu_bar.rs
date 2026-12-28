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
    /// Edit › Spelling and Grammar › Check Spelling While Typing.
    pub spellcheck: bool,
    /// Blyg › Switch To: the signed-in blygs.
    pub blygs: &'a [app::switcher::Entry],
    /// The main window is full screen (View › Exit Full Screen; macOS).
    pub full_screen: bool,
    /// The main window's toggles, as it last drew them (`Toggles`).
    pub toggles: Toggles,
    /// --- undo --- What Edit › Undo and Edit › Redo would take back and do
    /// again ("Undo Mark All Read"; `app::undo::names`).
    pub undo: Option<String>,
    pub redo: Option<String>,
}

/// The main window's on/off states the bar shows (HIG *menus* › Toggled
/// items): a check mark, or a label that says what choosing it does. The
/// main window publishes them as it draws (`MainView::menus_frame`), and
/// the bar is built again when they change.
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Toggles {
    /// Format › Formatting Buttons: the Aa row is open.
    pub format_row: bool,
    /// Post › Thread: the open post is a thread.
    pub thread: bool,
    /// Post › Save to Saved / Remove from Saved: the post in front is saved.
    pub saved: bool,
    /// Blyg › Feeds › Sources Pane.
    pub sources: bool,
    /// Blyg › Feeds › Browsing History.
    pub browse_history: bool,
    /// View › Preview.
    pub preview: bool,
    /// View › Focus.
    pub focus: bool,
    /// View › Quiet Writing.
    pub quiet: bool,
    /// View › Nearby Thoughts.
    pub nearby: bool,
    /// View › Show/Hide Browser Pane.
    pub browser: bool,
    /// View › Notes.
    pub notes: bool,
}

impl Toggles {
    /// Turn on the state `action` toggles; false for an action that isn't
    /// one of these.
    #[cfg(test)]
    pub(crate) fn set(&mut self, action: &str) -> bool {
        let field = match action {
            "ToggleFormatRow" => &mut self.format_row,
            "ToggleKind" => &mut self.thread,
            "ToggleShelf" => &mut self.saved,
            "ToggleSources" => &mut self.sources,
            "ToggleBrowseHistory" => &mut self.browse_history,
            "TogglePreview" => &mut self.preview,
            "ToggleFocus" => &mut self.focus,
            "ToggleQuietWriting" => &mut self.quiet,
            "ToggleNearby" => &mut self.nearby,
            "ToggleBrowser" => &mut self.browser,
            "ToggleNotes" => &mut self.notes,
            _ => return false,
        };
        *field = true;
        true
    }
}

/// The main window's toggles as it last drew them (`refresh_menus` reads
/// them).
#[derive(Default)]
struct Shown(Toggles);

impl Global for Shown {}

pub(crate) fn toggles(cx: &App) -> Toggles {
    cx.try_global::<Shown>()
        .map_or_else(Toggles::default, |s| s.0)
}

/// The main window drew `t`: the bar is built again when it differs from
/// what the bar shows.
pub(crate) fn heard_toggles(t: Toggles, cx: &mut App) {
    if toggles(cx) != t {
        cx.set_global(Shown(t));
        cx.defer(crate::refresh_menus);
    }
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

// --- help --- the Help menu (`02:T6`): the documentation site's pages.
gpui_kit::actions!(
    blygger,
    [
        ShowHelp,
        ShowKeyboardShortcuts,
        ShowReleaseNotes,
        ReportIssue
    ]
);

/// The documentation site: the Pages site the release notes are on
/// (`update::RELEASE_NOTES_URL`).
pub(crate) fn docs_url(page: &str) -> String {
    let base = crate::update::RELEASE_NOTES_URL
        .strip_suffix("releases.html")
        .unwrap_or(crate::update::RELEASE_NOTES_URL);
    format!("{base}{page}")
}

/// The pages Help's items open, by the `site/src` page each is built from
/// (`None`: the site's front page).
pub(crate) const HELP_PAGES: &[(&str, Option<&str>)] = &[
    ("ShowHelp", None),
    ("ShowKeyboardShortcuts", Some("keys.md")),
    ("ShowReleaseNotes", Some("releases.md")),
];

/// Where Help's item for `action` goes.
pub(crate) fn help_url(action: &str) -> Option<String> {
    if action == "ReportIssue" {
        return Some(format!("{}/issues/new", crate::about::info::repo_url()));
    }
    let (_, page) = HELP_PAGES.iter().find(|(a, _)| *a == action)?;
    Some(docs_url(
        &page.map_or(String::new(), |p| p.replace(".md", ".html")),
    ))
}

/// The system's Services submenu of the Burrow menu, by its title
/// (`platform::give_appkit_the_services_menu` finds it by this).
pub const SERVICES: &str = "Services";

/// The actions only the Mac's bar and keys have: on Windows the caption
/// buttons and the system own them, and Share… there would only copy the
/// link, as Copy URL beside it does (no share sheet yet: `share.rs`).
/// `keymap` leaves their rows out of Windows' table.
pub const MAC_ONLY_ACTIONS: &[&str] = &[
    "HideApp",
    "HideOthers",
    "ShowAll",
    "CloseWindow",
    "ToggleFullScreen",
    "Minimize",
    "Zoom",
    "BringAllToFront",
    "Share",
    // --- scan text --- macOS's text recognition reads it (`crate::ocr`).
    "ScanText",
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
            MenuItem::action("Resync All Feeds", app::reading::sources::CheckFeeds),
        ],
        Platform::Windows => Vec::new(),
    }
}

/// The bar `p` shows, in the HIG's order (the HIG plan's `02:T7`): Burrow,
/// File, Edit, Format, View, Blyg, Post, Window, Help on a Mac; Windows has
/// no app menu and no Window menu, and its File ends with Exit.
pub(crate) fn bar(p: Platform, s: &MenuState) -> Vec<Menu> {
    let mac = p == Platform::Mac;
    let t = &s.toggles;
    let mut bar = Vec::new();
    if mac {
        bar.push(burrow());
    }
    bar.extend([
        file(p),
        edit(s),
        format(t),
        view(p, s.full_screen, t),
        blyg(s.blygs, t),
        post(p, t),
    ]);
    if mac {
        bar.push(window());
    }
    bar.push(help(p));
    bar
}

fn menu(name: &str, items: Vec<MenuItem>) -> Menu {
    Menu {
        name: name.to_string().into(),
        items,
        disabled: false,
    }
}

fn submenu(name: &str, items: Vec<MenuItem>) -> MenuItem {
    MenuItem::submenu(menu(name, items))
}

/// The Mac's app menu: About alone first, Settings and Burrow's own
/// configuration, Services, Hide, Quit last.
fn burrow() -> Menu {
    menu(
        "Burrow",
        vec![
            MenuItem::action("About Burrow", about::ShowAbout),
            MenuItem::separator(),
            MenuItem::action("Settings…", app::OpenSettings),
            MenuItem::action("Check for Updates…", update::CheckForUpdates), // --- auto-update ---
            MenuItem::action("Open Config File", app::OpenConfigFile),
            MenuItem::action("Reload Config", app::ReloadConfig),
            MenuItem::separator(),
            MenuItem::os_submenu(SERVICES, SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action("Hide Burrow", HideApp),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::action("Show All", ShowAll),
            MenuItem::separator(),
            MenuItem::action("Quit Burrow", app::Quit),
        ],
    )
}

/// New, open, import and export; Close Window on a Mac. Windows' File also
/// holds what a Mac's app menu does, and ends with Exit.
fn file(p: Platform) -> Menu {
    let mut items = vec![
        MenuItem::action("New Post", app::NewDraft),
        MenuItem::action("Quick Capture", app::ShowCapture),
        MenuItem::action("Open…", app::profiles::OpenProfile),
        MenuItem::separator(),
        // --- OPML ---
        MenuItem::action(
            "Import Subscriptions from OPML…",
            app::reading::opml::ImportOpml,
        ),
        MenuItem::action(
            "Export Subscriptions as OPML…",
            app::reading::opml::ExportOpml,
        ),
        // --- parity WP10 --- the studio's backup, in the browser
        MenuItem::action("Download Backup…", app::edit::backup::DownloadBackup),
        MenuItem::separator(),
        MenuItem::action("Print…", app::edit::system_entry::Print), // --- system entry ---
        MenuItem::separator(),
    ];
    match p {
        Platform::Mac => items.push(MenuItem::action("Close Window", CloseWindow)),
        Platform::Windows => items.extend([
            MenuItem::action("Settings…", app::OpenSettings),
            MenuItem::action("Check for Updates…", update::CheckForUpdates),
            MenuItem::action("Open Config File", app::OpenConfigFile),
            MenuItem::action("Reload Config", app::ReloadConfig),
            MenuItem::separator(),
            MenuItem::action("Exit", app::Quit),
        ]),
    }
    menu("File", items)
}

/// The HIG's Edit menu (`02:T8`): undo, the clipboard, Find and spelling.
/// gpui-base's text actions are the clipboard's, as every text field binds.
fn edit(s: &MenuState) -> Menu {
    use gpui_kit::base::input::{Copy, Cut, Delete, Paste, Redo, SelectAll, Undo};
    let spellcheck = s.spellcheck;
    let named = |verb: &str, what: &Option<String>| match what {
        Some(w) => format!("{verb} {w}"),
        None => verb.to_string(),
    };
    menu(
        "Edit",
        vec![
            MenuItem::action(named("Undo", &s.undo), Undo),
            MenuItem::action(named("Redo", &s.redo), Redo),
            MenuItem::separator(),
            MenuItem::action("Cut", Cut),
            MenuItem::action("Copy", Copy),
            MenuItem::action("Paste", Paste),
            MenuItem::action("Paste and Match Style", app::edit::PasteAndMatchStyle),
            MenuItem::action("Delete", Delete),
            MenuItem::action("Select All", SelectAll),
            MenuItem::separator(),
            // --- writing additions --- the studio's tool row (WP4)
            MenuItem::action(
                "Link from Clipboard",
                app::edit::clip_link::LinkFromClipboard,
            ),
            MenuItem::action("Attach Image or Video…", app::edit::attach::AttachMedia),
            MenuItem::separator(),
            // --- find --- in the post (app/find.rs); Search Posts… is the
            // omnibar, the search field.
            submenu(
                "Find",
                vec![
                    MenuItem::action("Find…", app::find::Find),
                    MenuItem::action("Find and Replace…", app::find::FindAndReplace),
                    MenuItem::action("Find Next", app::find::FindNext),
                    MenuItem::action("Find Previous", app::find::FindPrevious),
                    MenuItem::action("Use Selection for Find", app::find::UseSelectionForFind),
                    MenuItem::action("Jump to Selection", app::find::JumpToSelection),
                    MenuItem::separator(),
                    MenuItem::action("Search Posts…", app::FocusSearch),
                ],
            ),
            // --- composer --- Burrow's own checker: no spelling panel, so no
            // Show Spelling and Grammar (⌘;'s word opens its suggestions).
            submenu(
                "Spelling and Grammar",
                vec![
                    MenuItem::action("Check Document Now", app::edit::CheckDocumentNow),
                    MenuItem::separator(),
                    MenuItem::action("Check Spelling While Typing", composer::ToggleSpellcheck)
                        .checked(spellcheck),
                ],
            ),
        ],
    )
}

/// The HIG's Format menu, of the bar: the editor's marks (`format.rs`) and
/// the Aa row's (`format_row.rs`).
fn format(t: &Toggles) -> Menu {
    use app::format::row::*;
    menu(
        "Format",
        vec![
            MenuItem::action("Bold", app::format::FormatBold),
            MenuItem::action("Italic", app::format::FormatItalic),
            MenuItem::action("Strikethrough", FormatStrike),
            MenuItem::action("Highlight", FormatHighlight),
            MenuItem::action("Superscript", FormatSuperscript),
            MenuItem::action("Subscript", FormatSubscript),
            MenuItem::separator(),
            MenuItem::action("Link", FormatLink),
            MenuItem::action("Formula", app::format::InsertFormula),
            MenuItem::separator(),
            MenuItem::action("Task List", TaskList),
            MenuItem::action("Table", InsertTable),
            MenuItem::action("Blockquote", FormatBlockquote),
            MenuItem::action("Code Block", InsertCodeBlock),
            MenuItem::action("Image Small", ImageSmall),
            MenuItem::action("Image Medium", ImageMedium),
            MenuItem::action("Image Full Width", ImageFull),
            MenuItem::separator(),
            MenuItem::action("Formatting Buttons", ToggleFormatRow).checked(t.format_row),
        ],
    )
}

/// What the window shows: the panes, the modes, the text's size.
fn view(p: Platform, full_screen: bool, t: &Toggles) -> Menu {
    let browser = if t.browser {
        "Hide Browser Pane"
    } else {
        "Show Browser Pane"
    };
    let mut items = vec![
        // --- full editor ---
        MenuItem::action("Write", app::studio::ViewWrite),
        MenuItem::action("List + Editor + Preview", app::studio::ViewSplit),
        MenuItem::action("Full Editor", app::studio::ViewStudio),
        MenuItem::separator(),
        MenuItem::action("Preview", app::TogglePreview).checked(t.preview),
        MenuItem::action("Focus", app::focus::ToggleFocus).checked(t.focus), // --- focus ---
        MenuItem::action("Quiet Writing", app::quiet::ToggleQuietWriting).checked(t.quiet), // --- quiet ---
        MenuItem::separator(),
        MenuItem::action("Notes", app::notes::ToggleNotes).checked(t.notes), // --- notes ---
        MenuItem::action("Nearby Thoughts", app::nearby::ToggleNearby).checked(t.nearby), // --- nearby ---
        // --- browser ---
        MenuItem::action(browser, app::browser::ToggleBrowser),
        MenuItem::action("Open Browser…", app::browser::OpenBrowser),
        MenuItem::separator(),
        // --- palette ---
        MenuItem::action("Command Palette…", app::command_palette::ShowPalette),
        MenuItem::separator(),
        MenuItem::action("Bigger", app::FontBigger),
        MenuItem::action("Smaller", app::FontSmaller),
        MenuItem::action("Actual Size", app::FontReset),
        // --- list width ---
        MenuItem::separator(),
        MenuItem::action("Wider List", app::side::list_width::WiderList),
        MenuItem::action("Narrower List", app::side::list_width::NarrowerList),
        // --- split ---
        MenuItem::separator(),
        MenuItem::action("Left Post", app::split::FocusLeftPost),
        MenuItem::action("Right Post", app::split::FocusRightPost),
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

/// The blyg: which one, its screens, then a submenu per kind of work
/// (the HIG's "most general first": Blyg before Post).
fn blyg(blygs: &[app::switcher::Entry], t: &Toggles) -> Menu {
    use app::reading;
    menu(
        "Blyg",
        vec![
            // --- blyg switcher ---
            MenuItem::action("Switch Blyg…", app::switcher::ShowBlygSwitcher),
            submenu("Switch To", app::switcher::menu_items(blygs)),
            MenuItem::action("Add a Blyg…", app::switcher::AddBlyg),
            MenuItem::action("Manage Blygs…", app::switcher::ManageBlygs),
            MenuItem::action("Connect…", app::switcher::ConnectBlyg),
            MenuItem::action("Log Out…", app::Disconnect),
            MenuItem::separator(),
            MenuItem::action("Reading", reading::ShowReading),
            MenuItem::action("Responses", reading::ShowMentions),
            MenuItem::action("Subscriptions", reading::ShowSubscriptions),
            MenuItem::action("Address Book…", reading::contacts::ShowContacts), // --- contacts ---
            // --- profiles ---
            MenuItem::action("Profile", app::profiles::ShowProfile),
            MenuItem::action("My Profile", app::profiles::MyProfile),
            MenuItem::separator(),
            submenu(
                "Feeds",
                vec![
                    // --- stream ---
                    MenuItem::action("Stream", reading::stream::StreamMode),
                    MenuItem::action("Reader", reading::stream::ReaderMode),
                    MenuItem::separator(),
                    // --- reader folders --- --- browse ---
                    MenuItem::action("Sources Pane", reading::sources::ToggleSources)
                        .checked(t.sources),
                    MenuItem::action("Browsing History", reading::browse::ToggleBrowseHistory)
                        .checked(t.browse_history),
                    MenuItem::action("Back", reading::browse::ReaderBack),
                    MenuItem::action("Compose While Reading", reading::compose::FocusCompose),
                    MenuItem::separator(),
                    MenuItem::action("Resync All Feeds", reading::sources::CheckFeeds),
                    MenuItem::action("Mark All Read", reading::sources::MarkAllRead),
                    MenuItem::action("Retry Reads", reading::retry_reads::RetryReads), // --- studio 0.71 ---
                    MenuItem::separator(),
                    MenuItem::action("New Folder…", reading::sources::NewFolder),
                    MenuItem::action("New Hopper…", reading::hoppers::NewHopper), // --- hoppers ---
                    MenuItem::action("Publish Trail…", app::trails::PublishTrail), // --- trails ---
                ],
            ),
            submenu(
                "Subscribe",
                vec![
                    MenuItem::action("Subscribe…", reading::SubscribeTo),
                    MenuItem::action(
                        "Subscribe to This Blyg…",
                        reading::agentic::SubscribeToThisBlyg,
                    ),
                    MenuItem::action("Discover Blygs…", reading::discover::ShowDiscover), // --- discover ---
                ],
            ),
            // --- agentic writer --- --- agentic driver ---
            submenu(
                "Agentic Feed",
                vec![
                    MenuItem::action(
                        "Write an Edition Now",
                        reading::agentic_writer::WriteAgenticEdition,
                    ),
                    MenuItem::action("Regenerate Now", reading::agentic::RegenerateAgentic),
                ],
            ),
            // --- upkeep ---
            submenu(
                "Upkeep",
                vec![
                    MenuItem::action("Stale Refs…", app::upkeep::ShowStaleQuotes),
                    MenuItem::action("Signals…", app::upkeep::ShowSignals),
                ],
            ),
            MenuItem::separator(),
            MenuItem::action("Site…", app::site::ShowSite), // --- site ---
            MenuItem::action("Site Settings…", reading::SiteSettings),
            // --- parity WP11 --- the studio's setup and what's-new walk
            MenuItem::action("Set Up Your Blyg…", app::onboarding::blyg_setup::SetUpBlyg),
            // --- access-ai ---
            MenuItem::action("Client Access…", app::access::ShowClientAccess),
            MenuItem::action("AI on Your Blyg…", app::server_ai::ShowServerAi),
            // --- dictionary ---
            MenuItem::action("Dictionary…", app::server_ai::dictionary::ShowDictionary),
        ],
    )
}

/// The post in front: publishing, sharing, its history, quoting it, keeping
/// it, AI, and the irreversible last.
fn post(p: Platform, t: &Toggles) -> Menu {
    use app::reading;
    let saved = if t.saved {
        "Remove from Saved"
    } else {
        "Save to Saved"
    };
    let mut items = vec![
        MenuItem::action("Publish…", app::Publish),
        MenuItem::action("Make Draft", app::scratch::MakeDraft),
        MenuItem::action("Thread", app::ToggleKind).checked(t.thread),
        MenuItem::action("Draft a Change Note", app::note_ai::DraftChangeNote), // --- access-ai ---
        MenuItem::separator(),
        MenuItem::action("Open Public Permalink", app::OpenPermalink),
    ];
    // --- system entry --- the share sheet (the Mac's alone).
    if p == Platform::Mac {
        items.push(MenuItem::action("Share…", app::edit::system_entry::Share));
    }
    items.extend([
        MenuItem::action("Copy URL", app::upkeep::CopyLink), // --- upkeep ---
        // --- writing additions ---
        MenuItem::action("Copy + Link", app::edit::copy_text::CopyTextAndLink),
        MenuItem::action("Copy [[id]]", app::edit::copy_text::CopyIdLink),
        MenuItem::action("Copies Elsewhere…", app::syndication::ShowCopiesElsewhere), // --- syndication ---
        MenuItem::separator(),
        // --- reading & versions ---
        MenuItem::action("Versions…", reading::ShowVersions),
        MenuItem::action("Lineage…", reading::ShowLineage),
        MenuItem::action("Catch Up…", reading::catchup::CatchUp), // --- catch up ---
        MenuItem::separator(),
        MenuItem::action("Reply", reading::own::ReplyToPost), // --- own posts ---
        MenuItem::action("Clear Reply", app::edit::stub_clear::ClearStub), // --- writing additions ---
        // --- tangles --- quoting and linking, the quote tray, split view
        submenu(
            "Tangle",
            vec![
                MenuItem::action("Quote…", reading::QuotePicker),
                MenuItem::action("Quote into a Thread", reading::own::QuotePost),
                MenuItem::action("Link Post · New Fragment", reading::own::LinkToPost),
                MenuItem::action("Quote Selection in Draft", app::notes::QuoteToDraft),
                MenuItem::action("Put on Quote Tray", app::tray::AddToTray),
                MenuItem::action("Clip Page to Draft", app::browser::ClipPage), // --- capture ---
                MenuItem::separator(),
                MenuItem::action("Open Beside", app::split::OpenBeside),
            ],
        ),
    ]);
    // --- scan text --- an image's text at the caret (the Mac's alone).
    if p == Platform::Mac {
        items.push(MenuItem::action(
            "Scan Text…",
            app::edit::scan_text::ScanText,
        ));
    }
    items.extend([
        MenuItem::separator(),
        // --- shelf --- --- hoppers --- --- contacts ---
        MenuItem::action("Saved…", app::shelf::ShowShelf),
        MenuItem::action(saved, app::shelf::ToggleShelf),
        MenuItem::action("Add to Hopper…", reading::hoppers::HopperPicker),
        MenuItem::action(
            "Add Author to Address Book…",
            reading::contacts::AddAuthorToContacts,
        ),
        MenuItem::separator(),
        // --- AI ---
        MenuItem::action("Generate (TK)", ai::AiGenerate),
        MenuItem::action("Shorten to Fit 1000", ai::AiShorten),
        // --- writing additions ---
        MenuItem::action(
            "Mark Selection as Generated",
            app::edit::mark_generated::MarkSelectionGenerated,
        ),
        // --- extensions ---
        MenuItem::action("Extensions…", app::extensions::ShowExtensions),
        // --- delete & withdraw ---
        MenuItem::separator(),
        MenuItem::action("Discard Changes…", app::discard::DiscardChanges),
        MenuItem::action("Discard Draft…", app::discard::DeleteDraft),
        MenuItem::action("Withdraw…", app::discard::Withdraw),
    ]);
    menu("Post", items)
}

/// Burrow's own help first (`02:T6`), then the tutorial and a way to
/// report a problem; About last on Windows, which has no app menu.
fn help(p: Platform) -> Menu {
    let mut items = vec![
        MenuItem::action("Burrow Help", ShowHelp),
        MenuItem::action("Keyboard Shortcuts", ShowKeyboardShortcuts),
        MenuItem::action("Release Notes", ShowReleaseNotes),
        MenuItem::separator(),
        // --- onboarding ---
        MenuItem::action("Burrow Tutorial", app::onboarding::ShowTutorial),
        MenuItem::action("Report an Issue…", ReportIssue),
        MenuItem::action("Error Log…", app::edit::error_log::ShowErrorLog),
    ];
    if p == Platform::Windows {
        items.extend([
            MenuItem::separator(),
            MenuItem::action("About Burrow", about::ShowAbout),
        ]);
    }
    menu("Help", items)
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
    // --- help --- each opens its page in the browser, from any window.
    cx.on_action(|_: &ShowHelp, cx| open_help("ShowHelp", cx));
    cx.on_action(|_: &ShowKeyboardShortcuts, cx| open_help("ShowKeyboardShortcuts", cx));
    cx.on_action(|_: &ShowReleaseNotes, cx| open_help("ShowReleaseNotes", cx));
    cx.on_action(|_: &ReportIssue, cx| open_help("ReportIssue", cx));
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

fn open_help(action: &str, cx: &mut App) {
    if let Some(url) = help_url(action) {
        cx.open_url(&url);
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
