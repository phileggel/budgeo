//! Flow tests: the transactions and the use cases that span them and another domain (an
//! account's balances and its transactions, a payee's transactions, a category's, the first
//! start), from input to stored result, on SQLite in memory. Transactions are seeded through
//! the repository: only the migration creates them (TRX-140, `tests/migration.rs`).

use std::time::{Duration, Instant};

use budgeo_lib::changes::{Change, ChangeBus};
use budgeo_lib::context::accounts::domain::{
    AccountId, AccountState, Amount, Fact as AccountsFact, Language, NewAccount,
};
use budgeo_lib::context::accounts::repository::SqliteAccountsRepository;
use budgeo_lib::context::accounts::service::AccountsService;
use budgeo_lib::context::categories::domain::{CategoryId, Kind, Place};
use budgeo_lib::context::categories::error::CategoriesError;
use budgeo_lib::context::categories::repository::SqliteCategoriesRepository;
use budgeo_lib::context::categories::service::CategoriesService;
use budgeo_lib::context::payees::domain::{Fact as PayeesFact, PayeeId, PayeeSummary, PayeeValues};
use budgeo_lib::context::payees::error::PayeesError;
use budgeo_lib::context::payees::repository::SqlitePayeesRepository;
use budgeo_lib::context::payees::service::PayeesService;
use budgeo_lib::context::transactions::domain::{
    self as trx, Fact as TransactionsFact, Transaction, TransactionId, TransactionStatus,
};
use budgeo_lib::context::transactions::error::{Refusal as TransactionRefusal, TransactionsError};
use budgeo_lib::context::transactions::repository::{
    SqliteTransactionsRepository, TransactionsRepository,
};
use budgeo_lib::context::transactions::service::TransactionsService;
use budgeo_lib::unit_of_work::Storage;
use budgeo_lib::use_cases::payee_categories::PayeeCategories;
use budgeo_lib::use_cases::payee_transactions::PayeeTransactions;
use budgeo_lib::use_cases::{account_balances, account_transactions, first_start};
use jiff::civil::Date;
use sqlx::SqlitePool;
use sqlx::sqlite::SqlitePoolOptions;
use tokio::sync::broadcast::Receiver;

type Accounts = AccountsService<SqliteAccountsRepository>;
type Categories = CategoriesService<SqliteCategoriesRepository>;
type Payees = PayeesService<SqlitePayeesRepository>;
type Transactions = TransactionsService<SqliteTransactionsRepository>;

/// Every service on one database, as the application starts them, and the repository the
/// tests seed transactions with.
struct Core {
    bus: ChangeBus,
    accounts: Accounts,
    categories: Categories,
    payees: Payees,
    transactions: Transactions,
    seed: SqliteTransactionsRepository,
    pool: SqlitePool,
    storage: Storage,
}

async fn core() -> Core {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("an in-memory database");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("the migrations apply");
    let bus = ChangeBus::default();
    let accounts = AccountsService::new(SqliteAccountsRepository::new(pool.clone()), bus.clone());
    let transactions =
        TransactionsService::new(SqliteTransactionsRepository::new(pool.clone()), bus.clone());
    let storage = Storage::new(pool.clone());
    first_start::prepare_first_start(&storage, &accounts, &transactions, Language::Fr)
        .await
        .expect("started");
    Core {
        accounts,
        categories: CategoriesService::new(
            SqliteCategoriesRepository::new(pool.clone()),
            bus.clone(),
        ),
        payees: PayeesService::new(SqlitePayeesRepository::new(pool.clone()), bus.clone()),
        transactions,
        seed: SqliteTransactionsRepository::new(pool.clone()),
        storage,
        pool,
        bus,
    }
}

fn day(text: &str) -> Date {
    Date::strptime("%Y-%m-%d", text).expect("a date")
}

fn published(receiver: &mut Receiver<Change>) -> Vec<Change> {
    std::iter::from_fn(|| receiver.try_recv().ok()).collect()
}

