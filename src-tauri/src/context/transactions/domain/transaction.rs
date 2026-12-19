//! A transaction and its transaction lines, a transaction in its account's list, and the sums
//! its account's balances take (TRX entity, TRX-040, TRX-050, TRX-220 to TRX-250, ACC-330,
//! ACC-340).

use jiff::civil::Date;

use super::rules::{clean_cheque_number, clean_note};
use super::transfer::TransferOf;
use super::values::{
    AccountId, Amount, CategoryId, PayeeId, PaymentMethodId, TransactionId, TransactionStatus,
};
use crate::context::transactions::error::{Refusal, TransactionsError};

/// A transaction line: one part of a transaction, with its category, any or none (TRX-120),
/// its amount (TRX-230) and its note (TRX-245).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionLine {
    pub category_id: Option<CategoryId>,
    pub amount: Amount,
    pub note: Option<String>,
}

/// A transaction as stored (the spec's entity), with its transaction lines in the order given
/// (TRX-225). The migration creates transactions (IMP-210); the entry will (#21).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub id: TransactionId,
    pub account_id: AccountId,
    pub transaction_date: Date,
    pub value_date: Option<Date>,
    pub payee_id: Option<PayeeId>,
    pub payment_method_id: Option<PaymentMethodId>,
    pub amount: Amount,
    pub transaction_status: TransactionStatus,
    pub cheque_number: Option<String>,
    pub note: Option<String>,
    pub lines: Vec<TransactionLine>,
}

/// The values a transaction is created with (TRX-140).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTransaction {
    pub account_id: AccountId,
    pub transaction_date: Date,
    pub value_date: Option<Date>,
    pub payee_id: Option<PayeeId>,
    pub payment_method_id: Option<PaymentMethodId>,
    pub amount: Amount,
    pub transaction_status: TransactionStatus,
    pub cheque_number: Option<String>,
    pub note: Option<String>,
    pub lines: Vec<TransactionLine>,
}

impl NewTransaction {
    /// The limits TRX-140 lists, without creating the transaction: its cheque number as TRX-030
    /// says, its note and its lines' notes as TRX-100 and TRX-245 say, one transaction line or
    /// more (TRX-220), which add up to its amount (TRX-230).
    pub fn check(&self) -> Result<(), TransactionsError> {
        let refused = TransactionsError::refused;
        clean_cheque_number(self.cheque_number.as_deref()).map_err(refused)?;
        clean_note(self.note.as_deref()).map_err(refused)?;
        if self.lines.is_empty() {
            return Err(refused(Refusal::NoTransactionLine));
        }
        let mut total: i64 = 0;
        for line in &self.lines {
            clean_note(line.note.as_deref()).map_err(refused)?;
            total = total
                .checked_add(line.amount.0)
                .ok_or_else(|| refused(Refusal::TransactionLinesAmount))?;
        }
        if total != self.amount.0 {
            return Err(refused(Refusal::TransactionLinesAmount));
        }
        Ok(())
    }
}

impl Transaction {
    /// A new transaction, within the limits of TRX-140 (`NewTransaction::check`), its lines in
    /// the order given (TRX-225), its texts kept as their rules say. The use case that creates
    /// it checks its account, its payee, its payment method and its lines' categories (TRX-120,
    /// TRX-130, TRX-210).
    pub fn new(given: NewTransaction) -> Result<Self, TransactionsError> {
        given.check()?;
        let kept = |text: Option<&str>| clean_note(text).ok().flatten();
        let cheque_number = clean_cheque_number(given.cheque_number.as_deref())
            .ok()
            .flatten();
        let note = kept(given.note.as_deref());
        let lines = given
            .lines
            .into_iter()
            .map(|line| TransactionLine {
                note: kept(line.note.as_deref()),
                ..line
            })
            .collect();
        Ok(Self {
            id: TransactionId::new(),
            account_id: given.account_id,
            transaction_date: given.transaction_date,
            value_date: given.value_date,
            payee_id: given.payee_id,
            payment_method_id: given.payment_method_id,
            amount: given.amount,
            transaction_status: given.transaction_status,
            cheque_number,
            note,
            lines,
        })
    }

    /// A transaction as stored, with every value of the spec's entity.
    #[expect(
        clippy::too_many_arguments,
        reason = "a stored transaction has every value of the spec's entity"
    )]
    pub fn restore(
        id: TransactionId,
        account_id: AccountId,
        transaction_date: Date,
        value_date: Option<Date>,
        payee_id: Option<PayeeId>,
        payment_method_id: Option<PaymentMethodId>,
        amount: Amount,
        transaction_status: TransactionStatus,
        cheque_number: Option<String>,
        note: Option<String>,
        lines: Vec<TransactionLine>,
    ) -> Self {
        Self {
            id,
            account_id,
            transaction_date,
            value_date,
            payee_id,
            payment_method_id,
            amount,
            transaction_status,
            cheque_number,
            note,
            lines,
        }
    }
}

/// A transaction in its account's list, with its running balance (TRX-050), in transaction
/// order (TRX-040), and the transfer it is in, none for a plain transaction (TRX-280).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedTransaction {
    pub transaction: Transaction,
    pub running_balance: Amount,
    pub transfer: Option<TransferOf>,
}

/// The sums of an account's transactions that its balances take: of all of them (ACC-330),
/// and of its reconciled ones (ACC-340), whatever their transaction dates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TransactionSums {
    pub all: Amount,
    pub reconciled: Amount,
}

impl TransactionSums {
    /// The sums of an account's listed transactions, read with them, so that its balances and
    /// its last running balance agree.
    pub fn of(listed: &[ListedTransaction]) -> TransactionSums {
        listed.iter().fold(TransactionSums::default(), |sums, one| {
            let amount = one.transaction.amount;
            TransactionSums {
                all: sums.all + amount,
                reconciled: if one.transaction.transaction_status == TransactionStatus::Reconciled {
                    sums.reconciled + amount
                } else {
                    sums.reconciled
                },
            }
        })
    }
}

#[cfg(test)]
#[path = "transaction_tests.rs"]
mod tests;
