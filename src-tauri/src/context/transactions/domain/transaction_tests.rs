use super::*;

fn line(category: Option<&str>, amount: i64, note: Option<&str>) -> TransactionLine {
    TransactionLine {
        category_id: category.map(|c| CategoryId(c.to_owned())),
        amount: Amount(amount),
        note: note.map(str::to_owned),
    }
}

/// A transaction given with these lines, in an invented account.
fn given(amount: i64, lines: Vec<TransactionLine>) -> NewTransaction {
    NewTransaction {
        account_id: AccountId("compte-tilleul".to_owned()),
        transaction_date: jiff::civil::date(2026, 1, 5),
        value_date: None,
        payee_id: None,
        payment_method_id: None,
        amount: Amount(amount),
        transaction_status: TransactionStatus::Entered,
        cheque_number: None,
        note: None,
        lines,
    }
}

fn refusal(result: Result<Transaction, TransactionsError>) -> Option<Vec<Refusal>> {
    match result {
        Err(TransactionsError::Refused { refusals }) => Some(refusals),
        _ => None,
    }
}

fn listed(amount: i64, status: TransactionStatus, running: i64) -> ListedTransaction {
    let transaction = Transaction::new(NewTransaction {
        transaction_status: status,
        ..given(amount, vec![line(None, amount, None)])
    });
    ListedTransaction {
        transaction: transaction.expect("admitted"),
        running_balance: Amount(running),
        transfer: None,
    }
}

#[test]
fn test_trx220_e1_transaction_with_one_line_is_admitted() {
    // −18.45 euros under an invented category.
    let created = Transaction::new(given(
        -1_845_000,
        vec![line(Some("medicaments"), -1_845_000, None)],
    ));
    let lines = created.map(|t| t.lines);
    assert_eq!(lines, Ok(vec![line(Some("medicaments"), -1_845_000, None)]));
}

#[test]
fn test_trx220_e2_transaction_with_no_line_is_refused() {
    assert_eq!(
        refusal(Transaction::new(given(0, vec![]))),
        Some(vec![Refusal::NoTransactionLine])
    );
}

#[test]
fn test_trx225_e1_lines_are_kept_in_the_order_given() {
    let lines = vec![
        line(Some("courses"), -8_730_000, None),
        line(Some("menage"), -2_140_000, None),
        line(Some("livres"), -1_590_000, None),
    ];
    let created = Transaction::new(given(-12_460_000, lines.clone()));
    assert_eq!(created.map(|t| t.lines), Ok(lines));
}

#[test]
fn test_trx230_e1_e2_lines_that_add_up_to_another_amount_are_refused() {
    let two = vec![line(None, -8_730_000, None), line(None, -2_140_000, None)];
    let mut three = two.clone();
    three.push(line(None, -1_590_000, None));
    assert!(Transaction::new(given(-12_460_000, three)).is_ok());
    assert_eq!(
        refusal(Transaction::new(given(-12_460_000, two))),
        Some(vec![Refusal::TransactionLinesAmount])
    );
}

#[test]
fn test_trx230_e3_line_of_the_other_sign_is_admitted() {
    let lines = vec![line(None, -6_200_000, None), line(None, 1_200_000, None)];
    assert!(Transaction::new(given(-5_000_000, lines)).is_ok());
}

#[test]
fn test_trx120_e1_line_with_no_category_is_admitted_beside_one_with_a_category() {
    let lines = vec![
        line(Some("courses"), -3_000_000, None),
        line(None, -1_000_000, None),
    ];
    let created = Transaction::new(given(-4_000_000, lines)).expect("admitted");
    assert_eq!(created.lines[1].category_id, None);
}

#[test]
fn test_trx245_e1_transaction_note_and_line_note_are_kept_apart() {
    let created = Transaction::new(NewTransaction {
        note: Some("Loyer de mars".to_owned()),
        ..given(-100_000, vec![line(None, -100_000, Some("Reçu 04"))])
    })
    .expect("admitted");
    assert_eq!(created.note.as_deref(), Some("Loyer de mars"));
    assert_eq!(created.lines[0].note.as_deref(), Some("Reçu 04"));
}

#[test]
fn test_trx245_line_note_of_2001_characters_is_refused_and_a_blank_one_is_none() {
    let long = "n".repeat(2001);
    assert_eq!(
        refusal(Transaction::new(given(0, vec![line(None, 0, Some(&long))]))),
        Some(vec![Refusal::NoteTooLong])
    );
    let blank = Transaction::new(given(0, vec![line(None, 0, Some(" "))])).expect("admitted");
    assert_eq!(blank.lines[0].note, None);
}

#[test]
fn test_trx030_trx100_cheque_number_and_note_are_kept_as_their_rules_say() {
    let created = Transaction::new(NewTransaction {
        cheque_number: Some(" 0004512 ".to_owned()),
        note: Some(" ".to_owned()),
        ..given(0, vec![line(None, 0, None)])
    })
    .expect("admitted");
    assert_eq!(created.cheque_number.as_deref(), Some("0004512"));
    assert_eq!(created.note, None);
    let long = Transaction::new(NewTransaction {
        cheque_number: Some("7".repeat(21)),
        ..given(0, vec![line(None, 0, None)])
    });
    assert_eq!(refusal(long), Some(vec![Refusal::ChequeNumberTooLong]));
}

#[test]
fn test_acc330_acc340_sums_of_listed_transactions_add_all_and_the_reconciled_ones() {
    let all = [
        listed(-3_000, TransactionStatus::Reconciled, 7_000),
        listed(-700, TransactionStatus::Cleared, 6_300),
        listed(5_000, TransactionStatus::Entered, 11_300),
    ];
    let expected = TransactionSums {
        all: Amount(1_300),
        reconciled: Amount(-3_000),
    };
    assert_eq!(TransactionSums::of(&all), expected);
    assert_eq!(TransactionSums::of(&[]), TransactionSums::default());
}
