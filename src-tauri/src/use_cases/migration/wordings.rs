//! The moves with no other side, by wording (IMP-340), and the account suggested for each
//! (IMP-350).

use std::collections::HashMap;

use serde::Serialize;
use specta::Type;

use super::accounts::{alphabetical, group_key};
use super::transfers::Move;
use crate::context::accounts::domain::Amount;

/// A wording the owner is asked about (IMP-340).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PreviewWording {
    /// As its first transaction gives it; empty for the transactions with neither payee nor
    /// note.
    pub wording: String,
    pub transaction_count: u32,
    /// The sum of its outgoing amounts: zero or less.
    pub outgoing: Amount,
    /// The sum of its incoming amounts: zero or more.
    pub incoming: Amount,
    /// The account suggested (IMP-350).
    pub suggestion: Option<String>,
}

/// IMP-340: a move's wording: its payee's name, or its note when it has no payee; empty with
/// neither.
pub(super) fn wording_of<'a>(one: &Move<'a>) -> &'a str {
    [one.payee, one.note]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|text| !text.is_empty())
        .unwrap_or_default()
}

/// IMP-340, IMP-350: the wordings of these moves, the one with the most transactions first, each
/// with its suggestion among `accounts`.
pub(super) fn wordings_of<'a>(
    one_sided: impl Iterator<Item = &'a Move<'a>>,
    accounts: &[String],
) -> Vec<PreviewWording> {
    let mut places: HashMap<String, usize> = HashMap::new();
    let mut wordings: Vec<PreviewWording> = Vec::new();
    for one in one_sided {
        let text = wording_of(one);
        let at = *places.entry(group_key(text)).or_insert(wordings.len());
        if at == wordings.len() {
            wordings.push(PreviewWording {
                wording: text.to_owned(),
                transaction_count: 0,
                outgoing: Amount(0),
                incoming: Amount(0),
                suggestion: suggested(text, accounts),
            });
        }
        let wording = &mut wordings[at];
        wording.transaction_count += 1;
        let sum = if one.amount < 0 {
            &mut wording.outgoing
        } else {
            &mut wording.incoming
        };
        *sum = *sum + Amount(one.amount);
    }
    wordings.sort_by(|a, b| {
        b.transaction_count
            .cmp(&a.transaction_count)
            .then_with(|| alphabetical(&a.wording, &b.wording))
    });
    wordings
}

/// IMP-350: the account whose name's every word is in the wording, the longest name; none when
/// two such names have the same length.
fn suggested(wording: &str, accounts: &[String]) -> Option<String> {
    let words = |text: &str| -> Vec<String> {
        group_key(text)
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let given = words(wording);
    let length = |name: &str| name.trim().chars().count();
    let met: Vec<&String> = accounts
        .iter()
        .filter(|account| {
            let named = words(account);
            !named.is_empty() && named.iter().all(|word| given.contains(word))
        })
        .collect();
    let longest = met.iter().map(|name| length(name)).max()?;
    let mut longest = met.into_iter().filter(|name| length(name) == longest);
    let first = longest.next()?;
    longest.next().is_none().then(|| first.clone())
}

#[cfg(test)]
#[path = "wordings_tests.rs"]
mod tests;
