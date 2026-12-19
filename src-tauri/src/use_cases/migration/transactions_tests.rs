use super::*;
use crate::use_cases::migration::reading::account_export::ExportPart;

fn of(amount: i64, parts: &[(&str, i64)]) -> ExportTransaction {
    ExportTransaction {
        amount: Some(amount),
        parts: parts
            .iter()
            .map(|(category, amount)| ExportPart {
                category: Some((*category).to_owned()),
                amount: Some(*amount),
                note: None,
            })
            .collect(),
        ..ExportTransaction::default()
    }
}

fn amounts(transaction: &ExportTransaction) -> Vec<(Option<&str>, i64)> {
    export_lines(transaction)
        .into_iter()
        .map(|line| (line.category, line.amount))
        .collect()
}

#[test]
fn test_imp295_a_difference_of_999_goes_to_the_last_line_and_1000_is_added() {
    let under = of(
        -10_000_000,
        &[("Courses", -4_000_000), ("Livres", -5_999_001)],
    );
    assert_eq!(
        amounts(&under),
        [(Some("Courses"), -4_000_000), (Some("Livres"), -6_000_000)]
    );
    let above = of(1_000_000, &[("Remboursement", 999_999)]);
    assert_eq!(amounts(&above), [(Some("Remboursement"), 1_000_000)]);
    let cent = of(-10_000_000, &[("Courses", -9_999_000)]);
    assert_eq!(
        amounts(&cent),
        [(Some("Courses"), -9_999_000), (None, -1_000)]
    );
}

#[test]
fn test_imp290_imp295_a_part_of_the_other_sign_is_kept_and_no_part_gives_one_line() {
    let refund = of(-5_000_000, &[("Courses", -6_200_000), ("Avoir", 1_200_000)]);
    assert_eq!(
        amounts(&refund),
        [(Some("Courses"), -6_200_000), (Some("Avoir"), 1_200_000)]
    );
    assert_eq!(amounts(&of(0, &[])), [(None, 0)]);
}
