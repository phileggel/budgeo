//! The migration of the transactions, their transaction lines and their transfers (IMP-210 to
//! IMP-390).

use std::collections::{BTreeMap, HashMap};

use super::MigrationResult;
use super::reading::account_export::{AccountExport, Becomes, ExportTransaction};
use super::reading::amounts::under_a_cent;
use crate::context::accounts::domain::AccountId;
use crate::context::categories::domain::{CategoryId, name_key_of as category_name_key};
use crate::context::payees::domain::{
    PayeeId, name_key_of as payee_name_key, name_too_long as payee_name_too_long,
};
use crate::context::transactions::domain::{
    AccountId as TransactionsAccountId, Amount, CategoryId as TransactionsCategoryId,
    NewTransaction, PayeeId as TransactionsPayeeId, TransactionId, TransactionLine,
    TransactionStatus, name_too_long as payment_method_name_too_long,
};
use crate::context::transactions::error::{Refusal, TransactionsError};
use crate::context::transactions::repository::TransactionsRepository;
use crate::context::transactions::service::TransactionsMigration;

/// IMP-300: the line of the first transaction of an account export that cannot be brought:
/// one with no transaction date, with an amount or a part's amount the migration cannot keep, one
/// TRX-140 refuses, or one whose payee's or payment method's name PAY-010 or TRX-090 refuses
/// for its length.
pub(super) fn invalid_transaction(export: &AccountExport) -> Option<u32> {
    let refused = |t: &ExportTransaction| {
        let (Some(transaction_date), Some(amount)) = (t.date, t.amount) else {
            return true;
        };
        if t.parts.iter().any(|part| part.amount.is_none()) {
            return true;
        }
        // The identities are not known yet: TRX-140 checks the values alone.
        let given = NewTransaction {
            account_id: TransactionsAccountId(String::new()),
            transaction_date,
            value_date: t.value_date,
            payee_id: None,
            payment_method_id: None,
            amount: Amount(amount),
            transaction_status: TransactionStatus::Entered,
            cheque_number: t.cheque_number.clone(),
            note: t.note.clone(),
            lines: export_lines(t)
                .into_iter()
                .map(|line| TransactionLine {
                    category_id: None,
                    amount: Amount(line.amount),
                    note: line.note.map(str::to_owned),
                })
                .collect(),
        };
        given.check().is_err()
            || t.payee.as_deref().is_some_and(payee_name_too_long)
            || t.payment_method
                .as_deref()
                .is_some_and(payment_method_name_too_long)
    };
    export
        .transactions
        .iter()
        .find(|t| refused(t))
        .map(|t| t.line)
}

/// A transaction line as the migration brings it (IMP-290).
pub(super) struct LineOf<'a> {
    pub category: Option<&'a str>,
    pub amount: i64,
    pub note: Option<&'a str>,
}

/// IMP-290, IMP-295: the transaction lines of a transaction of an account export: one for each
/// part, in their order, or one of its amount, with no category and no note, for a transaction
/// with no part. When the parts do not add up to the amount, the last one takes a difference
/// under a cent, and a line with no category and no note is added for a larger one.
pub(super) fn export_lines(transaction: &ExportTransaction) -> Vec<LineOf<'_>> {
    let amount = transaction.amount.unwrap_or_default();
    let mut lines: Vec<LineOf<'_>> = transaction
        .parts
        .iter()
        .map(|part| LineOf {
            category: part.category.as_deref(),
            amount: part.amount.unwrap_or_default(),
            note: part.note.as_deref(),
        })
        .collect();
    let given: i128 = lines.iter().map(|line| i128::from(line.amount)).sum();
    let difference = i128::from(amount) - given;
    // Defensive: the amounts are capped at 2^53 (`units_of`), so only a thousand parts or more
    // could pass `i64`; their lines are then left as they are, and TRX-230 refuses them.
    let Ok(difference) = i64::try_from(difference) else {
        return lines;
    };
    match lines.last_mut() {
        None => lines.push(LineOf {
            category: None,
            amount,
            note: None,
        }),
        Some(_) if difference == 0 => {}
        Some(last) if under_a_cent(i128::from(difference)) => last.amount += difference,
        Some(_) => lines.push(LineOf {
            category: None,
            amount: difference,
            note: None,
        }),
    }
    lines
}

