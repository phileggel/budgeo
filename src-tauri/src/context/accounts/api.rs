//! The accounts domain's commands (`docs/contracts/accounts-contract.md`); `get_accounts` is
//! the use case `account_balances`'s, `prepare_first_start` the use case `first_start`'s.

use tauri::State;

use super::domain::{
    AccountGroupId, AccountId, AccountLists, AccountValues, BankId, HolderId, NewAccount, Outcome,
};
use super::error::AccountsError;
use super::repository::SqliteAccountsRepository;
use super::service::AccountsService;

/// The accounts service the window's commands share.
pub type Accounts = AccountsService<SqliteAccountsRepository>;

/// A command's result; its facts reach the window through the change bus (ADR-002).
fn without_facts<T>(outcome: Outcome<T>) -> Result<T, AccountsError> {
    Ok(outcome?.0)
}

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_account_lists(
    accounts: State<'_, Accounts>,
) -> Result<AccountLists, AccountsError> {
    accounts.lists().await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn create_account_group(
    accounts: State<'_, Accounts>,
    name: String,
) -> Result<AccountGroupId, AccountsError> {
    without_facts(accounts.create_account_group(&name).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn rename_account_group(
    accounts: State<'_, Accounts>,
    account_group_id: AccountGroupId,
    name: String,
) -> Result<(), AccountsError> {
    without_facts(
        accounts
            .rename_account_group(&account_group_id, &name)
            .await,
    )
}

#[tauri::command(rename_all = "snake_case")]
pub async fn reorder_account_group(
    accounts: State<'_, Accounts>,
    account_group_id: AccountGroupId,
    position: u32,
) -> Result<(), AccountsError> {
    without_facts(
        accounts
            .reorder_account_group(&account_group_id, position)
            .await,
    )
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_account_group(
    accounts: State<'_, Accounts>,
    account_group_id: AccountGroupId,
) -> Result<(), AccountsError> {
    without_facts(accounts.delete_account_group(&account_group_id).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn create_bank(
    accounts: State<'_, Accounts>,
    name: String,
) -> Result<BankId, AccountsError> {
    without_facts(accounts.create_bank(&name).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn rename_bank(
    accounts: State<'_, Accounts>,
    bank_id: BankId,
    name: String,
) -> Result<(), AccountsError> {
    without_facts(accounts.rename_bank(&bank_id, &name).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_bank(
    accounts: State<'_, Accounts>,
    bank_id: BankId,
) -> Result<(), AccountsError> {
    without_facts(accounts.delete_bank(&bank_id).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn create_holder(
    accounts: State<'_, Accounts>,
    name: String,
) -> Result<HolderId, AccountsError> {
    without_facts(accounts.create_holder(&name).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn rename_holder(
    accounts: State<'_, Accounts>,
    holder_id: HolderId,
    name: String,
) -> Result<(), AccountsError> {
    without_facts(accounts.rename_holder(&holder_id, &name).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_holder(
    accounts: State<'_, Accounts>,
    holder_id: HolderId,
) -> Result<(), AccountsError> {
    without_facts(accounts.delete_holder(&holder_id).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn create_account(
    accounts: State<'_, Accounts>,
    account: NewAccount,
) -> Result<AccountId, AccountsError> {
    without_facts(accounts.create_account(account, today()).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn check_account(
    accounts: State<'_, Accounts>,
    account_id: Option<AccountId>,
    account: AccountValues,
) -> Result<(), AccountsError> {
    accounts.check_account(account_id.as_ref(), account).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn change_account(
    accounts: State<'_, Accounts>,
    account_id: AccountId,
    account: AccountValues,
) -> Result<(), AccountsError> {
    without_facts(accounts.change_account(&account_id, account).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn reorder_account(
    accounts: State<'_, Accounts>,
    account_id: AccountId,
    position: u32,
) -> Result<(), AccountsError> {
    without_facts(accounts.reorder_account(&account_id, position).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn close_account(
    accounts: State<'_, Accounts>,
    account_id: AccountId,
) -> Result<(), AccountsError> {
    without_facts(accounts.close_account(&account_id).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn reopen_account(
    accounts: State<'_, Accounts>,
    account_id: AccountId,
) -> Result<(), AccountsError> {
    without_facts(accounts.reopen_account(&account_id).await)
}
