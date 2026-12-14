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

use gpui_kit::{Menu, MenuItem};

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

/// The actions only the Mac's bar and keys have: on Windows the caption
/// buttons and the system own them. `keymap` leaves their rows out of
/// Windows' table.
pub const MAC_ONLY_ACTIONS: &[&str] = &[];

/// The Dock menu `p` shows (none on Windows).
pub(crate) fn dock(p: Platform) -> Vec<MenuItem> {
    let _ = p;
    Vec::new()
}

/// The bar `p` shows.
pub(crate) fn bar(p: Platform, s: &MenuState) -> Vec<Menu> {
    let _ = p;
    vec![
        burrow(p),
        edit(s.spellcheck),
        post(),
        blyg(s.blygs),
        view(p, s.full_screen),
        help(),
    ]
}

fn menu(name: &str, items: Vec<MenuItem>) -> Menu {
    Menu {
        name: name.to_string().into(),
        items,
        disabled: false,
    }
}

fn burrow(p: Platform) -> Menu {
    let _ = p;
    menu(
        "Burrow",
        vec![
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
            MenuItem::action("Quit Burrow", app::Quit),
        ],
    )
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
    let _ = (p, full_screen);
    menu(
        "View",
        vec![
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
        ],
    )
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
