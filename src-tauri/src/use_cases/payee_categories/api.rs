//! The use case's commands: `get_payees`, `create_payee` and `change_payee`
//! (`payees-contract.md`), and `delete_category` (`categories-contract.md`).

use tauri::State;

use super::PayeeCategories;
use crate::context::categories::api::Categories;
use crate::context::categories::domain::CategoryId;
use crate::context::categories::error::CategoriesError;
use crate::context::payees::api::{Payees, without_facts};
use crate::context::payees::domain::{PayeeId, PayeeSummary, PayeeValues};
use crate::context::payees::error::PayeesError;
use crate::context::transactions::api::Transactions;

/// PAY-110, PAY-090; a default category that no category has reads as none.
#[tauri::command(rename_all = "snake_case")]
pub async fn get_payees(
    use_case: State<'_, PayeeCategories>,
    categories: State<'_, Categories>,
    payees: State<'_, Payees>,
    transactions: State<'_, Transactions>,
) -> Result<Vec<PayeeSummary>, PayeesError> {
    let counts = transactions
        .transaction_counts()
        .await
        .map_err(|_| PayeesError::StorageFailure)?;
    use_case.payees(&categories, &payees, &counts).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn create_payee(
    use_case: State<'_, PayeeCategories>,
    categories: State<'_, Categories>,
    payees: State<'_, Payees>,
    payee: PayeeValues,
) -> Result<PayeeId, PayeesError> {
    without_facts(use_case.create_payee(&categories, &payees, payee).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn change_payee(
    use_case: State<'_, PayeeCategories>,
    categories: State<'_, Categories>,
    payees: State<'_, Payees>,
    payee_id: PayeeId,
    payee: PayeeValues,
) -> Result<(), PayeesError> {
    without_facts(
        use_case
            .change_payee(&categories, &payees, &payee_id, payee)
            .await,
    )
}

/// CAT-090; its facts, the category's and its payees', reach the window through the change
/// bus (ADR-002).
#[tauri::command(rename_all = "snake_case")]
pub async fn delete_category(
    use_case: State<'_, PayeeCategories>,
    categories: State<'_, Categories>,
    payees: State<'_, Payees>,
    transactions: State<'_, Transactions>,
    category_id: CategoryId,
) -> Result<(), CategoriesError> {
    use_case
        .delete_category(&categories, &payees, &transactions, &category_id)
        .await
}
