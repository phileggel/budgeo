//! What the payees commands do: load the payees, apply a rule, save what changed, publish its
//! facts (ADR-002).

use std::collections::{HashMap, HashSet};

use tokio::sync::{Mutex, MutexGuard};

use super::domain::{
    DefaultCategoryId, Fact, Outcome, PayeeBook, PayeeId, PayeeSummary, PayeeValues,
};
use super::error::PayeesError;
use super::repository::PayeesRepository;
use crate::changes::{Change, ChangeBus};
use crate::unit_of_work::UnitOfWork;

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

    /// Applies `rule` to the payees under the writing lock, and returns the change unsaved.
    async fn stage<T>(
        &self,
        rule: impl FnOnce(&mut PayeeBook) -> Outcome<T>,
    ) -> Result<PayeesChange<'_, R, T>, PayeesError> {
        let writing = self.writing.lock().await;
        let before = self.repository.load().await?;
        let mut after = before.clone();
        let (value, facts) = rule(&mut after)?;
        Ok(PayeesChange {
            service: self,
            _writing: writing,
            before,
            after,
            value,
            facts,
        })
    }

    /// Applies `rule` to the payees, saves them when it records a fact, and publishes the facts
    /// under the writing lock, so they reach the bus in the order of the saves (PAY-080).
    async fn change<T>(&self, rule: impl FnOnce(&mut PayeeBook) -> Outcome<T>) -> Outcome<T> {
        let change = self.stage(rule).await?;
        if !change.facts.is_empty() {
            self.repository.save(&change.before, &change.after).await?;
        }
        Ok(change.publish())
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

    /// Several creations in the book under the writing lock, unsaved: the use case `migration`
    /// saves them with its other domains' changes (IMP-200). `plan` applies the rules and gives
    /// their facts; its error drops every creation.
    pub async fn stage_plan(
        &self,
        plan: impl FnOnce(&mut PayeeBook) -> Result<Vec<Fact>, PayeesError>,
    ) -> Result<PayeesChange<'_, R, ()>, PayeesError> {
        self.stage(|book| Ok(((), plan(book)?))).await
    }

    /// PAY-060, the payees alone, unsaved: the command `merge_payee` is the use case
    /// `payee_transactions`'s, which saves it with the transactions moved (TRX-070).
    pub async fn stage_merge(
        &self,
        id: &PayeeId,
        kept: &PayeeId,
    ) -> Result<PayeesChange<'_, R, ()>, PayeesError> {
        self.stage(|book| book.merge(id, kept)).await
    }

    /// PAY-070, given the payee's transaction count (PAY-090, the use case
    /// `payee_transactions`).
    pub async fn delete_payee(&self, id: &PayeeId, transaction_count: u32) -> Outcome<()> {
        self.change(|book| book.delete(id, transaction_count)).await
    }

    /// CAT-090, unsaved: the use case `payee_categories` saves it with the category deleted.
    pub async fn stage_clear_default_category(
        &self,
        category: &DefaultCategoryId,
    ) -> Result<PayeesChange<'_, R, ()>, PayeesError> {
        self.stage(|book| book.clear_default_category(category))
            .await
    }
}

/// A change of the payees that their rules admitted, not yet saved: a use case saves it on its
/// unit of work with the other domains' changes, commits, then publishes it
/// (`docs/backend-rules.md` § Contexts and use cases). It holds the payees' writing lock until
/// it is published or dropped; dropped, it saved nothing and publishes nothing.
pub struct PayeesChange<'a, R, T> {
    service: &'a PayeesService<R>,
    _writing: MutexGuard<'a, ()>,
    before: PayeeBook,
    after: PayeeBook,
    value: T,
    facts: Vec<Fact>,
}

impl<R: PayeesRepository, T> PayeesChange<'_, R, T> {
    /// Writes the change on `work`; a change that records no fact writes nothing.
    pub async fn save_in(&self, work: &mut UnitOfWork) -> Result<(), PayeesError> {
        if self.facts.is_empty() {
            return Ok(());
        }
        self.service
            .repository
            .save_in(work, &self.before, &self.after)
            .await
    }

    /// Once the change is saved: publishes its facts, still under the writing lock, so they
    /// reach the bus in the order of the saves.
    pub fn publish(self) -> (T, Vec<Fact>) {
        if !self.facts.is_empty() {
            self.service.bus.publish(Change::Payees {
                facts: self.facts.clone(),
            });
        }
        (self.value, self.facts)
    }
}