/// An account in the account group at `group` (1: Courant), opened on 2026-01-01.
async fn account(core: &Core, name: &str, group: usize, opening: i64) -> AccountId {
    let lists = core.accounts.lists().await.expect("read");
    let account = NewAccount {
        name: name.to_owned(),
        account_group_id: lists.account_groups[group - 1].account_group_id.clone(),
        opening_date: Some(day("2026-01-01")),
        opening_balance: Some(Amount(opening)),
        ..NewAccount::default()
    };
    let (id, _) = core
        .accounts
        .create_account(account, day("2026-01-01"))
        .await
        .expect("created");
    id
}

fn transaction(
    account: &AccountId,
    date: &str,
    cents: i64,
    status: TransactionStatus,
) -> Transaction {
    Transaction {
        id: TransactionId::new(),
        account_id: trx::AccountId(account.0.clone()),
        transaction_date: day(date),
        value_date: None,
        payee_id: None,
        payment_method_id: None,
        amount: trx::Amount(cents),
        transaction_status: status,
        cheque_number: None,
        note: None,
        lines: vec![line(None, cents)],
    }
}

/// A transaction line of this amount, under this category.
fn line(category: Option<trx::CategoryId>, amount: i64) -> trx::TransactionLine {
    trx::TransactionLine {
        category_id: category,
        amount: trx::Amount(amount),
        note: None,
    }
}

fn of_payee(payee: &PayeeId, transaction: Transaction) -> Transaction {
    Transaction {
        payee_id: Some(trx::PayeeId(payee.0.clone())),
        ..transaction
    }
}

async fn payee(core: &Core, name: &str) -> PayeeId {
    let values = PayeeValues {
        name: name.to_owned(),
        default_category_id: None,
        note: None,
    };
    let (id, _) = core
        .payees
        .create_payee(values, &Default::default())
        .await
        .expect("created");
    id
}

/// The payees as `get_payees` reads them, with the transactions' counts (PAY-090).
async fn payees_read(core: &Core) -> Vec<PayeeSummary> {
    PayeeCategories::default()
        .payees(&core.categories, &core.payees, &core.transactions)
        .await
        .expect("read")
}

// ACC-330 to ACC-360 (the use case `account_balances`)

#[tokio::test]
async fn test_acc330_acc340_balances_come_from_transactions_whatever_their_dates() {
    let core = core().await;
    let current = account(&core, "Compte Tilleul", 1, 100_000).await;
    use TransactionStatus::*;
    core.seed
        .add(&[
            // Before the opening date: it counts all the same.
            transaction(&current, "2025-12-15", -20_000, Reconciled),
            transaction(&current, "2026-02-01", -5_000, Cleared),
            transaction(&current, "2026-03-01", 3_000, Entered),
        ])
        .await
        .expect("seeded");
    let overview = account_balances::accounts(&core.accounts, &core.transactions)
        .await
        .expect("read");
    let read = &overview.account_groups[0].accounts[0];
    assert_eq!(read.real_balance, Amount(78_000));
    assert_eq!(read.bank_balance, Amount(80_000));
}

#[tokio::test]
async fn test_acc350_acc360_totals_add_the_open_accounts_counted_in_totals() {
    let core = core().await;
    use TransactionStatus::*;
    let current = account(&core, "Compte Tilleul", 1, 10_000).await;
    let joint = account(&core, "Compte Érable", 1, 0).await;
    let closed = account(&core, "Compte Charme", 1, 0).await;
    let savings = account(&core, "Livret Bouleau", 2, 50_000).await;
    core.accounts.close_account(&closed).await.expect("closed");
    core.seed
        .add(&[
            transaction(&current, "2026-01-02", -2_000, Reconciled),
            transaction(&joint, "2026-01-03", 7_000, Entered),
            transaction(&closed, "2026-01-04", 900_000, Reconciled),
            transaction(&savings, "2026-01-05", 1_000, Reconciled),
        ])
        .await
        .expect("seeded");
    let overview = account_balances::accounts(&core.accounts, &core.transactions)
        .await
        .expect("read");
    let first = &overview.account_groups[0].account_group_total;
    assert_eq!(
        (first.real_balance, first.bank_balance),
        (Amount(15_000), Amount(8_000))
    );
    let all = &overview.overall_total;
    assert_eq!(
        (all.real_balance, all.bank_balance),
        (Amount(66_000), Amount(59_000))
    );
}

