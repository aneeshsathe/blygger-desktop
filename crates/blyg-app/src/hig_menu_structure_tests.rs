//! HIG oracle `02` O1, menu structure: the menu bar has the HIG's menus in
//! the HIG's order, each with its standard items, and Windows has a tree of
//! its own.
//!
//! The law (HIG *the-menu-bar* › Anatomy, App menu, Edit menu, View menu,
//! Window menu; the order is the one the HIG plan's Decisions settled):
//!
//! - macOS: Burrow, File, Edit, Format, View, Blyg, Post, Window, Help, as
//!   menus of the bar (Format is not a submenu of Edit). Burrow starts with
//!   About Burrow and ends with Quit Burrow, and holds Settings…, the
//!   system's Services menu, Hide Burrow, Hide Others and Show All. Edit
//!   holds Undo, Redo, Cut, Copy, Paste and Select All. View holds Enter Full
//!   Screen. Window holds Minimize, Zoom and Bring All to Front.
//! - Windows: File, Edit, Format, View, Blyg, Post, Help. No app menu and no
//!   Window menu, and none of the Mac's window items (the caption buttons
//!   own those). File ends with Exit; Help ends with About Burrow.
//!
//! Menus can't be screenshotted without synthetic clicks, so this reads the
//! data the bar is built from: `crate::menus`, the tree `cx.set_menus` gets
//! on macOS and the Windows Menu button reads back (`windows_menu.rs`).
//! Today both platforms get that one tree (`bar`); when the bar takes a
//! platform, `bar` passes it.
//!
//! Today's violations are in `fixtures/hig-menu-structure-baseline.txt`
//! (`hig_ratchet_tests.rs` says how a baseline works).

use gpui_kit::{Menu, MenuItem};

use crate::platform_text::Platform;

const BASELINE: &str = include_str!("../fixtures/hig-menu-structure-baseline.txt");
const BASELINE_PATH: &str = "crates/blyg-app/fixtures/hig-menu-structure-baseline.txt";

/// A menu bar as data: what the oracles read of GPUI's `Menu`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Node {
    Item {
        label: String,
        /// The action's name without its namespace (`TogglePreview`).
        action: String,
        checked: bool,
    },
    Sub {
        name: String,
        items: Vec<Node>,
    },
    /// A menu the system fills (`MenuItem::os_submenu`: Services).
    System {
        name: String,
    },
    Separator,
}

/// A menu of the bar.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Top {
    pub name: String,
    pub items: Vec<Node>,
}

pub(crate) fn tree(menus: Vec<Menu>) -> Vec<Top> {
    menus
        .into_iter()
        .map(|m| Top {
            name: m.name.to_string(),
            items: m.items.into_iter().map(node).collect(),
        })
        .collect()
}

fn node(item: MenuItem) -> Node {
    match item {
        MenuItem::Separator => Node::Separator,
        MenuItem::Submenu(m) => Node::Sub {
            name: m.name.to_string(),
            items: m.items.into_iter().map(node).collect(),
        },
        MenuItem::SystemMenu(m) => Node::System {
            name: m.name.to_string(),
        },
        MenuItem::Action {
            name,
            action,
            checked,
            ..
        } => Node::Item {
            label: name.to_string(),
            action: action
                .name()
                .rsplit("::")
                .next()
                .unwrap_or_default()
                .to_string(),
            checked,
        },
    }
}

/// The bar `p` shows. Both platforms show one tree today: macOS sets it,
/// and the Windows Menu button reads it back with `get_menus`. So each
/// platform's law is checked against that same tree, and where both laws
/// say the same thing (Post before View) both lines are listed: the Mac's
/// fix and the Windows tree's are separate changes. When the bar is built
/// per platform, this passes `p` on.
pub(crate) fn bar(p: Platform) -> Vec<Top> {
    let _ = p;
    tree(crate::menus(true))
}

pub(crate) fn tag(p: Platform) -> &'static str {
    match p {
        Platform::Mac => "mac",
        Platform::Windows => "windows",
    }
}

const MAC_ORDER: &[&str] = &[
    "Burrow", "File", "Edit", "Format", "View", "Blyg", "Post", "Window", "Help",
];
const WINDOWS_ORDER: &[&str] = &["File", "Edit", "Format", "View", "Blyg", "Post", "Help"];

#[derive(Clone, Copy, PartialEq)]
enum At {
    Anywhere,
    First,
    Last,
}

