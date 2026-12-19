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
mod tests {
    use super::*;

    fn names(book: &PaymentMethodBook) -> Vec<&str> {
        book.payment_methods()
            .iter()
            .map(|p| p.name.as_str())
            .collect()
    }

    #[test]
    fn test_trx010_first_payment_methods_in_english_in_their_order() {
        let mut book = PaymentMethodBook::default();
        let facts = book.first_start(Language::En).map(|(_, facts)| facts);
        assert_eq!(facts, Ok(vec![Fact::PaymentMethodCreated; 6]));
        assert_eq!(
            names(&book),
            [
                "Card",
                "Bank transfer",
                "Direct debit",
                "Cheque",
                "Cash withdrawal",
                "Deposit"
            ]
        );
    }

    #[test]
    fn test_trx010_first_payment_methods_in_french() {
        let mut book = PaymentMethodBook::default();
        let started = book.first_start(Language::Fr).map(|(_, facts)| facts.len());
        assert_eq!(started, Ok(6));
        assert_eq!(names(&book)[0], "Carte");
        assert_eq!(names(&book)[5], "Dépôt");
    }

    #[test]
    fn test_trx090_payment_method_name_is_kept_without_its_blanks() {
        let mut book = PaymentMethodBook::default();
        let created = book.create("  Titre Restaurant Orme ").map(|(_, f)| f);
        assert_eq!(created, Ok(vec![Fact::PaymentMethodCreated]));
        assert_eq!(names(&book), ["Titre Restaurant Orme"]);
    }

    #[test]
    fn test_trx090_payment_method_name_another_has_ignoring_case_is_refused() {
        let mut book = PaymentMethodBook::default();
        let first = book.create("Carte Ginkgo").map(|_| ());
        assert_eq!(first, Ok(()));
        let again = book.create("carte GINKGO").map(|_| ());
        assert_eq!(again, Err(TransactionsError::refused(Refusal::NameTaken)));
        assert_eq!(book.payment_methods().len(), 1);
    }

    #[test]
    fn test_trx160_trx200_rename_records_a_fact_only_when_the_name_changes() {
        let mut book = PaymentMethodBook::default();
        let (id, _) = book.create("Carte Ginkgo").expect("created");
        assert_eq!(book.rename(&id, " Carte Ginkgo "), Ok(((), vec![])));
        assert_eq!(
            book.rename(&id, "carte ginkgo"),
            Ok(((), vec![Fact::PaymentMethodRenamed]))
        );
        assert_eq!(names(&book), ["carte ginkgo"]);
    }

    #[test]
    fn test_trx170_trx210_delete_is_refused_with_transactions_or_unknown() {
        let mut book = PaymentMethodBook::default();
        let (id, _) = book.create("Carte Ginkgo").expect("created");
        assert_eq!(
            book.delete(&id, 3),
            Err(TransactionsError::HasTransactions {
                transaction_count: 3
            })
        );
        let unknown = PaymentMethodId::new();
        assert_eq!(
            book.delete(&unknown, 0),
            Err(TransactionsError::PaymentMethodNotFound)
        );
        assert_eq!(
            book.known(&unknown),
            Err(TransactionsError::PaymentMethodNotFound)
        );
        assert_eq!(
            book.delete(&id, 0),
            Ok(((), vec![Fact::PaymentMethodDeleted]))
        );
        assert!(book.payment_methods().is_empty());
    }

    #[test]
    fn test_trx090_empty_payment_method_name_is_refused() {
        let mut book = PaymentMethodBook::default();
        let refused = book.create(" ").map(|_| ());
        assert_eq!(refused, Err(TransactionsError::refused(Refusal::NameEmpty)));
    }

    #[test]
    fn test_imp012_a_migration_starts_only_with_no_transaction_or_emptied() {
        let mut book = PaymentMethodBook::default();
        let created = book.create("Carte Ginkgo").map(|_| ());
        assert_eq!(created, Ok(()));
        let refused = TransactionsError::HasTransactions {
            transaction_count: 2,
        };
        assert_eq!(book.start_migration(None, 2), Err(refused));
        assert_eq!(book.start_migration(None, 0), Ok(((), vec![])));
        assert_eq!(names(&book), ["Carte Ginkgo"]);
        // IMP-016: emptied, it holds what the first start creates.
        let facts = book.start_migration(Some(Language::Fr), 2);
        let facts = facts.map(|(_, facts)| (facts[0], facts.len()));
        assert_eq!(facts, Ok((Fact::BudgeoEmptied, 7)));
        assert_eq!(names(&book).len(), 6);
        assert!(!names(&book).contains(&"Carte Ginkgo"));
    }
}
