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
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::context::payees::domain::{DefaultCategoryId, PayeeValues};

    async fn repository() -> SqlitePayeesRepository {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("an in-memory database");
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("the migrations apply");
        SqlitePayeesRepository::new(pool)
    }

    #[tokio::test]
    async fn test_payees_saved_are_loaded_as_they_were() {
        let repository = repository().await;
        let empty = repository.load().await.expect("loaded");
        let food = DefaultCategoryId("category-alimentation".to_owned());
        let categories: HashSet<_> = [food.clone()].into_iter().collect();
        let mut after = empty.clone();
        let baker = PayeeValues {
            name: "Boulangerie Brindille".to_owned(),
            default_category_id: Some(food),
            note: Some("pain du dimanche".to_owned()),
        };
        after.create(baker, &categories).expect("admitted");
        let insurer = PayeeValues {
            name: "Assurance Hêtre".to_owned(),
            ..PayeeValues::default()
        };
        after.create(insurer, &categories).expect("admitted");
        repository.save(&empty, &after).await.expect("saved");
        let loaded = repository.load().await.expect("loaded");
        assert_eq!(loaded.summaries(|_| 0), after.summaries(|_| 0));
    }

    #[tokio::test]
    async fn test_payees_changed_merged_and_deleted_are_saved() {
        let repository = repository().await;
        let empty = repository.load().await.expect("loaded");
        let none = HashSet::new();
        let mut first = empty.clone();
        let mut create = |name: &str| {
            let values = PayeeValues {
                name: name.to_owned(),
                ..PayeeValues::default()
            };
            first.create(values, &none).expect("admitted").0
        };
        let baker = create("Boulangerie Brindille");
        let insurer = create("Assurance Hêtre");
        let garage = create("Garage Quartz");
        repository.save(&empty, &first).await.expect("saved");
        let mut second = first.clone();
        let changed = PayeeValues {
            name: "Garage du Quartz".to_owned(),
            default_category_id: None,
            note: Some("pneus".to_owned()),
        };
        second.change(&garage, changed, &none).expect("admitted");
        second.merge(&baker, &insurer).expect("merged");
        second.delete(&insurer, 0).expect("deleted");
        repository.save(&first, &second).await.expect("saved");
        let loaded = repository.load().await.expect("loaded");
        assert_eq!(loaded.summaries(|_| 0), second.summaries(|_| 0));
        assert_eq!(loaded.payees().len(), 1);
    }
}
