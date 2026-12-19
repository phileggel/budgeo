//! How the transactions domain reads and writes the database.

mod counts;
mod payment_methods;
mod transactions;

use std::collections::HashMap;
use std::future::Future;

use jiff::civil::Date;
use sqlx::SqlitePool;

use crate::context::transactions::domain::{
    AccountId, Amount, CategoryId, ListedTransaction, PayeeId, PaymentMethodBook, PaymentMethodId,
    Transaction, TransactionSums, Transfer,
};
use crate::context::transactions::error::TransactionsError;
use crate::logging;
use crate::unit_of_work::UnitOfWork;

/// Where the transactions and the payment methods are kept.
pub trait TransactionsRepository: Send + Sync {
    /// Whether the first payment methods were ever created (TRX-010).
    fn first_payment_methods_done(
        &self,
    ) -> impl Future<Output = Result<bool, TransactionsError>> + Send;

    /// Every payment method, in the order Budgeo created them.
    fn load_payment_methods(
        &self,
    ) -> impl Future<Output = Result<PaymentMethodBook, TransactionsError>> + Send;

    /// Writes what changed from `before` to `after` in its own database transaction: the
    /// payment methods created, renamed and deleted (TRX-150 to TRX-170).
    fn save_payment_methods_alone(
        &self,
        before: &PaymentMethodBook,
        after: &PaymentMethodBook,
    ) -> impl Future<Output = Result<(), TransactionsError>> + Send;

    /// Writes what changed from `before` to `after` on `work`, which the caller commits: the
    /// payment methods created, in their order, renamed and deleted; `first` also records that
    /// TRX-010 has run.
    fn save_payment_methods(
        &self,
        work: &mut UnitOfWork,
        before: &PaymentMethodBook,
        after: &PaymentMethodBook,
        first: bool,
    ) -> impl Future<Output = Result<(), TransactionsError>> + Send;

    /// Keeps new transactions with their transaction lines, in one database transaction of its
    /// own, recorded in the order given (TRX-040): the tests seed with it.
    fn add(
        &self,
        transactions: &[Transaction],
    ) -> impl Future<Output = Result<(), TransactionsError>> + Send;

    /// Keeps new transactions with their transaction lines on `work`, which the caller
    /// commits, recorded in the order given (TRX-040, TRX-225).
    fn add_in(
        &self,
        work: &mut UnitOfWork,
        transactions: &[Transaction],
    ) -> impl Future<Output = Result<(), TransactionsError>> + Send;

    /// Keeps new transfers on `work`, which the caller commits, their transactions kept before
    /// them (TRX-260).
    fn add_transfers_in(
        &self,
        work: &mut UnitOfWork,
        transfers: &[Transfer],
    ) -> impl Future<Output = Result<(), TransactionsError>> + Send;

    /// The number of transactions (IMP-012).
    fn transaction_count(&self) -> impl Future<Output = Result<u32, TransactionsError>> + Send;

    /// Removes every transaction, transaction line and transfer on `work`, which the caller
    /// commits (IMP-016).
    fn remove_every_transaction_in(
        &self,
        work: &mut UnitOfWork,
    ) -> impl Future<Output = Result<(), TransactionsError>> + Send;

    /// The sums of each account's transactions (ACC-330, ACC-340); an account with none is
    /// absent.
    fn sums_by_account(
        &self,
    ) -> impl Future<Output = Result<HashMap<AccountId, TransactionSums>, TransactionsError>> + Send;

    /// The sequence of the last transaction recorded; 0 with none (ACC-330).
    fn last_sequence(&self) -> impl Future<Output = Result<i64, TransactionsError>> + Send;

    /// For each account given with a date and a sequence, the sum of its transactions dated after
    /// that date, or of that date and recorded after the transaction of that sequence; an
    /// account with none is absent (ACC-330).
    fn sums_later_than(
        &self,
        valued: &[(AccountId, Date, i64)],
    ) -> impl Future<Output = Result<HashMap<AccountId, Amount>, TransactionsError>> + Send;

    /// Whether an account holds a transaction that is in no transfer (ACC-165).
    fn holds_plain_transactions(
        &self,
        account: &AccountId,
    ) -> impl Future<Output = Result<bool, TransactionsError>> + Send;

    /// An account's transactions in transaction order (TRX-040), each with its transaction
    /// lines in their order (TRX-225) and its running balance from `opening_balance` (TRX-050).
    fn listed(
        &self,
        account: &AccountId,
        opening_balance: Amount,
    ) -> impl Future<Output = Result<Vec<ListedTransaction>, TransactionsError>> + Send;

    /// The number of transactions each payee has (PAY-090); a payee with none is absent.
    fn counts_by_payee(
        &self,
    ) -> impl Future<Output = Result<HashMap<PayeeId, u32>, TransactionsError>> + Send;

    /// The number of transactions a payee has (PAY-090).
    fn count_of_payee(
        &self,
        payee: &PayeeId,
    ) -> impl Future<Output = Result<u32, TransactionsError>> + Send;

    /// The number of transactions each payment method has (TRX-180); one with none is absent.
    fn counts_by_payment_method(
        &self,
    ) -> impl Future<Output = Result<HashMap<PaymentMethodId, u32>, TransactionsError>> + Send;

    /// The number of transactions a payment method has (TRX-180).
    fn count_of_payment_method(
        &self,
        payment_method: &PaymentMethodId,
    ) -> impl Future<Output = Result<u32, TransactionsError>> + Send;

