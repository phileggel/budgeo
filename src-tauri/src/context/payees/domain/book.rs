//! The payees and their rules (PAY-010 to PAY-110).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use specta::Type;

use super::rules::{clean_name, clean_note, name_key};
use super::values::{DefaultCategoryId, Fact, PayeeId};
use crate::context::payees::error::{PayeesError, Refusal};

/// What a rule gives back: its value and the facts it recorded, or why it was refused.
pub type Outcome<T> = Result<(T, Vec<Fact>), PayeesError>;

/// A payee as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payee {
    pub id: PayeeId,
    pub name: String,
    pub default_category_id: Option<DefaultCategoryId>,
    pub note: Option<String>,
}

impl Payee {
    /// A payee as stored.
    pub fn restore(
        id: PayeeId,
        name: String,
        default_category_id: Option<DefaultCategoryId>,
        note: Option<String>,
    ) -> Self {
        Self {
            id,
            name,
            default_category_id,
            note,
        }
    }
}

/// Every value of a payee the owner sets (`create_payee`, `change_payee`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub struct PayeeValues {
    pub name: String,
    /// None: the payee has no default category.
    pub default_category_id: Option<DefaultCategoryId>,
    /// None: the payee has no note.
    pub note: Option<String>,
}

/// A payee as the view reads it, with its transaction count (PAY-090, PAY-110).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PayeeSummary {
    pub payee_id: PayeeId,
    pub name: String,
    pub default_category_id: Option<DefaultCategoryId>,
    pub note: Option<String>,
    pub transaction_count: u32,
}

/// Every payee.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PayeeBook {
    payees: Vec<Payee>,
}

impl PayeeBook {
    /// The payees as stored.
    pub fn restore(payees: Vec<Payee>) -> Self {
        Self { payees }
    }

    pub fn payees(&self) -> &[Payee] {
        &self.payees
    }

    /// IMP-016: removes every payee.
    pub fn empty(&mut self) -> Vec<Fact> {
        self.payees.clear();
        vec![Fact::BudgeoEmptied]
    }

    fn find(&self, id: &PayeeId) -> Result<&Payee, PayeesError> {
        self.payees
            .iter()
            .find(|p| &p.id == id)
            .ok_or(PayeesError::NotFound)
    }

    /// PAY-010, PAY-020, PAY-030: the values as kept, or every refused value at once
    /// (PAY-040, PAY-050, as ACC-390 says). `except` is the payee changed, whose own name is
    /// not another's.
    fn admit(
        &self,
        values: PayeeValues,
        except: Option<&PayeeId>,
        existing_categories: &HashSet<DefaultCategoryId>,
    ) -> Result<PayeeValues, PayeesError> {
        let mut refusals = Vec::new();
        let name = match clean_name(&values.name) {
            Ok(name) => {
                let key = name_key(&name);
                if self
                    .payees
                    .iter()
                    .any(|p| Some(&p.id) != except && name_key(&p.name) == key)
                {
                    refusals.push(Refusal::NameTaken);
                }
                name
            }
            Err(refusal) => {
                refusals.push(refusal);
                String::new()
            }
        };
        if values
            .default_category_id
            .as_ref()
            .is_some_and(|category| !existing_categories.contains(category))
        {
            refusals.push(Refusal::DefaultCategoryUnknown);
        }
        let note = clean_note(values.note.as_deref())
            .map_err(|refusal| refusals.push(refusal))
            .ok()
            .flatten();
        if !refusals.is_empty() {
            return Err(PayeesError::Refused { refusals });
        }
        Ok(PayeeValues {
            name,
            default_category_id: values.default_category_id,
            note,
        })
    }

    /// PAY-040.
    pub fn create(
        &mut self,
        values: PayeeValues,
        existing_categories: &HashSet<DefaultCategoryId>,
    ) -> Outcome<PayeeId> {
        let values = self.admit(values, None, existing_categories)?;
        let id = PayeeId::new();
        self.payees.push(Payee {
            id: id.clone(),
            name: values.name,
            default_category_id: values.default_category_id,
            note: values.note,
        });
        Ok((id, vec![Fact::PayeeCreated]))
    }

    /// PAY-050, PAY-080: every value that differs is applied, together, each recording its
    /// fact; one refused value applies none.
    pub fn change(
        &mut self,
        id: &PayeeId,
        values: PayeeValues,
        existing_categories: &HashSet<DefaultCategoryId>,
    ) -> Outcome<()> {
        self.find(id)?;
        let values = self.admit(values, Some(id), existing_categories)?;
        let mut facts = Vec::new();
        if let Some(payee) = self.payees.iter_mut().find(|p| &p.id == id) {
            if payee.name != values.name {
                payee.name = values.name;
                facts.push(Fact::PayeeRenamed);
            }
            if payee.default_category_id != values.default_category_id {
                payee.default_category_id = values.default_category_id;
                facts.push(Fact::PayeeDefaultCategoryChanged);
            }
            if payee.note != values.note {
                payee.note = values.note;
                facts.push(Fact::PayeeNoteChanged);
            }
        }
        Ok(((), facts))
    }

    /// PAY-060: the payee merged is deleted; the payee kept keeps its values. Its transactions
    /// follow the payee kept through the use case `payee_transactions` (TRX-070).
    pub fn merge(&mut self, id: &PayeeId, kept: &PayeeId) -> Outcome<()> {
        self.find(id)?;
        self.find(kept)?;
        if id == kept {
            return Err(PayeesError::MergedIntoItself);
        }
        self.payees.retain(|p| &p.id != id);
        Ok(((), vec![Fact::PayeesMerged]))
    }

    /// PAY-070, given the payee's transaction count (PAY-090).
    pub fn delete(&mut self, id: &PayeeId, transaction_count: u32) -> Outcome<()> {
        self.find(id)?;
        if transaction_count > 0 {
            return Err(PayeesError::HasTransactions { transaction_count });
        }
        self.payees.retain(|p| &p.id != id);
        Ok(((), vec![Fact::PayeeDeleted]))
    }

    /// CAT-090: the payees whose default category was `category` have none, each recording
    /// *payee default category changed*.
    pub fn clear_default_category(&mut self, category: &DefaultCategoryId) -> Outcome<()> {
        let mut facts = Vec::new();
        for payee in self
            .payees
            .iter_mut()
            .filter(|p| p.default_category_id.as_ref() == Some(category))
        {
            payee.default_category_id = None;
            facts.push(Fact::PayeeDefaultCategoryChanged);
        }
        Ok(((), facts))
    }

    /// PAY-110, given each payee's transaction count (PAY-090), by name ignoring case: the
    /// window orders them in the interface's language.
    pub fn summaries(&self, transaction_count: impl Fn(&PayeeId) -> u32) -> Vec<PayeeSummary> {
        let mut summaries: Vec<PayeeSummary> = self
            .payees
            .iter()
            .map(|p| PayeeSummary {
                payee_id: p.id.clone(),
                name: p.name.clone(),
                default_category_id: p.default_category_id.clone(),
                note: p.note.clone(),
                transaction_count: transaction_count(&p.id),
            })
            .collect();
        summaries.sort_by(|a, b| {
            (name_key(&a.name), &a.payee_id).cmp(&(name_key(&b.name), &b.payee_id))
        });
        summaries
    }
}

#[cfg(test)]
#[path = "book_tests.rs"]
mod tests;
