//! The categories domain (`core/categories.md`, CAT): its entity, values and rules.

mod tree;
mod values;

pub use tree::{Category, CategoryNode, CategoryTree, Outcome, Place, Unrestorable};
pub use values::{CategoryId, Fact, Kind};
