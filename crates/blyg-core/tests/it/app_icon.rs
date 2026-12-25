//! The app icon is a layered Icon Composer document (`packaging/Burrow.icon`),
//! compiled by `actool`, with a clean fallback where actool can't compile it
//! (HIG plan 03:L-D, requirement G6).
//!
//! The mistake it replaces: `packaging/icon.svg` was the only artwork, a
//! pre-masked 824 px rounded tile (`rx="185"`) with a hairline stroke, shipped
//! as a flat `.icns`. The HIG asks for square, unmasked layers (pre-masking
//! spoils the system's highlights and edges), and macOS 26+ shows a pre-masked
//! icon inside a grey squircle.
//!
//! What's held here:
//! - the `.icon` document: every layer it names exists, each layer is a square
//!   1024 canvas, the background fills the whole square with no corner radius
//!   and no stroke, and it has dark and tinted appearances;
//! - the legacy tile (`packaging/icon.svg`, which older macOS's `.icns`, the
//!   bare binary's Dock icon and the web app use) is drawn from those layers;
//! - `scripts/bundle.sh` takes the icon from `scripts/app-icon.sh`, which has an
//!   actool path and a fallback path; on macOS both are run for real (the actool
//!   one only where Xcode 26 or later is installed, said clearly otherwise).

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn icon_dir() -> PathBuf {
    root().join("packaging/Burrow.icon")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn icon_json() -> serde_json::Value {
    let path = icon_dir().join("icon.json");
    serde_json::from_str(&read(&path)).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Every layer of the document, with the name of the group it sits in.
fn layers(doc: &serde_json::Value) -> Vec<(String, serde_json::Value)> {
    let mut out = Vec::new();
    for g in doc["groups"].as_array().expect("icon.json has groups") {
        let group = g["name"].as_str().unwrap_or("").to_string();
        for l in g["layers"].as_array().expect("a group has layers") {
            out.push((group.clone(), l.clone()));
        }
    }
    out
}

fn layer_svg(layer: &serde_json::Value) -> (String, String) {
    let name = layer["image-name"]
        .as_str()
        .expect("a layer names its image")
        .to_string();
    let path = icon_dir().join("Assets").join(&name);
    assert!(
        path.is_file(),
        "the layer image {name} is missing from Assets/"
    );
    (name, read(&path))
}

/// The value of `attr="…"` in the first tag of `svg` named `tag`.
fn attr(svg: &str, tag: &str, attr: &str) -> Option<String> {
    let start = svg.find(&format!("<{tag}"))?;
    let end = start + svg[start..].find('>')?;
    let open = &svg[start..end];
    let key = format!(" {attr}=\"");
    let at = open.find(&key)? + key.len();
    Some(open[at..at + open[at..].find('"')?].to_string())
}

/// The shapes an SVG draws: what sits between its `<svg …>` and `</svg>`,
/// comments dropped, one trimmed line each.
fn shapes(svg: &str) -> Vec<String> {
    let body_start = svg
        .find("<svg")
        .and_then(|s| svg[s..].find('>').map(|e| s + e + 1));
    let body_end = svg.rfind("</svg>");
    let (Some(a), Some(b)) = (body_start, body_end) else {
        return Vec::new();
    };
    let mut body = svg[a..b].to_string();
    while let Some(c) = body.find("<!--") {
        let end = body[c..].find("-->").map_or(body.len(), |e| c + e + 3);
        body.replace_range(c..end, "");
    }
    body.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect()
}

fn has_appearance(v: &serde_json::Value, appearance: &str) -> bool {
    v["fill-specializations"]
        .as_array()
        .is_some_and(|s| s.iter().any(|e| e["appearance"] == appearance))
}

#[test]
fn the_icon_is_layered_square_and_unmasked() {
    let doc = icon_json();
    let layers = layers(&doc);
    assert!(
        layers.len() >= 2,
        "a background layer and at least one mark layer"
    );
    for (_, layer) in &layers {
        let (name, svg) = layer_svg(layer);
        for a in ["width", "height"] {
            assert_eq!(
                attr(&svg, "svg", a).as_deref(),
                Some("1024"),
                "{name}: Icon Composer layers are drawn on a square 1024 canvas"
            );
        }
        assert_eq!(
            attr(&svg, "svg", "viewBox").as_deref(),
            Some("0 0 1024 1024"),
            "{name}: square viewBox"
        );
    }

    // The background is the group drawn last (Icon Composer lists the top
    // group first), and its one layer fills the square: no mask, no edge.
    let (group, background) = layers.last().expect("layers");
    assert_eq!(group, "Background", "the bottom group is the background");
    let (name, svg) = layer_svg(background);
    assert!(
        !svg.contains(" rx=") && !svg.contains(" ry="),
        "{name} is pre-masked: the system draws the icon's corners, so the background has none"
    );
    assert!(
        !svg.contains("stroke"),
        "{name} has a stroke: the system draws the icon's edge"
    );
    let x = attr(&svg, "rect", "x").unwrap_or_else(|| "0".into());
    let y = attr(&svg, "rect", "y").unwrap_or_else(|| "0".into());
    assert_eq!(
        (x.as_str(), y.as_str()),
        ("0", "0"),
        "{name} starts at the corner"
    );
    assert_eq!(
        (attr(&svg, "rect", "width"), attr(&svg, "rect", "height")),
        (Some("1024".into()), Some("1024".into())),
        "{name} is a full-bleed square"
    );

    // Dark and tinted: the background and the mark each say what they become.
    for appearance in ["dark", "tinted"] {
        assert!(
            has_appearance(background, appearance),
            "the background has no {appearance} appearance"
        );
        assert!(
            layers[..layers.len() - 1]
                .iter()
                .any(|(_, l)| has_appearance(l, appearance)),
            "the mark has no {appearance} appearance"
        );
    }
}

#[test]
fn the_legacy_tile_is_drawn_from_the_layers() {
    let tile = read(&root().join("packaging/icon.svg"));
    for (group, layer) in layers(&icon_json()) {
        if group == "Background" {
            continue;
        }
        let (name, svg) = layer_svg(&layer);
        for shape in shapes(&svg) {
            assert!(
                tile.contains(&shape),
                "packaging/icon.svg lacks {name}'s `{shape}`: run scripts/make-icon.sh"
            );
        }
    }
    let (_, bg) = layer_svg(&layers(&icon_json()).last().expect("layers").1);
    let fill = attr(&bg, "rect", "fill").expect("the background has a fill");
    assert!(
        tile.contains(&format!("fill=\"{fill}\"")),
        "packaging/icon.svg's tile isn't the background's {fill}: run scripts/make-icon.sh"
    );
}

#[test]
fn bundle_sh_has_an_actool_path_and_a_fallback() {
    let bundle = read(&root().join("scripts/bundle.sh"));
    assert!(
        bundle
            .lines()
            .any(|l| !l.trim_start().starts_with('#') && l.contains("scripts/app-icon.sh")),
        "scripts/bundle.sh doesn't take the icon from scripts/app-icon.sh"
    );
    let script = read(&root().join("scripts/app-icon.sh"));
    for needle in [
        "actool",
        "packaging/Burrow.icon",
        "--app-icon",
        "Assets.car",
        "CFBundleIconName",
    ] {
        assert!(script.contains(needle), "the actool path lacks {needle}");
    }
    assert!(
        script.contains("packaging/Burrow.icns"),
        "the fallback path doesn't copy packaging/Burrow.icns"
    );
    let plist = read(&root().join("packaging/Info.plist.in"));
    assert!(
        plist.contains("<key>CFBundleIconFile</key>"),
        "Info.plist.in lost CFBundleIconFile, which the fallback needs"
    );
}

/// Runs `scripts/app-icon.sh` into a scratch bundle and returns it, with
/// what the script printed.
#[cfg(target_os = "macos")]
fn run_app_icon(actool: Option<&str>) -> (tempfile::TempDir, String) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let app = tmp.path().join("Burrow.app");
    std::fs::create_dir_all(app.join("Contents/Resources")).expect("mkdir");
    std::fs::write(
        app.join("Contents/Info.plist"),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>CFBundleIconFile</key><string>Burrow</string></dict></plist>\n",
    )
    .expect("write plist");
    let mut cmd = std::process::Command::new("bash");
    cmd.arg(root().join("scripts/app-icon.sh")).arg(&app);
    if let Some(a) = actool {
        cmd.env("ACTOOL", a);
    }
    let out = cmd.output().expect("run bash");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "scripts/app-icon.sh failed:\n{said}");
    (tmp, said)
}

