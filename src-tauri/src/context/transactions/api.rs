//! The transactions domain's commands that need no other domain
//! (`docs/contracts/transactions-contract.md`); `get_account_transactions` is the use case
//! `account_transactions`'s.

use tauri::State;

use super::domain::{PaymentMethodId, PaymentMethodSummary};
use super::error::TransactionsError;
use super::repository::SqliteTransactionsRepository;
use super::service::TransactionsService;

/// The transactions service the window's commands share.
pub type Transactions = TransactionsService<SqliteTransactionsRepository>;

/// TRX-190: the payment methods, in the order Budgeo created them, each with its transaction
/// count: the names the window shows beside each transaction, and the lists dialog's tab.
#[tauri::command(rename_all = "snake_case")]
pub async fn get_payment_methods(
    transactions: State<'_, Transactions>,
) -> Result<Vec<PaymentMethodSummary>, TransactionsError> {
    transactions.payment_methods().await
}

/// TRX-150.
#[tauri::command(rename_all = "snake_case")]
pub async fn create_payment_method(
    transactions: State<'_, Transactions>,
    name: String,
) -> Result<PaymentMethodId, TransactionsError> {
    transactions
        .create_payment_method(&name)
        .await
        .map(|(id, _facts)| id)
}

/// TRX-160, TRX-200, TRX-210.
#[tauri::command(rename_all = "snake_case")]
pub async fn rename_payment_method(
    transactions: State<'_, Transactions>,
    payment_method_id: PaymentMethodId,
    name: String,
) -> Result<(), TransactionsError> {
    transactions
        .rename_payment_method(&payment_method_id, &name)
        .await
        .map(|((), _facts)| ())
}

/// TRX-170, TRX-180, TRX-210.
#[tauri::command(rename_all = "snake_case")]
pub async fn delete_payment_method(
    transactions: State<'_, Transactions>,
    payment_method_id: PaymentMethodId,
) -> Result<(), TransactionsError> {
    transactions
        .delete_payment_method(&payment_method_id)
        .await
        .map(|((), _facts)| ())
}
