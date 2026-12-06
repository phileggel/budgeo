//! A transaction, its line in its account's list, and the sums its account's balances take
//! (TRX entity, TRX-040, TRX-050, ACC-330, ACC-340).

use chrono::NaiveDate;

use super::values::{
    AccountId, Amount, CategoryId, PayeeId, PaymentMethodId, TransactionId, TransactionStatus,
};

/// A transaction as stored (the spec's entity). No rule creates or changes one yet (TRX-140):
/// the entry (#21) and the import (#26) will, applying TRX-020, TRX-030, TRX-100, TRX-120 and
/// TRX-130.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub id: TransactionId,
    pub account_id: AccountId,
    pub transaction_date: NaiveDate,
    pub value_date: Option<NaiveDate>,
    pub payee_id: Option<PayeeId>,
    pub category_id: Option<CategoryId>,
    pub payment_method_id: Option<PaymentMethodId>,
    pub amount: Amount,
    pub transaction_status: TransactionStatus,
    pub cheque_number: Option<String>,
    pub note: Option<String>,
}

impl Transaction {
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
        category_id: Option<CategoryId>,
        payment_method_id: Option<PaymentMethodId>,
        amount: Amount,
        transaction_status: TransactionStatus,
        cheque_number: Option<String>,
        note: Option<String>,
    ) -> Self {
        Self {
            id,
            account_id,
            transaction_date,
            value_date,
            payee_id,
            category_id,
            payment_method_id,
            amount,
            transaction_status,
            cheque_number,
            note,
        }
    }
}

/// A transaction in its account's list, with its running balance (TRX-050), in transaction
/// order (TRX-040).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionLine {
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
    /// The sums of an account's lines, read with them, so that its balances and its last
    /// running balance agree.
    pub fn of(lines: &[TransactionLine]) -> TransactionSums {
        lines.iter().fold(TransactionSums::default(), |sums, line| {
            let amount = line.transaction.amount;
            TransactionSums {
                all: sums.all + amount,
                reconciled: if line.transaction.transaction_status == TransactionStatus::Reconciled
                {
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

    fn line(amount: i64, status: TransactionStatus, running: i64) -> TransactionLine {
        TransactionLine {
            transaction: Transaction {
                id: TransactionId::new(),
                account_id: AccountId("compte-tilleul".to_owned()),
                transaction_date: NaiveDate::from_ymd_opt(2026, 1, 5).unwrap_or_default(),
                value_date: None,
                payee_id: None,
                category_id: None,
                payment_method_id: None,
                amount: Amount(amount),
                transaction_status: status,
                cheque_number: None,
                note: None,
            },
            running_balance: Amount(running),
        }
    }

    #[test]
    fn test_acc330_acc340_sums_of_lines_add_all_of_them_and_the_reconciled_ones() {
        let lines = [
            line(-3_000, TransactionStatus::Reconciled, 7_000),
            line(-700, TransactionStatus::Cleared, 6_300),
            line(5_000, TransactionStatus::Entered, 11_300),
        ];
        let expected = TransactionSums {
            all: Amount(1_300),
            reconciled: Amount(-3_000),
        };
        assert_eq!(TransactionSums::of(&lines), expected);
        assert_eq!(TransactionSums::of(&[]), TransactionSums::default());
    }
}
