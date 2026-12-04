//! The use case's command: `prepare_first_start` (`accounts-contract.md`).

use tauri::State;

use crate::context::accounts::api::Accounts;
use crate::context::accounts::domain::Language;
use crate::context::accounts::error::AccountsError;
use crate::context::transactions::api::Transactions;
use crate::unit_of_work::Storage;

/// ACC-030, TRX-010; their facts reach the window through the change bus (ADR-002).
#[tauri::command(rename_all = "snake_case")]
pub async fn prepare_first_start(
    storage: State<'_, Storage>,
    accounts: State<'_, Accounts>,
    transactions: State<'_, Transactions>,
    language: Language,
) -> Result<(), AccountsError> {
    super::prepare_first_start(&storage, &accounts, &transactions, language).await
}
