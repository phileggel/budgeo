//! Flow tests: an investment account, followed by its transfers and the value the owner types
//! (`core/accounts.md`, ACC-165, ACC-325 to ACC-360, ACC-400 to ACC-420; the scenarios ACV-S1 to
//! ACV-S9), from input to stored result, on SQLite in memory. Transactions and transfers are
//! seeded through the repository: only the migration creates them (TRX-140).

use budgeo_lib::changes::{Change, ChangeBus};
use budgeo_lib::context::accounts::domain::{
    AccountId, AccountOverview, AccountType, Amount, Fact, Language, NewAccount, Totals,
};
use budgeo_lib::context::accounts::error::{AccountsError, Refusal};
use budgeo_lib::context::accounts::repository::{AccountsRepository, SqliteAccountsRepository};
use budgeo_lib::context::accounts::service::AccountsService;
use budgeo_lib::context::transactions::domain::{
    self as trx, Transaction, TransactionId, TransactionStatus, Transfer,
};
use budgeo_lib::context::transactions::repository::{
    SqliteTransactionsRepository, TransactionsRepository,
};
use budgeo_lib::context::transactions::service::TransactionsService;
use budgeo_lib::unit_of_work::Storage;
use budgeo_lib::use_cases::{account_balances, account_transactions, first_start};
use jiff::civil::Date;
use sqlx::sqlite::SqlitePoolOptions;

const EURO: i64 = 100_000;

struct Core {
    bus: ChangeBus,
    accounts: AccountsService<SqliteAccountsRepository>,
    transactions: TransactionsService<SqliteTransactionsRepository>,
    seed: SqliteTransactionsRepository,
    book: SqliteAccountsRepository,
    storage: Storage,
}

fn day(text: &str) -> Date {
    text.parse().expect("a date")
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
    let book = SqliteAccountsRepository::new(pool.clone());
    let seed = SqliteTransactionsRepository::new(pool.clone());
    let core = Core {
        accounts: AccountsService::new(book.clone(), bus.clone()),
        transactions: TransactionsService::new(seed.clone(), bus.clone()),
        storage: Storage::new(pool),
        seed,
        book,
        bus,
    };
    first_start::prepare_first_start(
        &core.storage,
        &core.accounts,
        &core.transactions,
        Language::Fr,
    )
    .await
    .expect("started");
    core
}

impl Core {
    /// An account of this account type, with nothing in it.
    async fn account(&self, name: &str, account_type: AccountType) -> AccountId {
        let lists = self.accounts.lists().await.expect("read");
        let account = NewAccount {
            name: name.to_owned(),
            account_group_id: lists.account_groups[0].account_group_id.clone(),
            account_type: Some(account_type),
            opening_date: Some(day("2026-01-01")),
            ..NewAccount::default()
        };
        let created = self.accounts.create_account(account, day("2026-01-01"));
        created.await.expect("created").0
    }

    /// A transaction of this many euros.
    async fn add(&self, account: &AccountId, date: &str, euros: i64) -> TransactionId {
        let amount = trx::Amount(euros * EURO);
        let transaction = Transaction {
            id: TransactionId::new(),
            account_id: trx::AccountId(account.0.clone()),
            transaction_date: day(date),
            value_date: None,
            payee_id: None,
            payment_method_id: None,
            amount,
            transaction_status: TransactionStatus::Entered,
            cheque_number: None,
            note: None,
            lines: vec![trx::TransactionLine {
                category_id: None,
                amount,
                note: None,
            }],
        };
        let id = transaction.id.clone();
        self.seed.add(&[transaction]).await.expect("added");
        id
    }

    /// Moves euros from one account to the other.
    async fn transfer(&self, from: &AccountId, to: &AccountId, date: &str, euros: i64) {
        let outgoing = self.add(from, date, -euros).await;
        let incoming = self.add(to, date, euros).await;
        let mut work = self.storage.begin().await.expect("begun");
        self.seed
            .add_transfers_in(&mut work, &[Transfer { outgoing, incoming }])
            .await
            .expect("linked");
        work.commit().await.expect("committed");
    }

    async fn value(&self, id: &AccountId, euros: i64, date: &str) -> Vec<Fact> {
        let amount = Amount(euros * EURO);
        account_balances::set_valuation(&self.accounts, &self.transactions, id, amount, day(date))
            .await
            .expect("given")
            .1
    }

    async fn read(&self, id: &AccountId) -> (AccountOverview, Totals) {
        let overview = account_balances::accounts(&self.accounts, &self.transactions)
            .await
            .expect("read");
        let account = overview
            .account_groups
            .iter()
            .flat_map(|group| &group.accounts)
            .find(|account| &account.account_id == id)
            .expect("the account");
        (account.clone(), overview.overall_total)
    }

