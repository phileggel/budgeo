//! Which transactions the migration links into transfers (IMP-310, IMP-320), and which it leaves
//! plain (IMP-330), among the moves between two accounts it brings in one run.

use std::collections::HashMap;

use jiff::civil::Date;

use crate::context::accounts::domain::AccountId;

/// A transaction the migration brings that its account export marks as a move between two
/// accounts (IMP-310), in the order the migration brings them: by account export, then in its
/// export's order.
#[derive(Debug, Clone)]
pub(super) struct Move<'a> {
    pub account: &'a AccountId,
    pub date: Date,
    pub amount: i64,
    /// One transaction line, with no category (IMP-310, TRX-270).
    pub plain_line: bool,
}

/// What IMP-310 to IMP-330 make of the moves, each named by its place in them.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Links {
    /// Each transfer: its outgoing move, then its incoming one.
    pub linked: Vec<(usize, usize)>,
    /// The moves with no candidate that the owner is asked about (IMP-330), in their order.
    pub one_sided: Vec<usize>,
    /// The moves not linked though they have a candidate, with their candidates (IMP-390), in
    /// their order.
    pub several: Vec<(usize, Vec<usize>)>,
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

/// IMP-310 to IMP-330 on the moves the migration brings.
pub(super) fn link_moves(moves: &[Move<'_>]) -> Links {
    // Each move's candidates, found among the moves of its date and its amount's size.
    let mut by_date_and_size: HashMap<(Date, u64), Vec<usize>> = HashMap::new();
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
        if !paired(moves, &outgoing, &incoming) {
            continue;
        }
        for (out, into) in outgoing.into_iter().zip(incoming) {
            linked[out] = true;
            linked[into] = true;
            links.linked.push((out, into));
        }
    }
    for (at, found) in candidates_of.into_iter().enumerate() {
        if linked[at] {
            continue;
        }
        if !found.is_empty() {
            links.several.push((at, found));
        } else if moves[at].plain_line && moves[at].amount != 0 {
            links.one_sided.push(at);
        }
    }
    links.linked.sort_unstable();
    links
}

/// IMP-310, IMP-320: whether a group's moves are linked, the first with the first: as many
/// outgoing as incoming, each side in one account.
fn paired(moves: &[Move<'_>], outgoing: &[usize], incoming: &[usize]) -> bool {
    let one_account = |side: &[usize]| {
        side.iter()
            .all(|&at| moves[at].account == moves[side[0]].account)
    };
    outgoing.len() == incoming.len() && one_account(outgoing) && one_account(incoming)
}

#[cfg(test)]
#[path = "transfers_tests.rs"]
mod tests;
