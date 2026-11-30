//! The transactions domain's commands that need no other domain
//! (`docs/contracts/transactions-contract.md`); `get_account_transactions` is the use case
//! `account_transactions`'s.

use tauri::State;

use super::domain::PaymentMethod;
use super::error::TransactionsError;
use super::repository::SqliteTransactionsRepository;
use super::service::TransactionsService;

/// The transactions service the window's commands share.
pub type Transactions = TransactionsService<SqliteTransactionsRepository>;

/// TRX-010: the payment methods, in the order Budgeo created them, for the names the window
/// shows beside each transaction's payment method.
#[tauri::command(rename_all = "snake_case")]
pub async fn get_payment_methods(
    transactions: State<'_, Transactions>,
) -> Result<Vec<PaymentMethod>, TransactionsError> {
    transactions.payment_methods().await
}
