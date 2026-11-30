//! Query parsing and hybrid retrieval.

mod engine;
mod filters;
mod fusion;
mod parse;
mod similar;

pub use engine::{Hit, MatchKinds, SearchEngine};
pub use fusion::rrf;
pub use parse::{parse, MatchLevel, SearchMode, SearchPlan};
pub use similar::similar;
