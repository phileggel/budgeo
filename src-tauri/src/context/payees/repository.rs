//! How the payees domain reads and writes the database.

use std::collections::HashMap;
use std::future::Future;

use sqlx::SqlitePool;

use super::domain::{DefaultCategoryId, Payee, PayeeBook, PayeeId};
use super::error::PayeesError;
use crate::logging;
use crate::unit_of_work::UnitOfWork;

/// Where the payees are kept.
pub trait PayeesRepository: Send + Sync {
    /// Every payee.
    fn load(&self) -> impl Future<Output = Result<PayeeBook, PayeesError>> + Send;

    /// Writes what differs between `before`, as loaded, and `after`, in one transaction.
    fn save(
        &self,
        before: &PayeeBook,
        after: &PayeeBook,
    ) -> impl Future<Output = Result<(), PayeesError>> + Send;

    /// Writes what differs between `before`, as loaded, and `after` on `work`, which the caller
    /// commits.
    fn save_in(
        &self,
        work: &mut UnitOfWork,
        before: &PayeeBook,
        after: &PayeeBook,
    ) -> impl Future<Output = Result<(), PayeesError>> + Send;
}

/// The payees in SQLite.
#[derive(Clone)]
pub struct SqlitePayeesRepository {
    pool: SqlitePool,
}

impl SqlitePayeesRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

/// A database error is a storage failure, logged by its kind alone, never by the database's
/// message, which could quote a stored value.
impl From<sqlx::Error> for PayeesError {
    fn from(error: sqlx::Error) -> Self {
        let kind = logging::database_failure_kind(&error);
        tracing::error!(target: logging::STORAGE, kind, "a database call failed");
        PayeesError::StorageFailure
    }
}

impl PayeesRepository for SqlitePayeesRepository {
    async fn load(&self) -> Result<PayeeBook, PayeesError> {
        let payees = sqlx::query!(r#"SELECT payee_id, name, default_category_id, note FROM payee"#)
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|row| {
                Payee::restore(
                    PayeeId(row.payee_id),
                    row.name,
                    row.default_category_id.map(DefaultCategoryId),
                    row.note,
                )
            })
            .collect();
        Ok(PayeeBook::restore(payees))
    }

    async fn save(&self, before: &PayeeBook, after: &PayeeBook) -> Result<(), PayeesError> {
        let mut work = UnitOfWork::begin(&self.pool).await?;
        self.save_in(&mut work, before, after).await?;
        Ok(work.commit().await?)
    }

    async fn save_in(
        &self,
        work: &mut UnitOfWork,
        before: &PayeeBook,
        after: &PayeeBook,
    ) -> Result<(), PayeesError> {
        let kept: HashMap<&PayeeId, &Payee> =
            after.payees().iter().map(|new| (&new.id, new)).collect();
        let held: HashMap<&PayeeId, &Payee> =
            before.payees().iter().map(|old| (&old.id, old)).collect();
        for gone in before
            .payees()
            .iter()
            .filter(|old| !kept.contains_key(&old.id))
        {
            sqlx::query!("DELETE FROM payee WHERE payee_id = ?", gone.id.0)
                .execute(work.connection())
                .await?;
        }
        for payee in after
            .payees()
            .iter()
            .filter(|new| held.get(&new.id) != Some(new))
        {
            let category = payee.default_category_id.as_ref().map(|c| c.0.as_str());
            sqlx::query!(
                r#"INSERT INTO payee (payee_id, name, default_category_id, note)
                   VALUES (?, ?, ?, ?)
                   ON CONFLICT (payee_id) DO UPDATE SET
                       name = excluded.name,
                       default_category_id = excluded.default_category_id,
                       note = excluded.note"#,
                payee.id.0,
                payee.name,
                category,
                payee.note,
            )
            .execute(work.connection())
            .await?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "repository_tests.rs"]
mod tests;
