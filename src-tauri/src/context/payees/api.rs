//! The payees domain's commands that need no category (`docs/contracts/payees-contract.md`);
//! `get_payees`, `create_payee` and `change_payee` are the use case `payee_categories`'s.

use tauri::State;

use super::domain::{Outcome, PayeeId};
use super::error::PayeesError;
use super::repository::SqlitePayeesRepository;
use super::service::PayeesService;

/// The payees service the window's commands share.
pub type Payees = PayeesService<SqlitePayeesRepository>;

/// A command's result; its facts reach the window through the change bus (ADR-002).
pub(crate) fn without_facts<T>(outcome: Outcome<T>) -> Result<T, PayeesError> {
    Ok(outcome?.0)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn merge_payee(
    payees: State<'_, Payees>,
    payee_id: PayeeId,
    kept_payee_id: PayeeId,
) -> Result<(), PayeesError> {
    without_facts(payees.merge_payee(&payee_id, &kept_payee_id).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_payee(payees: State<'_, Payees>, payee_id: PayeeId) -> Result<(), PayeesError> {
    without_facts(payees.delete_payee(&payee_id).await)
}
