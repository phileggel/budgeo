//! The payees domain's values: the identities and the facts its rules record.

use serde::{Deserialize, Serialize};
use specta::Type;

/// A payee's identity.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(transparent)]
#[specta(transparent)]
pub struct PayeeId(pub String);

impl PayeeId {
    /// A new identity, never used before.
    pub fn new() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }
}

impl Default for PayeeId {
    fn default() -> Self {
        Self::new()
    }
}

/// A payee's default category (PAY-020): the identity of a category, which another context
/// (categories) owns. The payees domain holds it as it is given and never reads the category;
/// whether it exists is checked by the use case `payee_categories`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(transparent)]
#[specta(transparent)]
pub struct DefaultCategoryId(pub String);

/// A fact a rule records. It is not stored: it names the change (the contract's Events).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
#[serde(rename = "PayeeFact")]
pub enum Fact {
    PayeeCreated,
    PayeeRenamed,
    PayeeDefaultCategoryChanged,
    PayeeNoteChanged,
    PayeesMerged,
    PayeeDeleted,
    /// IMP-016: recorded by each domain, which then holds nothing the owner made.
    BudgeoEmptied,
}
