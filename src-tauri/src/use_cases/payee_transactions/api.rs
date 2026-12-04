//! The use case's commands: `merge_payee` and `delete_payee` (`payees-contract.md`).

use tauri::State;

use super::PayeeTransactions;
use crate::context::payees::api::{Payees, without_facts};
use crate::context::payees::domain::PayeeId;
use crate::context::payees::error::PayeesError;
use crate::context::transactions::api::Transactions;
use crate::unit_of_work::Storage;

/// PAY-060, TRX-070.
#[tauri::command(rename_all = "snake_case")]
pub async fn merge_payee(
    use_case: State<'_, PayeeTransactions>,
    storage: State<'_, Storage>,
    payees: State<'_, Payees>,
    transactions: State<'_, Transactions>,
    payee_id: PayeeId,
    kept_payee_id: PayeeId,
) -> Result<(), PayeesError> {
    without_facts(
        use_case
            .merge_payee(&storage, &payees, &transactions, &payee_id, &kept_payee_id)
            .await,
    )
}

/// PAY-070, PAY-090.
#[tauri::command(rename_all = "snake_case")]
pub async fn delete_payee(
    use_case: State<'_, PayeeTransactions>,
    payees: State<'_, Payees>,
    transactions: State<'_, Transactions>,
    payee_id: PayeeId,
) -> Result<(), PayeesError> {
    without_facts(
        use_case
            .delete_payee(&payees, &transactions, &payee_id)
            .await,
    )
}
