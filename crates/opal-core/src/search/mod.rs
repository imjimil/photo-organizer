//! Query parsing and hybrid retrieval.

mod engine;
mod filters;
mod fusion;
pub mod mood;
mod parse;
mod score;
mod similar;
mod understand;

pub use engine::{filter_only, Baseline, Hit, MatchKinds, SearchEngine};
pub use filters::kind_counts;
pub use fusion::rrf;
pub use parse::{parse, parse_at, parse_knowing, parse_people, MatchLevel, SearchMode, SearchPlan};
pub use understand::{Kind, PlaceFilter, Understood};
pub use similar::similar;
