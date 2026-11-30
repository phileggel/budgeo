//! The use case's command: `get_accounts` (`accounts-contract.md`).

use tauri::State;

use crate::context::accounts::api::Accounts;
use crate::context::accounts::domain::AccountsOverview;
use crate::context::accounts::error::AccountsError;
use crate::context::transactions::api::Transactions;

/// ACC-060, ACC-330 to ACC-360.
#[tauri::command(rename_all = "snake_case")]
pub async fn get_accounts(
    accounts: State<'_, Accounts>,
    transactions: State<'_, Transactions>,
) -> Result<AccountsOverview, AccountsError> {
    super::accounts(&accounts, &transactions).await
}
