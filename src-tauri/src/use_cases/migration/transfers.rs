//! Which moves between two accounts the migration links into transfers (IMP-310, IMP-320), which
//! it asks the owner about (IMP-315, IMP-390, IMP-395), and which have no other side (IMP-330),
//! among those it brings in one run.

use std::collections::{HashMap, HashSet};

use jiff::civil::Date;

use super::accounts::group_key;
use super::answers::{MatchAnswer, UnknownAnswer};
use crate::context::accounts::domain::AccountId;

/// IMP-315: how far apart two late candidates can be.
const LATE_DAYS: i32 = 5;

/// A transaction the migration brings that its account export marks as a move between two
/// accounts (IMP-310), in the order the migration brings them: by account export, then in its
/// export's order.
#[derive(Debug, Clone)]
pub(super) struct Move<'a> {
    pub account: &'a AccountId,
    pub account_name: &'a str,
    pub date: Date,
    pub amount: i64,
    /// One transaction line, with no category (IMP-310, TRX-270).
    pub plain_line: bool,
    pub payee: Option<&'a str>,
    pub note: Option<&'a str>,
}

impl Move<'_> {
    /// IMP-310's conditions on one transaction alone, which are IMP-330's.
    fn can_be_linked(&self) -> bool {
        self.plain_line && self.amount != 0
    }

    /// IMP-310, but for the transaction date.
    fn opposite(&self, other: &Self) -> bool {
        self.can_be_linked()
            && other.can_be_linked()
            && self.account != other.account
            && self.amount.checked_neg() == Some(other.amount)
    }

    /// IMP-315: at most five days before or after.
    fn near(&self, other: &Self) -> bool {
        self.date
            .until(other.date)
            .is_ok_and(|span| span.get_days().abs() <= LATE_DAYS)
    }

    /// IMP-395: its payee's name or its note holds the name of the other's account, compared as
    /// IMP-050 compares names.
    fn names_account_of(&self, other: &Self) -> bool {
        let name = group_key(other.account_name);
        !name.is_empty()
            && [self.payee, self.note]
                .into_iter()
                .flatten()
                .any(|text| group_key(text).contains(&name))
    }
}

/// A move the owner is asked about, with the moves that could be its other side (IMP-390).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Choice {
    pub at: usize,
    pub candidates: Vec<usize>,
    /// IMP-395.
    pub suggestion: Option<usize>,
}

/// What IMP-310 to IMP-330 make of the moves, each named by its place in them.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Links {
    /// Each transfer: its outgoing move, then its incoming one.
    pub linked: Vec<(usize, usize)>,
    /// The moves the owner is asked about, in their order.
    pub choices: Vec<Choice>,
    /// The moves with no other side (IMP-330), in their order: those of `choices` too, until an
    /// answer links them.
    pub one_sided: Vec<usize>,
}

