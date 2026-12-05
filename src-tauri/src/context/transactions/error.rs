//! The transactions domain's errors (the contract's `TransactionsError`).

use serde::Serialize;
use specta::Type;

/// One refused value: a payment method's name (TRX-090).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
#[serde(rename = "TransactionRefusal")]
pub enum Refusal {
    NameEmpty,
    NameTooLong,
    NameTaken,
}

/// Why a command of the transactions domain failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type, thiserror::Error)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum TransactionsError {
    /// A refused value (TRX-090).
    #[error("refused: {refusals:?}")]
    Refused { refusals: Vec<Refusal> },
    /// The account asked for does not exist (TRX-080, ACC-310).
    #[error("account not found")]
    AccountNotFound,
    /// The payment method acted on does not exist (TRX-210).
    #[error("payment method not found")]
    PaymentMethodNotFound,
    /// The payment method to delete has transactions (TRX-170, TRX-180).
    #[error("has transactions")]
    HasTransactions { transaction_count: u32 },
    /// The database could not be read or written, or holds a value the core cannot read.
    #[error("storage failure")]
    StorageFailure,
}

impl TransactionsError {
    pub(crate) fn refused(refusal: Refusal) -> Self {
        TransactionsError::Refused {
            refusals: vec![refusal],
        }
    }
}
