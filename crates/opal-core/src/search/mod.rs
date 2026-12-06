//! Query parsing and hybrid retrieval.

mod engine;
mod filters;
mod fusion;
mod parse;
mod similar;
mod understand;

pub use engine::{filter_only, Hit, MatchKinds, SearchEngine};
pub use filters::kind_counts;
pub use fusion::rrf;
pub use parse::{parse, parse_at, parse_knowing, parse_people, MatchLevel, SearchMode, SearchPlan};
pub use understand::{Kind, PlaceFilter, Understood};
pub use similar::similar;
