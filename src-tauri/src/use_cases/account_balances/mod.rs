//! The accounts' balances and totals (`core/accounts.md`, ACC-330 to ACC-360), through the
//! accounts and transactions contexts' public surfaces: the transactions domain sums each
//! account's transactions, the accounts domain adds them to the opening balances and totals
//! them.

pub mod api;

use std::collections::HashMap;

use crate::context::accounts::domain::{AccountId, AccountsOverview, Amount, TransactionSums};
use crate::context::accounts::error::AccountsError;
use crate::context::accounts::repository::AccountsRepository;
use crate::context::accounts::service::AccountsService;
use crate::context::transactions::repository::TransactionsRepository;
use crate::context::transactions::service::TransactionsService;

/// ACC-060, ACC-330 to ACC-360: every account group and account with its balances, and the
/// totals. The transactions are only read: a failure to read them is a storage failure.
pub async fn accounts<A: AccountsRepository, T: TransactionsRepository>(
    accounts: &AccountsService<A>,
    transactions: &TransactionsService<T>,
) -> Result<AccountsOverview, AccountsError> {
    let by_account: HashMap<AccountId, TransactionSums> = transactions
        .sums_by_account()
        .await
        .map_err(|_| AccountsError::StorageFailure)?
        .into_iter()
        .map(|(account, sums)| {
            (
                AccountId(account.0),
                TransactionSums {
                    all_transactions: Amount(sums.all.0),
                    reconciled_transactions: Amount(sums.reconciled.0),
                },
            )
        })
        .collect();
    accounts.accounts(&by_account).await
}
