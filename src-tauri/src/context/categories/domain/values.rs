//! The categories domain's values: the identity, the kind and the facts its rules record.

use serde::{Deserialize, Serialize};
use specta::Type;

/// A category's identity.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(transparent)]
#[specta(transparent)]
pub struct CategoryId(pub String);

impl CategoryId {
    /// A new identity, never used before.
    pub fn new() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }
}

impl Default for CategoryId {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a category files income or expenses (CAT-020).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case", rename = "CategoryKind")]
pub enum Kind {
    Income,
    Expense,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Income => "income",
            Kind::Expense => "expense",
        }
    }

    pub fn parse(text: &str) -> Option<Kind> {
        match text {
            "income" => Some(Kind::Income),
            "expense" => Some(Kind::Expense),
            _ => None,
        }
    }
}

/// A fact a rule records. It is not stored: it names the change (the contract's Events).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
#[serde(rename = "CategoryFact")]
pub enum Fact {
    CategoryCreated,
    CategoryRenamed,
    CategoriesReordered,
    CategoryMoved,
    CategoryDeleted,
    /// IMP-016: recorded by each domain, which then holds nothing the owner made.
    BudgeoEmptied,
}
