//! HIG plan 04, oracle O1 (entry points): every system entry point the
//! bundle declares in `packaging/Info.plist.in` has exactly one handler in
//! blyg-app's code, and every handler in the code is declared.
//!
//! macOS reaches an app through what its Info.plist declares. A declared
//! entry with no handler is a menu item or a link that does nothing; a
//! handler with no declaration is code nothing can reach. Both drift
//! silently: nothing tied the Services `NSMessage` (`captureInBurrow`) to
//! the provider method in `crates/blyg-app/src/capture_service.rs` but a
//! comment, and a rename of either side broke "Capture in Burrow" with
//! every test passing.
//!
//! What it reads (text, not a plist parser: no new dependency):
//!
//! - **Services.** Each `NSMessage` string in the plist (comments cut) is a
//!   declared service; each `#[unsafe(method(<sel>:userData:error:))]` in
//!   blyg-app's product sources is a handler. One handler per message, no
//!   handler without a message, and exactly one `setServicesProvider` call
//!   while any service is declared.
//! - **URL schemes.** Each string under `CFBundleURLSchemes` is a declared
//!   scheme; a `.on_open_urls(` call is the handler (GPUI has one for every
//!   scheme). A declared scheme wants exactly one such call, and a call wants
//!   a declared scheme. Each scheme must also be registered on Windows
//!   (`Software\Classes\<scheme>`, in `scripts/package-windows.ps1` or in
//!   blyg-app's sources), since Windows passes it the same URLs as argv.
//! - **Required entries.** The HIG plan's Decisions (2026-12-13) settle
//!   the URL scheme as `blygger://`, matching the names that never change
//!   (`crates/blyg-app/src/never_rename_tests.rs`). [`REQUIRED`] holds it,
//!   so it is checked as if declared.
//! - **Kinds it has no rule for.** `CFBundleDocumentTypes`,
//!   `NSUserActivityTypes`, `UTExportedTypeDeclarations`,
//!   `UTImportedTypeDeclarations`, `NSExtension` and
//!   `OSAScriptingDefinition` are entry points too. One appearing in the
//!   plist is a finding until this file learns how to find its handler.
//!
//! What it doesn't cover: whether a handler does the right thing once
//! reached (O2 covers what a URL may do), the `NSPortName` / `NSSendTypes`
//! values, entry points that live outside the plist (the global hotkey,
//! the Dock menu, which `02` O1 owns), or a handler assembled by a macro.
//!
//! Today's violations are in `tests/fixtures/hig-entry-points-baseline.txt`,
//! one finding id per line. The baseline only shrinks: a finding not on it
//! fails, and a line whose finding is gone fails too.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const PLIST: &str = include_str!("../../../../packaging/Info.plist.in");
const WINDOWS_PACKAGING: &str = include_str!("../../../../scripts/package-windows.ps1");
const BASELINE: &str = include_str!("../fixtures/hig-entry-points-baseline.txt");
const BASELINE_PATH: &str = "crates/blyg-core/tests/fixtures/hig-entry-points-baseline.txt";

/// Entry points Burrow has settled on, checked whether or not the plist
/// declares them yet: the URL scheme (the HIG plan's Decisions,
/// 2026-12-13: `blygger://`).
const REQUIRED_SCHEMES: &[&str] = &["blygger"];

/// Plist keys that declare an entry point this oracle has no handler rule
/// for yet.
const UNCHECKED_KINDS: &[&str] = &[
    "CFBundleDocumentTypes",
    "NSUserActivityTypes",
    "UTExportedTypeDeclarations",
    "UTImportedTypeDeclarations",
    "NSExtension",
    "OSAScriptingDefinition",
];

/// What the plist declares.
#[derive(Debug, Default, PartialEq, Eq)]
struct Declared {
    services: BTreeSet<String>,
    schemes: BTreeSet<String>,
    unchecked: BTreeSet<String>,
}

/// What blyg-app's code handles: each by the files it is in (a file once
/// per occurrence).
#[derive(Debug, Default)]
struct Handled {
    /// Services selector (without `:userData:error:`) → files.
    services: BTreeMap<String, Vec<String>>,
    /// Files calling `setServicesProvider`.
    providers: Vec<String>,
    /// Files calling `.on_open_urls(`.
    url_handlers: Vec<String>,
    /// Text that may register a URL scheme on Windows.
    windows_registration: String,
}

