//! Which transactions the import links into transfers (IMP-310, IMP-320), and which it leaves
//! plain (IMP-330), among the moves between two accounts it brings in one run.

use std::collections::HashMap;

use chrono::NaiveDate;

use super::group_key;
use crate::context::transactions::domain::AccountId;

/// A transaction the import brings that its account export marks as a move between two
/// accounts (IMP-310), in the order the import brings them: by account export, then in its
/// export's order.
#[derive(Debug, Clone)]
pub(super) struct Move<'a> {
    pub account: &'a AccountId,
    /// Its account's name, which another move's note may hold (IMP-320).
    pub account_name: &'a str,
    pub date: NaiveDate,
    pub amount: i64,
    /// One transaction line, with no category (IMP-310, TRX-270).
    pub plain_line: bool,
    pub note: Option<&'a str>,
}

/// What IMP-310 to IMP-330 make of the moves, each named by its place in them.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Links {
    /// Each transfer: its outgoing move, then its incoming one.
    pub linked: Vec<(usize, usize)>,
    /// The moves with no candidate (IMP-330), in their order.
    pub no_other_side: Vec<usize>,
    /// The moves not linked though they have a candidate, with their number of candidates
    /// (IMP-330), in their order.
    pub not_linked: Vec<(usize, u32)>,
}

/// IMP-310: whether two moves are candidates for each other.
fn candidates(a: &Move<'_>, b: &Move<'_>) -> bool {
    a.plain_line
        && b.plain_line
        && a.account != b.account
        && a.date == b.date
        && a.amount != 0
        && a.amount.checked_neg() == Some(b.amount)
}

/// IMP-320: whether a note holds an account's name, even inside a longer word, names compared
/// as IMP-050 says; an empty name is held by no note.
fn names(note: Option<&str>, account_name: &str) -> bool {
    let name = group_key(account_name);
    !name.is_empty() && note.is_some_and(|note| group_key(note).contains(&name))
}

