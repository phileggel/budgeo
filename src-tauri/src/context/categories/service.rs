//! What the categories commands do: load the tree, apply a rule, save what changed, publish
//! its facts (ADR-002).

use tokio::sync::Mutex;

use super::domain::{CategoryId, CategoryNode, CategoryTree, Outcome, Place};
use super::error::CategoriesError;
use super::repository::CategoriesRepository;
use crate::changes::{Change, ChangeBus};

/// CAT-090: the number of transactions filed under a category. No transaction exists yet: it
/// is 0 for every category until transactions are kept (#86), so CAT-090 refuses no deletion
/// for its transactions until then.
fn transaction_count(_category: &CategoryId) -> u32 {
    0
}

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
        let _writing = self.writing.lock().await;
        let before = self.repository.load().await?;
        let mut after = before.clone();
        let (value, facts) = rule(&mut after)?;
        if !facts.is_empty() {
            self.repository.save(&before, &after).await?;
            self.bus.publish(Change::Categories(facts.clone()));
        }
        Ok((value, facts))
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

    /// CAT-090, the category alone: the command `delete_category` is the use case
    /// `payee_categories`'s, which then clears the payees' default category.
    pub async fn delete_category(&self, id: &CategoryId) -> Outcome<()> {
        self.change(|tree| tree.delete(id, transaction_count(id)))
            .await
    }
}