fn cut_xml_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("<!--") {
        out.push_str(&rest[..i]);
        match rest[i..].find("-->") {
            Some(j) => rest = &rest[i + j + 3..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// The text of `<tag>…</tag>` at the start of `s` (after whitespace), and
/// what follows it.
fn element<'a>(s: &'a str, tag: &str) -> Option<(&'a str, &'a str)> {
    let s = s.trim_start();
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let body = s.strip_prefix(open.as_str())?;
    let end = body.find(close.as_str())?;
    Some((&body[..end], &body[end + close.len()..]))
}

/// The values following each `<key>{key}</key>`: one `<string>`, or every
/// `<string>` of an `<array>`.
fn values_of(plist: &str, key: &str) -> Vec<String> {
    let marker = format!("<key>{key}</key>");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = plist[from..].find(marker.as_str()) {
        let after = &plist[from + i + marker.len()..];
        if let Some((s, _)) = element(after, "string") {
            out.push(s.trim().to_string());
        } else if let Some((mut arr, _)) = element(after, "array") {
            while let Some((s, rest)) = element(arr, "string") {
                out.push(s.trim().to_string());
                arr = rest;
            }
        }
        from += i + marker.len();
    }
    out
}

fn declared(plist: &str) -> Declared {
    let plist = cut_xml_comments(plist);
    Declared {
        services: values_of(&plist, "NSMessage").into_iter().collect(),
        schemes: values_of(&plist, "CFBundleURLSchemes")
            .into_iter()
            .collect(),
        unchecked: UNCHECKED_KINDS
            .iter()
            .filter(|k| plist.contains(&format!("<key>{k}</key>")))
            .map(|k| k.to_string())
            .collect(),
    }
}

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// A line without its `//` comment (a `//` inside a string is cut too,
/// which only loses text after a URL, never a handler).
fn code_of(line: &str) -> &str {
    match line.find("//") {
        Some(i) if !line[..i].ends_with(':') => &line[..i],
        _ => line,
    }
}

/// Read one product source file (`path` under `crates/`) into `h`.
fn handled_in(path: &str, text: &str, h: &mut Handled) {
    const SERVICE_TAIL: &str = ":userData:error:";
    let powershell = path.ends_with(".ps1");
    for raw in text.lines() {
        let line = if powershell {
            raw.split('#').next().unwrap_or("")
        } else {
            code_of(raw)
        };
        let mut from = 0;
        while let Some(i) = line[from..].find("method(") {
            let at = from + i + "method(".len();
            let sel: String = line[at..].chars().take_while(|c| is_ident(*c)).collect();
            if !sel.is_empty() && line[at + sel.len()..].starts_with(SERVICE_TAIL) {
                h.services
                    .entry(sel.clone())
                    .or_default()
                    .push(path.to_string());
            }
            from = at;
        }
        if line.contains("setServicesProvider") {
            h.providers.push(path.to_string());
        }
        if line.contains(".on_open_urls(") {
            h.url_handlers.push(path.to_string());
        }
        if line.contains("Classes\\") {
            h.windows_registration.push_str(line);
            h.windows_registration.push('\n');
        }
    }
}

fn registered_on_windows(h: &Handled, scheme: &str) -> bool {
    // PowerShell writes `Classes\blygger`; a Rust string `Classes\\blygger`.
    let t = &h.windows_registration;
    t.contains(&format!("Classes\\{scheme}")) || t.contains(&format!("Classes\\\\{scheme}"))
}

/// One finding: a stable id (what the baseline lists) and what to do.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Finding {
    id: String,
    why: String,
}

fn finding(id: impl Into<String>, why: impl Into<String>) -> Finding {
    Finding {
        id: id.into(),
        why: why.into(),
    }
}

/// Everything wrong with `d` against `h`, given the required schemes.
fn scan(d: &Declared, h: &Handled, required: &[&str]) -> Vec<Finding> {
    let mut out = Vec::new();
    for sel in &d.services {
        match h.services.get(sel).map_or(0, Vec::len) {
            1 => {}
            0 => out.push(finding(
                format!("unhandled service {sel}"),
                format!(
                    "packaging/Info.plist.in declares the Services message `{sel}`, and no \
                     `#[unsafe(method({sel}:userData:error:))]` in blyg-app handles it: the \
                     Services menu item does nothing. Rename the method or the NSMessage so \
                     they agree."
                ),
            )),
            n => out.push(finding(
                format!("handled-twice service {sel}"),
                format!(
                    "`{sel}:userData:error:` is defined {n} times ({}); AppKit calls the one \
                     on the registered provider, so the others are dead. Keep one.",
                    h.services[sel].join(", ")
                ),
            )),
        }
    }
    for (sel, files) in &h.services {
        if !d.services.contains(sel) {
            out.push(finding(
                format!("undeclared service {sel}"),
                format!(
                    "{} defines the Services handler `{sel}:userData:error:`, and \
                     packaging/Info.plist.in has no `NSMessage` `{sel}`: nothing can reach it. \
                     Declare it under NSServices, or remove the handler.",
                    files.join(", ")
                ),
            ));
        }
    }
    if !d.services.is_empty() && h.providers.len() != 1 {
        out.push(finding(
            "services-provider",
            format!(
                "Services are declared, and `setServicesProvider` is called {} times \
                 ({}); AppKit sends the messages to one provider object, so it must be \
                 registered exactly once.",
                h.providers.len(),
                h.providers.join(", ")
            ),
        ));
    }

    let mut schemes: BTreeSet<&str> = d.schemes.iter().map(String::as_str).collect();
    for s in required {
        schemes.insert(s);
        if !d.schemes.contains(*s) {
            out.push(finding(
                format!("undeclared url-scheme {s}"),
                format!(
                    "Burrow's URL scheme is `{s}://` (the HIG plan's Decisions), and \
                     packaging/Info.plist.in has no `CFBundleURLTypes` entry whose \
                     `CFBundleURLSchemes` lists `{s}`: macOS won't route `{s}:` links to Burrow."
                ),
            ));
        }
    }
    if !schemes.is_empty() {
        match h.url_handlers.len() {
            1 => {}
            0 => {
                for s in &schemes {
                    out.push(finding(
                        format!("unhandled url-scheme {s}"),
                        format!(
                            "`{s}://` is a URL scheme Burrow declares or has settled on, and no \
                             `.on_open_urls(` call in blyg-app receives its URLs. Register one \
                             handler that hands each URL to `deeplink::parse` (O2)."
                        ),
                    ));
                }
            }
            n => out.push(finding(
                "handled-twice url-schemes",
                format!(
                    "`.on_open_urls(` is called {n} times ({}); GPUI keeps one callback, so \
                     all but the last are dead. Keep one.",
                    h.url_handlers.join(", ")
                ),
            )),
        }
        for s in &schemes {
            if !registered_on_windows(h, s) {
                out.push(finding(
                    format!("windows-unregistered url-scheme {s}"),
                    format!(
                        "`{s}://` isn't registered on Windows: no `Software\\Classes\\{s}` in \
                         scripts/package-windows.ps1 or blyg-app's sources, so a `{s}:` link \
                         there opens nothing. Windows passes the URL as argv to blygger.exe."
                    ),
                ));
            }
        }
    } else if !h.url_handlers.is_empty() {
        out.push(finding(
            "undeclared url-handler",
            format!(
                "{} call `.on_open_urls(`, and packaging/Info.plist.in declares no URL \
                 scheme: nothing can reach it. Declare the scheme (CFBundleURLTypes), or \
                 remove the handler.",
                h.url_handlers.join(", ")
            ),
        ));
    }
    for k in &d.unchecked {
        out.push(finding(
            format!("unchecked {k}"),
            format!(
                "packaging/Info.plist.in declares `{k}`, an entry point this oracle has no \
                 handler rule for. Teach tests/it/hig_entry_points.rs where its handler is \
                 (and its Windows counterpart), then check it like the others."
            ),
        ));
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

fn crates_dir() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

fn is_test_file(rel: &str) -> bool {
    rel.ends_with("_tests.rs") || rel.ends_with("/tests.rs") || rel.contains("/tests/")
}

/// Every product `.rs` file under `dir`, by its path under `crates/`, with
/// an inline `#[cfg(test)] mod … {` tail cut.
fn product_files(dir: &Path, out: &mut BTreeMap<String, String>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            product_files(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs") {
            let rel = p.strip_prefix(crates_dir()).unwrap();
            let rel = rel.to_string_lossy().replace('\\', "/");
            if !is_test_file(&rel) {
                let text = std::fs::read_to_string(&p).unwrap();
                out.insert(rel, cut_test_tail(&text));
            }
        }
    }
}

fn cut_test_tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = String::new();
    for (n, l) in lines.iter().enumerate() {
        if l.starts_with("#[cfg(test)]")
            && lines
                .get(n + 1)
                .is_some_and(|m| m.starts_with("mod ") && m.trim_end().ends_with('{'))
        {
            break;
        }
        out.push_str(l);
        out.push('\n');
    }
    out
}

fn handled_in_app() -> Handled {
    let mut files = BTreeMap::new();
    product_files(&crates_dir().join("blyg-app/src"), &mut files);
    let mut h = Handled::default();
    for (path, text) in &files {
        handled_in(path, text, &mut h);
    }
    handled_in("scripts/package-windows.ps1", WINDOWS_PACKAGING, &mut h);
    h
}

/// `<finding id> | <reason>` lines.
fn parse_baseline(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (id, reason) = line
            .split_once(" | ")
            .unwrap_or_else(|| panic!("{BASELINE_PATH} line {}: no ` | <reason>`", n + 1));
        assert!(
            !reason.trim().is_empty(),
            "{BASELINE_PATH} line {}: empty reason",
            n + 1
        );
        out.insert(id.trim().to_string(), reason.trim().to_string());
    }
    out
}