/// (menu, the labels any one of which is the item, where it sits). A
/// menu's required items are listed in the order the menu shows them.
type Required = (&'static str, &'static [&'static str], At);

const EDIT: &[Required] = &[
    ("Edit", &["Undo"], At::Anywhere),
    ("Edit", &["Redo"], At::Anywhere),
    ("Edit", &["Cut"], At::Anywhere),
    ("Edit", &["Copy"], At::Anywhere),
    ("Edit", &["Paste"], At::Anywhere),
    ("Edit", &["Select All"], At::Anywhere),
];

/// Burrow's own decisions, not the HIG's for every app (the HIG plan's
/// Decisions): a File menu that holds Close Window, and Help that starts
/// with Burrow's own help.
const MAC_REQUIRED: &[Required] = &[
    ("File", &["Close Window", "Close"], At::Anywhere),
    ("Help", &["Burrow Help"], At::First),
    ("Burrow", &["About Burrow"], At::First),
    ("Burrow", &["Settings…"], At::Anywhere),
    // The system's Services menu (`MenuItem::os_submenu`).
    ("Burrow", &["Services"], At::Anywhere),
    ("Burrow", &["Hide Burrow"], At::Anywhere),
    ("Burrow", &["Hide Others"], At::Anywhere),
    ("Burrow", &["Show All"], At::Anywhere),
    ("Burrow", &["Quit Burrow"], At::Last),
    (
        "View",
        &["Enter Full Screen", "Exit Full Screen"],
        At::Anywhere,
    ),
    ("Window", &["Minimize"], At::Anywhere),
    ("Window", &["Zoom"], At::Anywhere),
    ("Window", &["Bring All to Front"], At::Anywhere),
];

const WINDOWS_REQUIRED: &[Required] = &[
    ("File", &["Exit"], At::Last),
    ("Help", &["Burrow Help"], At::First),
    ("Help", &["About Burrow"], At::Last),
];

/// Items only the Mac's bar has: on Windows the caption buttons and the
/// system own them.
const MAC_ONLY_ITEMS: &[&str] = &[
    "Services",
    "Hide Burrow",
    "Hide Others",
    "Show All",
    "Minimize",
    "Zoom",
    "Bring All to Front",
];

fn label(n: &Node) -> Option<&str> {
    match n {
        Node::Item { label, .. } => Some(label),
        Node::Sub { name, .. } | Node::System { name } => Some(name),
        Node::Separator => None,
    }
}

/// Every action item in the tree: its path (`Edit › Format › Bold`) and
/// its action.
pub(crate) fn actions(bar: &[Top]) -> Vec<(String, String)> {
    fn walk(prefix: &str, items: &[Node], out: &mut Vec<(String, String)>) {
        for n in items {
            match n {
                Node::Item { label, action, .. } => {
                    out.push((format!("{prefix} › {label}"), action.clone()))
                }
                Node::Sub { name, items } => walk(&format!("{prefix} › {name}"), items, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for t in bar {
        walk(&t.name, &t.items, &mut out);
    }
    out
}

/// Every label in the tree, with its path (`Edit › Format › Bold`).
pub(crate) fn paths(bar: &[Top]) -> Vec<String> {
    fn walk(prefix: &str, items: &[Node], out: &mut Vec<String>) {
        for n in items {
            if let Some(l) = label(n) {
                let path = format!("{prefix} › {l}");
                if let Node::Sub { items, .. } = n {
                    walk(&path, items, out);
                }
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    for t in bar {
        walk(&t.name, &t.items, &mut out);
    }
    out
}

/// Where `bar` breaks the law for `p`, one line per violation.
pub(crate) fn violations(p: Platform, bar: &[Top]) -> Vec<String> {
    let tag = tag(p);
    let (order, required): (&[&str], Vec<Required>) = match p {
        Platform::Mac => (MAC_ORDER, [EDIT, MAC_REQUIRED].concat()),
        Platform::Windows => (WINDOWS_ORDER, [EDIT, WINDOWS_REQUIRED].concat()),
    };
    let mut out = Vec::new();
    let names: Vec<&str> = bar.iter().map(|t| t.name.as_str()).collect();
    for want in order {
        if !names.contains(want) {
            out.push(format!("{tag}: no {want} menu"));
        }
    }
    for t in bar {
        if !order.contains(&t.name.as_str()) {
            out.push(format!(
                "{tag}: the bar has a {} menu, which its order doesn't",
                t.name
            ));
        }
    }
    // Order: each pair of the bar's menus that the order has, the other way round.
    let rank = |n: &str| order.iter().position(|o| *o == n);
    for (i, a) in names.iter().enumerate() {
        for b in &names[i + 1..] {
            if let (Some(ra), Some(rb)) = (rank(a), rank(b))
                && ra > rb
            {
                out.push(format!("{tag}: {a} comes before {b}"));
            }
        }
    }
    // A menu of the order nested in another menu (Edit › Format).
    for t in bar {
        for n in &t.items {
            if let Node::Sub { name, .. } = n
                && order.contains(&name.as_str())
            {
                out.push(format!(
                    "{tag}: {name} is a submenu of {}, not a menu of the bar",
                    t.name
                ));
            }
        }
    }
    // Where each required item sits in its menu, to check their order.
    let mut found: Vec<(&str, &str, usize)> = Vec::new();
    for (menu, labels, at) in required {
        let items: Vec<&Node> = bar
            .iter()
            .filter(|t| t.name == menu)
            .flat_map(|t| t.items.iter())
            .filter(|n| !matches!(n, Node::Separator))
            .collect();
        let is = |n: &Node| {
            let hit = label(n).is_some_and(|l| labels.contains(&l));
            // Services is the system's menu, not an item of that name.
            hit && (labels != ["Services"] || matches!(n, Node::System { .. }))
        };
        let name = labels[0];
        match items.iter().position(|n| is(n)) {
            None => out.push(format!("{tag}: {menu} › {name} is missing")),
            Some(i) if at == At::First && i != 0 => {
                found.push((menu, name, i));
                out.push(format!(
                    "{tag}: {menu} › {name} is not the menu's first item"
                ))
            }
            Some(i) if at == At::Last && i + 1 != items.len() => {
                found.push((menu, name, i));
                out.push(format!(
                    "{tag}: {menu} › {name} is not the menu's last item"
                ))
            }
            Some(i) => found.push((menu, name, i)),
        }
    }
    // The required items of a menu in their listed order.
    for (k, (menu, a, ia)) in found.iter().enumerate() {
        for (m2, b, ib) in &found[k + 1..] {
            if m2 == menu && ib < ia {
                out.push(format!("{tag}: {menu} › {b} comes before {a}"));
            }
        }
    }
    // About stands alone in its group (a separator after it).
    for t in bar.iter().filter(|t| t.name == "Burrow") {
        if let Some(i) = t
            .items
            .iter()
            .position(|n| label(n) == Some("About Burrow"))
            && !matches!(t.items.get(i + 1), Some(Node::Separator) | None)
        {
            out.push(format!(
                "{tag}: Burrow › About Burrow is not alone in its group"
            ));
        }
    }
    if p == Platform::Windows {
        for path in paths(bar) {
            let last = path.rsplit(" › ").next().unwrap_or_default();
            if MAC_ONLY_ITEMS.contains(&last) {
                out.push(format!(
                    "{tag}: {path} is the Mac's (the caption buttons own it on Windows)"
                ));
            }
        }
    }
    out
}

/// Both platforms' violations, as the baseline lists them.
fn today() -> Vec<String> {
    let mut out = violations(Platform::Mac, &bar(Platform::Mac));
    out.extend(violations(Platform::Windows, &bar(Platform::Windows)));
    out
}

#[test]
fn the_menu_bar_follows_the_hig() {
    crate::hig_ratchet_tests::Baseline {
        oracle: "the menu-structure oracle (02 O1)",
        path: BASELINE_PATH,
        text: BASELINE,
        measure: crate::hig_ratchet_tests::Measure::Listed,
    }
    .assert(&crate::hig_ratchet_tests::keys(today()), "");
}

/// The real instance the oracle landed on, held verbatim so it stays
/// caught after the bar is fixed: the bar of Burrow 0.34.0 (`menus_with`
/// in `main.rs` at `dfbe18b8`), each menu cut to the items that matter
/// here. No Window menu, no Services, no Hide; Post and Blyg before View;
/// Format inside Edit; and Windows shows the same tree, app menu and all.
fn bar_of_0_34_0() -> Vec<Top> {
    let items = |labels: &[&str]| -> Vec<MenuItem> { labels.iter().map(|l| item(l)).collect() };
    let mut edit = items(&["Undo", "Redo", "Cut", "Copy", "Paste", "Select All"]);
    edit.push(MenuItem::submenu(menu(
        "Format",
        items(&["Bold", "Italic"]),
    )));
    tree(vec![
        menu(
            "Burrow",
            vec![
                item("About Burrow"),
                MenuItem::separator(),
                item("Settings…"),
                item("Check for Updates…"),
                item("Open Config File"),
                item("Reload Config"),
                item("Quick Capture"),
                MenuItem::separator(),
                item("Connect…"),
                item("Disconnect…"),
                MenuItem::separator(),
                item("Quit Burrow"),
            ],
        ),
        menu("Edit", edit),
        menu("Post", items(&["New Post", "Find…", "Publish…"])),
        menu("Blyg", items(&["Switch Blyg…", "Reading"])),
        menu(
            "View",
            items(&["Write", "Preview", "Show/Hide Browser Pane"]),
        ),
        menu("Help", items(&["Burrow Tutorial", "About Burrow"])),
    ])
}

#[test]
fn the_bar_of_0_34_0_is_caught() {
    let found = violations(Platform::Mac, &bar_of_0_34_0());
    for want in [
        "mac: no Window menu",
        "mac: no File menu",
        "mac: Burrow › Services is missing",
        "mac: Burrow › Hide Burrow is missing",
        "mac: View › Enter Full Screen is missing",
        "mac: Window › Minimize is missing",
        "mac: Post comes before View",
        "mac: Post comes before Blyg",
        "mac: Format is a submenu of Edit, not a menu of the bar",
        "mac: File › Close Window is missing",
        "mac: Help › Burrow Help is missing",
    ] {
        assert!(
            found.iter().any(|f| f == want),
            "{want} not caught in {found:#?}"
        );
    }
    let found = violations(Platform::Windows, &bar_of_0_34_0());
    for want in [
        "windows: the bar has a Burrow menu, which its order doesn't",
        "windows: File › Exit is missing",
    ] {
        assert!(
            found.iter().any(|f| f == want),
            "{want} not caught in {found:#?}"
        );
    }
}

fn item(label: &str) -> MenuItem {
    MenuItem::action(label.to_string(), crate::app::Quit)
}

fn menu(name: &str, items: Vec<MenuItem>) -> Menu {
    Menu {
        name: name.to_string().into(),
        items,
        disabled: false,
    }
}

fn edit() -> Menu {
    menu(
        "Edit",
        ["Undo", "Redo", "Cut", "Copy", "Paste", "Select All"]
            .into_iter()
            .map(item)
            .collect(),
    )
}

/// The law can pass: a bar built the HIG's way has no violations, on
/// either platform, and Windows refuses the Mac's window items.
#[test]
fn a_bar_in_hig_order_passes() {
    let mac = tree(vec![
        menu(
            "Burrow",
            vec![
                item("About Burrow"),
                MenuItem::separator(),
                item("Settings…"),
                MenuItem::os_submenu("Services", gpui_kit::SystemMenuType::Services),
                item("Hide Burrow"),
                item("Hide Others"),
                item("Show All"),
                MenuItem::separator(),
                item("Quit Burrow"),
            ],
        ),
        menu("File", vec![item("New Post"), item("Close Window")]),
        edit(),
        menu("Format", vec![item("Bold")]),
        menu("View", vec![item("Enter Full Screen")]),
        menu("Blyg", vec![item("Reading")]),
        menu("Post", vec![item("Publish…")]),
        menu(
            "Window",
            vec![item("Minimize"), item("Zoom"), item("Bring All to Front")],
        ),
        menu("Help", vec![item("Burrow Help")]),
    ]);
    assert_eq!(violations(Platform::Mac, &mac), Vec::<String>::new());

    let windows = |extra: Vec<MenuItem>| {
        tree(vec![
            menu(
                "File",
                vec![item("New Post"), MenuItem::separator(), item("Exit")],
            ),
            edit(),
            menu("Format", vec![item("Bold")]),
            menu("View", extra),
            menu("Blyg", vec![item("Reading")]),
            menu("Post", vec![item("Publish…")]),
            menu("Help", vec![item("Burrow Help"), item("About Burrow")]),
        ])
    };
    assert_eq!(
        violations(Platform::Windows, &windows(vec![item("Preview")])),
        Vec::<String>::new()
    );
    assert_eq!(
        violations(Platform::Windows, &windows(vec![item("Minimize")])),
        vec!["windows: View › Minimize is the Mac's (the caption buttons own it on Windows)"]
    );
    // In-menu order: Quit above Hide, Redo above Undo, About in a group.
    let mut shuffled = mac.clone();
    shuffled[0].items.swap(4, 8);
    shuffled[0].items.remove(1);
    let edit_at = shuffled.iter().position(|t| t.name == "Edit").unwrap_or(0);
    shuffled[edit_at].items.swap(0, 1);
    assert_eq!(
        violations(Platform::Mac, &shuffled),
        vec![
            "mac: Burrow › Quit Burrow is not the menu's last item",
            "mac: Edit › Redo comes before Undo",
            "mac: Burrow › Hide Others comes before Hide Burrow",
            "mac: Burrow › Show All comes before Hide Burrow",
            "mac: Burrow › Quit Burrow comes before Hide Burrow",
            "mac: Burrow › Quit Burrow comes before Hide Others",
            "mac: Burrow › Quit Burrow comes before Show All",
            "mac: Burrow › About Burrow is not alone in its group",
        ]
    );
    // A plain item named Services is not the system's menu.
    let mut fake_services = mac.clone();
    fake_services[0].items[3] = Node::Item {
        label: "Services".into(),
        action: "Quit".into(),
        checked: false,
    };
    assert_eq!(
        violations(Platform::Mac, &fake_services),
        vec!["mac: Burrow › Services is missing"]
    );
}
