//! 03:M-G, the palette half: what [`Palette::unemphasized`] changes in
//! every built-in theme (HIG *color*, *windows*: an inactive window is
//! subdued, its selection unemphasized). That its text still reads is the
//! contrast oracle's job (`contrast_tests.rs` measures each theme's
//! inactive palette beside its own); the window half, that deactivating
//! the main window swaps the palette in and reactivating swaps it out, is
//! `app/inactive_window_tests.rs`.

use crate::theme::{Palette, builtins, contrast};

/// Every built-in theme's palette, by id.
fn every_builtin() -> Vec<(String, Palette)> {
    let t = builtins();
    t.registry
        .ids()
        .into_iter()
        .map(|id| {
            let p = t.get(&id).palette;
            (id, p)
        })
        .collect()
}

/// The selected row goes quiet: greyer than the theme's own, drawn toward
/// the page (or the sidebar, for a row in the sidebar's own shade), and
/// still standing apart from the sidebar it sits on.
#[test]
fn the_selection_is_unemphasized_in_every_builtin() {
    let mut bad = Vec::new();
    for (id, p) in every_builtin() {
        let u = p.unemphasized();
        if u.sel == p.sel {
            bad.push(format!("{id}: sel unchanged"));
        }
        if p.sel.s > 0.02 && u.sel.s > p.sel.s * 0.5 + 0.01 {
            bad.push(format!(
                "{id}: sel saturation {:.2} → {:.2}",
                p.sel.s, u.sel.s
            ));
        }
        // Toward the page, or the sidebar for a row in the sidebar's shade.
        let toward = if contrast(p.sel, p.bg) <= contrast(p.sel, p.side) {
            p.bg
        } else {
            p.side
        };
        let (was, now) = (contrast(p.sel, toward), contrast(u.sel, toward));
        if now > was + 0.05 {
            bad.push(format!(
                "{id}: sel moved away from its ground ({was:.2} → {now:.2})"
            ));
        }
        let (was, now) = (contrast(p.sel, p.side), contrast(u.sel, p.side));
        if now + 0.01 < was.min(1.08) {
            bad.push(format!(
                "{id}: sel no longer stands apart from the sidebar ({now:.2})"
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The accent marks lose most of their colour, the page's and the
/// sidebar's.
#[test]
fn the_accents_are_desaturated_in_every_builtin() {
    let mut bad = Vec::new();
    for (id, p) in every_builtin() {
        let u = p.unemphasized();
        for (what, was, now) in [
            ("accent", p.accent, u.accent),
            ("side accent", p.side_accent, u.side_accent),
        ] {
            if was.s > 0.1 && now.s > was.s * 0.5 {
                bad.push(format!(
                    "{id}: {what} saturation {:.2} → {:.2}",
                    was.s, now.s
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The title-bar ink is muted: less contrast on the bar wherever the
/// theme's own ink has room above the text floor, and never more. Paper's
/// (5.13:1) has none: its title ink is already its muted grey, and any
/// lighter would no longer read on the active view tab's ground, which the
/// oracle holds at 1.1:1 from the bar.
#[test]
fn the_title_bar_ink_is_muted_in_every_builtin() {
    let mut bad = Vec::new();
    for (id, p) in every_builtin() {
        let u = p.unemphasized();
        let (was, now) = (contrast(p.bar_ink, p.bar), contrast(u.bar_ink, p.bar));
        let room = was > 5.5;
        if (room && now >= was - 0.01) || now > was + 0.01 {
            bad.push(format!("{id}: title-bar ink {was:.2} → {now:.2}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The quiet palette changes nothing else: the page, its ink, the bars'
/// grounds and the status colours are the theme's own.
#[test]
fn the_rest_of_the_palette_is_the_themes_own() {
    for (id, p) in every_builtin() {
        let u = p.unemphasized();
        let restored = Palette {
            sel: p.sel,
            sel_ink: p.sel_ink,
            sel_muted: p.sel_muted,
            text_selection: p.text_selection,
            accent: p.accent,
            side_accent: p.side_accent,
            bar_ink: p.bar_ink,
            ..u
        };
        assert_eq!(restored, p, "{id}");
    }
}
