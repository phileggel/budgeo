//! The categories domain's errors (the contract's `CategoriesError`).

use serde::Serialize;
use specta::Type;

/// One refused name (CAT-010).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
#[serde(rename = "CategoryRefusal")]
pub enum Refusal {
    NameEmpty,
    NameTooLong,
    NameTaken,
}

/// Why a command of the categories domain failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type, thiserror::Error)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum CategoriesError {
    /// A refused name (CAT-010).
    #[error("refused: {refusals:?}")]
    Refused { refusals: Vec<Refusal> },
    /// A category, or a destination, that does not exist (CAT-120).
    #[error("not found")]
    NotFound,
    /// A position past the ends (CAT-070).
    #[error("position out of range")]
    PositionOutOfRange,
    /// A category, or one it holds, below level 4 (CAT-030, CAT-040, CAT-080).
    #[error("too deep")]
    TooDeep,
    /// A destination of the other kind (CAT-020, CAT-080).
    #[error("other kind")]
    OtherKind,
    /// A destination that is the category itself or one it holds (CAT-080).
    #[error("inside itself")]
    InsideItself,
    /// A category that holds others (CAT-090).
    #[error("holds {category_count} categories")]
    HoldsCategories { category_count: u32 },
    /// A category that transactions are filed under (CAT-090).
    #[error("{transaction_count} transaction(s) filed under it")]
    HasTransactions { transaction_count: u32 },
    /// The database could not be read or written, or holds a value the core cannot read.
    #[error("storage failure")]
    StorageFailure,
}

impl CategoriesError {
    pub(crate) fn refused(refusal: Refusal) -> Self {
        CategoriesError::Refused {
            refusals: vec![refusal],
        }
    }
}
