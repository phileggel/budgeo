//! The payment methods and their rules (TRX-010, TRX-090).

use serde::Serialize;
use specta::Type;

use super::rules::{clean_name, name_key};
use super::values::{Fact, Language, PaymentMethodId};
use crate::context::transactions::error::{Refusal, TransactionsError};

/// What a rule gives back: its value and the facts it recorded, or why it was refused.
pub type Outcome<T> = Result<(T, Vec<Fact>), TransactionsError>;

/// A payment method as stored, in the order Budgeo created them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentMethod {
    pub payment_method_id: PaymentMethodId,
    pub name: String,
}

impl PaymentMethod {
    /// A payment method as stored.
    pub fn restore(payment_method_id: PaymentMethodId, name: String) -> Self {
        Self {
            payment_method_id,
            name,
        }
    }
}

/// A payment method as the window reads it: its name and its transaction count (TRX-180,
/// TRX-190).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PaymentMethodSummary {
    pub payment_method_id: PaymentMethodId,
    pub name: String,
    pub transaction_count: u32,
}

/// Every payment method, in the order Budgeo created them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaymentMethodBook {
    payment_methods: Vec<PaymentMethod>,
}

impl PaymentMethodBook {
    /// The payment methods as stored, in the order they were created.
    pub fn restore(payment_methods: Vec<PaymentMethod>) -> Self {
        Self { payment_methods }
    }

    pub fn payment_methods(&self) -> &[PaymentMethod] {
        &self.payment_methods
    }

    /// What a migration starts from: these payment methods in a Budgeo with no transaction, else
    /// refused (IMP-012); or the first ones again when the owner empties it, `emptied` giving
    /// the interface's language (IMP-016).
    pub fn start_migration(
        &mut self,
        emptied: Option<Language>,
        transaction_count: u32,
    ) -> Outcome<()> {
        match emptied {
            Some(language) => self.empty(language),
            None if transaction_count > 0 => {
                Err(TransactionsError::HasTransactions { transaction_count })
            }
            None => Ok(((), Vec::new())),
        }
    }

    /// IMP-016: removes every payment method, then creates what TRX-010 creates.
    pub fn empty(&mut self, language: Language) -> Outcome<()> {
        self.payment_methods.clear();
        let mut facts = vec![Fact::BudgeoEmptied];
        facts.extend(self.first_start(language)?.1);
        Ok(((), facts))
    }

    /// TRX-190: every payment method, in the order Budgeo created them, with its transaction
    /// count; one `count` does not know has none.
    pub fn summaries(&self, count: impl Fn(&PaymentMethodId) -> u32) -> Vec<PaymentMethodSummary> {
        self.payment_methods
            .iter()
            .map(|p| PaymentMethodSummary {
                payment_method_id: p.payment_method_id.clone(),
                name: p.name.clone(),
                transaction_count: count(&p.payment_method_id),
            })
            .collect()
    }

    /// TRX-210: refuses a payment method that does not exist, before anything else is checked.
    pub fn known(&self, id: &PaymentMethodId) -> Result<(), TransactionsError> {
        self.index_of(id).map(|_| ())
    }

    /// TRX-210: the place of a payment method that exists.
    fn index_of(&self, id: &PaymentMethodId) -> Result<usize, TransactionsError> {
        self.payment_methods
            .iter()
            .position(|p| &p.payment_method_id == id)
            .ok_or(TransactionsError::PaymentMethodNotFound)
    }

    /// TRX-090: `name` kept as ACC-020 keeps names, refused when a payment method other than
    /// `except` has it, ignoring case.
    fn admitted_name(
        &self,
        name: &str,
        except: Option<&PaymentMethodId>,
    ) -> Result<String, TransactionsError> {
        let name = clean_name(name).map_err(TransactionsError::refused)?;
        let key = name_key(&name);
        if self
            .payment_methods
            .iter()
            .any(|p| Some(&p.payment_method_id) != except && name_key(&p.name) == key)
        {
            return Err(TransactionsError::refused(Refusal::NameTaken));
        }
        Ok(name)
    }

    /// TRX-150: a payment method with a name TRX-090 admits; TRX-010 creates the first ones
    /// through it.
    pub fn create(&mut self, name: &str) -> Outcome<PaymentMethodId> {
        let name = self.admitted_name(name, None)?;
        let id = PaymentMethodId::new();
        self.payment_methods.push(PaymentMethod {
            payment_method_id: id.clone(),
            name,
        });
        Ok((id, vec![Fact::PaymentMethodCreated]))
    }

    /// TRX-160: renamed to a name TRX-090 admits; TRX-200: to the name it has, character for
    /// character, it changes nothing and records no fact.
    pub fn rename(&mut self, id: &PaymentMethodId, name: &str) -> Outcome<()> {
        let index = self.index_of(id)?;
        let name = self.admitted_name(name, Some(id))?;
        if self.payment_methods[index].name == name {
            return Ok(((), vec![]));
        }
        self.payment_methods[index].name = name;
        Ok(((), vec![Fact::PaymentMethodRenamed]))
    }

    /// TRX-170: deleted when no transaction has it, given its transaction count (TRX-180).
    pub fn delete(&mut self, id: &PaymentMethodId, transaction_count: u32) -> Outcome<()> {
        let index = self.index_of(id)?;
        if transaction_count > 0 {
            return Err(TransactionsError::HasTransactions { transaction_count });
        }
        self.payment_methods.remove(index);
        Ok(((), vec![Fact::PaymentMethodDeleted]))
    }

    /// TRX-010: the six first payment methods, in their order, named once in the interface's
    /// language (as ACC-030 says). The service runs it only when none was ever created.
    pub fn first_start(&mut self, language: Language) -> Outcome<()> {
        let names = match language {
            Language::Fr => [
                "Carte",
                "Virement",
                "Prélèvement",
                "Chèque",
                "Retrait d'espèces",
                "Dépôt",
            ],
            Language::En => [
                "Card",
                "Bank transfer",
                "Direct debit",
                "Cheque",
                "Cash withdrawal",
                "Deposit",
            ],
        };
        let mut facts = Vec::new();
        for name in names {
            facts.extend(self.create(name)?.1);
        }
        Ok(((), facts))
    }
}

#[cfg(test)]
#[path = "payment_methods_tests.rs"]
mod tests;
