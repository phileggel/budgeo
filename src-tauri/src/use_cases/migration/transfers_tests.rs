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
        account_name: &account.0,
        date: day(5),
        amount,
        plain_line: true,
        payee: None,
        note: None,
    }
}

fn choice(at: usize, candidates: &[usize], suggestion: Option<usize>) -> Choice {
    Choice {
        at,
        candidates: candidates.to_vec(),
        suggestion,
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
        date: day(11),
        ..one(&savings, 10 * FIFTY)
    };
    let links = link_moves(&[one(&current, -10 * FIFTY), moved_in]);
    assert_eq!(links.linked, []);
    assert_eq!(links.choices, []);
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
    assert_eq!(links.choices, []);
    assert!(links.one_sided.is_empty());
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
    assert_eq!(links.choices, [choice(0, &[1, 2], None)]);
    assert_eq!(links.one_sided, [0, 1, 2]);
}

#[test]
fn test_imp320_as_many_in_two_accounts_as_out_of_one_links_none() {
    let (current, savings, joint) = (account("Current"), account("Savings"), account("Joint"));
    let links = link_moves(&[
        one(&current, -FIFTY),
        one(&current, -FIFTY),
        one(&savings, FIFTY),
        one(&joint, FIFTY),
    ]);
    assert_eq!(links.linked, []);
    assert_eq!(
        links.choices,
        [choice(0, &[2, 3], None), choice(1, &[2, 3], None)]
    );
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
    assert_eq!(links.choices, [choice(0, &[1, 2], None)]);
    assert_eq!(links.one_sided, [0, 1, 2]);
}

#[test]
fn test_imp390_the_only_incoming_move_is_asked_about_when_several_go_out() {
    let (current, savings) = (account("Current"), account("Savings"));
    let moves = [
        one(&current, -FIFTY),
        one(&current, -FIFTY),
        one(&savings, FIFTY),
    ];
    let mut links = link_moves(&moves);
    assert_eq!(links.choices, [choice(2, &[0, 1], None)]);
    let chosen = MatchAnswer {
        position: 2,
        other_side: Some(1),
    };
    assert_eq!(links.answer(&moves, &[chosen]), Ok(()));
    assert_eq!(links.linked, [(1, 2)]);
    assert_eq!(links.one_sided, [0]);
}

#[test]
fn test_imp390_an_answer_the_preview_does_not_offer_is_unknown() {
    let (current, savings) = (account("Current"), account("Savings"));
    let moves = [
        one(&current, -FIFTY),
        one(&current, -FIFTY),
        one(&savings, FIFTY),
        one(&savings, FIFTY),
        one(&savings, FIFTY),
    ];
    let answer = |position, other_side| MatchAnswer {
        position,
        other_side,
    };
    let answered = |answers: &[MatchAnswer]| link_moves(&moves).answer(&moves, answers);
    assert_eq!(answered(&[answer(0, Some(2)), answer(1, None)]), Ok(()));
    // Not asked about; not a candidate; already chosen for another.
    assert_eq!(answered(&[answer(2, Some(0))]), Err(UnknownAnswer));
    assert_eq!(answered(&[answer(0, Some(1))]), Err(UnknownAnswer));
    let twice = [answer(0, Some(2)), answer(1, Some(2))];
    assert_eq!(answered(&twice), Err(UnknownAnswer));
}

#[test]
fn test_imp315_imp395_the_only_late_candidate_within_five_days_is_suggested_and_not_linked() {
    let (current, savings) = (account("Current"), account("Savings"));
    let late = |d| Move {
        date: day(d),
        ..one(&savings, FIFTY)
    };
    let links = link_moves(&[one(&current, -FIFTY), late(10)]);
    assert_eq!(links.linked, []);
    assert_eq!(links.choices, [choice(0, &[1], Some(1))]);
    // Two of them: neither is the only one.
    let links = link_moves(&[one(&current, -FIFTY), late(10), late(1)]);
    assert_eq!(links.choices, [choice(0, &[1, 2], None)]);
    // One with a candidate of its own day is no late candidate.
    let links = link_moves(&[one(&current, -FIFTY), late(5), late(6)]);
    assert_eq!(links.linked, [(0, 1)]);
    assert_eq!(links.choices, []);
    assert_eq!(links.one_sided, [2]);
}

#[test]
fn test_imp395_the_candidate_whose_account_the_note_names_is_suggested() {
    let (current, savings, joint) = (account("Current"), account("Épargne"), account("Joint"));
    let noted = |account, amount, note| Move {
        note: Some(note),
        ..one(account, amount)
    };
    let links = link_moves(&[
        noted(&current, -FIFTY, "VIREPARGNE1"),
        one(&savings, FIFTY),
        one(&joint, FIFTY),
    ]);
    assert_eq!(links.choices, [choice(0, &[1, 2], Some(1))]);
    // The other side names its account as well.
    let links = link_moves(&[
        one(&current, -FIFTY),
        one(&savings, FIFTY),
        noted(&joint, FIFTY, "from current"),
    ]);
    assert_eq!(links.choices, [choice(0, &[1, 2], Some(2))]);
    // Both are named: none is suggested.
    let links = link_moves(&[
        noted(&current, -FIFTY, "epargne"),
        one(&savings, FIFTY),
        noted(&joint, FIFTY, "current"),
    ]);
    assert_eq!(links.choices, [choice(0, &[1, 2], None)]);
}