/// The findings not on the baseline, and the baseline lines with no
/// finding, as messages.
fn against_baseline(found: &[Finding], baseline: &BTreeMap<String, String>) -> Vec<String> {
    let ids: BTreeSet<&str> = found.iter().map(|f| f.id.as_str()).collect();
    let mut bad: Vec<String> = found
        .iter()
        .filter(|f| !baseline.contains_key(&f.id))
        .map(|f| format!("[{}] {}", f.id, f.why))
        .collect();
    for id in baseline.keys() {
        if !ids.contains(id.as_str()) {
            bad.push(format!(
                "{BASELINE_PATH} lists `{id}`, and it is no longer found: it was fixed. \
                 Delete the line (the baseline only shrinks)."
            ));
        }
    }
    bad
}

#[test]
fn every_entry_point_has_one_handler() {
    let found = scan(&declared(PLIST), &handled_in_app(), REQUIRED_SCHEMES);
    let bad = against_baseline(&found, &parse_baseline(BASELINE));
    assert!(
        bad.is_empty(),
        "tests/it/hig_entry_points.rs (HIG 04 O1) found {} problem(s):\n\n{}\n",
        bad.len(),
        bad.join("\n\n")
    );
}

/// The plist's NSServices entry and the provider as they are at 0.34.0
/// (`packaging/Info.plist.in`, `crates/blyg-app/src/capture_service.rs`,
/// cut to the parts read), with no scheme declared or handled.
const PLIST_0_34: &str = r#"
	<!-- Capture from anywhere: "Capture in Burrow" in the Services menu. -->
	<key>NSServices</key>
	<array>
		<dict>
			<key>NSMenuItem</key>
			<dict>
				<key>default</key>
				<string>Capture in @APP_NAME@</string>
			</dict>
			<key>NSMessage</key>
			<string>captureInBurrow</string>
			<key>NSPortName</key>
			<string>@APP_NAME@</string>
		</dict>
	</array>