    /// The number of transactions filed under a category: those with a transaction line that
    /// has it (TRX-250, CAT-090).
    fn count_of_category(
        &self,
        category: &CategoryId,
    ) -> impl Future<Output = Result<u32, TransactionsError>> + Send;

    /// Gives every transaction that has `payee` the payee `kept` instead, and changes nothing
    /// else of it (TRX-070), on `work`, which the caller commits.
    fn move_payee(
        &self,
        work: &mut UnitOfWork,
        payee: &PayeeId,
        kept: &PayeeId,
    ) -> impl Future<Output = Result<(), TransactionsError>> + Send;
}

/// The transactions and payment methods in SQLite.
#[derive(Clone)]
pub struct SqliteTransactionsRepository {
    pool: SqlitePool,
}

impl SqliteTransactionsRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

/// A database error is a storage failure, logged by its kind alone, never by the database's
/// message, which could quote a stored value.
impl From<sqlx::Error> for TransactionsError {
    fn from(error: sqlx::Error) -> Self {
        let kind = logging::database_failure_kind(&error);
        tracing::error!(target: logging::STORAGE, kind, "a database call failed");
        TransactionsError::StorageFailure
    }
}

/// A stored value the core cannot read, named by its table and column (never its value).
fn corrupt(column: &'static str) -> TransactionsError {
    tracing::error!(target: logging::STORAGE, column, "a stored value cannot be read");
    TransactionsError::StorageFailure
}

// Each method is the one of its name in `payment_methods.rs`, `transactions.rs` or `counts.rs`.
impl TransactionsRepository for SqliteTransactionsRepository {
    async fn first_payment_methods_done(&self) -> Result<bool, TransactionsError> {
        Self::first_payment_methods_done(self).await
    }

    async fn load_payment_methods(&self) -> Result<PaymentMethodBook, TransactionsError> {
        Self::load_payment_methods(self).await
    }

    async fn save_payment_methods_alone(
        &self,
        before: &PaymentMethodBook,
        after: &PaymentMethodBook,
    ) -> Result<(), TransactionsError> {
        Self::save_payment_methods_alone(self, before, after).await
    }

    async fn save_payment_methods(
        &self,
        work: &mut UnitOfWork,
        before: &PaymentMethodBook,
        after: &PaymentMethodBook,
        first: bool,
    ) -> Result<(), TransactionsError> {
        Self::save_payment_methods(self, work, before, after, first).await
    }

    async fn add(&self, transactions: &[Transaction]) -> Result<(), TransactionsError> {
        Self::add(self, transactions).await
    }

    async fn add_in(
        &self,
        work: &mut UnitOfWork,
        transactions: &[Transaction],
    ) -> Result<(), TransactionsError> {
        Self::add_in(self, work, transactions).await
    }

    async fn add_transfers_in(
        &self,
        work: &mut UnitOfWork,
        transfers: &[Transfer],
    ) -> Result<(), TransactionsError> {
        Self::add_transfers_in(self, work, transfers).await
    }

    async fn transaction_count(&self) -> Result<u32, TransactionsError> {
        Self::transaction_count(self).await
    }

    async fn remove_every_transaction_in(
        &self,
        work: &mut UnitOfWork,
    ) -> Result<(), TransactionsError> {
        Self::remove_every_transaction_in(self, work).await
    }

    async fn sums_by_account(
        &self,
    ) -> Result<HashMap<AccountId, TransactionSums>, TransactionsError> {
        Self::sums_by_account(self).await
    }

    async fn last_sequence(&self) -> Result<i64, TransactionsError> {
        Self::last_sequence(self).await
    }

    async fn sums_later_than(
        &self,
        valued: &[(AccountId, Date, i64)],
    ) -> Result<HashMap<AccountId, Amount>, TransactionsError> {
        Self::sums_later_than(self, valued).await
    }

    async fn holds_plain_transactions(
        &self,
        account: &AccountId,
    ) -> Result<bool, TransactionsError> {
        Self::holds_plain_transactions(self, account).await
    }

    async fn listed(
        &self,
        account: &AccountId,
        opening_balance: Amount,
    ) -> Result<Vec<ListedTransaction>, TransactionsError> {
        Self::listed(self, account, opening_balance).await
    }

    async fn counts_by_payee(&self) -> Result<HashMap<PayeeId, u32>, TransactionsError> {
        Self::counts_by_payee(self).await
    }

    async fn count_of_payee(&self, payee: &PayeeId) -> Result<u32, TransactionsError> {
        Self::count_of_payee(self, payee).await
    }

    async fn counts_by_payment_method(
        &self,
    ) -> Result<HashMap<PaymentMethodId, u32>, TransactionsError> {
        Self::counts_by_payment_method(self).await
    }

    async fn count_of_payment_method(
        &self,
        payment_method: &PaymentMethodId,
    ) -> Result<u32, TransactionsError> {
        Self::count_of_payment_method(self, payment_method).await
    }

    async fn count_of_category(&self, category: &CategoryId) -> Result<u32, TransactionsError> {
        Self::count_of_category(self, category).await
    }

    async fn move_payee(
        &self,
        work: &mut UnitOfWork,
        payee: &PayeeId,
        kept: &PayeeId,
    ) -> Result<(), TransactionsError> {
        Self::move_payee(self, work, payee, kept).await
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
