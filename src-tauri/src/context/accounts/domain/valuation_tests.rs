//! ACC-165, ACC-167 and ACC-400 to ACC-420 on the account book.

use std::collections::HashMap;

use super::*;
use crate::context::accounts::domain::{Language, NewAccount};
use crate::context::accounts::error::EntityKind;

fn day(d: i8) -> Date {
    Date::constant(2026, 6, d)
}

fn worth(amount: i64, d: i8) -> Valuation {
    Valuation {
        amount: Amount(amount),
        valuation_date: day(d),
        last_sequence: 0,
    }
}

/// A book with one account of this account type, opened with 5 euros.
fn book_with(account_type: AccountType) -> (AccountBook, AccountId) {
    let mut book = AccountBook::default();
    book.first_start(Language::Fr);
    let account = NewAccount {
        name: "PEA".to_owned(),
        account_group_id: book.account_groups[0].id.clone(),
        account_type: Some(account_type),
        opening_balance: Some(Amount(500_000)),
        overdraft_limit: Some(Amount(100_000)),
        ..NewAccount::default()
    };
    let (id, _) = book.create_account(account, day(1)).expect("created");
    (book, id)
}

#[test]
fn test_acc400_a_valuation_replaces_the_one_held_and_the_same_records_nothing() {
    let (mut book, id) = book_with(AccountType::Investment);
    let changed = Ok(((), vec![Fact::ValuationChanged]));
    assert_eq!(book.set_valuation(&id, worth(900, 3)), changed);
    let same = Valuation {
        last_sequence: 7,
        ..worth(900, 3)
    };
    assert_eq!(book.set_valuation(&id, same), Ok(((), vec![])));
    assert_eq!(book.valuations(), [(id.clone(), worth(900, 3))]);
    assert_eq!(book.set_valuation(&id, worth(900, 4)), changed);
    book.close_account(&id).expect("closed");
    assert_eq!(book.set_valuation(&id, worth(0, 4)), changed);
    assert_eq!(book.valuations(), [(id, worth(0, 4))]);
}

#[test]
fn test_acc400_acc310_a_valuation_is_refused_when_negative_or_for_another_account_type() {
    let (mut book, id) = book_with(AccountType::Savings);
    let refused = AccountsError::Refused {
        refusals: vec![Refusal::NotAnInvestment, Refusal::NegativeValuation],
    };
    assert_eq!(book.check_valuation(&id, Amount(-1)), Err(refused.clone()));
    assert_eq!(book.set_valuation(&id, worth(-1, 3)), Err(refused));
    let unknown = AccountsError::not_found(EntityKind::Account);
    assert_eq!(
        book.set_valuation(&AccountId::new(), worth(1, 3)),
        Err(unknown.clone())
    );
    assert_eq!(book.remove_valuation(&AccountId::new()), Err(unknown));
    assert_eq!(book.valuations(), []);
}

#[test]
fn test_acc410_removing_a_valuation_is_recorded_once() {
    let (mut book, id) = book_with(AccountType::Investment);
    book.set_valuation(&id, worth(900, 3)).expect("given");
    let removed = book.remove_valuation(&id);
    assert_eq!(removed, Ok(((), vec![Fact::ValuationRemoved])));
    assert_eq!(book.remove_valuation(&id), Ok(((), vec![])));
}

#[test]
fn test_acc325_to_acc340_balances_of_an_investment() {
    let (mut book, id) = book_with(AccountType::Investment);
    let sums = |later| {
        let sums = TransactionSums {
            all_transactions: Amount(300_000),
            reconciled_transactions: Amount(0),
            later_than_valuation: later,
        };
        HashMap::from([(id.clone(), sums)])
    };
    let read = |book: &AccountBook, later| {
        let account = book.overview(&sums(later)).account_groups[0].accounts[0].clone();
        let since = account
            .valuation
            .map(|v| (v.has_later_transactions, v.difference.0));
        (account.real_balance.0, account.bank_balance.0, since)
    };
    assert_eq!(read(&book, None), (800_000, 800_000, None));
    book.set_valuation(&id, worth(900_000, 3)).expect("given");
    assert_eq!(
        read(&book, None),
        (900_000, 800_000, Some((false, 100_000)))
    );
    let later = Some(Amount(-50_000));
    assert_eq!(read(&book, later), (850_000, 800_000, Some((true, 50_000))));
    // Two later transfers that cancel out are later all the same.
    assert_eq!(
        read(&book, Some(Amount(0))),
        (900_000, 800_000, Some((true, 100_000)))
    );
}

#[test]
fn test_acc167_an_investment_keeps_no_overdraft_limit() {
    let (book, id) = book_with(AccountType::Investment);
    assert_eq!(book.account(&id).and_then(|a| a.overdraft_limit), None);
    let (mut book, id) = book_with(AccountType::Savings);
    let mut values = book.known_account(&id).expect("known").values();
    values.account_type = AccountType::Investment;
    // ACC-167 drops even a limit ACC-190 refuses.
    values.overdraft_limit = Some(Amount(-1));
    let facts = vec![Fact::AccountDetailsChanged];
    assert_eq!(book.change_account(&id, values, false), Ok(((), facts)));
    assert_eq!(book.account(&id).and_then(|a| a.overdraft_limit), None);
}

#[test]
fn test_acc165_acc390_an_account_with_a_plain_transaction_becomes_no_investment() {
    let (mut book, id) = book_with(AccountType::Savings);
    let mut values = book.known_account(&id).expect("known").values();
    values.account_type = AccountType::Investment;
    values.name = String::new();
    let refused = Err(AccountsError::Refused {
        refusals: vec![Refusal::HoldsPlainTransactions, Refusal::NameEmpty],
    });
    assert_eq!(book.check_account(Some(&id), values.clone(), true), refused);
    assert_eq!(
        book.change_account(&id, values, true),
        refused.map(|()| ((), vec![]))
    );
}

#[test]
fn test_acc420_another_account_type_loses_the_valuation_any_other_change_keeps_it() {
    let (mut book, id) = book_with(AccountType::Investment);
    book.set_valuation(&id, worth(900, 3)).expect("given");
    let mut values = book.known_account(&id).expect("known").values();
    values.name = "Assurance vie".to_owned();
    book.change_account(&id, values.clone(), false)
        .expect("renamed");
    assert_eq!(book.valuations().len(), 1);
    values.account_type = AccountType::Savings;
    assert_eq!(
        book.change_account(&id, values, false),
        Ok((
            (),
            vec![Fact::AccountDetailsChanged, Fact::ValuationRemoved]
        ))
    );
    assert_eq!(book.valuations(), []);
}

#[test]
fn test_acc420_a_stored_valuation_of_another_account_type_cannot_be_read() {
    let (book, id) = book_with(AccountType::Savings);
    let values = book.known_account(&id).expect("known").values();
    let state = crate::context::accounts::domain::AccountState::Open;
    assert!(Account::restore(id, 1, state, values, Some(worth(1, 3))).is_err());
}
