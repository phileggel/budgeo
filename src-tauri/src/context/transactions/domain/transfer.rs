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
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::context::transactions::domain::{
        Amount, CategoryId, NewTransaction, TransactionLine, TransactionStatus,
    };

    /// A transaction of `amount` hundred-thousandths of a euro in an invented account, with these
    /// lines' categories and amounts, or one line with no category.
    fn transaction(account: &str, amount: i64, lines: &[(Option<&str>, i64)]) -> Transaction {
        let lines = if lines.is_empty() {
            vec![(None, amount)]
        } else {
            lines.to_vec()
        };
        Transaction::new(NewTransaction {
            account_id: AccountId(account.to_owned()),
            transaction_date: NaiveDate::from_ymd_opt(2026, 3, 5).unwrap_or_default(),
            value_date: None,
            payee_id: None,
            payment_method_id: None,
            amount: Amount(amount),
            transaction_status: TransactionStatus::Entered,
            cheque_number: None,
            note: None,
            lines: lines
                .into_iter()
                .map(|(category, amount)| TransactionLine {
                    category_id: category.map(|c| CategoryId(c.to_owned())),
                    amount: Amount(amount),
                    note: None,
                })
                .collect(),
        })
        .expect("admitted")
    }

    fn refusal(result: Result<Transfer, TransactionsError>) -> Option<Refusal> {
        match result {
            Err(TransactionsError::Refused { refusals }) => refusals.first().copied(),
            _ => None,
        }
    }

    const FIVE_HUNDRED: i64 = 50_000_000;

    #[test]
    fn test_trx260_e1_transfer_between_two_accounts_is_admitted() {
        let current = transaction("current", -FIVE_HUNDRED, &[]);
        let savings = transaction("savings", FIVE_HUNDRED, &[]);
        let linked = Transfer::link(Some(&current), Some(&savings), |_| false);
        assert_eq!(
            linked,
            Ok(Transfer {
                outgoing: current.id.clone(),
                incoming: savings.id.clone(),
            })
        );
    }

    #[test]
    fn test_trx260_e2_amounts_that_are_not_opposite_are_refused() {
        let current = transaction("current", -FIVE_HUNDRED, &[]);
        let savings = transaction("savings", 45_000_000, &[]);
        let linked = Transfer::link(Some(&current), Some(&savings), |_| false);
        assert_eq!(refusal(linked), Some(Refusal::TransferAmounts));
    }

    #[test]
    fn test_trx260_e3_two_transactions_of_one_account_are_refused() {
        let out = transaction("current", -FIVE_HUNDRED, &[]);
        let back = transaction("current", FIVE_HUNDRED, &[]);
        let linked = Transfer::link(Some(&out), Some(&back), |_| false);
        assert_eq!(refusal(linked), Some(Refusal::TransferSameAccount));
    }

    #[test]
    fn test_trx260_e4_zero_amounts_are_refused() {
        let current = transaction("current", 0, &[]);
        let savings = transaction("savings", 0, &[]);
        let linked = Transfer::link(Some(&current), Some(&savings), |_| false);
        assert_eq!(refusal(linked), Some(Refusal::TransferAmounts));
    }

    #[test]
    fn test_trx260_e5_transaction_already_in_a_transfer_is_refused() {
        let current = transaction("current", -FIVE_HUNDRED, &[]);
        let joint = transaction("joint", FIVE_HUNDRED, &[]);
        let taken = current.id.clone();
        let linked = Transfer::link(Some(&current), Some(&joint), |id| *id == taken);
        assert_eq!(refusal(linked), Some(Refusal::AlreadyInATransfer));
    }

    #[test]
    fn test_trx260_incoming_side_with_the_negative_amount_is_refused() {
        let current = transaction("current", FIVE_HUNDRED, &[]);
        let savings = transaction("savings", -FIVE_HUNDRED, &[]);
        let linked = Transfer::link(Some(&current), Some(&savings), |_| false);
        assert_eq!(refusal(linked), Some(Refusal::TransferAmounts));
    }

    #[test]
    fn test_trx260_transaction_that_does_not_exist_is_refused() {
        let current = transaction("current", -FIVE_HUNDRED, &[]);
        let linked = Transfer::link(Some(&current), None, |_| false);
        assert_eq!(refusal(linked), Some(Refusal::TransferTransactionMissing));
    }

    #[test]
    fn test_trx270_e1_transaction_with_a_category_is_refused() {
        let current = transaction(
            "current",
            -FIVE_HUNDRED,
            &[(Some("groceries"), -FIVE_HUNDRED)],
        );
        let savings = transaction("savings", FIVE_HUNDRED, &[]);
        let linked = Transfer::link(Some(&current), Some(&savings), |_| false);
        assert_eq!(refusal(linked), Some(Refusal::TransferLines));
    }

    #[test]
    fn test_trx270_e2_transaction_with_two_lines_is_refused() {
        let lines = [(None, -48_000_000), (None, -2_000_000)];
        let current = transaction("current", -FIVE_HUNDRED, &lines);
        let savings = transaction("savings", FIVE_HUNDRED, &[]);
        let linked = Transfer::link(Some(&current), Some(&savings), |_| false);
        assert_eq!(refusal(linked), Some(Refusal::TransferLines));
    }
}
