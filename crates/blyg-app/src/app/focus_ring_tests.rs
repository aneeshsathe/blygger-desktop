//! The keyboard focus ring (HIG 01:A9, R9; `a11y::focus_ring`): the
//! accent, at least 3:1 against the ground it is drawn on in every
//! built-in theme (WCAG 2.2's non-text contrast for a focus indicator),
//! else the ground's own ink.

use crate::theme::{builtins, contrast};

/// A focus indicator against its ground (WCAG 2.2, 1.4.11 and 2.4.13).
const RING: f32 = 3.0;

#[test]
fn the_ring_reads_on_every_ground_of_every_builtin_theme() {
    let t = builtins();
    let mut bad = Vec::new();
    for id in t.registry.ids() {
        let base = t.get(&id).palette;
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
