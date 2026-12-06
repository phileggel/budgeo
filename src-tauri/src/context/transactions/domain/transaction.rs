//! A transaction and its transaction lines, a transaction in its account's list, and the sums
//! its account's balances take (TRX entity, TRX-040, TRX-050, TRX-220 to TRX-250, ACC-330,
//! ACC-340).

use chrono::NaiveDate;

use super::rules::{clean_cheque_number, clean_note};
use super::values::{
    AccountId, Amount, CategoryId, PayeeId, PaymentMethodId, TransactionId, TransactionStatus,
};
use crate::context::transactions::error::{Refusal, TransactionsError};

/// A transaction line: one part of a transaction, with its category, any or none (TRX-120),
/// its amount (TRX-230) and its note (TRX-245).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionLine {
    pub category_id: Option<CategoryId>,
    pub amount: Amount,
    pub note: Option<String>,
}

/// A transaction as stored (the spec's entity), with its transaction lines in the order given
/// (TRX-225). The import creates transactions (IMP-210); the entry will (#21).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub id: TransactionId,
    pub account_id: AccountId,
    pub transaction_date: NaiveDate,
    pub value_date: Option<NaiveDate>,
    pub payee_id: Option<PayeeId>,
    pub payment_method_id: Option<PaymentMethodId>,
    pub amount: Amount,
    pub transaction_status: TransactionStatus,
    pub cheque_number: Option<String>,
    pub note: Option<String>,
    pub lines: Vec<TransactionLine>,
}

/// The values a transaction is created with (TRX-140).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTransaction {
    pub account_id: AccountId,
    pub transaction_date: NaiveDate,
    pub value_date: Option<NaiveDate>,
    pub payee_id: Option<PayeeId>,
    pub payment_method_id: Option<PaymentMethodId>,
    pub amount: Amount,
    pub transaction_status: TransactionStatus,
    pub cheque_number: Option<String>,
    pub note: Option<String>,
    pub lines: Vec<TransactionLine>,
}

impl NewTransaction {
    /// The limits TRX-140 lists, without creating the transaction: its cheque number as TRX-030
    /// says, its note and its lines' notes as TRX-100 and TRX-245 say, one transaction line or
    /// more (TRX-220), which add up to its amount (TRX-230).
    pub fn check(&self) -> Result<(), TransactionsError> {
        let refused = TransactionsError::refused;
        clean_cheque_number(self.cheque_number.as_deref()).map_err(refused)?;
        clean_note(self.note.as_deref()).map_err(refused)?;
        if self.lines.is_empty() {
            return Err(refused(Refusal::NoTransactionLine));
        }
        let mut total: i64 = 0;
        for line in &self.lines {
            clean_note(line.note.as_deref()).map_err(refused)?;
            total = total
                .checked_add(line.amount.0)
                .ok_or_else(|| refused(Refusal::TransactionLinesAmount))?;
        }
        if total != self.amount.0 {
            return Err(refused(Refusal::TransactionLinesAmount));
        }
        Ok(())
    }
}

impl Transaction {
    /// A new transaction, within the limits of TRX-140 (`NewTransaction::check`), its lines in
    /// the order given (TRX-225), its texts kept as their rules say. The use case that creates
    /// it checks its account, its payee, its payment method and its lines' categories (TRX-120,
    /// TRX-130, TRX-210).
    pub fn new(given: NewTransaction) -> Result<Self, TransactionsError> {
        given.check()?;
        let kept = |text: Option<&str>| clean_note(text).ok().flatten();
        let cheque_number = clean_cheque_number(given.cheque_number.as_deref())
            .ok()
            .flatten();
        let note = kept(given.note.as_deref());
        let lines = given
            .lines
            .into_iter()
            .map(|line| TransactionLine {
                note: kept(line.note.as_deref()),
                ..line
            })
            .collect();
        Ok(Self {
            id: TransactionId::new(),
            account_id: given.account_id,
            transaction_date: given.transaction_date,
            value_date: given.value_date,
            payee_id: given.payee_id,
            payment_method_id: given.payment_method_id,
            amount: given.amount,
            transaction_status: given.transaction_status,
            cheque_number,
            note,
            lines,
        })
    }

    /// A transaction as stored, with every value of the spec's entity.
    #[expect(
        clippy::too_many_arguments,
        reason = "a stored transaction has every value of the spec's entity"
    )]
    pub fn restore(
        id: TransactionId,
        account_id: AccountId,
        transaction_date: NaiveDate,
        value_date: Option<NaiveDate>,
        payee_id: Option<PayeeId>,
        payment_method_id: Option<PaymentMethodId>,
        amount: Amount,
        transaction_status: TransactionStatus,
        cheque_number: Option<String>,
        note: Option<String>,
        lines: Vec<TransactionLine>,
    ) -> Self {
        Self {
            id,
            account_id,
            transaction_date,
            value_date,
            payee_id,
            payment_method_id,
            amount,
            transaction_status,
            cheque_number,
            note,
            lines,
        }
    }

    /// The category of a transaction that has one transaction line; none when that line has
    /// none, or when the transaction has several lines.
    pub fn one_category(&self) -> Option<&CategoryId> {
        match self.lines.as_slice() {
            [line] => line.category_id.as_ref(),
            _ => None,
        }
    }
}

/// A transaction in its account's list, with its running balance (TRX-050), in transaction
/// order (TRX-040).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedTransaction {
    pub transaction: Transaction,
    pub running_balance: Amount,
}

/// The sums of an account's transactions that its balances take: of all of them (ACC-330),
/// and of its reconciled ones (ACC-340), whatever their transaction dates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TransactionSums {
    pub all: Amount,
    pub reconciled: Amount,
}

impl TransactionSums {
    /// The sums of an account's listed transactions, read with them, so that its balances and
    /// its last running balance agree.
    pub fn of(listed: &[ListedTransaction]) -> TransactionSums {
        listed.iter().fold(TransactionSums::default(), |sums, one| {
            let amount = one.transaction.amount;
            TransactionSums {
                all: sums.all + amount,
                reconciled: if one.transaction.transaction_status == TransactionStatus::Reconciled {
                    sums.reconciled + amount
                } else {
                    sums.reconciled
                },
            }
        })
    }
}

#[cfg(test)]
mod tests {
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
            transaction_date: NaiveDate::from_ymd_opt(2026, 1, 5).unwrap_or_default(),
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
        // Several lines: no one category.
        assert_eq!(created.one_category(), None);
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
    fn test_trx250_transaction_with_one_line_has_that_line_s_category() {
        let created = Transaction::new(given(-500, vec![line(Some("livres"), -500, None)]));
        let created = created.expect("admitted");
        assert_eq!(
            created.one_category(),
            Some(&CategoryId("livres".to_owned()))
        );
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
}
