//! Flow tests: the accounts service from input to stored result, on SQLite in memory.

use budgeo_lib::changes::{Change, ChangeBus};
use budgeo_lib::context::accounts::domain::{
    AccountValues, Amount, Fact, HolderId, Language, NewAccount,
};
use budgeo_lib::context::accounts::error::{AccountsError, Refusal};
use budgeo_lib::context::accounts::repository::AccountsRepository;
use budgeo_lib::context::accounts::repository::SqliteAccountsRepository;
use budgeo_lib::context::accounts::service::AccountsService;
use budgeo_lib::context::transactions::repository::SqliteTransactionsRepository;
use budgeo_lib::context::transactions::service::TransactionsService;
use budgeo_lib::unit_of_work::Storage;
use budgeo_lib::use_cases::first_start;
use jiff::civil::Date;
use sqlx::SqlitePool;
use sqlx::sqlite::SqlitePoolOptions;

async fn service() -> (AccountsService<SqliteAccountsRepository>, FirstStart) {
    service_on(&ChangeBus::default()).await
}

fn today() -> Date {
    Date::new(2026, 11, 28).unwrap()
}

#[tokio::test]
async fn test_acc030_first_start_runs_once() {
    let bus = ChangeBus::default();
    let (accounts, start) = service_on(&bus).await;
    let mut receiver = bus.subscribe();
    start.run(&accounts, Language::Fr).await;
    let Ok(Change::Accounts { facts, .. }) = receiver.try_recv() else {
        panic!("the first start publishes the accounts' facts first");
    };
    assert_eq!(facts.len(), 5);
    let _payment_methods = receiver.try_recv().unwrap();
    start.run(&accounts, Language::En).await;
    assert!(receiver.try_recv().is_err());
    let overview = accounts.accounts(&Default::default()).await.unwrap();
    assert_eq!(overview.account_groups.len(), 4);
    assert_eq!(overview.account_groups[0].name, "Courant");
}

#[tokio::test]
async fn test_acc030_first_start_after_everything_was_deleted_creates_nothing() {
    let (accounts, start) = service().await;
    start.run(&accounts, Language::Fr).await;
    for group in accounts.lists().await.unwrap().account_groups {
        accounts
            .delete_account_group(&group.account_group_id)
            .await
            .unwrap();
    }
    start.run(&accounts, Language::Fr).await;
    let lists = accounts.lists().await.unwrap();
    assert!(lists.account_groups.is_empty());
}

#[tokio::test]
async fn test_acc030_first_start_on_existing_data_is_noted_as_done() {
    let (accounts, start) = service().await;
    let (group, _) = accounts.create_account_group("Existant").await.unwrap();
    start.run(&accounts, Language::Fr).await;
    accounts.delete_account_group(&group).await.unwrap();
    start.run(&accounts, Language::Fr).await;
    let lists = accounts.lists().await.unwrap();
    assert!(lists.account_groups.is_empty());
}

#[tokio::test]
async fn test_acc150_account_created_is_stored_with_its_balances() {
    let (accounts, start) = service().await;
    start.run(&accounts, Language::Fr).await;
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
    let overview = accounts.accounts(&Default::default()).await.unwrap();
    assert_eq!(
        overview.account_groups[0].accounts[0].real_balance,
        Amount(248_650)
    );
    assert_eq!(overview.overall_total.bank_balance, Amount(248_650));
}

#[tokio::test]
async fn test_acc380_refused_change_leaves_the_stored_account_as_it_was() {
    let (accounts, start) = service().await;
    start.run(&accounts, Language::Fr).await;
    let lists = accounts.lists().await.unwrap();
    let account = NewAccount {
        name: "Courant".to_owned(),
        account_group_id: lists.account_groups[0].account_group_id.clone(),
        holder_ids: vec![lists.holders[0].holder_id.clone()],
        ..NewAccount::default()
    };
    let (id, _) = accounts.create_account(account, today()).await.unwrap();
    let before = accounts.accounts(&Default::default()).await.unwrap();
    let stored = &before.account_groups[0].accounts[0];
    let values = budgeo_lib::context::accounts::domain::AccountValues {
        name: "Quotidien".to_owned(),
        account_group_id: stored.account_group_id.clone(),
        account_type: stored.account_type,
        bank_id: None,
        holder_ids: vec![HolderId::new()],
        account_number: None,
        note: None,
        opening_date: stored.opening_date,
        opening_balance: stored.opening_balance,
        overdraft_limit: None,
        left_out_of_totals: false,
    };
    let refused = accounts.change_account(&id, values, false).await;
    assert_eq!(
        refused,
        Err(AccountsError::Refused {
            refusals: vec![Refusal::HolderUnknown]
        })
    );
    let after = accounts.accounts(&Default::default()).await.unwrap();
    assert_eq!(after, before);
}

