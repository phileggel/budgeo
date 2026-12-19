use super::*;
use crate::context::accounts::domain::{Language, NewAccount};
use crate::logging::captured;
use sqlx::sqlite::SqlitePoolOptions;

#[test]
fn test_unreadable_value_is_logged_by_its_column_and_is_a_storage_failure() {
    let mut failure = None;
    let log = captured(|| failure = Some(corrupt("account.account_type")));
    assert_eq!(failure, Some(AccountsError::StorageFailure));
    assert!(log.contains("storage"), "{log}");
    assert!(log.contains("account.account_type"), "{log}");
}

#[test]
fn test_database_error_is_logged_and_is_a_storage_failure() {
    let mut failure = None;
    let log = captured(|| failure = Some(AccountsError::from(sqlx::Error::RowNotFound)));
    assert_eq!(failure, Some(AccountsError::StorageFailure));
    assert!(log.contains("storage"), "{log}");
    assert!(log.contains("no row found"), "{log}");
}

#[tokio::test]
async fn test_database_error_is_logged_by_its_kind_never_by_a_stored_value() {
    let repository = repository().await;
    let insert = "INSERT INTO bank (bank_id, name) VALUES ('b', 'Banque Zéphyr-4711')";
    sqlx::query(insert).execute(&repository.pool).await.unwrap();
    let error = sqlx::query(insert)
        .execute(&repository.pool)
        .await
        .unwrap_err();
    let mut failure = None;
    let log = captured(|| failure = Some(AccountsError::from(error)));
    assert_eq!(failure, Some(AccountsError::StorageFailure));
    assert!(log.contains("UniqueViolation"), "{log}");
    assert!(!log.contains("Zéphyr"), "{log}");
}

async fn repository() -> SqliteAccountsRepository {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    SqliteAccountsRepository::new(pool)
}

fn today() -> Date {
    Date::new(2026, 11, 28).unwrap()
}

#[tokio::test]
async fn test_repository_saved_book_loads_back_the_same() {
    let repository = repository().await;
    let empty = AccountBook::default();
    let mut book = empty.clone();
    book.first_start(Language::Fr);
    let (bank, _) = book.create_bank("Banque Alpha").unwrap();
    let (camille, _) = book.create_holder("Camille").unwrap();
    let account = NewAccount {
        name: "Joint".to_owned(),
        account_group_id: book.account_groups[0].id.clone(),
        holder_ids: vec![camille, book.holders[0].id.clone()],
        bank_id: Some(bank),
        account_number: Some("FR76 0000".to_owned()),
        note: Some("Note".to_owned()),
        overdraft_limit: Some(Amount(80_000)),
        opening_balance: Some(Amount(-1_234)),
        ..NewAccount::default()
    };
    book.create_account(account, today()).unwrap();
    repository.save(&empty, &book, true).await.unwrap();
    let mut loaded = repository.load().await.unwrap();
    let mut expected = book.clone();
    for each in [&mut loaded, &mut expected] {
        each.account_groups.sort_by_key(|g| g.position);
        each.banks.sort_by(|a, b| a.id.cmp(&b.id));
        each.holders.sort_by(|a, b| a.id.cmp(&b.id));
    }
    assert_eq!(loaded, expected);
    let done = repository.first_start_done().await.unwrap();
    assert!(done);
}

#[tokio::test]
async fn test_acc200_account_with_no_holder_loads_back_with_none() {
    let repository = repository().await;
    let empty = AccountBook::default();
    let mut book = empty.clone();
    book.first_start(Language::Fr);
    let account = NewAccount {
        name: "Livret".to_owned(),
        account_group_id: book.account_groups[0].id.clone(),
        holder_ids: vec![],
        ..NewAccount::default()
    };
    let (id, _) = book.create_account(account, today()).unwrap();
    repository.save(&empty, &book, true).await.unwrap();
    let loaded = repository.load().await.unwrap();
    let holders = loaded.account(&id).map(|a| a.holder_ids.clone());
    assert_eq!(holders, Some(vec![]));
}

#[tokio::test]
async fn test_repository_deleted_items_are_gone_after_save() {
    let repository = repository().await;
    let empty = AccountBook::default();
    let mut book = empty.clone();
    book.first_start(Language::En);
    let (bank, _) = book.create_bank("Bank").unwrap();
    repository.save(&empty, &book, false).await.unwrap();
    let before = repository.load().await.unwrap();
    let mut after = before.clone();
    after.delete_bank(&bank).unwrap();
    let second = after.account_groups[1].id.clone();
    after.delete_account_group(&second).unwrap();
    repository.save(&before, &after, false).await.unwrap();
    let loaded = repository.load().await.unwrap();
    assert!(loaded.banks.is_empty());
    assert_eq!(loaded.account_groups.len(), 3);
    let done = repository.first_start_done().await.unwrap();
    assert!(!done);
}
