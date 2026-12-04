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
use crate::unit_of_work::Storage;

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
    /// transactions have the payee kept and the payee merged is deleted, saved together or not
    /// at all. Only *payees merged* is recorded. A refused merge moves no transaction.
    pub async fn merge_payee<P: PayeesRepository, T: TransactionsRepository>(
        &self,
        storage: &Storage,
        payees: &PayeesService<P>,
        transactions: &TransactionsService<T>,
        id: &PayeeId,
        kept: &PayeeId,
    ) -> PayeeOutcome<()> {
        let _writing = self.writing.lock().await;
        let storage_failure = |_| PayeesError::StorageFailure;
        let merged = payees.stage_merge(id, kept).await?;
        let moved = transactions.stage_move_payee(&held(id), &held(kept)).await;
        let mut work = storage.begin().await.map_err(PayeesError::from)?;
        // The transactions leave the payee merged before it is deleted.
        moved.save_in(&mut work).await.map_err(storage_failure)?;
        merged.save_in(&mut work).await?;
        work.commit().await.map_err(PayeesError::from)?;
        moved.publish();
        Ok(merged.publish())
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
