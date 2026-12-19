//! The payment methods in SQLite.

use std::collections::HashMap;

use super::SqliteTransactionsRepository;
use crate::context::transactions::domain::{PaymentMethod, PaymentMethodBook, PaymentMethodId};
use crate::context::transactions::error::TransactionsError;
use crate::unit_of_work::UnitOfWork;

/// The setting that says TRX-010 has run: the first payment methods were created once.
const FIRST_PAYMENT_METHODS_DONE: &str = "first_payment_methods_done";

impl SqliteTransactionsRepository {
    pub(super) async fn first_payment_methods_done(&self) -> Result<bool, TransactionsError> {
        let row = sqlx::query!(
            r#"SELECT value FROM setting WHERE key = ?"#,
            FIRST_PAYMENT_METHODS_DONE
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.is_some())
    }

    pub(super) async fn load_payment_methods(
        &self,
    ) -> Result<PaymentMethodBook, TransactionsError> {
        let payment_methods =
            sqlx::query!(r#"SELECT payment_method_id, name FROM payment_method ORDER BY sequence"#)
                .fetch_all(&self.pool)
                .await?
                .into_iter()
                .map(|row| PaymentMethod::restore(PaymentMethodId(row.payment_method_id), row.name))
                .collect();
        Ok(PaymentMethodBook::restore(payment_methods))
    }

    pub(super) async fn save_payment_methods_alone(
        &self,
        before: &PaymentMethodBook,
        after: &PaymentMethodBook,
    ) -> Result<(), TransactionsError> {
        let mut work = UnitOfWork::begin(&self.pool).await?;
        self.save_payment_methods(&mut work, before, after, false)
            .await?;
        Ok(work.commit().await?)
    }

    pub(super) async fn save_payment_methods(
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
}
