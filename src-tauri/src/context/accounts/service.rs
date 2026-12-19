//! What the accounts commands do: load the account book, apply a rule, save what changed.

use std::collections::HashMap;

use jiff::civil::Date;
use tokio::sync::{Mutex, MutexGuard};

use super::domain::{
    Account, AccountBook, AccountGroupId, AccountId, AccountLists, AccountValues, AccountsOverview,
    Amount, BankId, Fact, HolderId, Language, NewAccount, Outcome, TransactionSums, Valuation,
};
use super::error::AccountsError;
use super::repository::AccountsRepository;
use crate::changes::{Change, ChangeBus};
use crate::unit_of_work::UnitOfWork;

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

    /// ACC-030 unsaved, under the writing lock: the use case `first_start` saves it with the
    /// first payment methods (TRX-010). Once it has run, the change writes nothing.
    pub async fn stage_first_start(
        &self,
        language: Language,
    ) -> Result<AccountsChange<'_, R>, AccountsError> {
        let writing = self.writing.lock().await;
        let mut change = AccountsChange {
            service: self,
            _writing: writing,
            write: None,
            first_start: true,
            publications: vec![],
        };
        if self.repository.first_start_done().await? {
            return Ok(change);
        }
        let before = self.repository.load().await?;
        let mut after = before.clone();
        let facts = after.first_start(language);
        change.publications.push((None, facts));
        change.write = Some((before, after));
        Ok(change)
    }

    /// Several writes on the account book under the writing lock, unsaved: the use case
    /// `migration` saves them with its other domains' changes (IMP-200). `plan` applies the rules
    /// and gives each write's facts, in order, with the account they touch; its error drops
    /// every write.
    pub async fn stage_plan(
        &self,
        plan: impl FnOnce(&mut AccountBook) -> Result<Publications, AccountsError>,
    ) -> Result<AccountsChange<'_, R>, AccountsError> {
        let writing = self.writing.lock().await;
        let before = self.repository.load().await?;
        let mut after = before.clone();
        let publications = plan(&mut after)?;
        Ok(AccountsChange {
            service: self,
            _writing: writing,
            write: Some((before, after)),
            first_start: false,
            publications,
        })
    }

    /// ACC-060, ACC-330 to ACC-360, given the sums of each account's transactions (the use
    /// case `account_balances`).
    pub async fn accounts(
        &self,
        sums: &HashMap<AccountId, TransactionSums>,
    ) -> Result<AccountsOverview, AccountsError> {
        Ok(self.repository.load().await?.overview(sums))
    }

    /// An account, with its opening balance (TRX-050) and its valuation; an unknown one is
    /// refused (ACC-310).
    pub async fn account(&self, id: &AccountId) -> Result<Account, AccountsError> {
        Ok(self.repository.load().await?.known_account(id)?.clone())
    }

    /// Every valuation, with its account (ACC-400).
    pub async fn valuations(&self) -> Result<Vec<(AccountId, Valuation)>, AccountsError> {
        Ok(self.repository.load().await?.valuations())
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

    pub async fn create_account(&self, account: NewAccount, today: Date) -> Outcome<AccountId> {
        self.change(
            |book| book.create_account(account, today),
            |id| Some(id.clone()),
        )
        .await
    }

    /// UXC-190: an account's values checked as creating it or changing it would; nothing is
    /// saved or published. The use case `account_balances` says whether the account holds a
    /// plain transaction (ACC-165), here and in `change_account`.
    pub async fn check_account(
        &self,
        id: Option<&AccountId>,
        values: AccountValues,
        holds_plain_transactions: bool,
    ) -> Result<(), AccountsError> {
        self.repository
            .load()
            .await?
            .check_account(id, values, holds_plain_transactions)
    }

    pub async fn change_account(
        &self,
        id: &AccountId,
        values: AccountValues,
        holds_plain_transactions: bool,
    ) -> Outcome<()> {
        self.change(
            |book| book.change_account(id, values, holds_plain_transactions),
            |_| Some(id.clone()),
        )
        .await
    }

    /// UXC-190: a valuation's amount checked as `set_valuation` would; nothing is saved or
    /// published.
    pub async fn check_valuation(
        &self,
        id: &AccountId,
        amount: Amount,
    ) -> Result<(), AccountsError> {
        self.repository.load().await?.check_valuation(id, amount)
    }

    /// ACC-400, `valuation` with where the transactions stand (the use case
    /// `account_balances`).
    pub async fn set_valuation(&self, id: &AccountId, valuation: Valuation) -> Outcome<()> {
        self.change(
            |book| book.set_valuation(id, valuation),
            |_| Some(id.clone()),
        )
        .await
    }

    /// ACC-410.
    pub async fn remove_valuation(&self, id: &AccountId) -> Outcome<()> {
        self.change(|book| book.remove_valuation(id), |_| Some(id.clone()))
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

/// A change of the account book that its rules admitted, not yet saved: a use case saves it on
/// its unit of work with the other domains' changes, commits, then publishes it
/// (`docs/backend-rules.md` § Contexts and use cases). It holds the accounts' writing lock
/// until it is published or dropped; dropped, it saved nothing and publishes nothing.
pub struct AccountsChange<'a, R> {
    service: &'a AccountsService<R>,
    _writing: MutexGuard<'a, ()>,
    /// The account book as loaded and as changed; none when ACC-030 has already run.
    write: Option<(AccountBook, AccountBook)>,
    /// Whether the change is ACC-030, which is noted as done once saved.
    first_start: bool,
    publications: Publications,
}

/// Each write's facts, in order, with the account they touch; none for an account group.
pub type Publications = Vec<(Option<AccountId>, Vec<Fact>)>;

impl<R: AccountsRepository> AccountsChange<'_, R> {
    /// Writes the change on `work`: ACC-030 always, as it is noted as done even when it
    /// records no fact; any other change only when it records one.
    pub async fn save_in(&self, work: &mut UnitOfWork) -> Result<(), AccountsError> {
        let records = self.publications.iter().any(|(_, facts)| !facts.is_empty());
        match &self.write {
            Some((before, after)) if self.first_start || records => {
                self.service
                    .repository
                    .save_in(work, before, after, self.first_start)
                    .await
            }
            _ => Ok(()),
        }
    }

    /// Once the change is saved: publishes each write's facts with the account they touch, in
    /// order, and returns them all.
    pub fn publish(self) -> Vec<Fact> {
        let mut all = Vec::new();
        for (account_id, facts) in self.publications {
            self.service.publish(account_id, &facts);
            all.extend(facts);
        }
        all
    }
}
