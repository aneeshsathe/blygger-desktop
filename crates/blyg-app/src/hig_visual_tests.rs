//! HIG visual-design oracles (`docs/hig-plan/03-visual-layout.md` §4): laws
//! about what Burrow draws, each checked against every built-in theme or a
//! list of scenes.
//!
//! - `contrast_tests`: the listed text/ground pairs read, text isn't dimmed
//!   at the call site, and status colours reach text only through their
//!   helpers (O1; `text_dimming_tests`, `status_text_tests`).
//! - `accent_tests`: the system's accent (03:M-H), or one set in the config,
//!   reads in every theme and every look, whatever the colour.
//! - `hit_targets_tests`: every measured click target is at least 20×20 pt
//!   (O3); `hit_walk_tests` holds the `a11y::` controls the demo scenes and
//!   a list of other states draw to it, and lists those it doesn't measure.
//! - `translucency_tests`: floating chrome's grounds go through the Reduce
//!   Transparency helpers; washes over opaque grounds are a reviewed list (O6).
//! - `concentric_tests`: a listed nested corner is no rounder than its parent
//!   allows (O4).
//! - `chrome_scale_tests`: the title row at every size of text and width of
//!   window, and what hangs under the bars (01:A17).
//! - `pane_scale_tests`: what the panes draw beside their controls grows
//!   with the text, and stays with it (HIG `01:A17`).
//! - `text_scale_tests`: the interface holds together at 150% and 200% text
//!   (01:A17).
//! - `selection_tests`: a selection is never fainter under Increase Contrast
//!   than without it, and has a cue at 3:1 there (O1).
//! - `surface_tests`: every text field takes the theme's colours, and the
//!   capture panel's edge clears its window's corners.
//! - `ornament_tests`: the sidebar's text reads on every ornament it
//!   crosses, which is at full strength below the last row (O1).
//! - `inactive_tests`: an inactive window's palette (03:M-G) is quieter
//!   where it should be and the theme's own elsewhere; `contrast_tests`
//!   holds its text.
//!
//! Each oracle landed while the app still broke its law, so each compares
//! what it finds with a reviewed baseline in `crates/blyg-app/fixtures/`
//! (`hig_ratchet_tests`, with a `Measure::Score` per oracle). The baseline
//! only shrinks: a violation not on it fails; a figure worse than its line
//! fails, with no way out but fixing the code; a better figure, or a line
//! that now passes, fails until the line is updated or deleted. Each oracle
//! also has a self-test that holds a real instance it caught.

mod accent_tests;
mod chrome_scale_tests;
mod concentric_tests;
pub(crate) mod contrast_tests;
mod hit_targets_tests;
pub(crate) mod hit_walk_tests;
mod inactive_tests;
mod ornament_tests;
mod pane_scale_tests;
pub(crate) mod selection_tests;
mod status_text_tests;
mod surface_tests;
mod text_dimming_tests;
pub(crate) mod text_scale_tests;
mod theme_sites_tests;
mod tour_scale_tests;
mod translucency_tests;
