use super::*;

const FIFTY: i64 = 5_000_000;

fn day(day: i8) -> Date {
    Date::new(2026, 3, day).expect("a day of March")
}

fn account(name: &str) -> AccountId {
    AccountId(name.to_owned())
}

fn one(account: &AccountId, amount: i64) -> Move<'_> {
    Move {
        account,
        date: day(5),
        amount,
        plain_line: true,
    }
}

#[test]
fn test_imp310_e1_move_out_and_move_in_of_the_same_day_are_linked() {
    let (current, savings) = (account("Current"), account("Savings"));
    let links = link_moves(&[one(&current, -10 * FIFTY), one(&savings, 10 * FIFTY)]);
    assert_eq!(
        links,
        Links {
            linked: vec![(0, 1)],
            ..Links::default()
        }
    );
}

#[test]
fn test_imp310_moves_of_two_days_are_not_linked() {
    let (current, savings) = (account("Current"), account("Savings"));
    let moved_in = Move {
        date: day(6),
        ..one(&savings, 10 * FIFTY)
    };
    let links = link_moves(&[one(&current, -10 * FIFTY), moved_in]);
    assert_eq!(links.linked, []);
    assert_eq!(links.one_sided, [0, 1]);
}

#[test]
fn test_imp330_a_move_with_a_category_is_not_one_sided() {
    let (current, savings) = (account("Current"), account("Savings"));
    let filed = Move {
        plain_line: false,
        ..one(&current, -10 * FIFTY)
    };
    let links = link_moves(&[filed, one(&savings, 10 * FIFTY)]);
    assert_eq!(links.linked, []);
    assert_eq!(links.one_sided, [1]);
}

#[test]
fn test_imp310_imp330_moves_of_one_account_are_one_sided_and_those_of_zero_are_not() {
    let (current, savings) = (account("Current"), account("Savings"));
    let links = link_moves(&[
        one(&current, -FIFTY),
        one(&current, FIFTY),
        one(&savings, 0),
        one(&current, 0),
    ]);
    assert_eq!(links.linked, []);
    assert_eq!(links.one_sided, [0, 1]);
}

#[test]
fn test_imp320_e1_moves_between_two_accounts_are_linked_in_their_order() {
    let (current, savings) = (account("Current"), account("Savings"));
    let links = link_moves(&[
        one(&current, -FIFTY),
        one(&current, -FIFTY),
        one(&savings, FIFTY),
        one(&savings, FIFTY),
    ]);
    assert_eq!(links.linked, [(0, 2), (1, 3)]);
    assert_eq!(links.several, []);
}

#[test]
fn test_imp320_a_set_of_three_accounts_is_left_with_its_candidates() {
    let (current, savings, joint) = (account("Current"), account("Savings"), account("Joint"));
    let links = link_moves(&[
        one(&current, -FIFTY),
        one(&savings, FIFTY),
        one(&joint, FIFTY),
    ]);
    assert_eq!(links.linked, []);
    assert_eq!(links.several, [(0, vec![1, 2]), (1, vec![0]), (2, vec![0])]);
}

#[test]
fn test_imp320_not_as_many_out_as_in_links_none() {
    let (current, savings) = (account("Current"), account("Savings"));
    let links = link_moves(&[
        one(&current, -FIFTY),
        one(&savings, FIFTY),
        one(&savings, FIFTY),
    ]);
    assert_eq!(links.linked, []);
    assert_eq!(links.several, [(0, vec![1, 2]), (1, vec![0]), (2, vec![0])]);
}