"#;

const PROVIDER_0_34: &str = r#"
        impl Provider {
            /// The Info.plist's `NSMessage` (`captureInBurrow`).
            #[unsafe(method(captureInBurrow:userData:error:))]
            fn capture(&self, pboard: &AnyObject) {}
        }
    pub fn register(tx: async_channel::Sender<(String, Option<String>)>) {
            let _: () = msg_send![app, setServicesProvider: &*provider];
    }
"#;

fn handled(files: &[(&str, &str)]) -> Handled {
    let mut h = Handled::default();
    for (p, t) in files {
        handled_in(p, t, &mut h);
    }
    h
}

fn ids(found: &[Finding]) -> Vec<&str> {
    found.iter().map(|f| f.id.as_str()).collect()
}

/// The real instance: at 0.34.0 the `blygger://` scheme the Decisions
/// settled on is neither declared, handled nor registered on Windows,
/// while the Services entry holds.
#[test]
fn the_missing_blygger_scheme_is_caught() {
    let h = handled(&[("blyg-app/src/capture_service.rs", PROVIDER_0_34)]);
    let found = scan(&declared(PLIST_0_34), &h, REQUIRED_SCHEMES);
    assert_eq!(
        ids(&found),
        [
            "undeclared url-scheme blygger",
            "unhandled url-scheme blygger",
            "windows-unregistered url-scheme blygger",
        ],
        "{found:#?}"
    );
}