// TRX-080 (the use case `account_transactions`)

#[tokio::test]
async fn test_trx080_account_transactions_come_in_order_with_running_balances_and_the_balances() {
    let core = core().await;
    use TransactionStatus::*;
    let current = account(&core, "Compte Tilleul", 1, 50_000).await;
    let other = account(&core, "Compte Érable", 1, 0).await;
    let baker = payee(&core, "Boulangerie Brindille").await;
    core.seed
        .add(&[
            transaction(&current, "2026-01-10", -1_000, Reconciled),
            of_payee(&baker, transaction(&current, "2026-01-05", -2_500, Cleared)),
            transaction(&other, "2026-01-06", 777, Entered),
            transaction(&current, "2026-01-10", 4_000, Entered),
        ])
        .await
        .expect("seeded");
    core.accounts.close_account(&current).await.expect("closed");
    let read =
        account_transactions::account_transactions(&core.accounts, &core.transactions, &current)
            .await
            .expect("read");
    let lines: Vec<(i64, i64)> = read
        .transactions
        .iter()
        .map(|t| (t.amount.0, t.running_balance.0))
        .collect();
    assert_eq!(lines, [(-2_500, 47_500), (-1_000, 46_500), (4_000, 50_500)]);
    assert_eq!(read.transactions[0].payee_id, Some(baker));
    assert_eq!(read.transactions[0].transaction_status, Cleared);
    assert_eq!(read.real_balance, Amount(50_500));
    assert_eq!(read.bank_balance, Amount(49_000));
}

#[tokio::test]
async fn test_trx220_trx225_a_transaction_is_read_with_its_lines_in_their_order() {
    let core = core().await;
    let current = account(&core, "Compte Tilleul", 1, 0).await;
    let place = Place::Top {
        kind: Kind::Expense,
    };
    let (food, _) = core
        .categories
        .create_category("Alimentation", &place)
        .await
        .expect("created");
    let food = trx::CategoryId(food.0);
    core.seed
        .add(&[
            Transaction {
                lines: vec![line(Some(food.clone()), -110)],
                ..transaction(&current, "2026-01-05", -110, TransactionStatus::Entered)
            },
            Transaction {
                lines: vec![line(Some(food.clone()), -60), line(None, -50)],
                ..transaction(&current, "2026-01-06", -110, TransactionStatus::Entered)
            },
            transaction(&current, "2026-01-07", -110, TransactionStatus::Entered),
        ])
        .await
        .expect("seeded");
    let read =
        account_transactions::account_transactions(&core.accounts, &core.transactions, &current)
            .await
            .expect("read");
    let lines: Vec<Vec<(Option<String>, i64)>> = read
        .transactions
        .iter()
        .map(|t| {
            t.lines
                .iter()
                .map(|l| (l.category_id.as_ref().map(|c| c.0.clone()), l.amount.0))
                .collect()
        })
        .collect();
    let food = Some(food.0);
    assert_eq!(
        lines,
        [
            vec![(food.clone(), -110)],
            vec![(food, -60), (None, -50)],
            vec![(None, -110)],
        ]
    );
}

#[tokio::test]
async fn test_trx080_transactions_of_an_unknown_account_are_refused() {
    let core = core().await;
    let read = account_transactions::account_transactions(
        &core.accounts,
        &core.transactions,
        &AccountId("compte-inconnu".to_owned()),
    )
    .await;
    assert_eq!(read.map(|_| ()), Err(TransactionsError::AccountNotFound));
}