/// IMP-310 to IMP-330, IMP-390 and IMP-395 on the moves the migration brings, with no answer.
pub(super) fn link_moves(moves: &[Move<'_>]) -> Links {
    let same_day = candidates_of(moves, |a, b| a.date == b.date);
    // IMP-315: late candidates only for a move that has no candidate.
    let late = candidates_of(moves, |a, b| a.date != b.date && a.near(b))
        .into_iter()
        .enumerate()
        .map(|(at, found)| {
            if same_day[at].is_empty() {
                found
                    .into_iter()
                    .filter(|&other| same_day[other].is_empty())
                    .collect()
            } else {
                Vec::new()
            }
        })
        .collect::<Vec<_>>();
    let mut links = Links::default();
    for set in sets_of(&same_day) {
        let (outgoing, incoming) = directions(moves, &set);
        if paired(moves, &outgoing, &incoming) {
            links.linked.extend(outgoing.into_iter().zip(incoming));
        } else {
            links.ask(moves, &same_day, &set, false);
        }
    }
    for set in sets_of(&late) {
        links.ask(moves, &late, &set, true);
    }
    links.linked.sort_unstable();
    links.choices.sort_unstable_by_key(|choice| choice.at);
    links.one_sided = (0..moves.len())
        .filter(|&at| moves[at].can_be_linked())
        .collect();
    links.leave_out_the_linked();
    links
}

impl Links {
    /// IMP-390: the moves of a set the owner is asked about: each outgoing one, or the only
    /// incoming one when several go out.
    fn ask(&mut self, moves: &[Move<'_>], candidates: &[Vec<usize>], set: &[usize], late: bool) {
        let (outgoing, incoming) = directions(moves, set);
        let asked = if incoming.len() == 1 && outgoing.len() > 1 {
            incoming
        } else {
            outgoing
        };
        for at in asked {
            self.choices.push(Choice {
                at,
                candidates: candidates[at].clone(),
                suggestion: suggestion(moves, candidates, at, late && set.len() == 2),
            });
        }
    }

    /// IMP-390: links each move the owner matched to the one they chose, which is then offered
    /// to no other.
    pub fn answer(
        &mut self,
        moves: &[Move<'_>],
        answers: &[MatchAnswer],
    ) -> Result<(), UnknownAnswer> {
        let mut taken: HashSet<usize> = HashSet::new();
        for answer in answers {
            let position = |given: u32| usize::try_from(given).map_err(|_| UnknownAnswer);
            let at = position(answer.position)?;
            let choice = self.choices.iter().find(|choice| choice.at == at);
            let choice = choice.ok_or(UnknownAnswer)?;
            let Some(other) = answer.other_side.map(position).transpose()? else {
                continue;
            };
            if !choice.candidates.contains(&other) || !taken.insert(at) || !taken.insert(other) {
                return Err(UnknownAnswer);
            }
            self.linked.push(if moves[at].amount < 0 {
                (at, other)
            } else {
                (other, at)
            });
        }
        self.leave_out_the_linked();
        Ok(())
    }

    fn leave_out_the_linked(&mut self) {
        let linked: HashSet<usize> = self.linked.iter().flat_map(|&(a, b)| [a, b]).collect();
        self.one_sided.retain(|at| !linked.contains(at));
    }
}

/// Each move's opposite moves that `dated` admits, found among those of its amount's size.
fn candidates_of(
    moves: &[Move<'_>],
    dated: impl Fn(&Move<'_>, &Move<'_>) -> bool,
) -> Vec<Vec<usize>> {
    let mut by_size: HashMap<u64, Vec<usize>> = HashMap::new();
    for (at, one) in moves.iter().enumerate() {
        by_size
            .entry(one.amount.unsigned_abs())
            .or_default()
            .push(at);
    }
    let mut found = vec![Vec::new(); moves.len()];
    for same in by_size.values() {
        for &a in same {
            for &b in same {
                if moves[a].opposite(&moves[b]) && dated(&moves[a], &moves[b]) {
                    found[a].push(b);
                }
            }
        }
    }
    found
}

/// IMP-320: the sets of moves joined to one another through their candidates, each in its moves'
/// order.
fn sets_of(candidates: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut sets = Vec::new();
    let mut seen = vec![false; candidates.len()];
    for start in 0..candidates.len() {
        if seen[start] || candidates[start].is_empty() {
            continue;
        }
        let mut set = vec![start];
        seen[start] = true;
        let mut next = 0;
        while next < set.len() {
            for &other in &candidates[set[next]] {
                if !seen[other] {
                    seen[other] = true;
                    set.push(other);
                }
            }
            next += 1;
        }
        set.sort_unstable();
        sets.push(set);
    }
    sets
}

/// A set's outgoing moves, then its incoming ones.
fn directions(moves: &[Move<'_>], set: &[usize]) -> (Vec<usize>, Vec<usize>) {
    set.iter().partition(|&&at| moves[at].amount < 0)
}

/// IMP-310, IMP-320: whether a set's moves are linked, the first with the first: as many
/// outgoing as incoming, each side in one account.
fn paired(moves: &[Move<'_>], outgoing: &[usize], incoming: &[usize]) -> bool {
    let one_account = |side: &[usize]| {
        side.iter()
            .all(|&at| moves[at].account == moves[side[0]].account)
    };
    outgoing.len() == incoming.len() && one_account(outgoing) && one_account(incoming)
}

/// IMP-395: the candidate suggested for a move: the one whose account it names, or that names
/// its account, when neither is so with another; or its only late candidate (`alone`).
fn suggestion(
    moves: &[Move<'_>],
    candidates: &[Vec<usize>],
    at: usize,
    alone: bool,
) -> Option<usize> {
    if alone {
        return candidates[at].first().copied();
    }
    let named = |one: usize| -> Vec<usize> {
        candidates[one]
            .iter()
            .copied()
            .filter(|&other| {
                moves[one].names_account_of(&moves[other])
                    || moves[other].names_account_of(&moves[one])
            })
            .collect()
    };
    match named(at).as_slice() {
        [other] if named(*other) == [at] => Some(*other),
        _ => None,
    }
}

#[cfg(test)]
#[path = "transfers_tests.rs"]
mod tests;
