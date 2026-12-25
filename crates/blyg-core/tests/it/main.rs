//! The crate's integration tests in one binary (one link instead of one
//! per file): one module per suite.

#![expect(
    clippy::disallowed_types,
    reason = "tests run git, cargo, scripts and the e2e studio"
)]

#[path = "../common/mod.rs"]
mod common;

mod agentic;
mod agentic_driver; // --- agentic driver ---
mod agentic_write; // --- agentic writer ---
mod app_icon;
mod auth;
mod capability_gates;
mod chain_scan;
mod changelog_stitch;
mod clip_links; // Link from Clipboard (studio 0.83 links.ts)
mod config;
mod config_docs;
mod contacts;
mod contract_coverage;
mod crate_graph;
mod dictionary;
mod doc_paths;
mod e2e;
mod generated_titles;
mod helpers;
mod hig_ai_disclosure;
mod hig_entry_points;
mod hig_notifications;
mod install_command;
mod lint_exceptions;
mod list_prune_scan;
mod newer_contract;
mod no_git;
mod personal_data;
mod private_items;
mod private_scope;
mod profiles;
mod publish;
mod read_sync;
mod reader_order;
mod reading;
mod reading_cadence; // --- reading cadence ---
mod row_changes; // --- precise changes --- events that carry the changed row
mod save_if_base;
mod scratch;
mod shell_scripts;
mod studio071;
mod studio080; // studio 0.79-0.80: quote refresh, the editorial queue, in response to
mod studio083; // studio 0.81-0.83: generated text names its sources, video clips
mod sync;
mod syndication_contract;
mod system_accent; // HIG 03:M-H
mod test_first_script;
mod theme_pairs; // HIG 03:M-F
mod timing_scan;
mod typing;
mod versions;
mod wording_scan;

mod version_gates;
