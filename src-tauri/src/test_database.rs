//! The database of the repositories' own tests.

use sqlx::SqlitePool;
use sqlx::sqlite::SqlitePoolOptions;

/// A database in memory with every migration applied.
pub(crate) async fn database() -> SqlitePool {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("an in-memory database");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("the migrations apply");
    pool
}
