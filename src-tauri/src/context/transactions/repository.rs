//! How the transactions domain reads and writes the database.

use std::collections::HashMap;
use std::future::Future;

use chrono::NaiveDate;
use sqlx::SqlitePool;

use super::domain::{
    AccountId, Amount, CategoryId, PayeeId, PaymentMethod, PaymentMethodBook, PaymentMethodId,
    Transaction, TransactionId, TransactionLine, TransactionStatus, TransactionSums,
};
use super::error::TransactionsError;
use crate::logging;
use crate::unit_of_work::UnitOfWork;

/// The setting that says TRX-010 has run: the first payment methods were created once.
const FIRST_PAYMENT_METHODS_DONE: &str = "first_payment_methods_done";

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

    /// Keeps new transactions, in one transaction, recorded in the order given (TRX-040). No
    /// rule creates a transaction yet (TRX-140): the tests seed with it; the entry (#21) and the
    /// import (#26) will.
    fn add(
        &self,
        transactions: &[Transaction],
    ) -> impl Future<Output = Result<(), TransactionsError>> + Send;

    /// The sums of each account's transactions (ACC-330, ACC-340); an account with none is
    /// absent.
    fn sums_by_account(
        &self,
    ) -> impl Future<Output = Result<HashMap<AccountId, TransactionSums>, TransactionsError>> + Send;

    /// An account's transactions in transaction order (TRX-040), each with its running
    /// balance from `opening_balance` (TRX-050).
    fn lines(
        &self,
        account: &AccountId,
        opening_balance: Amount,
    ) -> impl Future<Output = Result<Vec<TransactionLine>, TransactionsError>> + Send;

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

    /// The number of transactions filed under a category (CAT-090).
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

fn date(text: &str, column: &'static str) -> Result<NaiveDate, TransactionsError> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").map_err(|_| corrupt(column))
}

fn count(value: i64, column: &'static str) -> Result<u32, TransactionsError> {
    u32::try_from(value).map_err(|_| corrupt(column))
}

impl TransactionsRepository for SqliteTransactionsRepository {
    async fn first_payment_methods_done(&self) -> Result<bool, TransactionsError> {
        let row = sqlx::query!(
            r#"SELECT value FROM setting WHERE key = ?"#,
            FIRST_PAYMENT_METHODS_DONE
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.is_some())
    }

    async fn load_payment_methods(&self) -> Result<PaymentMethodBook, TransactionsError> {
        let payment_methods =
            sqlx::query!(r#"SELECT payment_method_id, name FROM payment_method ORDER BY sequence"#)
                .fetch_all(&self.pool)
                .await?
                .into_iter()
                .map(|row| PaymentMethod::restore(PaymentMethodId(row.payment_method_id), row.name))
                .collect();
        Ok(PaymentMethodBook::restore(payment_methods))
    }

    async fn save_payment_methods_alone(
        &self,
        before: &PaymentMethodBook,
        after: &PaymentMethodBook,
    ) -> Result<(), TransactionsError> {
        let mut work = UnitOfWork::begin(&self.pool).await?;
        self.save_payment_methods(&mut work, before, after, false)
            .await?;
        Ok(work.commit().await?)
    }

    async fn save_payment_methods(
        &self,
        work: &mut UnitOfWork,
        before: &PaymentMethodBook,
        after: &PaymentMethodBook,
        first: bool,
    ) -> Result<(), TransactionsError> {
        let was: HashMap<&PaymentMethodId, &PaymentMethod> = before
            .payment_methods()
            .iter()
            .map(|p| (&p.payment_method_id, p))
            .collect();
        let kept: HashMap<&PaymentMethodId, &PaymentMethod> = after
            .payment_methods()
            .iter()
            .map(|p| (&p.payment_method_id, p))
            .collect();
        for gone in before
            .payment_methods()
            .iter()
            .filter(|p| !kept.contains_key(&p.payment_method_id))
        {
            sqlx::query!(
                r#"DELETE FROM payment_method WHERE payment_method_id = ?"#,
                gone.payment_method_id.0
            )
            .execute(work.connection())
            .await?;
        }
        for renamed in after.payment_methods().iter().filter(|p| {
            was.get(&p.payment_method_id)
                .is_some_and(|old| old.name != p.name)
        }) {
            sqlx::query!(
                r#"UPDATE payment_method SET name = ? WHERE payment_method_id = ?"#,
                renamed.name,
                renamed.payment_method_id.0
            )
            .execute(work.connection())
            .await?;
        }
        for payment_method in after
            .payment_methods()
            .iter()
            .filter(|p| !was.contains_key(&p.payment_method_id))
        {
            sqlx::query!(
                r#"INSERT INTO payment_method (payment_method_id, name, sequence)
                   VALUES (?, ?, (SELECT COALESCE(MAX(sequence), 0) + 1 FROM payment_method))"#,
                payment_method.payment_method_id.0,
                payment_method.name,
            )
            .execute(work.connection())
            .await?;
        }
        if first {
            sqlx::query!(
                r#"INSERT OR REPLACE INTO setting (key, value) VALUES (?, 'yes')"#,
                FIRST_PAYMENT_METHODS_DONE
            )
            .execute(work.connection())
            .await?;
        }
        Ok(())
    }

    async fn add(&self, transactions: &[Transaction]) -> Result<(), TransactionsError> {
        let mut tx = self.pool.begin().await?;
        for transaction in transactions {
            let transaction_date = transaction.transaction_date.format("%Y-%m-%d").to_string();
            let value_date = transaction
                .value_date
                .map(|d| d.format("%Y-%m-%d").to_string());
            let payee = transaction.payee_id.as_ref().map(|p| p.0.as_str());
            let category = transaction.category_id.as_ref().map(|c| c.0.as_str());
            let payment_method = transaction.payment_method_id.as_ref().map(|p| p.0.as_str());
            let status = transaction.transaction_status.code();
            sqlx::query!(
                r#"INSERT INTO "transaction" (transaction_id, account_id, transaction_date,
                       value_date, payee_id, category_id, payment_method_id, amount,
                       transaction_status, cheque_number, note, sequence)
                   VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?,
                       (SELECT COALESCE(MAX(sequence), 0) + 1 FROM "transaction"))"#,
                transaction.id.0,
                transaction.account_id.0,
                transaction_date,
                value_date,
                payee,
                category,
                payment_method,
                transaction.amount.0,
                status,
                transaction.cheque_number,
                transaction.note,
            )
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn sums_by_account(
        &self,
    ) -> Result<HashMap<AccountId, TransactionSums>, TransactionsError> {
        let rows = sqlx::query!(
            r#"SELECT account_id,
                      SUM(amount) AS "all_amounts!: i64",
                      SUM(CASE WHEN transaction_status = 'reconciled' THEN amount ELSE 0 END)
                          AS "reconciled_amounts!: i64"
               FROM "transaction" GROUP BY account_id"#
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| {
                (
                    AccountId(row.account_id),
                    TransactionSums {
                        all: Amount(row.all_amounts),
                        reconciled: Amount(row.reconciled_amounts),
                    },
                )
            })
            .collect())
    }

