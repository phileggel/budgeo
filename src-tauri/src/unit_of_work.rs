//! The unit of work (`docs/backend-rules.md` § Contexts and use cases): one SQLite transaction
//! that the repositories of several contexts write on, saved or dropped as one. It knows no
//! domain: a use case has each context write its own change on it, then commits it.

use sqlx::{Sqlite, SqliteConnection, SqlitePool, Transaction};

/// Where the use cases begin their units of work: the database the repositories use.
#[derive(Clone)]
pub struct Storage {
    pool: SqlitePool,
}

impl Storage {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn begin(&self) -> Result<UnitOfWork, sqlx::Error> {
        UnitOfWork::begin(&self.pool).await
    }
}

/// The writes of one operation, on one transaction: committed, they are all saved; dropped
/// without a commit, none is.
pub struct UnitOfWork {
    transaction: Transaction<'static, Sqlite>,
}

impl UnitOfWork {
    pub async fn begin(pool: &SqlitePool) -> Result<Self, sqlx::Error> {
        Ok(Self {
            transaction: pool.begin().await?,
        })
    }

    /// What a repository writes on.
    pub fn connection(&mut self) -> &mut SqliteConnection {
        &mut self.transaction
    }

    pub async fn commit(self) -> Result<(), sqlx::Error> {
        self.transaction.commit().await
    }
}