#[cfg(target_os = "macos")]
fn plist_has_icon_name(app: &Path) -> bool {
    read(&app.join("Contents/Info.plist")).contains("CFBundleIconName")
}

#[cfg(target_os = "macos")]
#[test]
fn without_actool_the_bundle_gets_the_icns() {
    let (tmp, said) = run_app_icon(Some("none"));
    let app = tmp.path().join("Burrow.app");
    let res = app.join("Contents/Resources");
    assert!(res.join("Burrow.icns").is_file(), "{said}");
    assert!(!res.join("Assets.car").exists(), "{said}");
    assert!(
        !plist_has_icon_name(&app),
        "the fallback names an asset-catalog icon it didn't ship"
    );
    assert!(
        said.contains("fallback"),
        "it doesn't say it fell back:\n{said}"
    );
}

/// actool's major version, when it runs; `.icon` documents need 26 or later.
#[cfg(target_os = "macos")]
fn actool_major() -> Option<u32> {
    let out = std::process::Command::new("xcrun")
        .args(["actool", "--version"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let key = "<key>short-bundle-version</key>";
    let at = text.find(key)? + key.len();
    let v = text[at..].split("<string>").nth(1)?.split('<').next()?;
    v.split('.').next()?.trim().parse().ok()
}

#[cfg(target_os = "macos")]
#[test]
fn actool_compiles_the_icon() {
    match actool_major() {
        Some(major) if major >= 26 => {}
        found => {
            eprintln!(
                "SKIPPED actool_compiles_the_icon: needs Xcode 26 or later's actool, found {found:?}"
            );
            return;
        }
    }
    let (tmp, said) = run_app_icon(None);
    let app = tmp.path().join("Burrow.app");
    let res = app.join("Contents/Resources");
    assert!(res.join("Assets.car").is_file(), "no Assets.car:\n{said}");
    assert!(
        res.join("Burrow.icns").is_file(),
        "no .icns fallback:\n{said}"
    );
    assert!(plist_has_icon_name(&app), "no CFBundleIconName:\n{said}");
    let info = std::process::Command::new("xcrun")
        .args(["assetutil", "--info"])
        .arg(res.join("Assets.car"))
        .output()
        .expect("assetutil");
    let info = String::from_utf8_lossy(&info.stdout);
    for appearance in [
        "NSAppearanceNameAqua",
        "NSAppearanceNameDarkAqua",
        "ISAppearanceTintable",
    ] {
        assert!(
            info.contains(appearance),
            "Assets.car has no {appearance} icon stack"
        );
    }
}
