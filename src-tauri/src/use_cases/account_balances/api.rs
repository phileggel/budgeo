//! The use case's commands: `get_accounts`, `check_account`, `change_account` and
//! `set_valuation` (`accounts-contract.md`).

use jiff::civil::Date;
use tauri::State;

use crate::context::accounts::api::Accounts;
use crate::context::accounts::domain::{AccountId, AccountValues, AccountsOverview, Amount};
use crate::context::accounts::error::AccountsError;
use crate::context::transactions::api::Transactions;

/// ACC-060, ACC-325 to ACC-360.
#[tauri::command(rename_all = "snake_case")]
pub async fn get_accounts(
    accounts: State<'_, Accounts>,
    transactions: State<'_, Transactions>,
) -> Result<AccountsOverview, AccountsError> {
    super::accounts(&accounts, &transactions).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn check_account(
    accounts: State<'_, Accounts>,
    transactions: State<'_, Transactions>,
    account_id: Option<AccountId>,
    account: AccountValues,
) -> Result<(), AccountsError> {
    super::check_account(&accounts, &transactions, account_id.as_ref(), account).await
}

/// Its facts reach the window through the change bus (ADR-002), as `set_valuation`'s do.
#[tauri::command(rename_all = "snake_case")]
pub async fn change_account(
    accounts: State<'_, Accounts>,
    transactions: State<'_, Transactions>,
    account_id: AccountId,
    account: AccountValues,
) -> Result<(), AccountsError> {
    super::change_account(&accounts, &transactions, &account_id, account).await?;
    Ok(())
}

/// ACC-400.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_valuation(
    accounts: State<'_, Accounts>,
    transactions: State<'_, Transactions>,
    account_id: AccountId,
    amount: Amount,
    valuation_date: Date,
) -> Result<(), AccountsError> {
    super::set_valuation(
        &accounts,
        &transactions,
        &account_id,
        amount,
        valuation_date,
    )
    .await?;
    Ok(())
}
