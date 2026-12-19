//! What the categories commands do: load the tree, apply a rule, save what changed, publish
//! its facts (ADR-002).

use tokio::sync::{Mutex, MutexGuard};

use super::domain::{CategoryId, CategoryNode, CategoryTree, Fact, Outcome, Place};
use super::error::CategoriesError;
use super::repository::CategoriesRepository;
use crate::changes::{Change, ChangeBus};
use crate::unit_of_work::UnitOfWork;

/// The categories domain's service: one change at a time, its facts published once saved.
pub struct CategoriesService<R> {
    repository: R,
    writing: Mutex<()>,
    bus: ChangeBus,
}

impl<R: CategoriesRepository> CategoriesService<R> {
    pub fn new(repository: R, bus: ChangeBus) -> Self {
        Self {
            repository,
            writing: Mutex::new(()),
            bus,
        }
    }

    /// Applies `rule` to the tree, saves it when it records a fact, and publishes the facts
    /// under the writing lock, so they reach the bus in the order of the saves (CAT-110).
    async fn change<T>(&self, rule: impl FnOnce(&mut CategoryTree) -> Outcome<T>) -> Outcome<T> {
        let change = self.stage(rule).await?;
        if !change.facts.is_empty() {
            self.repository.save(&change.before, &change.after).await?;
        }
        Ok(change.publish())
    }

    /// Applies `rule` to the tree under the writing lock, and returns the change unsaved.
    async fn stage<T>(
        &self,
        rule: impl FnOnce(&mut CategoryTree) -> Outcome<T>,
    ) -> Result<CategoriesChange<'_, R, T>, CategoriesError> {
        let writing = self.writing.lock().await;
        let before = self.repository.load().await?;
        let mut after = before.clone();
        let (value, facts) = rule(&mut after)?;
        Ok(CategoriesChange {
            service: self,
            _writing: writing,
            before,
            after,
            value,
            facts,
        })
    }

    pub async fn categories(&self) -> Result<Vec<CategoryNode>, CategoriesError> {
        Ok(self.repository.load().await?.nodes())
    }

    pub async fn create_category(&self, name: &str, place: &Place) -> Outcome<CategoryId> {
        self.change(|tree| tree.create(name, place)).await
    }

    pub async fn rename_category(&self, id: &CategoryId, name: &str) -> Outcome<()> {
        self.change(|tree| tree.rename(id, name)).await
    }

    pub async fn reorder_category(&self, id: &CategoryId, position: u32) -> Outcome<()> {
        self.change(|tree| tree.reorder(id, position)).await
    }

    pub async fn move_category(&self, id: &CategoryId, place: &Place) -> Outcome<()> {
        self.change(|tree| tree.move_to(id, place)).await
    }

    /// Several creations in the tree under the writing lock, unsaved: the use case `migration`
    /// saves them with its other domains' changes (IMP-200). `plan` applies the rules and gives
    /// their facts; its error drops every creation.
    pub async fn stage_plan(
        &self,
        plan: impl FnOnce(&mut CategoryTree) -> Result<Vec<Fact>, CategoriesError>,
    ) -> Result<CategoriesChange<'_, R, ()>, CategoriesError> {
        self.stage(|tree| Ok(((), plan(tree)?))).await
    }

    /// CAT-090, the category alone, unsaved, given the number of transactions filed under it:
    /// the command `delete_category` is the use case `payee_categories`'s, which counts them and
    /// saves the deletion with the payees' default category cleared.
    pub async fn stage_delete(
        &self,
        id: &CategoryId,
        transaction_count: u32,
    ) -> Result<CategoriesChange<'_, R, ()>, CategoriesError> {
        self.stage(|tree| tree.delete(id, transaction_count)).await
    }
}

/// A change of the categories that their rules admitted, not yet saved: a use case saves it on
/// its unit of work with the other domains' changes, commits, then publishes it
/// (`docs/backend-rules.md` § Contexts and use cases). It holds the categories' writing lock
/// until it is published or dropped; dropped, it saved nothing and publishes nothing.
pub struct CategoriesChange<'a, R, T> {
    service: &'a CategoriesService<R>,
    _writing: MutexGuard<'a, ()>,
    before: CategoryTree,
    after: CategoryTree,
    value: T,
    facts: Vec<Fact>,
}

impl<R: CategoriesRepository, T> CategoriesChange<'_, R, T> {
    /// Writes the change on `work`; a change that records no fact writes nothing.
    pub async fn save_in(&self, work: &mut UnitOfWork) -> Result<(), CategoriesError> {
        if self.facts.is_empty() {
            return Ok(());
        }
        self.service
            .repository
            .save_in(work, &self.before, &self.after)
            .await
    }

    /// Once the change is saved: publishes its facts, still under the writing lock, so they
    /// reach the bus in the order of the saves (CAT-110).
    pub fn publish(self) -> (T, Vec<Fact>) {
        if !self.facts.is_empty() {
            self.service.bus.publish(Change::Categories {
                facts: self.facts.clone(),
            });
        }
        (self.value, self.facts)
    }
}