async fn service_on(bus: &ChangeBus) -> (AccountsService<SqliteAccountsRepository>, FirstStart) {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    (
        AccountsService::new(SqliteAccountsRepository::new(pool.clone()), bus.clone()),
        FirstStart::on(&pool, bus),
    )
}

/// What the use case `first_start` needs besides the accounts: the transactions and the storage
/// on the same database.
struct FirstStart {
    transactions: TransactionsService<SqliteTransactionsRepository>,
    storage: Storage,
}

impl FirstStart {
    fn on(pool: &SqlitePool, bus: &ChangeBus) -> Self {
        Self {
            transactions: TransactionsService::new(
                SqliteTransactionsRepository::new(pool.clone()),
                bus.clone(),
            ),
            storage: Storage::new(pool.clone()),
        }
    }

    /// ACC-030 and TRX-010, as the window runs them when Budgeo starts.
    async fn run<A: AccountsRepository>(&self, accounts: &AccountsService<A>, language: Language) {
        first_start::prepare_first_start(&self.storage, accounts, &self.transactions, language)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn test_adr002_saved_change_publishes_its_facts_on_the_bus() {
    let bus = ChangeBus::default();
    let mut receiver = bus.subscribe();
    let (accounts, _) = service_on(&bus).await;
    accounts.create_account_group("Épargne").await.unwrap();
    let published = receiver.try_recv().expect("a change is published");
    assert_eq!(
        published,
        Change::Accounts {
            account_id: None,
            facts: vec![Fact::AccountGroupCreated]
        }
    );
}

#[tokio::test]
async fn test_adr002_refused_or_empty_change_publishes_nothing() {
    let bus = ChangeBus::default();
    let mut receiver = bus.subscribe();
    let (accounts, start) = service_on(&bus).await;
    assert!(accounts.create_account_group("  ").await.is_err());
    start.run(&accounts, Language::Fr).await;
    let _first_account_groups = receiver.try_recv().unwrap();
    let _first_payment_methods = receiver.try_recv().unwrap();
    // A second first start changes nothing, so it publishes nothing.
    start.run(&accounts, Language::Fr).await;
    assert!(receiver.try_recv().is_err());
}

#[tokio::test]
async fn test_uxc190_checked_values_are_neither_stored_nor_published() {
    let bus = ChangeBus::default();
    let (accounts, start) = service_on(&bus).await;
    start.run(&accounts, Language::Fr).await;
    let mut receiver = bus.subscribe();
    let lists = accounts.lists().await.unwrap();
    let values = AccountValues {
        name: "Compte courant".to_owned(),
        account_group_id: lists.account_groups[0].account_group_id.clone(),
        account_type: Default::default(),
        bank_id: None,
        holder_ids: vec![],
        account_number: None,
        note: None,
        opening_date: today(),
        opening_balance: Amount(0),
        overdraft_limit: None,
        left_out_of_totals: false,
    };
    assert_eq!(
        accounts.check_account(None, values.clone(), false).await,
        Ok(())
    );
    let refused = AccountValues {
        name: " ".to_owned(),
        ..values
    };
    assert!(matches!(
        accounts.check_account(None, refused, false).await,
        Err(AccountsError::Refused { .. })
    ));
    let overview = accounts.accounts(&Default::default()).await.unwrap();
    assert!(
        overview
            .account_groups
            .iter()
            .all(|g| g.accounts.is_empty())
    );
    assert!(receiver.try_recv().is_err());
}
