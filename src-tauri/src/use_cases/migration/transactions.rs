//! The migration of the transactions, their transaction lines and their transfers (IMP-210 to
//! IMP-330).

use std::collections::HashMap;

use jiff::civil::Date;

use super::MigrationResult;
use super::preview::{PreviewChoice, PreviewMove};
use super::reading::account_export::{AccountExport, ExportTransaction};
use super::reading::amounts::under_a_cent;
use super::transfers;
use crate::context::accounts::domain::{AccountId, Amount as AccountsAmount};
use crate::context::categories::domain::{CategoryId, name_key_of as category_name_key};
use crate::context::payees::domain::{
    PayeeId, name_key_of as payee_name_key, name_too_long as payee_name_too_long,
};
use crate::context::transactions::domain::{
    AccountId as TransactionsAccountId, Amount, CategoryId as TransactionsCategoryId,
    NewTransaction, PayeeId as TransactionsPayeeId, TransactionId, TransactionLine,
    TransactionStatus, name_too_long as payment_method_name_too_long,
};
use crate::context::transactions::error::TransactionsError;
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

/// A transaction the migration brought that its account export marks as a move between two
/// accounts (IMP-310).
pub(super) struct Brought<'a> {
    id: TransactionId,
    account: &'a AccountId,
    account_name: &'a str,
    date: Date,
    amount: i64,
    plain_line: bool,
    payee: Option<&'a str>,
    note: Option<&'a str>,
}

impl Brought<'_> {
    fn shown(&self) -> PreviewMove {
        PreviewMove {
            account_name: self.account_name.to_owned(),
            transaction_date: self.date,
            amount: AccountsAmount(self.amount),
            payee_name: self.payee.map(str::to_owned),
            note: self.note.map(str::to_owned),
        }
    }
}

/// IMP-210 to IMP-260, IMP-290: each transaction of the exports to bring, in their order, with
/// its payee, its payment method and its transaction lines. The moves between two accounts it
/// brought, in that order (IMP-310).
pub(super) fn bring_transactions<'a, T: TransactionsRepository>(
    migration: &mut TransactionsMigration<'_, T>,
    bringing: &'a [(AccountId, AccountExport)],
    category_ids: &HashMap<String, CategoryId>,
    payee_ids: &HashMap<String, PayeeId>,
    result: &mut MigrationResult,
) -> Result<Vec<Brought<'a>>, TransactionsError> {
    let mut brought = Vec::new();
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
            let lines = export_lines(transaction);
            // IMP-310: the category the export gives counts, even one CAT-010 refuses.
            let plain_line = matches!(lines.as_slice(), [line] if line.category.is_none());
            let lines = lines
                .into_iter()
                .map(|line| TransactionLine {
                    category_id: line
                        .category
                        .and_then(|name| category_ids.get(&category_name_key(name)))
                        .map(|id| TransactionsCategoryId(id.0.clone())),
                    amount: Amount(line.amount),
                    note: line.note.map(str::to_owned),
                })
                .collect::<Vec<_>>();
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
            if transaction.between_accounts {
                brought.push(Brought {
                    id,
                    account,
                    account_name: &export.name,
                    date: transaction_date,
                    amount,
                    plain_line,
                    payee: transaction.payee.as_deref(),
                    note: transaction.note.as_deref(),
                });
            }
            result.transactions_created += 1;
        }
    }
    Ok(brought)
}

/// The moves between two accounts the migration brings and links into no transfer (IMP-018).
#[derive(Default)]
pub(super) struct Unlinked {
    /// Those with no candidate (IMP-330).
    pub one_sided: Vec<PreviewMove>,
    /// Those with a candidate, and their candidates (IMP-390).
    pub several: Vec<PreviewChoice>,
}

/// IMP-310 to IMP-330: the transfers among the moves the migration brings, linked with
/// TRX-260's and TRX-270's limits; the others with their candidates.
pub(super) fn link_transfers<T: TransactionsRepository>(
    migration: &mut TransactionsMigration<'_, T>,
    brought: &[Brought<'_>],
    result: &mut MigrationResult,
) -> Result<Unlinked, TransactionsError> {
    let moves: Vec<transfers::Move<'_>> = brought
        .iter()
        .map(|one| transfers::Move {
            account: one.account,
            date: one.date,
            amount: one.amount,
            plain_line: one.plain_line,
        })
        .collect();
    let links = transfers::link_moves(&moves);
    for &(outgoing, incoming) in &links.linked {
        migration.link(&brought[outgoing].id, &brought[incoming].id)?;
    }
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    result.transfers_created = count(links.linked.len());
    result.moves_left_plain = count(brought.len() - 2 * links.linked.len());
    Ok(Unlinked {
        one_sided: links
            .one_sided
            .iter()
            .map(|&at| brought[at].shown())
            .collect(),
        several: links
            .several
            .iter()
            .map(|(at, candidates)| PreviewChoice {
                transaction: brought[*at].shown(),
                candidates: candidates.iter().map(|&at| brought[at].shown()).collect(),
            })
            .collect(),
    })
}

#[cfg(test)]
#[path = "transactions_tests.rs"]
mod tests;
