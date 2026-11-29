//! The accounts domain's commands (`docs/contracts/accounts-contract.md`).

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Emitter, Runtime, State};

use super::domain::{
    AccountGroupId, AccountId, AccountLists, AccountValues, AccountsOverview, BankId, Fact,
    HolderId, Language, NewAccount, Outcome,
};
use super::error::AccountsError;
use super::repository::SqliteAccountsRepository;
use super::service::AccountsService;
use crate::logging;

/// The accounts service the window's commands share.
pub type Accounts = AccountsService<SqliteAccountsRepository>;

/// The notification sent after a command that changed something.
pub const ACCOUNTS_CHANGED: &str = "accounts-changed";

/// The payload of `accounts-changed`: the facts of one command, in the order recorded.
#[derive(Debug, Clone, Serialize, Type)]
pub struct AccountsChanged {
    pub facts: Vec<Fact>,
}

/// Sends `accounts-changed` when the command recorded a fact, and returns its result.
fn notify<R: Runtime, T>(app: &AppHandle<R>, outcome: Outcome<T>) -> Result<T, AccountsError> {
    let (value, facts) = outcome?;
    if !facts.is_empty() {
        // A notification that cannot be sent leaves the change made: the views read again on
        // their next load.
        logged_if_dropped(app.emit(ACCOUNTS_CHANGED, AccountsChanged { facts }));
    }
    Ok(value)
}

/// Logs a notification the views did not get.
fn logged_if_dropped<E: std::fmt::Display>(sent: Result<(), E>) {
    if let Err(error) = sent {
        tracing::warn!(target: logging::NOTIFICATION, %error, event = ACCOUNTS_CHANGED, "a notification was not sent");
    }
}

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

#[tauri::command(rename_all = "snake_case")]
pub async fn prepare_first_start<R: Runtime>(
    app: AppHandle<R>,
    accounts: State<'_, Accounts>,
    language: Language,
) -> Result<(), AccountsError> {
    let facts = accounts.prepare_first_start(language).await?;
    notify(&app, Ok(((), facts)))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_accounts(
    accounts: State<'_, Accounts>,
) -> Result<AccountsOverview, AccountsError> {
    accounts.accounts().await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_account_lists(
    accounts: State<'_, Accounts>,
) -> Result<AccountLists, AccountsError> {
    accounts.lists().await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn create_account_group<R: Runtime>(
    app: AppHandle<R>,
    accounts: State<'_, Accounts>,
    name: String,
) -> Result<AccountGroupId, AccountsError> {
    notify(&app, accounts.create_account_group(&name).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn rename_account_group<R: Runtime>(
    app: AppHandle<R>,
    accounts: State<'_, Accounts>,
    account_group_id: AccountGroupId,
    name: String,
) -> Result<(), AccountsError> {
    notify(
        &app,
        accounts
            .rename_account_group(&account_group_id, &name)
            .await,
    )
}

#[tauri::command(rename_all = "snake_case")]
pub async fn reorder_account_group<R: Runtime>(
    app: AppHandle<R>,
    accounts: State<'_, Accounts>,
    account_group_id: AccountGroupId,
    position: u32,
) -> Result<(), AccountsError> {
    notify(
        &app,
        accounts
            .reorder_account_group(&account_group_id, position)
            .await,
    )
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_account_group<R: Runtime>(
    app: AppHandle<R>,
    accounts: State<'_, Accounts>,
    account_group_id: AccountGroupId,
) -> Result<(), AccountsError> {
    notify(&app, accounts.delete_account_group(&account_group_id).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn create_bank<R: Runtime>(
    app: AppHandle<R>,
    accounts: State<'_, Accounts>,
    name: String,
) -> Result<BankId, AccountsError> {
    notify(&app, accounts.create_bank(&name).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn rename_bank<R: Runtime>(
    app: AppHandle<R>,
    accounts: State<'_, Accounts>,
    bank_id: BankId,
    name: String,
) -> Result<(), AccountsError> {
    notify(&app, accounts.rename_bank(&bank_id, &name).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_bank<R: Runtime>(
    app: AppHandle<R>,
    accounts: State<'_, Accounts>,
    bank_id: BankId,
) -> Result<(), AccountsError> {
    notify(&app, accounts.delete_bank(&bank_id).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn create_holder<R: Runtime>(
    app: AppHandle<R>,
    accounts: State<'_, Accounts>,
    name: String,
) -> Result<HolderId, AccountsError> {
    notify(&app, accounts.create_holder(&name).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn rename_holder<R: Runtime>(
    app: AppHandle<R>,
    accounts: State<'_, Accounts>,
    holder_id: HolderId,
    name: String,
) -> Result<(), AccountsError> {
    notify(&app, accounts.rename_holder(&holder_id, &name).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_holder<R: Runtime>(
    app: AppHandle<R>,
    accounts: State<'_, Accounts>,
    holder_id: HolderId,
) -> Result<(), AccountsError> {
    notify(&app, accounts.delete_holder(&holder_id).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn create_account<R: Runtime>(
    app: AppHandle<R>,
    accounts: State<'_, Accounts>,
    account: NewAccount,
) -> Result<AccountId, AccountsError> {
    notify(&app, accounts.create_account(account, today()).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn change_account<R: Runtime>(
    app: AppHandle<R>,
    accounts: State<'_, Accounts>,
    account_id: AccountId,
    account: AccountValues,
) -> Result<(), AccountsError> {
    notify(&app, accounts.change_account(&account_id, account).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn reorder_account<R: Runtime>(
    app: AppHandle<R>,
    accounts: State<'_, Accounts>,
    account_id: AccountId,
    position: u32,
) -> Result<(), AccountsError> {
    notify(&app, accounts.reorder_account(&account_id, position).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn close_account<R: Runtime>(
    app: AppHandle<R>,
    accounts: State<'_, Accounts>,
    account_id: AccountId,
) -> Result<(), AccountsError> {
    notify(&app, accounts.close_account(&account_id).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn reopen_account<R: Runtime>(
    app: AppHandle<R>,
    accounts: State<'_, Accounts>,
    account_id: AccountId,
) -> Result<(), AccountsError> {
    notify(&app, accounts.reopen_account(&account_id).await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logging::captured;

    #[test]
    fn test_notification_that_cannot_be_sent_is_logged() {
        let log = captured(|| logged_if_dropped(Err::<(), _>("no window")));
        assert!(log.contains("notification"), "{log}");
        assert!(log.contains("accounts-changed"), "{log}");
    }

    #[test]
    fn test_notification_sent_logs_nothing() {
        assert_eq!(captured(|| logged_if_dropped(Ok::<(), &str>(()))), "");
    }
}
