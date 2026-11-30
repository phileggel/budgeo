//! What the accounts commands do: load the account book, apply a rule, save what changed.

use std::collections::HashMap;

use chrono::NaiveDate;
use tokio::sync::Mutex;

use super::domain::{
    AccountBook, AccountGroupId, AccountId, AccountLists, AccountValues, AccountsOverview, Amount,
    BankId, Fact, HolderId, Language, NewAccount, Outcome, TransactionSums,
};
use super::error::AccountsError;
use super::repository::AccountsRepository;
use crate::changes::{Change, ChangeBus};

/// A write that touches no account (an account group, a bank, a holder).
fn none<T>(_: &T) -> Option<AccountId> {
    None
}

/// The accounts domain's service: one change at a time, its facts published once saved
/// (ADR-002).
pub struct AccountsService<R> {
    repository: R,
    writing: Mutex<()>,
    bus: ChangeBus,
}

impl<R: AccountsRepository> AccountsService<R> {
    pub fn new(repository: R, bus: ChangeBus) -> Self {
        Self {
            repository,
            writing: Mutex::new(()),
            bus,
        }
    }

    /// Publishes the facts of a write that was saved, with the account they touch, if any; a
    /// write with none changed nothing. It runs under the writing lock, so the facts reach the
    /// bus in the order of the saves; publishing never waits.
    fn publish(&self, account_id: Option<AccountId>, facts: &[Fact]) {
        if !facts.is_empty() {
            self.bus.publish(Change::Accounts {
                account_id,
                facts: facts.to_vec(),
            });
        }
    }

    /// Applies `rule` to the account book and saves it when it records a fact (ACC-320);
    /// `touched` names the account the write touches, from the rule's result.
    // The lock is held across the load and the save on purpose: two changes never
    // interleave, so neither saves over the other.
    async fn change<T>(
        &self,
        rule: impl FnOnce(&mut AccountBook) -> Outcome<T>,
        touched: impl FnOnce(&T) -> Option<AccountId>,
    ) -> Outcome<T> {
        let _writing = self.writing.lock().await;
        let before = self.repository.load().await?;
        let mut after = before.clone();
        let (value, facts) = rule(&mut after)?;
        if !facts.is_empty() {
            self.repository.save(&before, &after, false).await?;
            self.publish(touched(&value), &facts);
        }
        Ok((value, facts))
    }

    /// ACC-030, once: when no account group and no holder have ever been created.
    pub async fn prepare_first_start(
        &self,
        language: Language,
    ) -> Result<Vec<Fact>, AccountsError> {
        let _writing = self.writing.lock().await;
        if self.repository.first_start_done().await? {
            return Ok(vec![]);
        }
        let before = self.repository.load().await?;
        let mut after = before.clone();
        let facts = after.first_start(language);
        self.repository.save(&before, &after, true).await?;
        self.publish(None, &facts);
        Ok(facts)
    }

    /// ACC-060, ACC-330 to ACC-360, given the sums of each account's transactions (the use
    /// case `account_balances`).
    pub async fn accounts(
        &self,
        sums: &HashMap<AccountId, TransactionSums>,
    ) -> Result<AccountsOverview, AccountsError> {
        Ok(self.repository.load().await?.overview(sums))
    }

    /// An account's opening balance (TRX-050); an unknown account is refused (ACC-310).
    pub async fn opening_balance(&self, id: &AccountId) -> Result<Amount, AccountsError> {
        self.repository.load().await?.opening_balance(id)
    }

    pub async fn lists(&self) -> Result<AccountLists, AccountsError> {
        Ok(self.repository.load().await?.lists())
    }

    pub async fn create_account_group(&self, name: &str) -> Outcome<AccountGroupId> {
        self.change(|book| book.create_account_group(name), none)
            .await
    }

    pub async fn rename_account_group(&self, id: &AccountGroupId, name: &str) -> Outcome<()> {
        self.change(|book| book.rename_account_group(id, name), none)
            .await
    }

    pub async fn reorder_account_group(&self, id: &AccountGroupId, position: u32) -> Outcome<()> {
        self.change(|book| book.reorder_account_group(id, position), none)
            .await
    }

    pub async fn delete_account_group(&self, id: &AccountGroupId) -> Outcome<()> {
        self.change(|book| book.delete_account_group(id), none)
            .await
    }

    pub async fn create_bank(&self, name: &str) -> Outcome<BankId> {
        self.change(|book| book.create_bank(name), none).await
    }

    pub async fn rename_bank(&self, id: &BankId, name: &str) -> Outcome<()> {
        self.change(|book| book.rename_bank(id, name), none).await
    }

    pub async fn delete_bank(&self, id: &BankId) -> Outcome<()> {
        self.change(|book| book.delete_bank(id), none).await
    }

    pub async fn create_holder(&self, name: &str) -> Outcome<HolderId> {
        self.change(|book| book.create_holder(name), none).await
    }

    pub async fn rename_holder(&self, id: &HolderId, name: &str) -> Outcome<()> {
        self.change(|book| book.rename_holder(id, name), none).await
    }

    pub async fn delete_holder(&self, id: &HolderId) -> Outcome<()> {
        self.change(|book| book.delete_holder(id), none).await
    }

    pub async fn create_account(
        &self,
        account: NewAccount,
        today: NaiveDate,
    ) -> Outcome<AccountId> {
        self.change(
            |book| book.create_account(account, today),
            |id| Some(id.clone()),
        )
        .await
    }

    pub async fn change_account(&self, id: &AccountId, values: AccountValues) -> Outcome<()> {
        self.change(|book| book.change_account(id, values), |_| Some(id.clone()))
            .await
    }

    pub async fn reorder_account(&self, id: &AccountId, position: u32) -> Outcome<()> {
        self.change(
            |book| book.reorder_account(id, position),
            |_| Some(id.clone()),
        )
        .await
    }

    pub async fn close_account(&self, id: &AccountId) -> Outcome<()> {
        self.change(|book| book.close_account(id), |_| Some(id.clone()))
            .await
    }

    pub async fn reopen_account(&self, id: &AccountId) -> Outcome<()> {
        self.change(|book| book.reopen_account(id), |_| Some(id.clone()))
            .await
    }
}
