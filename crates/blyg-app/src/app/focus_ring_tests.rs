//! The keyboard focus ring (HIG 01:A9, R9; `a11y::focus_ring`): the
//! accent, at least 3:1 against the ground it is drawn on in every
//! built-in theme (WCAG 2.2's non-text contrast for a focus indicator),
//! else the ground's own ink.

use crate::theme::{builtins, contrast};

/// A focus indicator against its ground (WCAG 2.2, 1.4.11 and 2.4.13): an
/// edge, at the minimum Increase Contrast holds edges to.
use crate::hig_visual_tests::contrast_tests::IC_EDGE as RING;

/// Every built-in theme, plain and under Increase Contrast.
fn themes() -> Vec<(String, crate::theme::Theme)> {
    let t = builtins();
    let mut out = Vec::new();
    for id in t.registry.ids() {
        let plain = (*t.get(&id)).clone();
        out.push((format!("{id}, increased"), plain.increased()));
        out.push((id.to_string(), plain));
    }
    out
}

#[test]
fn the_ring_reads_on_every_ground_of_every_builtin_theme() {
    let mut bad = Vec::new();
    for (id, th) in themes() {
        let base = th.palette;
        for (ground, p) in [
            ("page", base),
            ("sidebar", base.on_side()),
            ("reading page", base.on_page()),
        ] {
            let ring = crate::a11y::ring_colour(&p);
            let c = contrast(ring, p.bg);
            if c < RING {
                bad.push(format!("{id} | {ground}: {c:.2}"));
            }
            // The accent wherever it reads.
            if contrast(p.accent, p.bg) >= RING {
                assert_eq!(
                    ring, p.accent,
                    "{id} | {ground}: the accent reads, so it's the ring"
                );
            }
        }
    }
    assert!(bad.is_empty(), "rings under {RING}:1: {bad:#?}");
}

/// The Posts list and the sources pane draw their ring over the sidebar's
/// ornament (`ornament::sidebar_ground`), not only its plain ground: the
/// ring reads at 3:1 on each of the ornament's colours too, laid over the
/// sidebar at the ornament's opacity. (A painted pattern can mix its
/// colours further; each colour alone is what is measured.)
#[test]
fn the_ring_reads_on_the_sidebars_ornament() {
    use blyg_core::config::theme::Slot;
    let mut bad = Vec::new();
    for (id, th) in themes() {
        let side = th.palette.on_side();
        let ring = crate::a11y::sidebar_ring(&th);
        let r = contrast(ring, side.bg);
        if r < RING {
            bad.push(format!("{id} | sidebar: {r:.2}"));
        }
        for slot in [Slot::SidebarGround, Slot::SidebarTop] {
            let o = th.slot(slot);
            let alpha = o.opacity.unwrap_or(1.0);
            for c in &o.colors {
                let g = crate::theme::mix(side.bg, crate::theme::hsla(*c), alpha);
                let r = contrast(ring, g);
                if r < RING {
                    bad.push(format!("{id} | {slot:?} {c:?}: {r:.2}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "rings under {RING}:1: {bad:#?}");
}
