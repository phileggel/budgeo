//! Storage tests: the transactions repository against SQLite in memory, the migrations applied.

use std::time::{Duration, Instant};

use jiff::civil::Date;

use super::*;
use crate::context::transactions::domain::*;
use crate::test_database::database;

impl SqliteTransactionsRepository {
    /// Puts transactions in the database, in a unit of work of their own.
    async fn add(&self, transactions: &[Transaction]) -> Result<(), TransactionsError> {
        let mut work = UnitOfWork::begin(&self.pool).await?;
        self.add_in(&mut work, transactions).await?;
        Ok(work.commit().await?)
    }
}

async fn repository() -> SqliteTransactionsRepository {
    SqliteTransactionsRepository::new(database().await)
}

fn day(text: &str) -> Date {
    Date::strptime("%Y-%m-%d", text).expect("a date")
}

fn transaction(account: &str, date: &str, amount: i64, status: TransactionStatus) -> Transaction {
    Transaction {
        id: TransactionId::new(),
        account_id: AccountId(account.to_owned()),
        transaction_date: day(date),
        value_date: None,
        payee_id: None,
        payment_method_id: None,
        amount: Amount(amount),
        transaction_status: status,
        cheque_number: None,
        note: None,
        lines: vec![line(None, amount, None)],
    }
}

fn line(category: Option<&CategoryId>, amount: i64, note: Option<&str>) -> TransactionLine {
    TransactionLine {
        category_id: category.cloned(),
        amount: Amount(amount),
        note: note.map(str::to_owned),
    }
}

fn amounts(lines: &[ListedTransaction]) -> Vec<(i64, i64)> {
    lines
        .iter()
        .map(|line| (line.transaction.amount.0, line.running_balance.0))
        .collect()
}

#[tokio::test]
async fn test_trx010_payment_methods_saved_are_loaded_in_their_order_and_marked_done() {
    let repository = repository().await;
    assert_eq!(repository.first_payment_methods_done().await, Ok(false));
    let before = repository.load_payment_methods().await.expect("loaded");
    let mut after = before.clone();
    after.first_start(Language::En).expect("created");
    let mut work = UnitOfWork::begin(&repository.pool).await.expect("begun");
    repository
        .save_payment_methods(&mut work, &before, &after, true)
        .await
        .expect("saved");
    work.commit().await.expect("committed");
    assert_eq!(repository.load_payment_methods().await, Ok(after));
    assert_eq!(repository.first_payment_methods_done().await, Ok(true));
}

#[tokio::test]
async fn test_trx040_trx050_lines_come_by_date_then_recorded_order_with_running_balances() {
    let repository = repository().await;
    let entered = TransactionStatus::Entered;
    let seeded = [
        transaction("compte-tilleul", "2026-03-10", -4_500, entered),
        transaction("compte-tilleul", "2026-03-02", 120_000, entered),
        transaction("compte-tilleul", "2026-03-10", -1_250, entered),
        transaction("compte-erable", "2026-03-01", 99_999, entered),
        transaction("compte-tilleul", "2026-02-27", 0, entered),
    ];
    repository.add(&seeded).await.expect("added");
    let lines = repository
        .listed(&AccountId("compte-tilleul".to_owned()), Amount(10_000))
        .await
        .expect("read");
    assert_eq!(
        amounts(&lines),
        [
            (0, 10_000),
            (120_000, 130_000),
            (-4_500, 125_500),
            (-1_250, 124_250)
        ]
    );
    assert_eq!(lines[2].transaction, seeded[0]);
}

#[tokio::test]
async fn test_trx080_account_with_no_transaction_has_no_line() {
    let repository = repository().await;
    let lines = repository
        .listed(&AccountId("compte-vide".to_owned()), Amount(500))
        .await;
    assert_eq!(lines, Ok(vec![]));
}

#[tokio::test]
async fn test_trx020_every_value_of_a_transaction_is_kept_as_given() {
    let repository = repository().await;
    let before = repository.load_payment_methods().await.expect("loaded");
    let mut after = before.clone();
    let (cheque, _) = after.create("Chèque Saule").expect("created");
    let mut work = UnitOfWork::begin(&repository.pool).await.expect("begun");
    repository
        .save_payment_methods(&mut work, &before, &after, false)
        .await
        .expect("saved");
    work.commit().await.expect("committed");
    let full = Transaction {
        value_date: Some(day("2025-12-31")),
        payee_id: Some(PayeeId("payee-brindille".to_owned())),
        payment_method_id: Some(cheque),
        cheque_number: Some("0004711".to_owned()),
        note: Some("galette des rois".to_owned()),
        // TRX-225, TRX-245: its lines in the order given, each with its note.
        lines: vec![
            line(
                Some(&CategoryId("category-pain".to_owned())),
                -2_000,
                Some("part 1"),
            ),
            line(None, -390, None),
        ],
        ..transaction(
            "compte-tilleul",
            "2026-01-06",
            -2_390,
            TransactionStatus::Cleared,
        )
    };
    repository
        .add(std::slice::from_ref(&full))
        .await
        .expect("added");
    let lines = repository
        .listed(&full.account_id, Amount(0))
        .await
        .expect("read");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].transaction, full);
    assert_eq!(lines[0].running_balance, Amount(-2_390));
}

