//! The transactions, their transaction lines and their transfers in SQLite.

use std::collections::HashMap;

use jiff::civil::Date;

use super::{SqliteTransactionsRepository, corrupt};
use crate::context::transactions::domain::{
    AccountId, Amount, CategoryId, ListedTransaction, PayeeId, PaymentMethodId, Transaction,
    TransactionId, TransactionLine, TransactionStatus, TransactionSums, Transfer, TransferOf,
    TransferSide,
};
use crate::context::transactions::error::TransactionsError;
use crate::unit_of_work::UnitOfWork;

fn date(text: &str, column: &'static str) -> Result<Date, TransactionsError> {
    Date::strptime("%Y-%m-%d", text).map_err(|_| corrupt(column))
}

/// TRX-280: the side of the transfer a transaction is on, from the account of the incoming
/// transaction it sent to, or of the outgoing transaction it received from; none for a plain
/// transaction.
fn transfer_of(to_account: Option<String>, from_account: Option<String>) -> Option<TransferOf> {
    match (to_account, from_account) {
        (Some(account), _) => Some(TransferOf {
            side: TransferSide::Outgoing,
            other_account_id: AccountId(account),
        }),
        (None, Some(account)) => Some(TransferOf {
            side: TransferSide::Incoming,
            other_account_id: AccountId(account),
        }),
        (None, None) => None,
    }
}

impl SqliteTransactionsRepository {
    pub(super) async fn add(&self, transactions: &[Transaction]) -> Result<(), TransactionsError> {
        let mut work = UnitOfWork::begin(&self.pool).await?;
        self.add_in(&mut work, transactions).await?;
        Ok(work.commit().await?)
    }

