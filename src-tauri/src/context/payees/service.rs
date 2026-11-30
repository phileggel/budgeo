//! What the payees commands do: load the payees, apply a rule, save what changed, publish its
//! facts (ADR-002).

use std::collections::{HashMap, HashSet};

use tokio::sync::Mutex;

use super::domain::{DefaultCategoryId, Outcome, PayeeBook, PayeeId, PayeeSummary, PayeeValues};
use super::error::PayeesError;
use super::repository::PayeesRepository;
use crate::changes::{Change, ChangeBus};

/// The payees domain's service: one change at a time, its facts published once saved.
pub struct PayeesService<R> {
    repository: R,
    writing: Mutex<()>,
    bus: ChangeBus,
}

impl<R: PayeesRepository> PayeesService<R> {
    pub fn new(repository: R, bus: ChangeBus) -> Self {
        Self {
            repository,
            writing: Mutex::new(()),
            bus,
        }
    }

    /// Applies `rule` to the payees, saves them when it records a fact, and publishes the facts
    /// under the writing lock, so they reach the bus in the order of the saves (PAY-080).
    async fn change<T>(&self, rule: impl FnOnce(&mut PayeeBook) -> Outcome<T>) -> Outcome<T> {
        let _writing = self.writing.lock().await;
        let before = self.repository.load().await?;
        let mut after = before.clone();
        let (value, facts) = rule(&mut after)?;
        if !facts.is_empty() {
            self.repository.save(&before, &after).await?;
            self.bus.publish(Change::Payees {
                facts: facts.clone(),
            });
        }
        Ok((value, facts))
    }

    /// PAY-110, given each payee's transaction count (PAY-090, the use case
    /// `payee_transactions`); a payee `transaction_counts` lacks has none.
    pub async fn payees(
        &self,
        transaction_counts: &HashMap<PayeeId, u32>,
    ) -> Result<Vec<PayeeSummary>, PayeesError> {
        let count = |id: &PayeeId| transaction_counts.get(id).copied().unwrap_or(0);
        Ok(self.repository.load().await?.summaries(count))
    }

    /// PAY-040, the categories that exist given by the use case `payee_categories` (PAY-020).
    pub async fn create_payee(
        &self,
        values: PayeeValues,
        existing_categories: &HashSet<DefaultCategoryId>,
    ) -> Outcome<PayeeId> {
        self.change(|book| book.create(values, existing_categories))
            .await
    }

    /// PAY-050, PAY-080, the categories that exist given by the use case `payee_categories`
    /// (PAY-020).
    pub async fn change_payee(
        &self,
        id: &PayeeId,
        values: PayeeValues,
        existing_categories: &HashSet<DefaultCategoryId>,
    ) -> Outcome<()> {
        self.change(|book| book.change(id, values, existing_categories))
            .await
    }

    /// PAY-060's refusals, without merging: the use case `payee_transactions` moves the
    /// transactions (TRX-070) only for a merge the payees' rules admit.
    pub async fn check_merge(&self, id: &PayeeId, kept: &PayeeId) -> Result<(), PayeesError> {
        let mut book = self.repository.load().await?;
        book.merge(id, kept).map(|_| ())
    }

    /// PAY-060, the payees alone: the command `merge_payee` is the use case
    /// `payee_transactions`'s, which moves the transactions first (TRX-070).
    pub async fn merge_payee(&self, id: &PayeeId, kept: &PayeeId) -> Outcome<()> {
        self.change(|book| book.merge(id, kept)).await
    }

    /// PAY-070, given the payee's transaction count (PAY-090, the use case
    /// `payee_transactions`).
    pub async fn delete_payee(&self, id: &PayeeId, transaction_count: u32) -> Outcome<()> {
        self.change(|book| book.delete(id, transaction_count)).await
    }

    /// CAT-090, once the category is deleted (the use case `payee_categories`).
    pub async fn clear_default_category(&self, category: &DefaultCategoryId) -> Outcome<()> {
        self.change(|book| book.clear_default_category(category))
            .await
    }
}