    /// The account's paid-in amount and real balance, in euros, checked to be those its own
    /// transactions show, and whether a transfer is later than its value.
    async fn worth(&self, id: &AccountId) -> (i64, i64, Option<bool>) {
        let (account, _) = self.read(id).await;
        let listed =
            account_transactions::account_transactions(&self.accounts, &self.transactions, id)
                .await
                .expect("read");
        assert_eq!(
            (listed.bank_balance, listed.real_balance),
            (account.bank_balance, account.real_balance)
        );
        (
            account.bank_balance.0 / EURO,
            account.real_balance.0 / EURO,
            account.valuation.map(|v| v.has_later_transactions),
        )
    }

    async fn change_type(
        &self,
        id: &AccountId,
        account_type: AccountType,
    ) -> Result<((), Vec<Fact>), AccountsError> {
        let mut values = self.accounts.account(id).await.expect("read").values();
        values.account_type = account_type;
        account_balances::change_account(&self.accounts, &self.transactions, id, values).await
    }
}

#[tokio::test]
async fn test_acv_s1_the_value_of_an_investment() {
    let core = core().await;
    let current = core.account("Courant", AccountType::Current).await;
    let pea = core.account("PEA", AccountType::Investment).await;
    core.transfer(&current, &pea, "2026-06-01", 10_000).await;
    let mut receiver = core.bus.subscribe();
    let facts = core.value(&pea, 12_000, "2026-12-19").await;
    assert_eq!(facts, [Fact::ValuationChanged]);
    let published = Change::Accounts {
        account_id: Some(pea.clone()),
        facts,
    };
    assert_eq!(receiver.try_recv().ok(), Some(published));
    assert_eq!(core.worth(&pea).await, (10_000, 12_000, Some(false)));
    let (account, totals) = core.read(&pea).await;
    let held = account.valuation.expect("a valuation");
    assert_eq!(held.valuation_date, day("2026-12-19"));
    // The current account is at −10,000.
    assert_eq!(totals.real_balance, Amount(2_000 * EURO));
    assert_eq!(totals.bank_balance, Amount(10_000 * EURO));
}

#[tokio::test]
async fn test_acv_s2_the_first_value_typed() {
    let core = core().await;
    let current = core.account("Courant", AccountType::Current).await;
    let pea = core.account("PEA", AccountType::Investment).await;
    core.transfer(&current, &pea, "2026-06-01", 6_000).await;
    core.transfer(&pea, &current, "2026-07-01", 1_000).await;
    assert_eq!(core.worth(&pea).await, (5_000, 5_000, None));
    let (_, before) = core.read(&pea).await;
    core.value(&pea, 4_600, "2026-12-19").await;
    let (_, after) = core.read(&pea).await;
    assert_eq!(after.real_balance.0 - before.real_balance.0, -400 * EURO);
    assert_eq!(after.bank_balance, before.bank_balance);
}

#[tokio::test]
async fn test_acv_s3_money_paid_in_after_the_value_was_typed() {
    let core = core().await;
    let current = core.account("Courant", AccountType::Current).await;
    let pea = core.account("PEA", AccountType::Investment).await;
    core.transfer(&current, &pea, "2026-01-10", 10_000).await;
    core.value(&pea, 12_000, "2026-06-30").await;
    let (_, before) = core.read(&pea).await;
    core.transfer(&current, &pea, "2026-07-05", 1_000).await;
    assert_eq!(core.worth(&pea).await, (11_000, 13_000, Some(true)));
    let (_, after) = core.read(&pea).await;
    assert_eq!(after.real_balance, before.real_balance);
}

#[tokio::test]
async fn test_acc330_each_investment_counts_from_its_own_value() {
    let core = core().await;
    let current = core.account("Courant", AccountType::Current).await;
    let pea = core.account("PEA", AccountType::Investment).await;
    let pension = core.account("Retraite", AccountType::Investment).await;
    core.transfer(&current, &pea, "2026-03-10", 100).await;
    core.transfer(&current, &pension, "2026-03-10", 100).await;
    core.value(&pea, 500, "2026-02-01").await;
    core.value(&pension, 500, "2026-03-10").await;
    core.transfer(&current, &pension, "2026-03-10", 20).await;
    // PEA: after its value. Pension: on the day of its value, one recorded before, one after.
    assert_eq!(core.worth(&pea).await, (100, 600, Some(true)));
    assert_eq!(core.worth(&pension).await, (120, 520, Some(true)));
}