/// A rename on one side of the Services link: both ends are reported.
#[test]
fn a_renamed_service_message_is_caught_on_both_sides() {
    let plist = PLIST_0_34.replace("captureInBurrow", "captureInBurrowV2");
    let h = handled(&[("blyg-app/src/capture_service.rs", PROVIDER_0_34)]);
    let found = scan(&declared(&plist), &h, &[]);
    assert_eq!(
        ids(&found),
        [
            "undeclared service captureInBurrow",
            "unhandled service captureInBurrowV2",
        ],
        "{found:#?}"
    );
    // A provider never registered is dead too.
    let unregistered = PROVIDER_0_34.replace("setServicesProvider", "setServicesMenu");
    let h = handled(&[("blyg-app/src/capture_service.rs", &unregistered)]);
    assert_eq!(
        ids(&scan(&declared(PLIST_0_34), &h, &[])),
        ["services-provider"]
    );
}

/// The shape the URL-scheme work (04:T3, T3w) lands: declared, one
/// handler, registered on Windows.
#[test]
fn a_declared_handled_and_registered_scheme_passes() {
    let plist = format!(
        "{PLIST_0_34}\n<key>CFBundleURLTypes</key>\n<array><dict>\n\
         <key>CFBundleURLName</key><string>@BUNDLE_ID@</string>\n\
         <key>CFBundleURLSchemes</key>\n<array>\n<string>blygger</string>\n</array>\n\
         </dict></array>"
    );
    let d = declared(&plist);
    assert_eq!(d.schemes, BTreeSet::from(["blygger".to_string()]));
    let h = handled(&[
        ("blyg-app/src/capture_service.rs", PROVIDER_0_34),
        (
            "blyg-app/src/main.rs",
            "    cx.on_open_urls(|urls| deeplink::route_all(urls)); // one handler\n",
        ),
        (
            "scripts/package-windows.ps1",
            "New-Item -Path 'HKCU:\\Software\\Classes\\blygger' -Force\n",
        ),
    ]);
    assert_eq!(scan(&d, &h, REQUIRED_SCHEMES), vec![]);
    // A second handler, and a scheme in a comment, are not handlers.
    let h2 = handled(&[
        ("blyg-app/src/capture_service.rs", PROVIDER_0_34),
        ("blyg-app/src/main.rs", "    cx.on_open_urls(|u| a(u));\n"),
        ("blyg-app/src/other.rs", "    cx.on_open_urls(|u| b(u));\n"),
        (
            "scripts/package-windows.ps1",
            "# Software\\Classes\\blygger comes later\n",
        ),
    ]);
    assert_eq!(
        ids(&scan(&d, &h2, REQUIRED_SCHEMES)),
        [
            "handled-twice url-schemes",
            "windows-unregistered url-scheme blygger"
        ]
    );
}

#[test]
fn a_handler_with_nothing_declared_and_an_unchecked_kind_are_caught() {
    let plist = format!("{PLIST_0_34}<key>NSUserActivityTypes</key><array/>");
    let h = handled(&[
        ("blyg-app/src/capture_service.rs", PROVIDER_0_34),
        ("blyg-app/src/main.rs", "    cx.on_open_urls(|u| a(u));\n"),
    ]);
    assert_eq!(
        ids(&scan(&declared(&plist), &h, &[])),
        ["unchecked NSUserActivityTypes", "undeclared url-handler"]
    );
}

#[test]
fn a_fixed_finding_left_on_the_baseline_is_reported() {
    let baseline =
        parse_baseline("# comment\nundeclared url-scheme blygger | not yet\ngone | fixed since\n");
    let found = vec![finding("undeclared url-scheme blygger", "")];
    let bad = against_baseline(&found, &baseline);
    assert_eq!(bad.len(), 1, "{bad:#?}");
    assert!(bad[0].contains("`gone`"), "{}", bad[0]);
}
