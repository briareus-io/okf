//! Core library for reading, querying, validating, and updating OKF bundles.
//!
//! Callers supply inputs and receive typed results. The CLI handles argument parsing,
//! output, and process exit codes. The [`ports`] module provides filesystem, Git,
//! clock, and network interfaces for operations that accept injected dependencies.
#![allow(dead_code, unused)]

pub mod bundle;
pub mod check;
pub mod error;
pub mod fingerprint;
pub mod graph;
pub mod model;
pub mod mutate;
pub mod ontology;
pub mod operation;
pub mod output;
pub mod parse;
pub mod ports;
pub mod query;
pub mod render;
pub mod transfer;
