//! Links a writer puts in a post. Pure: no UI, no network, so the desktop
//! and the web app share them.
//!
//! - [`clip`]: Link from Clipboard's rules (blygger-studio 0.83
//!   `src/ui/links.ts`): a lone http(s) URL, its trackers stripped, as
//!   `[selection](url)` or `<url>`.

pub mod clip;
