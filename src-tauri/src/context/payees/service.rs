//! What the payees commands do: load the payees, apply a rule, save what changed, publish its
//! facts (ADR-002).

use std::collections::HashSet;

use tokio::sync::Mutex;

use super::domain::{DefaultCategoryId, Outcome, PayeeBook, PayeeId, PayeeSummary, PayeeValues};
use super::error::PayeesError;
use super::repository::PayeesRepository;
use crate::changes::{Change, ChangeBus};

/// PAY-090: the transaction count of a payee. No transaction exists yet: it is 0 for every
/// payee until transactions are kept (#86), so PAY-070 refuses no deletion until then.
fn transaction_count(_payee: &PayeeId) -> u32 {
    0
}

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
            self.bus.publish(Change::Payees(facts.clone()));
        }
        Ok((value, facts))
    }

    /// PAY-110.
    pub async fn payees(&self) -> Result<Vec<PayeeSummary>, PayeesError> {
        Ok(self.repository.load().await?.summaries(transaction_count))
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

    /// PAY-060.
    pub async fn merge_payee(&self, id: &PayeeId, kept: &PayeeId) -> Outcome<()> {
        self.change(|book| book.merge(id, kept)).await
    }

    /// PAY-070.
    pub async fn delete_payee(&self, id: &PayeeId) -> Outcome<()> {
        self.change(|book| book.delete(id, transaction_count(id)))
            .await
    }

    /// CAT-090, once the category is deleted (the use case `payee_categories`).
    pub async fn clear_default_category(&self, category: &DefaultCategoryId) -> Outcome<()> {
        self.change(|book| book.clear_default_category(category))
            .await
    }
}
