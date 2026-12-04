//! How the accounts domain reads and writes the database.

use std::collections::HashMap;
use std::future::Future;

use chrono::NaiveDate;
use sqlx::SqlitePool;

use super::domain::{
    Account, AccountBook, AccountGroup, AccountGroupId, AccountId, AccountState, AccountType,
    AccountValues, Amount, Bank, BankId, Holder, HolderId, Unrestorable,
};
use super::error::AccountsError;
use crate::logging;
use crate::unit_of_work::UnitOfWork;

const FIRST_START_DONE: &str = "first_start_done";

/// Where the account book is kept.
pub trait AccountsRepository: Send + Sync {
    /// The whole account book.
    fn load(&self) -> impl Future<Output = Result<AccountBook, AccountsError>> + Send;

    /// Writes what differs between `before`, as loaded, and `after`, in one transaction;
    /// `first_start` also notes that ACC-030 has run.
    fn save(
        &self,
        before: &AccountBook,
        after: &AccountBook,
        first_start: bool,
    ) -> impl Future<Output = Result<(), AccountsError>> + Send;

    /// As `save`, on `work`, which the caller commits.
    fn save_in(
        &self,
        work: &mut UnitOfWork,
        before: &AccountBook,
        after: &AccountBook,
        first_start: bool,
    ) -> impl Future<Output = Result<(), AccountsError>> + Send;

    /// Whether ACC-030 has already run.
    fn first_start_done(&self) -> impl Future<Output = Result<bool, AccountsError>> + Send;
}

/// The account book in SQLite.
#[derive(Clone)]
pub struct SqliteAccountsRepository {
    pool: SqlitePool,
}

impl SqliteAccountsRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

/// A stored value the core cannot read, named by its table and column (never its value).
fn corrupt(column: &'static str) -> AccountsError {
    tracing::error!(target: logging::STORAGE, column, "a stored value cannot be read");
    AccountsError::StorageFailure
}

/// Only the repository knows the database: a database error is a storage failure, logged
/// by its kind alone, never by the database's message, which could quote a stored value.
impl From<sqlx::Error> for AccountsError {
    fn from(error: sqlx::Error) -> Self {
        let kind = logging::database_failure_kind(&error);
        tracing::error!(target: logging::STORAGE, kind, "a database call failed");
        AccountsError::StorageFailure
    }
}

fn position(value: i64, column: &'static str) -> Result<u32, AccountsError> {
    u32::try_from(value).map_err(|_| corrupt(column))
}

/// A value the domain refuses to restore is a stored value the core cannot read.
impl From<Unrestorable> for AccountsError {
    fn from(Unrestorable(column): Unrestorable) -> Self {
        corrupt(column)
    }
}

