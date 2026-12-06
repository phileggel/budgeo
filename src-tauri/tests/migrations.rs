//! Storage tests of the migrations that change stored values, on a database in memory.

use sqlx::SqlitePool;
use sqlx::sqlite::SqlitePoolOptions;

/// The migration that takes the amounts from whole cents to five decimals (ACC-010, #143).
const FIVE_DECIMALS: &str = "20261206000001_amounts_five_decimals.sql";

/// The migrations' files, by name, which is their order.
fn migrations() -> Vec<(String, String)> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/migrations");
    let mut files: Vec<(String, String)> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(&path).unwrap())
        })
        .collect();
    files.sort();
    files
}

/// A database in memory with every migration before the one named applied.
async fn migrated_before(name: &str) -> SqlitePool {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    for (_, sql) in migrations()
        .into_iter()
        .filter(|(file, _)| file.as_str() < name)
    {
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
            .execute(&pool)
            .await
            .unwrap();
    }
    pool
}

/// Applies the one migration named.
async fn migrate(pool: &SqlitePool, name: &str) {
    let (_, sql) = migrations()
        .into_iter()
        .find(|(file, _)| file == name)
        .expect("the migration exists");
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn test_acc010_amounts_stored_in_cents_are_multiplied_by_a_thousand_when_migrated() {
    let pool = migrated_before(FIVE_DECIMALS).await;
    // Invented data, as the earlier versions stored it: whole cents.
    sqlx::raw_sql(
        r#"
        INSERT INTO account_group (account_group_id, name, position)
        VALUES ('g1', 'Courant', 1);
        INSERT INTO account (account_id, name, account_group_id, position, account_type,
            opening_date, opening_balance, overdraft_limit, left_out_of_totals, account_state)
        VALUES
            ('a1', 'Compte courant', 'g1', 1, 'current', '2026-01-01', 125040, 50000, 0, 'open'),
            ('a2', 'Livret', 'g1', 2, 'savings', '2026-01-01', -1, NULL, 0, 'open');
        INSERT INTO "transaction" (transaction_id, account_id, transaction_date, amount,
            transaction_status, sequence)
        VALUES
            ('t1', 'a1', '2026-01-02', -1524, 'entered', 1),
            ('t2', 'a1', '2026-01-03', 0, 'entered', 2);
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();

    migrate(&pool, FIVE_DECIMALS).await;

    let accounts: Vec<(i64, Option<i64>)> =
        sqlx::query_as("SELECT opening_balance, overdraft_limit FROM account ORDER BY account_id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(accounts, [(125_040_000, Some(50_000_000)), (-1_000, None)]);
    let transactions: Vec<(i64,)> =
        sqlx::query_as(r#"SELECT amount FROM "transaction" ORDER BY sequence"#)
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(transactions, [(-1_524_000,), (0,)]);
}
