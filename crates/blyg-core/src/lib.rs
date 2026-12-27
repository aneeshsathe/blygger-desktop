//! blyg-core: everything that isn't pixels. API client, local SQLite store,
//! outbox + sync worker, and the `Backend` trait the UI talks to.

#![forbid(unsafe_code)]

pub mod access_ai; // --- access-ai ---
pub mod agentic; // --- agentic feed --- (studio 0.69, contract 6.2.0)
pub mod agentic_write; // --- agentic writer --- Burrow's own AI writes the edition
pub mod api;
pub mod backend;
pub mod background; // --- background --- (studio 0.61, contract 5.10.0)
pub mod browse; // --- browse ---
pub mod catchup; // --- catch up ---
pub mod change_size; // --- background --- isNearSame (studio 0.68)
pub mod changelog; // --- changelog display --- (studio 0.58, contract 5.8.0)
pub mod config;
pub mod contacts; // --- contacts --- (studio 0.56)
pub mod custom_theme; // --- custom theme --- the studio's theme editor: check, share, pair (studio 0.83)
pub mod dictionary; // --- dictionary --- (studio 0.69, contract 6.2.0)
pub mod discover; // --- discover --- (studio 0.60, desktop only)
pub mod editorial; // --- editorial queue --- (studio 0.79, contract 7.6.0)
pub mod floor;
#[cfg(test)]
mod grant_times_tests;
pub mod generate; // --- studio 0.71 --- generate on the blyg, its checkpoint (contract 6.3.0)
pub mod grammar;
pub mod helpers; // --- helpers --- catch-up summary (studio 0.69)
pub mod hopper_order;
pub mod ids; // SubId, RemoteId: a reading post's two ids, typed apart
pub mod impyrt; // --- impyrt sources --- generated text names its sources (studio 0.83)
pub mod in_response_to; // --- in response to --- a stub's target in Reading (studio 0.79)
pub mod lineage; // --- lineage counts ---
pub mod links; // --- writing additions --- Link from Clipboard (studio 0.83 links.ts)
pub mod live;
pub mod loose; // --- loose ends ---
pub mod mark_read; // --- studio 0.71 --- readerMarkRead (contract 6.3.0)
pub mod maths_text; // a formula as the text a reader would say (ux 0.28/0.29)
pub mod model;
pub mod nearby; // --- nearby ---
pub mod notify; // --- notifications --- what to tell the system (HIG 04:T5)
pub mod opml; // --- OPML import/export ---
pub mod order; // the one list order (reading rows, your posts)
pub mod origin; // --- unicode --- §12.2 origin spelling (decision #103)
pub mod outbound; // --- contacts --- sent mentions, groups, sources
pub mod own; // your published posts as reading rows
pub mod pace; // the pace-layered Feed (studio 0.68)
pub mod pick;
pub mod profile; // --- profiles ---
pub mod quote_refresh; // --- quote refresh --- the daemon, its runs and settings (studio 0.79)
pub mod row_change; // --- precise changes --- a changed row, with what it was
pub mod scratch_media;
pub mod setup_walk; // --- parity WP11 --- the studio's setup and what's-new walk
#[cfg(test)]
mod setup_walk_tests;
pub mod shelf; // --- shelf sync --- (studio 0.61, `GET/PUT /api/shelf`)
pub mod site; // --- site ---
pub mod state;
pub mod store;
pub mod sync;
pub mod syndication; // --- syndication --- (decision #98)
/// Synthetic data at scale, for performance tests and benchmarks.
#[doc(hidden)]
pub mod synth;
pub mod text; // --- unicode --- §5 text rules (decision #103)
pub mod tk;
pub mod tk_order; // --- tk position --- a generated scope's disclosure kept by position
pub mod trails; // --- trails ---
pub mod trash; // --- trash --- the unsubscribe trash (studio 0.78, contract 7.5.0)
#[cfg(test)]
mod trash_tests;
pub mod upkeep; // --- upkeep --- stale quotes, signals
mod util;
pub mod video_clips; // --- video clips --- (studio 0.81-0.82, contracts 7.8.0-7.9.0)
pub mod wait; // the one sleep (crates' clippy.toml)

pub use backend::{
    Backend, CoreError, MediaRef, Promote, Promoted, PublicItem, PublishOutcome, Result,
    STALE_MESSAGE, promotion_kind, stale,
};
pub use config::{Config, ConfigStore};
pub use live::LiveBackend;
pub use model::*;
pub use pick::{PickQuery, PickSort, PickSource, Pickable};
pub use profile::{BlogrollEntry, Profile, ProfileKind, ProfilePost, Relation}; // --- profiles ---
pub use row_change::{ItemChange, RowChange}; // --- precise changes ---
pub use sync::{SyncCadence, SyncOptions};
pub use trails::{Trail, TrailStop}; // --- trails ---
