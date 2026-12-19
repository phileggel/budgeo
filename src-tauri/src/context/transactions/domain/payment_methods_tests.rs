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

/// A book of the owner's, whose one payment method the first start does not create.
fn owned() -> PaymentMethodBook {
    let mut book = PaymentMethodBook::default();
    book.create("Carte Ginkgo").expect("created");
    book
}

#[test]
fn test_imp012_a_migration_does_not_start_with_transactions() {
    let mut book = owned();
    let refused = TransactionsError::HasTransactions {
        transaction_count: 2,
    };
    assert_eq!(book.start_migration(None, 2), Err(refused));
    assert_eq!(names(&book), ["Carte Ginkgo"]);
}

#[test]
fn test_imp012_a_migration_with_no_transaction_keeps_the_payment_methods() {
    let mut book = owned();
    assert_eq!(book.start_migration(None, 0), Ok(((), vec![])));
    assert_eq!(names(&book), ["Carte Ginkgo"]);
}

#[test]
fn test_imp016_an_emptied_budgeo_holds_the_first_start_s_payment_methods() {
    let mut book = owned();
    let mut first = PaymentMethodBook::default();
    let (_, created) = first.first_start(Language::Fr).expect("started");
    let (_, facts) = book
        .start_migration(Some(Language::Fr), 2)
        .expect("emptied");
    assert_eq!(facts, [vec![Fact::BudgeoEmptied], created].concat());
    assert_eq!(names(&book), names(&first));
}
