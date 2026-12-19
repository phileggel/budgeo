//! What several flow tests share. Each test file is a crate of its own, and uses a part of it.
#![allow(
    dead_code,
    reason = "a test file that does not use an item sees it as dead"
)]

use budgeo_lib::changes::Change;
use budgeo_lib::context::transactions::domain::Transaction;
use budgeo_lib::context::transactions::error::TransactionsError;
use budgeo_lib::context::transactions::repository::{
    SqliteTransactionsRepository, TransactionsRepository,
};
use budgeo_lib::unit_of_work::UnitOfWork;
use jiff::civil::Date;
use sqlx::SqlitePool;
use sqlx::sqlite::SqlitePoolOptions;
use tokio::sync::broadcast::Receiver;

/// A database in memory that holds nothing, not even a table.
pub async fn empty_database() -> SqlitePool {
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("an in-memory database")
}

/// A database in memory with every migration applied.
pub async fn database() -> SqlitePool {
    let pool = empty_database().await;
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("the migrations apply");
    pool
}

/// A date written `YYYY-MM-DD`.
pub fn day(text: &str) -> Date {
    text.parse().expect("a date")
}

/// The changes published since the last call.
pub fn published(receiver: &mut Receiver<Change>) -> Vec<Change> {
    std::iter::from_fn(|| receiver.try_recv().ok()).collect()
}

/// Puts transactions in the database as they are given, past the rules of the service.
pub struct Seed(pub SqlitePool);

impl Seed {
    pub async fn add(&self, transactions: &[Transaction]) -> Result<(), TransactionsError> {
        let mut work = UnitOfWork::begin(&self.0).await?;
        SqliteTransactionsRepository::new(self.0.clone())
            .add_in(&mut work, transactions)
            .await?;
        Ok(work.commit().await?)
    }
}