    async fn lines(
        &self,
        account: &AccountId,
        opening_balance: Amount,
    ) -> Result<Vec<TransactionLine>, TransactionsError> {
        // TRX-040 and TRX-050 in one read, for TRV-060's time on 10,000 transactions: the
        // order is the account's index (transaction date, then the order recorded), and each
        // running balance the opening balance plus the sum of the amounts up to its line.
        let rows = sqlx::query!(
            r#"SELECT transaction_id, transaction_date, value_date, payee_id, category_id,
                      payment_method_id, amount, transaction_status, cheque_number, note,
                      ? + SUM(amount) OVER (
                          ORDER BY transaction_date, sequence
                          ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW
                      ) AS "running_balance!: i64"
               FROM "transaction"
               WHERE account_id = ?
               ORDER BY transaction_date, sequence"#,
            opening_balance.0,
            account.0
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|row| {
                Ok(TransactionLine {
                    transaction: Transaction::restore(
                        TransactionId(row.transaction_id),
                        account.clone(),
                        date(&row.transaction_date, "transaction.transaction_date")?,
                        row.value_date
                            .map(|d| date(&d, "transaction.value_date"))
                            .transpose()?,
                        row.payee_id.map(PayeeId),
                        row.category_id.map(CategoryId),
                        row.payment_method_id.map(PaymentMethodId),
                        Amount(row.amount),
                        TransactionStatus::from_code(&row.transaction_status)
                            .ok_or_else(|| corrupt("transaction.transaction_status"))?,
                        row.cheque_number,
                        row.note,
                    ),
                    running_balance: Amount(row.running_balance),
                })
            })
            .collect()
    }

    async fn counts_by_payee(&self) -> Result<HashMap<PayeeId, u32>, TransactionsError> {
        sqlx::query!(
            r#"SELECT payee_id AS "payee_id!", COUNT(*) AS "transaction_count!: i64"
               FROM "transaction" WHERE payee_id IS NOT NULL GROUP BY payee_id"#
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| {
            Ok((
                PayeeId(row.payee_id),
                count(row.transaction_count, "transaction.payee_id")?,
            ))
        })
        .collect()
    }

    async fn count_of_payee(&self, payee: &PayeeId) -> Result<u32, TransactionsError> {
        let row = sqlx::query!(
            r#"SELECT COUNT(*) AS "transaction_count!: i64"
               FROM "transaction" WHERE payee_id = ?"#,
            payee.0
        )
        .fetch_one(&self.pool)
        .await?;
        count(row.transaction_count, "transaction.payee_id")
    }

    async fn counts_by_payment_method(
        &self,
    ) -> Result<HashMap<PaymentMethodId, u32>, TransactionsError> {
        sqlx::query!(
            r#"SELECT payment_method_id AS "payment_method_id!", COUNT(*) AS "transaction_count!: i64"
               FROM "transaction" WHERE payment_method_id IS NOT NULL GROUP BY payment_method_id"#
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| {
            Ok((
                PaymentMethodId(row.payment_method_id),
                count(row.transaction_count, "transaction.payment_method_id")?,
            ))
        })
        .collect()
    }

    async fn count_of_payment_method(
        &self,
        payment_method: &PaymentMethodId,
    ) -> Result<u32, TransactionsError> {
        let row = sqlx::query!(
            r#"SELECT COUNT(*) AS "transaction_count!: i64"
               FROM "transaction" WHERE payment_method_id = ?"#,
            payment_method.0
        )
        .fetch_one(&self.pool)
        .await?;
        count(row.transaction_count, "transaction.payment_method_id")
    }

    async fn count_of_category(&self, category: &CategoryId) -> Result<u32, TransactionsError> {
        let row = sqlx::query!(
            r#"SELECT COUNT(*) AS "transaction_count!: i64"
               FROM "transaction" WHERE category_id = ?"#,
            category.0
        )
        .fetch_one(&self.pool)
        .await?;
        count(row.transaction_count, "transaction.category_id")
    }

    async fn move_payee(
        &self,
        work: &mut UnitOfWork,
        payee: &PayeeId,
        kept: &PayeeId,
    ) -> Result<(), TransactionsError> {
        sqlx::query!(
            r#"UPDATE "transaction" SET payee_id = ? WHERE payee_id = ?"#,
            kept.0,
            payee.0
        )
        .execute(work.connection())
        .await?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "repository_tests.rs"]
mod tests;