/// The identity of each category by the key of its name, and those of IMP-285, none when the
/// migration needs none.
#[derive(Default)]
pub(super) struct CategoryIds {
    pub named: HashMap<String, CategoryId>,
    pub other_expenses: Option<CategoryId>,
    pub other_income: Option<CategoryId>,
}

impl CategoryIds {
    /// IMP-280, IMP-285, IMP-370: the category of a transaction line; none in a transfer.
    fn of(&self, line: &LineOf<'_>, becomes: &Becomes) -> Option<TransactionsCategoryId> {
        let Becomes::Plain { category } = becomes else {
            return None;
        };
        let other = if line.amount > 0 {
            &self.other_income
        } else {
            &self.other_expenses
        };
        line.category
            .or(category.as_deref())
            .and_then(|name| self.named.get(&category_name_key(name)))
            .or(other.as_ref())
            .map(|id| TransactionsCategoryId(id.0.clone()))
    }
}

/// The two sides of a transfer brought so far, the outgoing one first.
type Sides = (Option<TransactionId>, Option<TransactionId>);

/// IMP-210 to IMP-260, IMP-290 to IMP-390: each transaction of the exports to bring, in their
/// order, with its payee, its payment method and its transaction lines, then the transfers the
/// moves were settled into, with TRX-260's and TRX-270's limits.
pub(super) fn bring_transactions<T: TransactionsRepository>(
    migration: &mut TransactionsMigration<'_, T>,
    bringing: &[(AccountId, AccountExport)],
    categories: &CategoryIds,
    payee_ids: &HashMap<String, PayeeId>,
    result: &mut MigrationResult,
) -> Result<(), TransactionsError> {
    let mut transfers: BTreeMap<usize, Sides> = BTreeMap::new();
    for (account, export) in bringing {
        for transaction in &export.transactions {
            // IMP-300 refused the export of a transaction with no date or no amount.
            let (Some(transaction_date), Some(amount)) = (transaction.date, transaction.amount)
            else {
                continue;
            };
            let payment_method_id = match &transaction.payment_method {
                Some(name) => migration.payment_method_named(name)?,
                None => None,
            };
            let payee_id = transaction
                .payee
                .as_deref()
                .and_then(|name| payee_ids.get(&payee_name_key(name)))
                .map(|id| TransactionsPayeeId(id.0.clone()));
            let lines = export_lines(transaction)
                .into_iter()
                .map(|line| TransactionLine {
                    category_id: categories.of(&line, &transaction.becomes),
                    amount: Amount(line.amount),
                    note: line.note.map(str::to_owned),
                })
                .collect();
            // IMP-260.
            let transaction_status = if transaction.reconciled {
                TransactionStatus::Reconciled
            } else if transaction.checked {
                TransactionStatus::Cleared
            } else {
                TransactionStatus::Entered
            };
            let id = migration.add(NewTransaction {
                account_id: TransactionsAccountId(account.0.clone()),
                transaction_date,
                value_date: transaction.value_date,
                payee_id,
                payment_method_id,
                amount: Amount(amount),
                transaction_status,
                cheque_number: transaction.cheque_number.clone(),
                note: transaction.note.clone(),
                lines,
            })?;
            result.transactions_created += 1;
            match transaction.becomes {
                Becomes::Transfer(transfer) => {
                    let (outgoing, incoming) = transfers.entry(transfer).or_default();
                    *(if amount < 0 { outgoing } else { incoming }) = Some(id);
                }
                Becomes::Plain { .. } if transaction.between_accounts => {
                    result.moves_left_plain += 1;
                }
                Becomes::Plain { .. } => {}
            }
        }
    }
    for sides in transfers.into_values() {
        let (Some(outgoing), Some(incoming)) = sides else {
            return Err(TransactionsError::refused(
                Refusal::TransferTransactionMissing,
            ));
        };
        migration.link(&outgoing, &incoming)?;
        result.transfers_created += 1;
    }
    Ok(())
}

#[cfg(test)]
#[path = "transactions_tests.rs"]
mod tests;
