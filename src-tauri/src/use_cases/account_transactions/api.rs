//! The use case's command: `get_account_transactions` (`transactions-contract.md`).

use tauri::State;

use super::AccountTransactions;
use crate::context::accounts::api::Accounts;
use crate::context::accounts::domain::AccountId;
use crate::context::transactions::api::Transactions;
use crate::context::transactions::error::TransactionsError;

/// TRX-080, with the account's balances (ACC-330, ACC-340).
#[tauri::command(rename_all = "snake_case")]
pub async fn get_account_transactions(
    accounts: State<'_, Accounts>,
    transactions: State<'_, Transactions>,
    account_id: AccountId,
) -> Result<AccountTransactions, TransactionsError> {
    super::account_transactions(&accounts, &transactions, &account_id).await
}
