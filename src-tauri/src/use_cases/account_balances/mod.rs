//! What an account is worth, and the changes that depend on its transactions
//! (`core/accounts.md`, ACC-165, ACC-325 to ACC-360, ACC-400), through the accounts and
//! transactions contexts' public surfaces: the transactions domain sums each account's
//! transactions and says which are plain; the accounts domain adds them to the opening balances
//! and the valuations, totals them, and applies its rules.

pub mod api;

use std::collections::HashMap;

use jiff::civil::Date;

use crate::context::accounts::domain::{
    AccountId, AccountValues, AccountsOverview, Amount, Outcome, TransactionSums, Valuation,
};
use crate::context::accounts::error::AccountsError;
use crate::context::accounts::repository::AccountsRepository;
use crate::context::accounts::service::AccountsService;
use crate::context::transactions::domain::AccountId as TransactionsAccountId;
use crate::context::transactions::error::TransactionsError;
use crate::context::transactions::repository::TransactionsRepository;
use crate::context::transactions::service::TransactionsService;

/// The transactions are only read here: a failure to read them is a storage failure.
fn unread(_: TransactionsError) -> AccountsError {
    AccountsError::StorageFailure
}

/// ACC-060, ACC-325 to ACC-360: every account group and account with its balances, and the
/// totals.
pub async fn accounts<A: AccountsRepository, T: TransactionsRepository>(
    accounts: &AccountsService<A>,
    transactions: &TransactionsService<T>,
) -> Result<AccountsOverview, AccountsError> {
    let mut by_account: HashMap<AccountId, TransactionSums> = transactions
        .sums_by_account()
        .await
        .map_err(unread)?
        .into_iter()
        .map(|(account, sums)| {
            (
                AccountId(account.0),
                TransactionSums {
                    all_transactions: Amount(sums.all.0),
                    reconciled_transactions: Amount(sums.reconciled.0),
                    later_than_valuation: None,
                },
            )
        })
        .collect();
    let valued: Vec<(TransactionsAccountId, Date, i64)> = accounts
        .valuations()
        .await?
        .into_iter()
        .map(|(account, valuation)| {
            (
                TransactionsAccountId(account.0),
                valuation.valuation_date,
                valuation.last_sequence(),
            )
        })
        .collect();
    let later = transactions
        .sums_later_than(&valued)
        .await
        .map_err(unread)?;
    for (account, amount) in later {
        if let Some(sums) = by_account.get_mut(&AccountId(account.0)) {
            sums.later_than_valuation = Some(Amount(amount.0));
        }
    }
    accounts.accounts(&by_account).await
}

/// UXC-190: an account's values checked as creating it (`id` none) or changing it would.
pub async fn check_account<A: AccountsRepository, T: TransactionsRepository>(
    accounts: &AccountsService<A>,
    transactions: &TransactionsService<T>,
    id: Option<&AccountId>,
    values: AccountValues,
) -> Result<(), AccountsError> {
    let holds_plain = match id {
        Some(id) => holds_plain_transactions(transactions, id).await?,
        None => false,
    };
    accounts.check_account(id, values, holds_plain).await
}

/// ACC-165, ACC-210 to ACC-270, ACC-300, ACC-320, ACC-380, ACC-420.
pub async fn change_account<A: AccountsRepository, T: TransactionsRepository>(
    accounts: &AccountsService<A>,
    transactions: &TransactionsService<T>,
    id: &AccountId,
    values: AccountValues,
) -> Outcome<()> {
    let holds_plain = holds_plain_transactions(transactions, id).await?;
    accounts.change_account(id, values, holds_plain).await
}

/// ACC-400: the valuation is recorded after every transaction Budgeo holds (ACC-330).
pub async fn set_valuation<A: AccountsRepository, T: TransactionsRepository>(
    accounts: &AccountsService<A>,
    transactions: &TransactionsService<T>,
    id: &AccountId,
    amount: Amount,
    valuation_date: Date,
) -> Outcome<()> {
    let last_sequence = transactions.last_sequence().await.map_err(unread)?;
    let valuation = Valuation::new(amount, valuation_date, last_sequence);
    accounts.set_valuation(id, valuation).await
}

async fn holds_plain_transactions<T: TransactionsRepository>(
    transactions: &TransactionsService<T>,
    id: &AccountId,
) -> Result<bool, AccountsError> {
    transactions
        .holds_plain_transactions(&TransactionsAccountId(id.0.clone()))
        .await
        .map_err(unread)
}
