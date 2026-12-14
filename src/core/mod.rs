//! The pure-Rust core: logic that doesn't touch JavaScript values, so native tests cover it.
//!
//! The bindings convert their JavaScript arguments with [`crate::convert`], call into this layer,
//! and convert the results back.

pub mod account_id;
pub mod codec;
pub mod decrypt;
pub mod parse;
pub mod proof_context;
pub mod state_format;
