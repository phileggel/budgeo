//! How many transactions there are, and how many have a payee, a payment method or a category.

use std::collections::HashMap;

use super::{SqliteTransactionsRepository, corrupt};
use crate::context::transactions::domain::{CategoryId, PayeeId, PaymentMethodId};
use crate::context::transactions::error::TransactionsError;

fn count(value: i64, column: &'static str) -> Result<u32, TransactionsError> {
    u32::try_from(value).map_err(|_| corrupt(column))
}

impl SqliteTransactionsRepository {
    pub(super) async fn transaction_count(&self) -> Result<u32, TransactionsError> {
        let row = sqlx::query!(r#"SELECT COUNT(*) AS "count: i64" FROM "transaction""#)
            .fetch_one(&self.pool)
            .await?;
        count(row.count, "transaction count")
    }

    pub(super) async fn counts_by_payee(&self) -> Result<HashMap<PayeeId, u32>, TransactionsError> {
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

    pub(super) async fn count_of_payee(&self, payee: &PayeeId) -> Result<u32, TransactionsError> {
        let row = sqlx::query!(
            r#"SELECT COUNT(*) AS "transaction_count!: i64"
               FROM "transaction" WHERE payee_id = ?"#,
            payee.0
        )
        .fetch_one(&self.pool)
        .await?;
        count(row.transaction_count, "transaction.payee_id")
    }

    pub(super) async fn counts_by_payment_method(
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

    pub(super) async fn count_of_payment_method(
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

    pub(super) async fn count_of_category(
        &self,
        category: &CategoryId,
    ) -> Result<u32, TransactionsError> {
        let row = sqlx::query!(
            r#"SELECT COUNT(DISTINCT transaction_id) AS "transaction_count!: i64"
               FROM transaction_line WHERE category_id = ?"#,
            category.0
        )
        .fetch_one(&self.pool)
        .await?;
        count(row.transaction_count, "transaction_line.category_id")
    }
}
