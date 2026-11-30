//! What spans payees and transactions (`core/payees.md`, `core/transactions.md`), through the
//! two contexts' public surfaces: a payee that transactions have is not deleted (PAY-070,
//! PAY-090), and a merged payee's transactions follow the payee kept (PAY-060, TRX-070).

pub mod api;

use tokio::sync::Mutex;

use crate::context::payees::domain::{Outcome as PayeeOutcome, PayeeId};
use crate::context::payees::error::PayeesError;
use crate::context::payees::repository::PayeesRepository;
use crate::context::payees::service::PayeesService;
use crate::context::transactions::domain::PayeeId as TransactionsPayeeId;
use crate::context::transactions::repository::TransactionsRepository;
use crate::context::transactions::service::TransactionsService;

/// The use case's state: one of its changes at a time, so that a payee's transactions cannot
/// move between the count that lets it be deleted and its deletion.
#[derive(Default)]
pub struct PayeeTransactions {
    writing: Mutex<()>,
}

fn held(id: &PayeeId) -> TransactionsPayeeId {
    TransactionsPayeeId(id.0.clone())
}

impl PayeeTransactions {
    /// PAY-060, TRX-070: once the payees' rules admit the merge, the payee merged's
    /// transactions have the payee kept, then the payee merged is deleted. Only *payees
    /// merged* is recorded. A refused merge moves no transaction.
    ///
    /// The two writes are two transactions, one per domain, made one after the other (all or
    /// nothing with #94). The transactions move first: when the payees cannot be written after
    /// them, the command fails with a storage failure, the payee merged stays with no
    /// transaction, and the same merge made again finishes it.
    pub async fn merge_payee<P: PayeesRepository, T: TransactionsRepository>(
        &self,
        payees: &PayeesService<P>,
        transactions: &TransactionsService<T>,
        id: &PayeeId,
        kept: &PayeeId,
    ) -> PayeeOutcome<()> {
        let _writing = self.writing.lock().await;
        payees.check_merge(id, kept).await?;
        transactions
            .move_payee(&held(id), &held(kept))
            .await
            .map_err(|_| PayeesError::StorageFailure)?;
        let merged = payees.merge_payee(id, kept).await;
        if merged.is_err() {
            // The transactions moved but *payees merged* was not published: the window is
            // still told to read every account's transactions again.
            transactions.publish_every_account_changed().await;
        }
        merged
    }

    /// PAY-070, given the payee's transaction count (PAY-090).
    pub async fn delete_payee<P: PayeesRepository, T: TransactionsRepository>(
        &self,
        payees: &PayeesService<P>,
        transactions: &TransactionsService<T>,
        id: &PayeeId,
    ) -> PayeeOutcome<()> {
        let _writing = self.writing.lock().await;
        let count = transactions
            .transaction_count_of_payee(&held(id))
            .await
            .map_err(|_| PayeesError::StorageFailure)?;
        payees.delete_payee(id, count).await
    }
}
