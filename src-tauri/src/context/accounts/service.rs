//! What the accounts commands do: load the account book, apply a rule, save what changed.

use chrono::NaiveDate;
use tokio::sync::Mutex;

use super::domain::{
    AccountBook, AccountGroupId, AccountId, AccountLists, AccountValues, AccountsOverview, BankId,
    Fact, HolderId, Language, NewAccount, Outcome,
};
use super::error::AccountsError;
use super::repository::AccountsRepository;

/// The accounts domain's service: one change at a time.
pub struct AccountsService<R> {
    repository: R,
    writing: Mutex<()>,
}

impl<R: AccountsRepository> AccountsService<R> {
    pub fn new(repository: R) -> Self {
        Self {
            repository,
            writing: Mutex::new(()),
        }
    }

    /// Applies `rule` to the account book and saves it when it records a fact (ACC-320).
    // The lock is held across the load and the save on purpose: two changes never
    // interleave, so neither saves over the other.
    async fn change<T>(&self, rule: impl FnOnce(&mut AccountBook) -> Outcome<T>) -> Outcome<T> {
        let _writing = self.writing.lock().await;
        let before = self.repository.load().await?;
        let mut after = before.clone();
        let (value, facts) = rule(&mut after)?;
        if !facts.is_empty() {
            self.repository.save(&before, &after, false).await?;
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
        Ok(facts)
    }

    pub async fn accounts(&self) -> Result<AccountsOverview, AccountsError> {
        Ok(self.repository.load().await?.overview())
    }

    pub async fn lists(&self) -> Result<AccountLists, AccountsError> {
        Ok(self.repository.load().await?.lists())
    }

    pub async fn create_account_group(&self, name: &str) -> Outcome<AccountGroupId> {
        self.change(|book| book.create_account_group(name)).await
    }

    pub async fn rename_account_group(&self, id: &AccountGroupId, name: &str) -> Outcome<()> {
        self.change(|book| book.rename_account_group(id, name))
            .await
    }

    pub async fn reorder_account_group(&self, id: &AccountGroupId, position: u32) -> Outcome<()> {
        self.change(|book| book.reorder_account_group(id, position))
            .await
    }

    pub async fn delete_account_group(&self, id: &AccountGroupId) -> Outcome<()> {
        self.change(|book| book.delete_account_group(id)).await
    }

    pub async fn create_bank(&self, name: &str) -> Outcome<BankId> {
        self.change(|book| book.create_bank(name)).await
    }

    pub async fn rename_bank(&self, id: &BankId, name: &str) -> Outcome<()> {
        self.change(|book| book.rename_bank(id, name)).await
    }

    pub async fn delete_bank(&self, id: &BankId) -> Outcome<()> {
        self.change(|book| book.delete_bank(id)).await
    }

    pub async fn create_holder(&self, name: &str) -> Outcome<HolderId> {
        self.change(|book| book.create_holder(name)).await
    }

    pub async fn rename_holder(&self, id: &HolderId, name: &str) -> Outcome<()> {
        self.change(|book| book.rename_holder(id, name)).await
    }

    pub async fn delete_holder(&self, id: &HolderId) -> Outcome<()> {
        self.change(|book| book.delete_holder(id)).await
    }

    pub async fn create_account(
        &self,
        account: NewAccount,
        today: NaiveDate,
    ) -> Outcome<AccountId> {
        self.change(|book| book.create_account(account, today))
            .await
    }

    pub async fn change_account(&self, id: &AccountId, values: AccountValues) -> Outcome<()> {
        self.change(|book| book.change_account(id, values)).await
    }

    pub async fn reorder_account(&self, id: &AccountId, position: u32) -> Outcome<()> {
        self.change(|book| book.reorder_account(id, position)).await
    }

    pub async fn close_account(&self, id: &AccountId) -> Outcome<()> {
        self.change(|book| book.close_account(id)).await
    }

    pub async fn reopen_account(&self, id: &AccountId) -> Outcome<()> {
        self.change(|book| book.reopen_account(id)).await
    }
}
