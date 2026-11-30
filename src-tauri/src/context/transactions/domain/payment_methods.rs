//! The payment methods and their rules (TRX-010, TRX-090).

use serde::Serialize;
use specta::Type;

use super::rules::{clean_name, name_key};
use super::values::{Fact, Language, PaymentMethodId};
use crate::context::transactions::error::{Refusal, TransactionsError};

/// What a rule gives back: its value and the facts it recorded, or why it was refused.
pub type Outcome<T> = Result<(T, Vec<Fact>), TransactionsError>;

/// A payment method as stored and as the window reads it, in the order Budgeo created them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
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

    /// A payment method named by TRX-090: its name kept as ACC-020 keeps names, refused when
    /// another payment method has it, ignoring case. The owner creates none yet (#88): TRX-010
    /// creates the first ones through it.
    pub fn create(&mut self, name: &str) -> Outcome<PaymentMethodId> {
        let name = clean_name(name).map_err(TransactionsError::refused)?;
        let key = name_key(&name);
        if self
            .payment_methods
            .iter()
            .any(|p| name_key(&p.name) == key)
        {
            return Err(TransactionsError::refused(Refusal::NameTaken));
        }
        let id = PaymentMethodId::new();
        self.payment_methods.push(PaymentMethod {
            payment_method_id: id.clone(),
            name,
        });
        Ok((id, vec![Fact::PaymentMethodCreated]))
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
    fn test_trx090_empty_payment_method_name_is_refused() {
        let mut book = PaymentMethodBook::default();
        let refused = book.create(" ").map(|_| ());
        assert_eq!(refused, Err(TransactionsError::refused(Refusal::NameEmpty)));
    }
}