#[tokio::test]
async fn test_trv060_ten_thousand_transactions_are_read_well_under_a_second() {
    let core = core().await;
    let current = account(&core, "Compte Tilleul", 1, 0).await;
    let seeded: Vec<Transaction> = (0..10_000_u64)
        .map(|i| Transaction {
            transaction_date: day("2000-01-01")
                + jiff::Span::new().days(i64::try_from(i / 4).expect("a few days")),
            payee_id: Some(trx::PayeeId(format!("payee-{}", i % 50))),
            lines: vec![line(
                Some(trx::CategoryId(format!("category-{}", i % 30))),
                (i % 13) as i64 * 100 - 600,
            )],
            note: Some("courses de la semaine".to_owned()),
            ..transaction(
                &current,
                "2000-01-01",
                (i % 13) as i64 * 100 - 600,
                TransactionStatus::Reconciled,
            )
        })
        .collect();
    core.seed.add(&seeded).await.expect("seeded");
    let begun = Instant::now();
    let read =
        account_transactions::account_transactions(&core.accounts, &core.transactions, &current)
            .await
            .expect("read");
    let json = serde_json::to_string(&read).expect("serialisable");
    let took = begun.elapsed();
    println!(
        "10,000 transactions read and serialised in {took:?} ({} bytes)",
        json.len()
    );
    assert_eq!(read.transactions.len(), 10_000);
    assert!(took < Duration::from_secs(1), "{took:?}");
}

// TRX-070, PAY-060, PAY-070, PAY-090 (the use cases `payee_transactions`, `payee_categories`)

#[tokio::test]
async fn test_trx070_merged_payee_transactions_follow_the_payee_kept_and_only_payees_merged_is_published()
 {
    let core = core().await;
    let use_case = PayeeTransactions::default();
    use TransactionStatus::*;
    let current = account(&core, "Compte Tilleul", 1, 0).await;
    let baker = payee(&core, "Boulangerie Brindille").await;
    let bakery = payee(&core, "Fournil Brindille").await;
    let noted = Transaction {
        note: Some("baguette".to_owned()),
        ..of_payee(&baker, transaction(&current, "2026-01-05", -110, Cleared))
    };
    core.seed
        .add(&[
            noted.clone(),
            of_payee(&bakery, transaction(&current, "2026-01-06", -350, Entered)),
        ])
        .await
        .expect("seeded");
    let mut receiver = core.bus.subscribe();
    let merged = use_case
        .merge_payee(
            &core.storage,
            &core.payees,
            &core.transactions,
            &baker,
            &bakery,
        )
        .await;
    assert_eq!(merged, Ok(((), vec![PayeesFact::PayeesMerged])));
    assert_eq!(
        published(&mut receiver),
        vec![Change::Payees {
            facts: vec![PayeesFact::PayeesMerged]
        }]
    );
    let read =
        account_transactions::account_transactions(&core.accounts, &core.transactions, &current)
            .await
            .expect("read");
    assert_eq!(read.transactions[0].payee_id, Some(bakery.clone()));
    assert_eq!(read.transactions[0].note.as_deref(), Some("baguette"));
    assert_eq!(read.transactions[0].amount, Amount(-110));
    let counts: Vec<(PayeeId, u32)> = payees_read(&core)
        .await
        .into_iter()
        .map(|p| (p.payee_id, p.transaction_count))
        .collect();
    assert_eq!(counts, vec![(bakery, 2)]);
}

#[tokio::test]
async fn test_pay060_refused_merge_moves_no_transaction() {
    let core = core().await;
    let use_case = PayeeTransactions::default();
    let current = account(&core, "Compte Tilleul", 1, 0).await;
    let baker = payee(&core, "Boulangerie Brindille").await;
    core.seed
        .add(&[of_payee(
            &baker,
            transaction(&current, "2026-01-05", -110, TransactionStatus::Entered),
        )])
        .await
        .expect("seeded");
    let unknown = PayeeId("payee-inconnu".to_owned());
    let refused = use_case
        .merge_payee(
            &core.storage,
            &core.payees,
            &core.transactions,
            &baker,
            &unknown,
        )
        .await;
    assert_eq!(refused, Err(PayeesError::NotFound));
    let itself = use_case
        .merge_payee(
            &core.storage,
            &core.payees,
            &core.transactions,
            &baker,
            &baker,
        )
        .await;
    assert_eq!(itself, Err(PayeesError::MergedIntoItself));
    let read =
        account_transactions::account_transactions(&core.accounts, &core.transactions, &current)
            .await
            .expect("read");
    assert_eq!(read.transactions[0].payee_id, Some(baker));
}

