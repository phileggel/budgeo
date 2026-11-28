//! Flow tests: the accounts service from input to stored result, on SQLite in memory.

use budgeo_lib::context::accounts::domain::{Amount, Fact, Language, NewAccount};
use budgeo_lib::context::accounts::error::{AccountsError, Refusal};
use budgeo_lib::context::accounts::repository::SqliteAccountsRepository;
use budgeo_lib::context::accounts::service::AccountsService;
use chrono::NaiveDate;
use sqlx::sqlite::SqlitePoolOptions;

async fn service() -> AccountsService<SqliteAccountsRepository> {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    AccountsService::new(SqliteAccountsRepository::new(pool))
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 28).unwrap()
}

#[tokio::test]
async fn test_acc030_first_start_runs_once() {
    let accounts = service().await;
    let facts = accounts.prepare_first_start(Language::Fr).await.unwrap();
    assert_eq!(facts.len(), 5);
    let again = accounts.prepare_first_start(Language::En).await.unwrap();
    assert!(again.is_empty());
    let overview = accounts.accounts().await.unwrap();
    assert_eq!(overview.account_groups.len(), 4);
    assert_eq!(overview.account_groups[0].name, "Courant");
}

#[tokio::test]
async fn test_acc030_first_start_after_everything_was_deleted_creates_nothing() {
    let accounts = service().await;
    accounts.prepare_first_start(Language::Fr).await.unwrap();
    for group in accounts.lists().await.unwrap().account_groups {
        accounts
            .delete_account_group(&group.account_group_id)
            .await
            .unwrap();
    }
    accounts.prepare_first_start(Language::Fr).await.unwrap();
    let lists = accounts.lists().await.unwrap();
    assert!(lists.account_groups.is_empty());
}

#[tokio::test]
async fn test_acc150_account_created_is_stored_with_its_balances() {
    let accounts = service().await;
    accounts.prepare_first_start(Language::Fr).await.unwrap();
    let lists = accounts.lists().await.unwrap();
    let account = NewAccount {
        name: "Compte courant".to_owned(),
        account_group_id: lists.account_groups[0].account_group_id.clone(),
        holder_ids: vec![lists.holders[0].holder_id.clone()],
        opening_balance: Some(Amount(248_650)),
        ..NewAccount::default()
    };
    let (_, facts) = accounts.create_account(account, today()).await.unwrap();
    assert_eq!(facts, [Fact::AccountCreated]);
    let overview = accounts.accounts().await.unwrap();
    assert_eq!(
        overview.account_groups[0].accounts[0].real_balance,
        Amount(248_650)
    );
    assert_eq!(overview.overall_total.bank_balance, Amount(248_650));
}

#[tokio::test]
async fn test_acc380_refused_change_leaves_the_stored_account_as_it_was() {
    let accounts = service().await;
    accounts.prepare_first_start(Language::Fr).await.unwrap();
    let lists = accounts.lists().await.unwrap();
    let account = NewAccount {
        name: "Courant".to_owned(),
        account_group_id: lists.account_groups[0].account_group_id.clone(),
        holder_ids: vec![lists.holders[0].holder_id.clone()],
        ..NewAccount::default()
    };
    let (id, _) = accounts.create_account(account, today()).await.unwrap();
    let before = accounts.accounts().await.unwrap();
    let stored = &before.account_groups[0].accounts[0];
    let values = budgeo_lib::context::accounts::domain::AccountValues {
        name: "Quotidien".to_owned(),
        account_group_id: stored.account_group_id.clone(),
        account_type: stored.account_type,
        bank_id: None,
        holder_ids: vec![],
        account_number: None,
        note: None,
        opening_date: stored.opening_date,
        opening_balance: stored.opening_balance,
        overdraft_limit: None,
        left_out_of_totals: false,
    };
    let refused = accounts.change_account(&id, values).await;
    assert_eq!(
        refused,
        Err(AccountsError::Refused {
            refusals: vec![Refusal::NoHolder]
        })
    );
    let after = accounts.accounts().await.unwrap();
    assert_eq!(after, before);
}