impl AccountsRepository for SqliteAccountsRepository {
    async fn load(&self) -> Result<AccountBook, AccountsError> {
        let mut connection = self.pool.acquire().await?;
        let account_groups = sqlx::query!(
            r#"SELECT account_group_id, name, position FROM account_group ORDER BY position"#
        )
        .fetch_all(&mut *connection)
        .await?
        .into_iter()
        .map(|row| {
            Ok(AccountGroup::restore(
                AccountGroupId(row.account_group_id),
                row.name,
                position(row.position, "account_group.position")?,
            )?)
        })
        .collect::<Result<Vec<_>, AccountsError>>()?;
        let banks = sqlx::query!(r#"SELECT bank_id, name FROM bank"#)
            .fetch_all(&mut *connection)
            .await?
            .into_iter()
            .map(|row| Bank::restore(BankId(row.bank_id), row.name))
            .collect();
        let holders = sqlx::query!(r#"SELECT holder_id, name FROM holder"#)
            .fetch_all(&mut *connection)
            .await?
            .into_iter()
            .map(|row| Holder::restore(HolderId(row.holder_id), row.name))
            .collect();
        let mut holders_of: HashMap<String, Vec<HolderId>> = HashMap::new();
        for row in sqlx::query!(
            r#"SELECT account_id, holder_id FROM account_holder ORDER BY account_id, ordinal"#
        )
        .fetch_all(&mut *connection)
        .await?
        {
            holders_of
                .entry(row.account_id)
                .or_default()
                .push(HolderId(row.holder_id));
        }
        // Nothing relies on this order: the overview sorts account groups and accounts by their
        // positions (`domain/book.rs`); the order only keeps each load the same.
        let accounts = sqlx::query!(
            r#"SELECT account_id, name, account_group_id, position, account_type, bank_id,
                      account_number, note, opening_date, opening_balance, overdraft_limit,
                      left_out_of_totals, account_state
               FROM account ORDER BY account_group_id, position"#
        )
        .fetch_all(&mut *connection)
        .await?
        .into_iter()
        .map(|row| {
            let values = AccountValues {
                holder_ids: holders_of.remove(&row.account_id).unwrap_or_default(),
                name: row.name,
                account_group_id: AccountGroupId(row.account_group_id),
                account_type: AccountType::from_code(&row.account_type)
                    .ok_or_else(|| corrupt("account.account_type"))?,
                bank_id: row.bank_id.map(BankId),
                account_number: row.account_number,
                note: row.note,
                opening_date: NaiveDate::parse_from_str(&row.opening_date, "%Y-%m-%d")
                    .map_err(|_| corrupt("account.opening_date"))?,
                opening_balance: Amount(row.opening_balance),
                overdraft_limit: row.overdraft_limit.map(Amount),
                left_out_of_totals: row.left_out_of_totals != 0,
            };
            Ok(Account::restore(
                AccountId(row.account_id),
                position(row.position, "account.position")?,
                AccountState::from_code(&row.account_state)
                    .ok_or_else(|| corrupt("account.account_state"))?,
                values,
            )?)
        })
        .collect::<Result<Vec<_>, AccountsError>>()?;
        Ok(AccountBook::restore(
            account_groups,
            banks,
            holders,
            accounts,
        ))
    }

    async fn save(
        &self,
        before: &AccountBook,
        after: &AccountBook,
        first_start: bool,
    ) -> Result<(), AccountsError> {
        let mut work = UnitOfWork::begin(&self.pool).await?;
        self.save_in(&mut work, before, after, first_start).await?;
        Ok(work.commit().await?)
    }

    async fn save_in(
        &self,
        work: &mut UnitOfWork,
        before: &AccountBook,
        after: &AccountBook,
        first_start: bool,
    ) -> Result<(), AccountsError> {
        for group in &after.account_groups {
            if before.account_groups.contains(group) {
                continue;
            }
            let position = i64::from(group.position);
            sqlx::query!(
                r#"INSERT INTO account_group (account_group_id, name, position) VALUES (?, ?, ?)
                   ON CONFLICT (account_group_id) DO UPDATE SET name = excluded.name,
                   position = excluded.position"#,
                group.id.0,
                group.name,
                position
            )
            .execute(work.connection())
            .await?;
        }
        for bank in &after.banks {
            if before.banks.contains(bank) {
                continue;
            }
            sqlx::query!(
                r#"INSERT INTO bank (bank_id, name) VALUES (?, ?)
                   ON CONFLICT (bank_id) DO UPDATE SET name = excluded.name"#,
                bank.id.0,
                bank.name
            )
            .execute(work.connection())
            .await?;
        }
        for holder in &after.holders {
            if before.holders.contains(holder) {
                continue;
            }
            sqlx::query!(
                r#"INSERT INTO holder (holder_id, name) VALUES (?, ?)
                   ON CONFLICT (holder_id) DO UPDATE SET name = excluded.name"#,
                holder.id.0,
                holder.name
            )
            .execute(work.connection())
            .await?;
        }
        for account in &after.accounts {
            if before.accounts.contains(account) {
                continue;
            }
            let position = i64::from(account.position);
            let account_type = account.account_type.code();
            let bank_id = account.bank_id.as_ref().map(|bank| bank.0.as_str());
            let opening_date = account.opening_date.format("%Y-%m-%d").to_string();
            let overdraft_limit = account.overdraft_limit.map(|limit| limit.0);
            let left_out_of_totals = i64::from(account.left_out_of_totals);
            let account_state = account.account_state.code();
            sqlx::query!(
                r#"INSERT INTO account (account_id, name, account_group_id, position, account_type,
                       bank_id, account_number, note, opening_date, opening_balance,
                       overdraft_limit, left_out_of_totals, account_state)
                   VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                   ON CONFLICT (account_id) DO UPDATE SET name = excluded.name,
                       account_group_id = excluded.account_group_id,
                       position = excluded.position, account_type = excluded.account_type,
                       bank_id = excluded.bank_id, account_number = excluded.account_number,
                       note = excluded.note, opening_date = excluded.opening_date,
                       opening_balance = excluded.opening_balance,
                       overdraft_limit = excluded.overdraft_limit,
                       left_out_of_totals = excluded.left_out_of_totals,
                       account_state = excluded.account_state"#,
                account.id.0,
                account.name,
                account.account_group_id.0,
                position,
                account_type,
                bank_id,
                account.account_number,
                account.note,
                opening_date,
                account.opening_balance.0,
                overdraft_limit,
                left_out_of_totals,
                account_state
            )
            .execute(work.connection())
            .await?;
            // `account_holder`'s primary key is (account_id, holder_id): a holder appears once
            // per account (ACC-200); `ordinal` keeps the order the owner gave.
            sqlx::query!(
                r#"DELETE FROM account_holder WHERE account_id = ?"#,
                account.id.0
            )
            .execute(work.connection())
            .await?;
            for (ordinal, holder) in account.holder_ids.iter().enumerate() {
                let ordinal =
                    i64::try_from(ordinal).map_err(|_| corrupt("account_holder.ordinal"))?;
                sqlx::query!(
                    r#"INSERT INTO account_holder (account_id, holder_id, ordinal) VALUES (?, ?, ?)"#,
                    account.id.0,
                    holder.0,
                    ordinal
                )
                .execute(work.connection())
                .await?;
            }
        }
        for account in &before.accounts {
            if after.accounts.iter().all(|a| a.id != account.id) {
                sqlx::query!(r#"DELETE FROM account WHERE account_id = ?"#, account.id.0)
                    .execute(work.connection())
                    .await?;
            }
        }
        for group in &before.account_groups {
            if after.account_groups.iter().all(|g| g.id != group.id) {
                sqlx::query!(
                    r#"DELETE FROM account_group WHERE account_group_id = ?"#,
                    group.id.0
                )
                .execute(work.connection())
                .await?;
            }
        }
        for bank in &before.banks {
            if after.banks.iter().all(|b| b.id != bank.id) {
                sqlx::query!(r#"DELETE FROM bank WHERE bank_id = ?"#, bank.id.0)
                    .execute(work.connection())
                    .await?;
            }
        }
        for holder in &before.holders {
            if after.holders.iter().all(|h| h.id != holder.id) {
                sqlx::query!(r#"DELETE FROM holder WHERE holder_id = ?"#, holder.id.0)
                    .execute(work.connection())
                    .await?;
            }
        }
        if first_start {
            sqlx::query!(
                r#"INSERT OR REPLACE INTO setting (key, value) VALUES (?, 'yes')"#,
                FIRST_START_DONE
            )
            .execute(work.connection())
            .await?;
        }
        Ok(())
    }

    async fn first_start_done(&self) -> Result<bool, AccountsError> {
        let row = sqlx::query!(
            r#"SELECT value FROM setting WHERE key = ?"#,
            FIRST_START_DONE
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.is_some())
    }
}

#[cfg(test)]
mod tests {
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

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 28).unwrap()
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
}
