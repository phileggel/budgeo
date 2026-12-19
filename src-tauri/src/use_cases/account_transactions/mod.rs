//! An account's transactions (`core/transactions.md`, TRX-080), through the accounts and
//! transactions contexts' public surfaces: the accounts domain checks that the account exists
//! (ACC-310) and gives its opening balance and its balances (ACC-325 to ACC-340); the
//! transactions domain gives its transactions in transaction order with their running balances
//! (TRX-040, TRX-050). What the window reads carries the identities and the amounts of the
//! domains that own them.

pub mod api;

use jiff::civil::Date;
use serde::Serialize;
use specta::Type;

use crate::context::accounts::domain::{AccountId, Amount, TransactionSums};
use crate::context::accounts::error::AccountsError;
use crate::context::accounts::repository::AccountsRepository;
use crate::context::accounts::service::AccountsService;
use crate::context::categories::domain::CategoryId;
use crate::context::payees::domain::PayeeId;
use crate::context::transactions::domain::{
    AccountId as TransactionsAccountId, Amount as TransactionsAmount, ListedTransaction,
    PaymentMethodId, TransactionId, TransactionStatus, TransferSide,
};
use crate::context::transactions::error::TransactionsError;
use crate::context::transactions::repository::TransactionsRepository;
use crate::context::transactions::service::TransactionsService;

/// A transaction as the window reads it in its account's list, with its running balance
/// (TRX-050).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct AccountTransaction {
    pub transaction_id: TransactionId,
    pub transaction_date: Date,
    pub value_date: Option<Date>,
    pub payee_id: Option<PayeeId>,
    /// Its transaction lines, one or more, in their order (TRX-220, TRX-225).
    pub lines: Vec<AccountTransactionLine>,
    pub payment_method_id: Option<PaymentMethodId>,
    pub amount: Amount,
    pub transaction_status: TransactionStatus,
    pub cheque_number: Option<String>,
    pub note: Option<String>,
    pub running_balance: Amount,
    /// The transfer it is in; none for a plain transaction (TRX-260, TRX-280).
    pub transfer: Option<TransactionTransfer>,
}

/// The transfer a transaction is in, as the window reads it: its side, and the account of the
/// transfer's other transaction (TRX-260, TRX-280).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct TransactionTransfer {
    pub side: TransferSide,
    pub other_account_id: AccountId,
}

/// A transaction line as the window reads it: its category and its amount (TRX-120, TRX-230);
/// its note is not shown (TRV-255).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct AccountTransactionLine {
    pub category_id: Option<CategoryId>,
    pub amount: Amount,
}

/// An account's transactions in transaction order (TRX-040, TRX-080), and the account's
/// balances (ACC-330, ACC-340), read together so that they agree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct AccountTransactions {
    pub account_id: AccountId,
    pub real_balance: Amount,
    pub bank_balance: Amount,
    pub transactions: Vec<AccountTransaction>,
}

fn amount(amount: TransactionsAmount) -> Amount {
    Amount(amount.0)
}

fn listed(listed: ListedTransaction) -> AccountTransaction {
    let t = listed.transaction;
    let lines = t
        .lines
        .into_iter()
        .map(|line| AccountTransactionLine {
            category_id: line.category_id.map(|c| CategoryId(c.0)),
            amount: amount(line.amount),
        })
        .collect();
    AccountTransaction {
        transaction_id: t.id,
        transaction_date: t.transaction_date,
        value_date: t.value_date,
        payee_id: t.payee_id.map(|p| PayeeId(p.0)),
        lines,
        payment_method_id: t.payment_method_id,
        amount: amount(t.amount),
        transaction_status: t.transaction_status,
        cheque_number: t.cheque_number,
        note: t.note,
        running_balance: amount(listed.running_balance),
        transfer: listed.transfer.map(|transfer| TransactionTransfer {
            side: transfer.side,
            other_account_id: AccountId(transfer.other_account_id.0),
        }),
    }
}

/// TRX-080: the transactions of an account, open or closed, in transaction order, each with
/// its running balance; an account that does not exist is refused (ACC-310). The lines and the
/// sums the balances take come from one read of the transactions, from one opening balance, so
/// that the last running balance is the real balance. An investment account with a valuation
/// has another real balance, from the transactions later than it (ACC-330), read apart.
pub async fn account_transactions<A: AccountsRepository, T: TransactionsRepository>(
    accounts: &AccountsService<A>,
    transactions: &TransactionsService<T>,
    id: &AccountId,
) -> Result<AccountTransactions, TransactionsError> {
    let account = accounts.account(id).await.map_err(|error| match error {
        AccountsError::NotFound { .. } => TransactionsError::AccountNotFound,
        AccountsError::StorageFailure => TransactionsError::StorageFailure,
        // A reading refuses nothing else: none of these can come back.
        AccountsError::Refused { .. }
        | AccountsError::InUse { .. }
        | AccountsError::PositionOutOfRange
        | AccountsError::AlreadyClosed
        | AccountsError::AlreadyOpen => TransactionsError::StorageFailure,
    })?;
    let transactions_id = TransactionsAccountId(id.0.clone());
    let (lines, sums) = transactions
        .account_transactions(
            &transactions_id,
            TransactionsAmount(account.opening_balance().0),
        )
        .await?;
    let later_than_valuation = match account.valuation() {
        Some(valuation) => transactions
            .sums_later_than(&[(
                transactions_id.clone(),
                valuation.valuation_date,
                valuation.last_sequence(),
            )])
            .await?
            .remove(&transactions_id)
            .map(amount),
        None => None,
    };
    let balances = account.balances(&TransactionSums {
        all_transactions: amount(sums.all),
        reconciled_transactions: amount(sums.reconciled),
        later_than_valuation,
    });
    Ok(AccountTransactions {
        account_id: id.clone(),
        real_balance: balances.real_balance,
        bank_balance: balances.bank_balance,
        transactions: lines.into_iter().map(listed).collect(),
    })
}