#[tokio::test]
async fn test_pay070_payee_with_transactions_is_not_deleted_one_without_is() {
    let core = core().await;
    let use_case = PayeeTransactions::default();
    let current = account(&core, "Compte Tilleul", 1, 0).await;
    let baker = payee(&core, "Boulangerie Brindille").await;
    let insurer = payee(&core, "Assurance Hêtre").await;
    core.seed
        .add(&[
            of_payee(
                &baker,
                transaction(&current, "2026-01-05", -110, TransactionStatus::Entered),
            ),
            of_payee(
                &baker,
                transaction(&current, "2026-01-07", -90, TransactionStatus::Entered),
            ),
        ])
        .await
        .expect("seeded");
    let mut receiver = core.bus.subscribe();
    let refused = use_case
        .delete_payee(&core.payees, &core.transactions, &baker)
        .await;
    assert_eq!(
        refused,
        Err(PayeesError::HasTransactions {
            transaction_count: 2
        })
    );
    let deleted = use_case
        .delete_payee(&core.payees, &core.transactions, &insurer)
        .await;
    assert_eq!(deleted, Ok(((), vec![PayeesFact::PayeeDeleted])));
    assert_eq!(
        published(&mut receiver),
        vec![Change::Payees {
            facts: vec![PayeesFact::PayeeDeleted]
        }]
    );
}

#[tokio::test]
async fn test_pay090_transaction_count_spans_every_account_open_or_closed() {
    let core = core().await;
    use TransactionStatus::*;
    let current = account(&core, "Compte Tilleul", 1, 0).await;
    let savings = account(&core, "Livret Bouleau", 2, 0).await;
    let closed = account(&core, "Compte Charme", 1, 0).await;
    let baker = payee(&core, "Boulangerie Brindille").await;
    let insurer = payee(&core, "Assurance Hêtre").await;
    core.seed
        .add(&[
            of_payee(&baker, transaction(&current, "2026-01-05", -110, Entered)),
            of_payee(&baker, transaction(&savings, "2026-01-06", -90, Reconciled)),
            of_payee(&baker, transaction(&closed, "2026-01-07", -70, Cleared)),
            of_payee(
                &insurer,
                transaction(&closed, "2026-01-08", -5_000, Cleared),
            ),
        ])
        .await
        .expect("seeded");
    core.accounts.close_account(&closed).await.expect("closed");
    let counts: Vec<(String, u32)> = payees_read(&core)
        .await
        .into_iter()
        .map(|p| (p.name, p.transaction_count))
        .collect();
    assert_eq!(
        counts,
        vec![
            ("Assurance Hêtre".to_owned(), 1),
            ("Boulangerie Brindille".to_owned(), 3)
        ]
    );
    let refused = PayeeTransactions::default()
        .delete_payee(&core.payees, &core.transactions, &insurer)
        .await;
    assert_eq!(
        refused,
        Err(PayeesError::HasTransactions {
            transaction_count: 1
        })
    );
}

/// Makes every later write of a payee fail in the database itself, as a full disk would.
const PAYEES_UNWRITABLE: &str = "\
    CREATE TRIGGER payee_insert_fails BEFORE INSERT ON payee \
      BEGIN SELECT RAISE(ABORT, 'unwritable'); END; \
    CREATE TRIGGER payee_update_fails BEFORE UPDATE ON payee \
      BEGIN SELECT RAISE(ABORT, 'unwritable'); END; \
    CREATE TRIGGER payee_delete_fails BEFORE DELETE ON payee \
      BEGIN SELECT RAISE(ABORT, 'unwritable'); END;";

/// Makes every later creation of a payment method fail in the database itself.
const PAYMENT_METHODS_UNWRITABLE: &str = "\
    CREATE TRIGGER payment_method_insert_fails BEFORE INSERT ON payment_method \
      BEGIN SELECT RAISE(ABORT, 'unwritable'); END;";

