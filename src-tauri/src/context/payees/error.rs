//! The payees domain's errors (the contract's `PayeesError`).

use serde::Serialize;
use specta::Type;

/// One refused value (PAY-010, PAY-030); `default_category_unknown`: a default category that
/// does not exist (PAY-020, PAY-100).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
#[serde(rename = "PayeeRefusal")]
pub enum Refusal {
    NameEmpty,
    NameTooLong,
    NameTaken,
    DefaultCategoryUnknown,
    NoteTooLong,
}

/// Why a command of the payees domain failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type, thiserror::Error)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum PayeesError {
    /// Every refused value at once (PAY-040, PAY-050, as ACC-390 says).
    #[error("refused: {refusals:?}")]
    Refused { refusals: Vec<Refusal> },
    /// A payee, or the payee a merge keeps, that does not exist (PAY-100).
    #[error("not found")]
    NotFound,
    /// A payee merged into itself (PAY-060).
    #[error("merged into itself")]
    MergedIntoItself,
    /// A payee that transactions have (PAY-070, PAY-090).
    #[error("has {transaction_count} transaction(s)")]
    HasTransactions { transaction_count: u32 },
    /// The database could not be read or written, or holds a value the core cannot read.
    #[error("storage failure")]
    StorageFailure,
}