#[tokio::test]
async fn test_acc330_acc340_sums_count_every_transaction_and_the_reconciled_ones() {
    let repository = repository().await;
    repository
        .add(&[
            transaction(
                "compte-tilleul",
                "2026-01-05",
                -3_000,
                TransactionStatus::Reconciled,
            ),
            transaction(
                "compte-tilleul",
                "2026-01-06",
                -700,
                TransactionStatus::Cleared,
            ),
            transaction(
                "compte-tilleul",
                "2026-01-07",
                5_000,
                TransactionStatus::Entered,
            ),
            transaction(
                "compte-erable",
                "2026-01-07",
                1_111,
                TransactionStatus::Reconciled,
            ),
        ])
        .await
        .expect("added");
    let tilleul = AccountId("compte-tilleul".to_owned());
    let expected = TransactionSums {
        all: Amount(1_300),
        reconciled: Amount(-3_000),
    };
    let by_account = repository.sums_by_account().await.expect("read");
    assert_eq!(by_account.get(&tilleul), Some(&expected));
    assert_eq!(by_account.len(), 2);
    assert_eq!(by_account.get(&AccountId("compte-vide".to_owned())), None);
}

#[tokio::test]
async fn test_pay090_cat090_counts_by_payee_and_by_category() {
    let repository = repository().await;
    let baker = PayeeId("payee-brindille".to_owned());
    let bread = CategoryId("category-pain".to_owned());
    let with = |payee: Option<&PayeeId>, category: Option<&CategoryId>| Transaction {
        payee_id: payee.cloned(),
        lines: vec![line(category, -100, None)],
        ..transaction(
            "compte-tilleul",
            "2026-01-05",
            -100,
            TransactionStatus::Entered,
        )
    };
    repository
        .add(&[
            with(Some(&baker), Some(&bread)),
            with(Some(&baker), None),
            with(None, Some(&bread)),
            with(None, None),
        ])
        .await
        .expect("added");
    assert_eq!(repository.count_of_payee(&baker).await, Ok(2));
    assert_eq!(repository.count_of_category(&bread).await, Ok(2));
    let unknown = PayeeId("payee-inconnu".to_owned());
    assert_eq!(repository.count_of_payee(&unknown).await, Ok(0));
    let counts = repository.counts_by_payee().await.expect("read");
    assert_eq!(counts.get(&baker), Some(&2));
    assert_eq!(counts.len(), 1);
}

#[tokio::test]
async fn test_trx070_moving_a_payee_changes_only_the_payee_of_its_transactions() {
    let repository = repository().await;
    let merged = PayeeId("payee-brindille".to_owned());
    let kept = PayeeId("payee-fournil".to_owned());
    let mine = Transaction {
        payee_id: Some(merged.clone()),
        note: Some("baguette".to_owned()),
        ..transaction(
            "compte-tilleul",
            "2026-01-05",
            -110,
            TransactionStatus::Cleared,
        )
    };
    let other = Transaction {
        payee_id: Some(PayeeId("payee-hetre".to_owned())),
        ..transaction(
            "compte-tilleul",
            "2026-01-06",
            -5_000,
            TransactionStatus::Entered,
        )
    };
    repository
        .add(&[mine.clone(), other.clone()])
        .await
        .expect("added");
    let mut work = UnitOfWork::begin(&repository.pool).await.expect("begun");
    repository
        .move_payee(&mut work, &merged, &kept)
        .await
        .expect("moved");
    work.commit().await.expect("committed");
    let lines = repository
        .listed(&mine.account_id, Amount(0))
        .await
        .expect("read");
    let moved = Transaction {
        payee_id: Some(kept.clone()),
        ..mine
    };
    assert_eq!(lines[0].transaction, moved);
    assert_eq!(lines[1].transaction, other);
    assert_eq!(repository.count_of_payee(&merged).await, Ok(0));
}

#[tokio::test]
async fn test_trv060_ten_thousand_lines_are_read_well_under_a_second() {
    let repository = repository().await;
    let start = day("2000-01-01");
    let seeded: Vec<Transaction> = (0..10_000)
        .map(|i| Transaction {
            transaction_date: start + jiff::Span::new().days(i64::from(i / 3)),
            ..transaction(
                "compte-tilleul",
                "2000-01-01",
                -(i as i64 % 97) * 10 + 500,
                TransactionStatus::Entered,
            )
        })
        .collect();
    repository.add(&seeded).await.expect("added");
    let begun = Instant::now();
    let lines = repository
        .listed(&AccountId("compte-tilleul".to_owned()), Amount(0))
        .await
        .expect("read");
    let took = begun.elapsed();
    assert_eq!(lines.len(), 10_000);
    let total: i64 = seeded.iter().map(|t| t.amount.0).sum();
    assert_eq!(lines.last().map(|l| l.running_balance), Some(Amount(total)));
    assert!(took < Duration::from_secs(1), "{took:?}");
}