async fn run_sql(pool: &SqlitePool, sql: &'static str) {
    sqlx::raw_sql(sql).execute(pool).await.expect("applied");
}

#[tokio::test]
async fn test_trx070_merge_whose_payees_cannot_be_written_moves_no_transaction() {
    let core = core().await;
    let current = account(&core, "Compte Tilleul", 1, 0).await;
    let baker = payee(&core, "Boulangerie Brindille").await;
    let bakery = payee(&core, "Fournil Brindille").await;
    core.seed
        .add(&[of_payee(
            &baker,
            transaction(&current, "2026-01-05", -110, TransactionStatus::Entered),
        )])
        .await
        .expect("seeded");
    run_sql(&core.pool, PAYEES_UNWRITABLE).await;
    let mut receiver = core.bus.subscribe();
    let merged = PayeeTransactions::default()
        .merge_payee(
            &core.storage,
            &core.payees,
            &core.transactions,
            &baker,
            &bakery,
        )
        .await;
    assert_eq!(merged, Err(PayeesError::StorageFailure));
    assert!(published(&mut receiver).is_empty());
    let read =
        account_transactions::account_transactions(&core.accounts, &core.transactions, &current)
            .await
            .expect("read");
    assert_eq!(read.transactions[0].payee_id, Some(baker.clone()));
}

// CAT-090 (the use case `payee_categories`)

#[tokio::test]
async fn test_cat090_trx250_e1_category_with_transactions_filed_under_it_is_not_deleted() {
    let core = core().await;
    let current = account(&core, "Compte Tilleul", 1, 0).await;
    let place = Place::Top {
        kind: Kind::Expense,
    };
    let (food, _) = core
        .categories
        .create_category("Alimentation", &place)
        .await
        .expect("created");
    let filed = Transaction {
        lines: vec![line(Some(trx::CategoryId(food.0.clone())), -110)],
        ..transaction(&current, "2026-01-05", -110, TransactionStatus::Entered)
    };
    core.seed.add(&[filed]).await.expect("seeded");
    let mut receiver = core.bus.subscribe();
    let refused = PayeeCategories::default()
        .delete_category(
            &core.storage,
            &core.categories,
            &core.payees,
            &core.transactions,
            &food,
        )
        .await;
    assert_eq!(
        refused,
        Err(CategoriesError::HasTransactions {
            transaction_count: 1
        })
    );
    assert!(published(&mut receiver).is_empty());
    let left: Vec<CategoryId> = core
        .categories
        .categories()
        .await
        .expect("read")
        .into_iter()
        .map(|c| c.category_id)
        .collect();
    assert_eq!(left, vec![food]);
}

// TRX-010 (the use case `first_start`)

#[tokio::test]
async fn test_trx010_first_start_whose_payment_methods_cannot_be_written_creates_nothing() {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("an in-memory database");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("the migrations apply");
    let bus = ChangeBus::default();
    let accounts = AccountsService::new(SqliteAccountsRepository::new(pool.clone()), bus.clone());
    let transactions =
        TransactionsService::new(SqliteTransactionsRepository::new(pool.clone()), bus.clone());
    let storage = Storage::new(pool.clone());
    run_sql(&pool, PAYMENT_METHODS_UNWRITABLE).await;
    let mut receiver = bus.subscribe();
    let started =
        first_start::prepare_first_start(&storage, &accounts, &transactions, Language::Fr).await;
    assert!(started.is_err());
    assert!(published(&mut receiver).is_empty());
    assert!(
        accounts
            .lists()
            .await
            .expect("read")
            .account_groups
            .is_empty()
    );
    // Started again once the payment methods can be written, it creates both.
    run_sql(&pool, "DROP TRIGGER payment_method_insert_fails").await;
    first_start::prepare_first_start(&storage, &accounts, &transactions, Language::Fr)
        .await
        .expect("started");
    assert_eq!(
        accounts.lists().await.expect("read").account_groups.len(),
        4
    );
    assert!(
        !transactions
            .payment_methods()
            .await
            .expect("read")
            .is_empty()
    );
}

