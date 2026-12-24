//! The crate's integration tests in one binary (one link instead of one
//! per file): one module per suite.

#[path = "../common/mod.rs"]
mod common;

mod engine_parity;
mod impyrt_names;
mod list_start;
mod math_shape;
mod mentions;
mod one_tk_parser;
mod parity;
mod preview;
mod resync_0_75;
mod resync_0_78;
mod resync_0_80;
mod resync_0_83;
mod spec102;
mod text_content;