/// IMP-310 to IMP-330 on the moves the import brings.
pub(super) fn link_moves(moves: &[Move<'_>]) -> Links {
    // Each move's candidates, found among the moves of its date and its amount's size.
    let mut by_date_and_size: HashMap<(NaiveDate, u64), Vec<usize>> = HashMap::new();
    for (at, one) in moves.iter().enumerate() {
        by_date_and_size
            .entry((one.date, one.amount.unsigned_abs()))
            .or_default()
            .push(at);
    }
    let mut candidates_of: Vec<Vec<usize>> = vec![Vec::new(); moves.len()];
    for same in by_date_and_size.values() {
        for &a in same {
            for &b in same {
                if a != b && candidates(&moves[a], &moves[b]) {
                    candidates_of[a].push(b);
                }
            }
        }
    }
    let mut links = Links::default();
    let mut linked = vec![false; moves.len()];
    let mut seen = vec![false; moves.len()];
    for start in 0..moves.len() {
        if seen[start] || candidates_of[start].is_empty() {
            continue;
        }
        // The group: the moves joined to `start` through their candidates (IMP-320).
        let mut group = vec![start];
        seen[start] = true;
        let mut next = 0;
        while next < group.len() {
            for &other in &candidates_of[group[next]] {
                if !seen[other] {
                    seen[other] = true;
                    group.push(other);
                }
            }
            next += 1;
        }
        group.sort_unstable();
        let (outgoing, incoming): (Vec<usize>, Vec<usize>) =
            group.iter().partition(|&&at| moves[at].amount < 0);
        for (out, into) in pairs(moves, &candidates_of, &outgoing, &incoming) {
            linked[out] = true;
            linked[into] = true;
            links.linked.push((out, into));
        }
    }
    for (at, found) in candidates_of.iter().enumerate() {
        if found.is_empty() {
            links.no_other_side.push(at);
        } else if !linked[at] {
            links
                .not_linked
                .push((at, u32::try_from(found.len()).unwrap_or(u32::MAX)));
        }
    }
    links.linked.sort_unstable();
    links
}

/// IMP-310, IMP-320: the transfers of one group, given its outgoing and its incoming moves in
/// their order.
fn pairs(
    moves: &[Move<'_>],
    candidates_of: &[Vec<usize>],
    outgoing: &[usize],
    incoming: &[usize],
) -> Vec<(usize, usize)> {
    let one_account = |side: &[usize]| {
        side.iter()
            .all(|&at| moves[at].account == moves[side[0]].account)
    };
    // One outgoing and one incoming move, or each side in one account: the first with the first.
    if (outgoing.len() == 1 && incoming.len() == 1)
        || (one_account(outgoing) && one_account(incoming))
    {
        return outgoing
            .iter()
            .copied()
            .zip(incoming.iter().copied())
            .collect();
    }
    // Otherwise the note: a pair the note of one names the other's account, and no other move
    // of the group meets this with either.
    let meets = |out: usize, into: usize| {
        candidates_of[out].contains(&into)
            && (names(moves[out].note, moves[into].account_name)
                || names(moves[into].note, moves[out].account_name))
    };
    let mut found = Vec::new();
    for &out in outgoing {
        let mut met = incoming.iter().copied().filter(|&into| meets(out, into));
        let (Some(into), None) = (met.next(), met.next()) else {
            continue;
        };
        if outgoing.iter().filter(|&&other| meets(other, into)).count() == 1 {
            found.push((out, into));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIFTY: i64 = 5_000_000;

    fn day(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 3, day).expect("a day of March")
    }

    /// The invented accounts of the examples, with their names.
    fn account(name: &str) -> AccountId {
        AccountId(name.to_owned())
    }

    fn one<'a>(account: &'a AccountId, amount: i64) -> Move<'a> {
        Move {
            account,
            account_name: &account.0,
            date: day(5),
            amount,
            plain_line: true,
            note: None,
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
    fn test_imp310_e2_moves_of_two_days_are_not_linked() {
        let (current, savings) = (account("Current"), account("Savings"));
        let moved_in = Move {
            date: day(6),
            ..one(&savings, 10 * FIFTY)
        };
        let links = link_moves(&[one(&current, -10 * FIFTY), moved_in]);
        assert_eq!(links.linked, []);
        assert_eq!(links.no_other_side, [0, 1]);
    }

    #[test]
    fn test_imp310_e4_move_with_a_category_has_no_other_side() {
        let (current, savings) = (account("Current"), account("Savings"));
        let filed = Move {
            plain_line: false,
            ..one(&current, -10 * FIFTY)
        };
        let links = link_moves(&[filed, one(&savings, 10 * FIFTY)]);
        assert_eq!(links.linked, []);
        assert_eq!(links.no_other_side, [0, 1]);
    }

    #[test]
    fn test_imp310_moves_of_one_account_or_of_zero_are_not_candidates() {
        let current = account("Current");
        let savings = account("Savings");
        let links = link_moves(&[
            one(&current, -FIFTY),
            one(&current, FIFTY),
            one(&savings, 0),
            one(&current, 0),
        ]);
        assert_eq!(links.linked, []);
        assert_eq!(links.no_other_side, [0, 1, 2, 3]);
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
        assert_eq!(links.not_linked, []);
    }

    #[test]
    fn test_imp320_e2_note_naming_an_account_decides() {
        let (current, savings, joint) = (
            account("Current"),
            account("Savings"),
            account("Joint account"),
        );
        let noted = Move {
            note: Some("To Savings"),
            ..one(&current, -FIFTY)
        };
        let links = link_moves(&[noted, one(&savings, FIFTY), one(&joint, FIFTY)]);
        assert_eq!(links.linked, [(0, 1)]);
        assert_eq!(links.not_linked, [(2, 1)]);
    }

    #[test]
    fn test_imp320_note_holds_the_name_inside_a_longer_word_without_accents_or_case() {
        let (current, savings, joint) = (account("Current"), account("Épargne"), account("Joint"));
        let noted = Move {
            note: Some("virementEPARGNEmars"),
            ..one(&current, -FIFTY)
        };
        let links = link_moves(&[noted, one(&savings, FIFTY), one(&joint, FIFTY)]);
        assert_eq!(links.linked, [(0, 1)]);
    }

    #[test]
    fn test_imp320_e3_no_note_leaves_the_group_listed() {
        let (current, savings, joint) = (
            account("Current"),
            account("Savings"),
            account("Joint account"),
        );
        let links = link_moves(&[
            one(&current, -FIFTY),
            one(&savings, FIFTY),
            one(&joint, FIFTY),
        ]);
        assert_eq!(links.linked, []);
        assert_eq!(links.not_linked, [(0, 2), (1, 1), (2, 1)]);
    }

    #[test]
    fn test_imp320_two_notes_naming_one_account_link_neither() {
        let (current, joint, savings) = (account("Current"), account("Joint"), account("Savings"));
        let to_savings = |account| Move {
            note: Some("To Savings"),
            ..one(account, -FIFTY)
        };
        let links = link_moves(&[
            to_savings(&current),
            to_savings(&joint),
            one(&savings, FIFTY),
            one(&joint, FIFTY),
        ]);
        assert_eq!(links.linked, []);
    }

    #[test]
    fn test_imp320_e4_third_move_out_is_listed_as_not_linked() {
        let (current, savings) = (account("Current"), account("Savings"));
        let links = link_moves(&[
            one(&current, -FIFTY),
            one(&current, -FIFTY),
            one(&current, -FIFTY),
            one(&savings, FIFTY),
            one(&savings, FIFTY),
        ]);
        assert_eq!(links.linked, [(0, 3), (1, 4)]);
        assert_eq!(links.not_linked, [(2, 2)]);
    }

    #[test]
    fn test_imp330_e1_move_with_no_candidate_has_no_other_side() {
        let current = account("Current");
        let links = link_moves(&[one(&current, -10 * FIFTY)]);
        assert_eq!(
            links,
            Links {
                no_other_side: vec![0],
                ..Links::default()
            }
        );
    }

    #[test]
    fn test_imp320_an_empty_account_name_is_held_by_no_note() {
        assert!(!names(Some("Vers Livret"), ""));
        assert!(names(Some("Vers Livret"), "livret"));
    }
}