#[tokio::test]
async fn test_trx010_first_start_creates_the_payment_methods_once_in_the_interface_language() {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("an in-memory database");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("the migrations apply");
    let bus = ChangeBus::default();
    let accounts = AccountsService::new(SqliteAccountsRepository::new(pool.clone()), bus.clone());
    let transactions =
        TransactionsService::new(SqliteTransactionsRepository::new(pool.clone()), bus.clone());
    let storage = Storage::new(pool);
    let mut receiver = bus.subscribe();
    for language in [Language::Fr, Language::En] {
        first_start::prepare_first_start(&storage, &accounts, &transactions, language)
            .await
            .expect("started");
    }
    let names: Vec<String> = transactions
        .payment_methods()
        .await
        .expect("read")
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert_eq!(
        names,
        [
            "Carte",
            "Virement",
            "Prélèvement",
            "Chèque",
            "Retrait d'espèces",
            "Dépôt"
        ]
    );
    // ACC-030's facts, then TRX-010's, once each, after the one commit.
    assert_eq!(
        published(&mut receiver),
        vec![
            Change::Accounts {
                account_id: None,
                facts: [
                    vec![AccountsFact::AccountGroupCreated; 4],
                    vec![AccountsFact::HolderCreated]
                ]
                .concat()
            },
            Change::Transactions {
                account_id: None,
                facts: vec![TransactionsFact::PaymentMethodCreated; 6]
            }
        ]
    );
}

// ADR-002: the facts carry the account they touch

#[tokio::test]
async fn test_adr002_accounts_facts_carry_the_account_they_touch() {
    let core = core().await;
    let mut receiver = core.bus.subscribe();
    let current = account(&core, "Compte Tilleul", 1, 0).await;
    core.accounts.close_account(&current).await.expect("closed");
    core.accounts
        .create_bank("Banque Zéphyr")
        .await
        .expect("created");
    assert_eq!(
        published(&mut receiver),
        vec![
            Change::Accounts {
                account_id: Some(current.clone()),
                facts: vec![AccountsFact::AccountCreated]
            },
            Change::Accounts {
                account_id: Some(current.clone()),
                facts: vec![AccountsFact::AccountClosed]
            },
            Change::Accounts {
                account_id: None,
                facts: vec![AccountsFact::BankCreated]
            },
        ]
    );
    let overview = account_balances::accounts(&core.accounts, &core.transactions)
        .await
        .expect("read");
    assert_eq!(
        overview.account_groups[0].accounts[0].account_state,
        AccountState::Closed
    );
}

// TRX-150 to TRX-210 (the payment methods, #88)

fn with_method(method: &trx::PaymentMethodId, transaction: Transaction) -> Transaction {
    Transaction {
        payment_method_id: Some(method.clone()),
        ..transaction
    }
}

/// The payment methods as `get_payment_methods` reads them: each name with its count.
async fn methods_read(core: &Core) -> Vec<(String, u32)> {
    core.transactions
        .payment_methods()
        .await
        .expect("read")
        .into_iter()
        .map(|m| (m.name, m.transaction_count))
        .collect()
}

fn method_change(facts: Vec<TransactionsFact>) -> Change {
    Change::Transactions {
        account_id: None,
        facts,
    }
}

#[tokio::test]
async fn test_trx150_trx160_trx200_payment_method_created_renamed_and_renamed_to_its_name() {
    let core = core().await;
    let mut receiver = core.bus.subscribe();
    let (id, facts) = core
        .transactions
        .create_payment_method("  Titre Restaurant Orme ")
        .await
        .expect("created");
    assert_eq!(facts, vec![TransactionsFact::PaymentMethodCreated]);
    let renamed = core
        .transactions
        .rename_payment_method(&id, "Titre Repas Orme")
        .await;
    assert_eq!(
        renamed,
        Ok(((), vec![TransactionsFact::PaymentMethodRenamed]))
    );
    // TRX-200: the name it has, character for character, changes nothing.
    let same = core
        .transactions
        .rename_payment_method(&id, "Titre Repas Orme")
        .await;
    assert_eq!(same, Ok(((), vec![])));
    // TRX-090: another's name, ignoring case, is refused.
    let taken = core.transactions.rename_payment_method(&id, "carte").await;
    assert_eq!(
        taken,
        Err(TransactionsError::Refused {
            refusals: vec![TransactionRefusal::NameTaken]
        })
    );
    let read = methods_read(&core).await;
    assert_eq!(read.last(), Some(&("Titre Repas Orme".to_owned(), 0)));
    assert_eq!(read.len(), 7);
    assert_eq!(
        published(&mut receiver),
        vec![
            method_change(vec![TransactionsFact::PaymentMethodCreated]),
            method_change(vec![TransactionsFact::PaymentMethodRenamed]),
        ]
    );
}

