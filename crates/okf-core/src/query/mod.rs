//! Read bundle content, evaluate context queries, and compare retained evidence.
pub mod artifact;
pub mod browse;
pub mod computation;
pub mod diff;
pub mod resolve;
pub mod search;
pub mod show;
pub mod stats;

pub mod selector;

pub(crate) mod context_eval;
mod context_predicate;
pub mod definition;
pub mod engine;
/// Versioned evidence codecs and baseline comparison.
pub mod evidence;
pub mod metadata;
/// Exact heading paths and fragment selection.
pub mod section;
