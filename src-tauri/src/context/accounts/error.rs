//! The accounts domain's errors (the contract's `AccountsError`).

use serde::Serialize;
use specta::Type;

/// One refused value (ACC-020, ACC-165, ACC-170 to ACC-200, ACC-310, ACC-400).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    NameEmpty,
    NameTooLong,
    NameTaken,
    AccountNumberTooLong,
    AccountNumberTaken,
    NoteTooLong,
    NegativeOverdraftLimit,
    HolderRepeated,
    AccountGroupUnknown,
    BankUnknown,
    HolderUnknown,
    /// The account type investment for an account that holds a plain transaction (ACC-165).
    HoldsPlainTransactions,
    /// A valuation for an account of another account type (ACC-400).
    NotAnInvestment,
    /// ACC-400.
    NegativeValuation,
}

/// What a reference names (ACC-310).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum EntityKind {
    AccountGroup,
    Bank,
    Holder,
    Account,
}

/// Why a command of the accounts domain failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type, thiserror::Error)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum AccountsError {
    /// Every refused value at once (ACC-390).
    #[error("refused: {refusals:?}")]
    Refused { refusals: Vec<Refusal> },
    /// An unknown account, account group, bank or holder (ACC-310).
    #[error("not found: {kind:?}")]
    NotFound { kind: EntityKind },
    /// An account group, a bank or a holder that accounts use (ACC-080, ACC-110, ACC-140).
    #[error("in use by {account_count} account(s)")]
    InUse { account_count: u32 },
    /// A position past the ends (ACC-070, ACC-230).
    #[error("position out of range")]
    PositionOutOfRange,
    /// ACC-280.
    #[error("already closed")]
    AlreadyClosed,
    /// ACC-290.
    #[error("already open")]
    AlreadyOpen,
    /// The database could not be read or written, or holds a value the core cannot read.
    #[error("storage failure")]
    StorageFailure,
}

impl AccountsError {
    pub(crate) fn refused(refusal: Refusal) -> Self {
        AccountsError::Refused {
            refusals: vec![refusal],
        }
    }

    pub(crate) fn not_found(kind: EntityKind) -> Self {
        AccountsError::NotFound { kind }
    }
}