#[tokio::test]
async fn test_acv_s4_a_value_typed_by_mistake() {
    let core = core().await;
    let pea = core.account("PEA", AccountType::Investment).await;
    core.value(&pea, 12_000, "2026-06-30").await;
    let removed = core.accounts.remove_valuation(&pea).await;
    assert_eq!(removed, Ok(((), vec![Fact::ValuationRemoved])));
    assert_eq!(core.worth(&pea).await, (0, 0, None));
}

#[tokio::test]
async fn test_acv_s5_an_everyday_account_cannot_become_an_investment() {
    let core = core().await;
    let current = core.account("Courant", AccountType::Current).await;
    let savings = core.account("Livret", AccountType::Savings).await;
    core.transfer(&current, &savings, "2026-06-01", 100).await;
    core.add(&current, "2026-06-02", -30).await;
    let refused = Err(AccountsError::Refused {
        refusals: vec![Refusal::HoldsPlainTransactions],
    });
    let changed = core.change_type(&current, AccountType::Investment).await;
    assert_eq!(changed, refused);
    let mut values = core
        .accounts
        .account(&current)
        .await
        .expect("read")
        .values();
    assert_eq!(values.account_type, AccountType::Current);
    values.account_type = AccountType::Investment;
    let checked =
        account_balances::check_account(&core.accounts, &core.transactions, Some(&current), values);
    assert_eq!(checked.await, refused.map(|_| ()));
    // An account of which every transaction is in a transfer becomes one.
    let changed = core.change_type(&savings, AccountType::Investment).await;
    assert_eq!(changed, Ok(((), vec![Fact::AccountDetailsChanged])));
}

#[tokio::test]
async fn test_acv_s6_an_investment_that_becomes_a_savings_account() {
    let core = core().await;
    let current = core.account("Courant", AccountType::Current).await;
    let pea = core.account("PEA", AccountType::Investment).await;
    core.transfer(&current, &pea, "2026-06-01", 8_000).await;
    core.value(&pea, 9_000, "2026-12-19").await;
    core.change_type(&pea, AccountType::Savings)
        .await
        .expect("changed");
    assert_eq!(core.worth(&pea).await, (0, 8_000, None));
    // It comes back an investment with no valuation: none was kept.
    core.change_type(&pea, AccountType::Investment)
        .await
        .expect("changed");
    assert_eq!(core.worth(&pea).await, (8_000, 8_000, None));
}

#[tokio::test]
async fn test_acv_s7_an_overdraft_limit_on_an_investment() {
    let core = core().await;
    let savings = core.account("Livret", AccountType::Savings).await;
    let mut values = core
        .accounts
        .account(&savings)
        .await
        .expect("read")
        .values();
    values.overdraft_limit = Some(Amount(500 * EURO));
    account_balances::change_account(&core.accounts, &core.transactions, &savings, values)
        .await
        .expect("changed");
    let changed = core.change_type(&savings, AccountType::Investment).await;
    assert_eq!(changed, Ok(((), vec![Fact::AccountDetailsChanged])));
    let (account, _) = core.read(&savings).await;
    assert_eq!(account.account_type, AccountType::Investment);
    assert_eq!(account.overdraft_limit, None);
}

#[tokio::test]
async fn test_acv_s8_money_paid_in_on_the_day_of_the_value() {
    let core = core().await;
    let current = core.account("Courant", AccountType::Current).await;
    let pea = core.account("PEA", AccountType::Investment).await;
    core.transfer(&current, &pea, "2026-12-19", 10_000).await;
    core.value(&pea, 12_000, "2026-12-19").await;
    // Recorded before the value, on its day: the value already counts it.
    assert_eq!(core.worth(&pea).await, (10_000, 12_000, Some(false)));
    let (_, before) = core.read(&pea).await;
    core.transfer(&current, &pea, "2026-12-19", 1_000).await;
    assert_eq!(core.worth(&pea).await, (11_000, 13_000, Some(true)));
    let (_, after) = core.read(&pea).await;
    assert_eq!(after.real_balance, before.real_balance);
    // Recorded after the value, but dated before it: the value counts it.
    core.transfer(&current, &pea, "2026-12-18", 500).await;
    assert_eq!(core.worth(&pea).await, (11_500, 13_000, Some(true)));
}

#[tokio::test]
async fn test_imp016_emptying_budgeo_removes_the_valuations() {
    let core = core().await;
    let pea = core.account("PEA", AccountType::Investment).await;
    core.value(&pea, 12_000, "2026-06-30").await;
    let before = core.book.load().await.expect("read");
    assert_eq!(before.valuations().len(), 1);
    let mut after = before.clone();
    after.empty(Language::Fr);
    core.book.save(&before, &after, false).await.expect("saved");
    let emptied = core.book.load().await.expect("read");
    assert_eq!(emptied.valuations(), []);
}
