//! Emptying the account book before the migration (IMP-012, IMP-016).

use super::book::{AccountBook, Language};
use super::values::Fact;

impl AccountBook {
    /// The number of accounts, open or closed (IMP-012).
    pub fn account_count(&self) -> usize {
        self.accounts.len()
    }

    /// IMP-012: whether Budgeo is empty, with `transaction_count` the transactions it holds.
    pub fn is_budgeo_empty(&self, transaction_count: u32) -> bool {
        self.accounts.is_empty() && transaction_count == 0
    }

    /// IMP-016: removes every account, account group, bank and holder, then creates what
    /// ACC-030 creates.
    pub fn empty(&mut self, language: Language) -> Vec<Fact> {
        *self = Self::default();
        let mut facts = vec![Fact::BudgeoEmptied];
        facts.extend(self.first_start(language));
        facts
    }
}

#[cfg(test)]
#[path = "emptying_tests.rs"]
mod tests;