#[tokio::test]
async fn test_trx170_trx180_trx190_payment_method_with_transactions_is_not_deleted_one_without_is()
{
    let core = core().await;
    use TransactionStatus::*;
    let current = account(&core, "Compte Tilleul", 1, 0).await;
    let closed = account(&core, "Compte Charme", 1, 0).await;
    let methods = core.transactions.payment_methods().await.expect("read");
    let (card, cheque) = (&methods[0].payment_method_id, &methods[3].payment_method_id);
    core.seed
        .add(&[
            with_method(card, transaction(&current, "2026-01-05", -110, Entered)),
            with_method(card, transaction(&closed, "2026-01-06", -90, Cleared)),
            with_method(cheque, transaction(&closed, "2026-01-07", -70, Reconciled)),
        ])
        .await
        .expect("seeded");
    core.accounts.close_account(&closed).await.expect("closed");
    // TRX-190, TRX-180: every payment method, in every account, open or closed.
    assert_eq!(
        methods_read(&core).await,
        vec![
            ("Carte".to_owned(), 2),
            ("Virement".to_owned(), 0),
            ("Prélèvement".to_owned(), 0),
            ("Chèque".to_owned(), 1),
            ("Retrait d'espèces".to_owned(), 0),
            ("Dépôt".to_owned(), 0),
        ]
    );
    let mut receiver = core.bus.subscribe();
    let refused = core.transactions.delete_payment_method(card).await;
    assert_eq!(
        refused,
        Err(TransactionsError::HasTransactions {
            transaction_count: 2
        })
    );
    let deposit = methods[5].payment_method_id.clone();
    let deleted = core.transactions.delete_payment_method(&deposit).await;
    assert_eq!(
        deleted,
        Ok(((), vec![TransactionsFact::PaymentMethodDeleted]))
    );
    assert_eq!(methods_read(&core).await.len(), 5);
    assert_eq!(
        published(&mut receiver),
        vec![method_change(vec![TransactionsFact::PaymentMethodDeleted])]
    );
}

#[tokio::test]
async fn test_trx210_unknown_payment_method_is_refused_and_nothing_changes() {
    let core = core().await;
    let mut receiver = core.bus.subscribe();
    let unknown = trx::PaymentMethodId::new();
    assert_eq!(
        core.transactions
            .rename_payment_method(&unknown, "Carte Ginkgo")
            .await,
        Err(TransactionsError::PaymentMethodNotFound)
    );
    assert_eq!(
        core.transactions.delete_payment_method(&unknown).await,
        Err(TransactionsError::PaymentMethodNotFound)
    );
    assert_eq!(methods_read(&core).await.len(), 6);
    assert_eq!(published(&mut receiver), vec![]);
}

#[tokio::test]
async fn test_trx150_payment_method_that_cannot_be_written_is_not_created_nor_published() {
    let core = core().await;
    run_sql(&core.pool, PAYMENT_METHODS_UNWRITABLE).await;
    let mut receiver = core.bus.subscribe();
    let failed = core
        .transactions
        .create_payment_method("Carte Ginkgo")
        .await;
    assert_eq!(failed, Err(TransactionsError::StorageFailure));
    assert_eq!(methods_read(&core).await.len(), 6);
    assert_eq!(published(&mut receiver), vec![]);
}
