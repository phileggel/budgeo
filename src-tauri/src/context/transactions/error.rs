//! The transactions domain's errors (the contract's `TransactionsError`).

use serde::Serialize;
use specta::Type;

/// One refused value: a payment method's name (TRX-090), a value of a transaction (TRX-030,
/// TRX-100, TRX-220, TRX-230, TRX-245), or a transfer (TRX-260, TRX-270).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
#[serde(rename = "TransactionRefusal")]
pub enum Refusal {
    NameEmpty,
    NameTooLong,
    NameTaken,
    /// TRX-030.
    ChequeNumberTooLong,
    /// TRX-100, TRX-245.
    NoteTooLong,
    /// TRX-220.
    NoTransactionLine,
    /// TRX-230.
    TransactionLinesAmount,
    /// TRX-260: a transfer's two transactions are in one account.
    TransferSameAccount,
    /// TRX-260: the outgoing transaction's amount is not negative, or the incoming one's is not
    /// its opposite.
    TransferAmounts,
    /// TRX-260: one of the transactions is already in a transfer.
    AlreadyInATransfer,
    /// TRX-260: one of the transactions does not exist.
    TransferTransactionMissing,
    /// TRX-270: one of the transactions has several transaction lines, or one with a category.
    TransferLines,
}

/// Why a command of the transactions domain failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type, thiserror::Error)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum TransactionsError {
    /// A refused value (TRX-090; a transaction's: TRX-030, TRX-100, TRX-220, TRX-230, TRX-245).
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
