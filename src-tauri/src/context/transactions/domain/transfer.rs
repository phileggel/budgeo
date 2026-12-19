//! A transfer: one outgoing and one incoming transaction of two accounts (TRX-260, TRX-270), and
//! the side of a transfer a transaction is on, with the account of the other (TRX-280).

use serde::Serialize;
use specta::Type;

use super::transaction::Transaction;
use super::values::{AccountId, TransactionId};
use crate::context::transactions::error::{Refusal, TransactionsError};

/// A transfer as stored: its outgoing and its incoming transaction (TRX-260).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transfer {
    pub outgoing: TransactionId,
    pub incoming: TransactionId,
}

/// The side of a transfer a transaction is on (TRX-260).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TransferSide {
    Outgoing,
    Incoming,
}

/// The transfer a transaction is in: its side, and the account of the transfer's other
/// transaction (TRX-280).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferOf {
    pub side: TransferSide,
    pub other_account_id: AccountId,
}

impl Transfer {
    /// TRX-260, TRX-270: a transfer of `outgoing` and `incoming`, none when that transaction does
    /// not exist; `in_a_transfer` says whether a transaction is already in one.
    pub fn link(
        outgoing: Option<&Transaction>,
        incoming: Option<&Transaction>,
        in_a_transfer: impl Fn(&TransactionId) -> bool,
    ) -> Result<Self, TransactionsError> {
        let refused = |refusal| Err(TransactionsError::refused(refusal));
        let (Some(outgoing), Some(incoming)) = (outgoing, incoming) else {
            return refused(Refusal::TransferTransactionMissing);
        };
        if outgoing.account_id == incoming.account_id {
            return refused(Refusal::TransferSameAccount);
        }
        if outgoing.amount.0 >= 0 || incoming.amount.0.checked_neg() != Some(outgoing.amount.0) {
            return refused(Refusal::TransferAmounts);
        }
        let plain_line =
            |t: &Transaction| matches!(t.lines.as_slice(), [line] if line.category_id.is_none());
        if !plain_line(outgoing) || !plain_line(incoming) {
            return refused(Refusal::TransferLines);
        }
        if in_a_transfer(&outgoing.id) || in_a_transfer(&incoming.id) {
            return refused(Refusal::AlreadyInATransfer);
        }
        Ok(Self {
            outgoing: outgoing.id.clone(),
            incoming: incoming.id.clone(),
        })
    }
}

#[cfg(test)]
#[path = "transfer_tests.rs"]
mod tests;
