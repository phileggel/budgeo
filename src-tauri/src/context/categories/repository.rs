//! How the categories domain reads and writes the database.

use std::future::Future;

use sqlx::SqlitePool;

use super::domain::{Category, CategoryId, CategoryTree, Kind, Unrestorable};
use super::error::CategoriesError;
use crate::logging;
use crate::unit_of_work::UnitOfWork;

/// Where the category tree is kept.
pub trait CategoriesRepository: Send + Sync {
    /// The whole category tree.
    fn load(&self) -> impl Future<Output = Result<CategoryTree, CategoriesError>> + Send;

    /// Writes what differs between `before`, as loaded, and `after`, in one transaction.
    fn save(
        &self,
        before: &CategoryTree,
        after: &CategoryTree,
    ) -> impl Future<Output = Result<(), CategoriesError>> + Send;

    /// Writes what differs between `before`, as loaded, and `after` on `work`, which the caller
    /// commits.
    fn save_in(
        &self,
        work: &mut UnitOfWork,
        before: &CategoryTree,
        after: &CategoryTree,
    ) -> impl Future<Output = Result<(), CategoriesError>> + Send;
}

/// The category tree in SQLite.
#[derive(Clone)]
pub struct SqliteCategoriesRepository {
    pool: SqlitePool,
}

impl SqliteCategoriesRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

/// A stored value the core cannot read, named by its table and column (never its value).
fn corrupt(column: &'static str) -> CategoriesError {
    tracing::error!(target: logging::STORAGE, column, "a stored value cannot be read");
    CategoriesError::StorageFailure
}

/// A database error is a storage failure, logged by its kind alone, never by the database's
/// message, which could quote a stored value.
impl From<sqlx::Error> for CategoriesError {
    fn from(error: sqlx::Error) -> Self {
        let kind = logging::database_failure_kind(&error);
        tracing::error!(target: logging::STORAGE, kind, "a database call failed");
        CategoriesError::StorageFailure
    }
}

impl From<Unrestorable> for CategoriesError {
    fn from(Unrestorable(column): Unrestorable) -> Self {
        corrupt(column)
    }
}

impl CategoriesRepository for SqliteCategoriesRepository {
    async fn load(&self) -> Result<CategoryTree, CategoriesError> {
        let categories = sqlx::query!(
            r#"SELECT category_id, name, kind, category_group_id, position FROM category"#
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| {
            let kind = Kind::parse(&row.kind).ok_or_else(|| corrupt("category.kind"))?;
            let position = u32::try_from(row.position).map_err(|_| corrupt("category.position"))?;
            Ok(Category::restore(
                CategoryId(row.category_id),
                row.name,
                kind,
                row.category_group_id.map(CategoryId),
                position,
            )?)
        })
        .collect::<Result<Vec<_>, CategoriesError>>()?;
        Ok(CategoryTree::restore(categories)?)
    }

    async fn save(
        &self,
        before: &CategoryTree,
        after: &CategoryTree,
    ) -> Result<(), CategoriesError> {
        let mut work = UnitOfWork::begin(&self.pool).await?;
        self.save_in(&mut work, before, after).await?;
        Ok(work.commit().await?)
    }

    async fn save_in(
        &self,
        work: &mut UnitOfWork,
        before: &CategoryTree,
        after: &CategoryTree,
    ) -> Result<(), CategoriesError> {
        for gone in before
            .categories()
            .iter()
            .filter(|old| !after.categories().iter().any(|new| new.id == old.id))
        {
            sqlx::query!("DELETE FROM category WHERE category_id = ?", gone.id.0)
                .execute(work.connection())
                .await?;
        }
        for category in after
            .categories()
            .iter()
            .filter(|new| !before.categories().contains(new))
        {
            let kind = category.kind.as_str();
            let group = category.group.as_ref().map(|g| g.0.as_str());
            let position = i64::from(category.position);
            sqlx::query!(
                r#"INSERT INTO category (category_id, name, kind, category_group_id, position)
                   VALUES (?, ?, ?, ?, ?)
                   ON CONFLICT (category_id) DO UPDATE SET
                       name = excluded.name,
                       kind = excluded.kind,
                       category_group_id = excluded.category_group_id,
                       position = excluded.position"#,
                category.id.0,
                category.name,
                kind,
                group,
                position,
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