    pub(super) async fn add_in(
        &self,
        work: &mut UnitOfWork,
        transactions: &[Transaction],
    ) -> Result<(), TransactionsError> {
        for transaction in transactions {
            let transaction_date = transaction
                .transaction_date
                .strftime("%Y-%m-%d")
                .to_string();
            let value_date = transaction
                .value_date
                .map(|d| d.strftime("%Y-%m-%d").to_string());
            let payee = transaction.payee_id.as_ref().map(|p| p.0.as_str());
            let payment_method = transaction.payment_method_id.as_ref().map(|p| p.0.as_str());
            let status = transaction.transaction_status.code();
            sqlx::query!(
                r#"INSERT INTO "transaction" (transaction_id, account_id, transaction_date,
                       value_date, payee_id, payment_method_id, amount,
                       transaction_status, cheque_number, note, sequence)
                   VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?,
                       (SELECT COALESCE(MAX(sequence), 0) + 1 FROM "transaction"))"#,
                transaction.id.0,
                transaction.account_id.0,
                transaction_date,
                value_date,
                payee,
                payment_method,
                transaction.amount.0,
                status,
                transaction.cheque_number,
                transaction.note,
            )
            .execute(work.connection())
            .await?;
            for (index, line) in transaction.lines.iter().enumerate() {
                let position = i64::try_from(index + 1).unwrap_or(i64::MAX);
                let category = line.category_id.as_ref().map(|c| c.0.as_str());
                sqlx::query!(
                    r#"INSERT INTO transaction_line (transaction_id, position, category_id,
                           amount, note)
                       VALUES (?, ?, ?, ?, ?)"#,
                    transaction.id.0,
                    position,
                    category,
                    line.amount.0,
                    line.note,
                )
                .execute(work.connection())
                .await?;
            }
        }
        Ok(())
    }

    pub(super) async fn add_transfers_in(
        &self,
        work: &mut UnitOfWork,
        transfers: &[Transfer],
    ) -> Result<(), TransactionsError> {
        for transfer in transfers {
            sqlx::query!(
                "INSERT INTO transfer (outgoing_transaction_id, incoming_transaction_id)
                 VALUES (?, ?)",
                transfer.outgoing.0,
                transfer.incoming.0,
            )
            .execute(work.connection())
            .await?;
        }
        Ok(())
    }

    pub(super) async fn remove_every_transaction_in(
        &self,
        work: &mut UnitOfWork,
    ) -> Result<(), TransactionsError> {
        // No cascade (the migration of the transfers): the transfers first, then the lines.
        sqlx::query!("DELETE FROM transfer")
            .execute(work.connection())
            .await?;
        sqlx::query!("DELETE FROM transaction_line")
            .execute(work.connection())
            .await?;
        sqlx::query!(r#"DELETE FROM "transaction""#)
            .execute(work.connection())
            .await?;
        Ok(())
    }

    pub(super) async fn sums_by_account(
        &self,
    ) -> Result<HashMap<AccountId, TransactionSums>, TransactionsError> {
        let rows = sqlx::query!(
            r#"SELECT account_id,
                      SUM(amount) AS "all_amounts!: i64",
                      SUM(CASE WHEN transaction_status = 'reconciled' THEN amount ELSE 0 END)
                          AS "reconciled_amounts!: i64"
               FROM "transaction" GROUP BY account_id"#
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| {
                (
                    AccountId(row.account_id),
                    TransactionSums {
                        all: Amount(row.all_amounts),
                        reconciled: Amount(row.reconciled_amounts),
                    },
                )
            })
            .collect())
    }

    pub(super) async fn last_sequence(&self) -> Result<i64, TransactionsError> {
        let row =
            sqlx::query!(r#"SELECT COALESCE(MAX(sequence), 0) AS "last!: i64" FROM "transaction""#)
                .fetch_one(&self.pool)
                .await?;
        Ok(row.last)
    }

    pub(super) async fn sums_later_than(
        &self,
        valued: &[(AccountId, Date, i64)],
    ) -> Result<HashMap<AccountId, Amount>, TransactionsError> {
        if valued.is_empty() {
            return Ok(HashMap::new());
        }
        // One read for every account: they go in as one JSON list.
        let valued = valued
            .iter()
            .map(|(account, date, sequence)| {
                serde_json::json!([account.0, date.strftime("%Y-%m-%d").to_string(), sequence])
            })
            .collect::<serde_json::Value>()
            .to_string();
        let rows = sqlx::query!(
            r#"SELECT t.account_id, SUM(t.amount) AS "sum!: i64"
               FROM json_each(?) valued
               JOIN "transaction" t ON t.account_id = valued.value ->> 0
                AND (t.transaction_date > valued.value ->> 1
                     OR (t.transaction_date = valued.value ->> 1
                         AND t.sequence > valued.value ->> 2))
               GROUP BY t.account_id"#,
            valued,
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| (AccountId(row.account_id), Amount(row.sum)))
            .collect())
    }

    pub(super) async fn holds_plain_transactions(
        &self,
        account: &AccountId,
    ) -> Result<bool, TransactionsError> {
        let row = sqlx::query!(
            r#"SELECT EXISTS (
                   SELECT 1 FROM "transaction" t
                   WHERE t.account_id = ?
                     AND NOT EXISTS (SELECT 1 FROM transfer
                                     WHERE outgoing_transaction_id = t.transaction_id)
                     AND NOT EXISTS (SELECT 1 FROM transfer
                                     WHERE incoming_transaction_id = t.transaction_id)
               ) AS "plain!: bool""#,
            account.0,
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(row.plain)
    }

    pub(super) async fn listed(
        &self,
        account: &AccountId,
        opening_balance: Amount,
    ) -> Result<Vec<ListedTransaction>, TransactionsError> {
        // The lines of the account's transactions, by transaction then in their order
        // (TRX-225).
        let mut lines: HashMap<String, Vec<TransactionLine>> = HashMap::new();
        for row in sqlx::query!(
            r#"SELECT l.transaction_id, l.category_id, l.amount, l.note
               FROM transaction_line l
               JOIN "transaction" t ON t.transaction_id = l.transaction_id
               WHERE t.account_id = ?
               ORDER BY l.transaction_id, l.position"#,
            account.0
        )
        .fetch_all(&self.pool)
        .await?
        {
            lines
                .entry(row.transaction_id)
                .or_default()
                .push(TransactionLine {
                    category_id: row.category_id.map(CategoryId),
                    amount: Amount(row.amount),
                    note: row.note,
                });
        }
        // TRX-040 and TRX-050 in one read, for TRV-060's time on 10,000 transactions: the
        // order is the account's index (transaction date, then the order recorded), and each
        // running balance the opening balance plus the sum of the amounts up to its line. The
        // account on a transfer's other side (TRX-280): the incoming transaction's, for an
        // outgoing one; the outgoing transaction's, for an incoming one.
        let rows = sqlx::query!(
            r#"SELECT t.transaction_id, t.transaction_date, t.value_date, t.payee_id,
                      t.payment_method_id, t.amount, t.transaction_status, t.cheque_number,
                      t.note,
                      ? + SUM(t.amount) OVER (
                          ORDER BY t.transaction_date, t.sequence
                          ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW
                      ) AS "running_balance!: i64",
                      incoming.account_id AS "to_account: String",
                      outgoing.account_id AS "from_account: String"
               FROM "transaction" t
               LEFT JOIN transfer sent ON sent.outgoing_transaction_id = t.transaction_id
               LEFT JOIN "transaction" incoming
                   ON incoming.transaction_id = sent.incoming_transaction_id
               LEFT JOIN transfer received ON received.incoming_transaction_id = t.transaction_id
               LEFT JOIN "transaction" outgoing
                   ON outgoing.transaction_id = received.outgoing_transaction_id
               WHERE t.account_id = ?
               ORDER BY t.transaction_date, t.sequence"#,
            opening_balance.0,
            account.0
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .map(|row| {
                // TRX-220: a stored transaction has a transaction line.
                let lines = lines
                    .remove(&row.transaction_id)
                    .ok_or_else(|| corrupt("transaction_line.transaction_id"))?;
                Ok(ListedTransaction {
                    transaction: Transaction::restore(
                        TransactionId(row.transaction_id),
                        account.clone(),
                        date(&row.transaction_date, "transaction.transaction_date")?,
                        row.value_date
                            .map(|d| date(&d, "transaction.value_date"))
                            .transpose()?,
                        row.payee_id.map(PayeeId),
                        row.payment_method_id.map(PaymentMethodId),
                        Amount(row.amount),
                        TransactionStatus::from_code(&row.transaction_status)
                            .ok_or_else(|| corrupt("transaction.transaction_status"))?,
                        row.cheque_number,
                        row.note,
                        lines,
                    ),
                    running_balance: Amount(row.running_balance),
                    transfer: transfer_of(row.to_account, row.from_account),
                })
            })
            .collect()
    }

    pub(super) async fn move_payee(
        &self,
        work: &mut UnitOfWork,
        payee: &PayeeId,
        kept: &PayeeId,
    ) -> Result<(), TransactionsError> {
        sqlx::query!(
            r#"UPDATE "transaction" SET payee_id = ? WHERE payee_id = ?"#,
            kept.0,
            payee.0
        )
        .execute(work.connection())
        .await?;
        Ok(())
    }
}
