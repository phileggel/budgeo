//! The categories domain (`core/categories.md`, CAT): its entity, values and rules.

mod tree;
mod values;

pub use tree::{
    Category, CategoryNode, CategoryTree, DEEPEST, NAME_MAX, Outcome, Place, Unrestorable,
    name_key_of,
};
pub use values::{CategoryId, Fact, Kind};
