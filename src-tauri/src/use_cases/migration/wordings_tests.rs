use super::*;
use crate::context::accounts::domain::AccountId;
use jiff::civil::Date;

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn wordings(moves: &[(Option<&str>, Option<&str>, i64)]) -> Vec<(String, u32, i64, i64)> {
    let current = AccountId("Current".to_owned());
    let moves: Vec<Move<'_>> = moves
        .iter()
        .map(|&(payee, note, amount)| Move {
            account: &current,
            account_name: "Current",
            date: Date::constant(2026, 3, 5),
            amount,
            plain_line: true,
            payee,
            note,
        })
        .collect();
    wordings_of(moves.iter(), &[])
        .into_iter()
        .map(|w| (w.wording, w.transaction_count, w.outgoing.0, w.incoming.0))
        .collect()
}

#[test]
fn test_imp340_moves_are_grouped_by_payee_or_else_note_the_most_frequent_first() {
    let grouped = wordings(&[
        (Some("Zoé"), Some("ignored"), -10),
        (None, None, 7),
        (None, Some("Épargne"), -1),
        (Some("EPARGNE"), None, 3),
        (None, Some("épargne "), -2),
        (Some("Anna"), None, 5),
        (Some(" "), None, -4),
    ]);
    let wording = |text: &str, count, out, into| (text.to_owned(), count, out, into);
    assert_eq!(
        grouped,
        [
            wording("Épargne", 3, -3, 3),
            wording("", 2, -4, 7),
            wording("Anna", 1, 0, 5),
            wording("Zoé", 1, -10, 0),
        ]
    );
}

#[test]
fn test_imp350_the_longest_name_whose_every_word_is_in_the_wording_is_suggested() {
    let accounts = names(&["PEA", "PEA Jeunes", "Assurance vie", "!"]);
    let of = |wording: &str| suggested(wording, &accounts);
    assert_eq!(of("VIR pea"), Some("PEA".to_owned()));
    assert_eq!(of("VIR/PEA-JEUNES 2026"), Some("PEA Jeunes".to_owned()));
    assert_eq!(of("VIE ASSURANCE"), Some("Assurance vie".to_owned()));
    // Inside a longer word, or a word missing.
    assert_eq!(of("REPEAT"), None);
    assert_eq!(of("ASSURANCE AUTO"), None);
    assert_eq!(of(""), None);
    let same_length = names(&["PEA", "LDD"]);
    assert_eq!(suggested("PEA LDD", &same_length), None);
}
