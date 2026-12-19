use jiff::civil::Date;

use super::super::account::NewAccount;
use super::*;

/// A French book after the first start, with one account, closed. An invented name.
fn with_a_closed_account() -> AccountBook {
    let mut book = AccountBook::default();
    book.first_start(Language::Fr);
    let account = NewAccount {
        name: "Compte Tilleul".to_owned(),
        account_group_id: book.account_groups[0].id.clone(),
        ..NewAccount::default()
    };
    let (id, _) = book
        .create_account(account, Date::constant(2026, 12, 19))
        .unwrap();
    book.close_account(&id).unwrap();
    book
}

#[test]
fn test_imp012_budgeo_is_empty_with_no_account_and_no_transaction() {
    let mut started = AccountBook::default();
    started.first_start(Language::Fr);
    // Account groups and a holder do not count; a closed account does.
    assert!(started.is_budgeo_empty(0));
    assert!(!started.is_budgeo_empty(1));
    let used = with_a_closed_account();
    assert!(!used.is_budgeo_empty(0));
    assert_eq!(used.account_count(), 1);
}

#[test]
fn test_imp016_emptying_leaves_what_the_first_start_creates() {
    let mut book = with_a_closed_account();
    book.create_bank("Banque Tilleul").unwrap();
    let mut first = AccountBook::default();
    let mut facts = vec![Fact::BudgeoEmptied];
    facts.extend(first.first_start(Language::En));
    assert_eq!(book.empty(Language::En), facts);
    assert!(book.accounts.is_empty());
    assert!(book.banks.is_empty());
    let names = |book: &AccountBook| -> Vec<String> {
        book.account_groups.iter().map(|g| g.name.clone()).collect()
    };
    assert_eq!(names(&book), names(&first));
}
