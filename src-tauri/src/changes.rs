//! The change bus (ADR-002): each core domain's service publishes the facts of each saved write,
//! and the forwarder `lib.rs` starts takes them to the window, a few at a time. No surface emits
//! on its own.

use std::time::Duration;

use serde::Serialize;
use specta::Type;
use tokio::sync::broadcast::{self, error::RecvError};

use crate::context::accounts::domain::{AccountId, Fact as AccountsFact};
use crate::context::categories::domain::Fact as CategoriesFact;
use crate::context::payees::domain::Fact as PayeesFact;
use crate::context::transactions::domain::{
    AccountId as TransactionsAccountId, Fact as TransactionsFact,
};
use crate::logging;

/// The facts of one committed write, by the domain that made it, with the identity of the
/// account they touch when they touch one, so that the window reads again only that account's
/// readings (ADR-002).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "domain", rename_all = "snake_case")]
pub enum Change {
    /// `account_id`: the account the write created or changed; none when it touched no
    /// account (an account group, a bank, a holder, the first start).
    Accounts {
        account_id: Option<AccountId>,
        facts: Vec<AccountsFact>,
    },
    Categories {
        facts: Vec<CategoriesFact>,
    },
    Payees {
        facts: Vec<PayeesFact>,
    },
    /// `account_id`: the account whose transactions the write changed; none when it touched
    /// no account's transactions (a payment method). The window reads it as an `AccountId`:
    /// the transactions domain holds the accounts domain's identity as its own.
    Transactions {
        #[specta(type = Option<AccountId>)]
        account_id: Option<TransactionsAccountId>,
        facts: Vec<TransactionsFact>,
    },
}

/// How many changes wait for the forwarder before the oldest are lost (then the window reads
/// everything again).
const CAPACITY: usize = 1024;

/// The bus the core owns: the domains publish on it, the shell's forwarder listens.
#[derive(Clone)]
pub struct ChangeBus {
    sender: broadcast::Sender<Change>,
}

impl Default for ChangeBus {
    fn default() -> Self {
        let (sender, _) = broadcast::channel(CAPACITY);
        Self { sender }
    }
}

impl ChangeBus {
    /// Publishes a committed write's facts. With no listener (no window yet), nobody needs them.
    pub fn publish(&self, change: Change) {
        let _ = self.sender.send(change);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Change> {
        self.sender.subscribe()
    }
}

/// The event the window gets.
pub const CHANGES: &str = "changes";

/// How long the forwarder gathers changes before it sends them as one event.
pub const SPAN: Duration = Duration::from_millis(50);

/// What the window is told: the changes of a short span, and whether some were lost, so that
/// it reads everything again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct Changes {
    pub changes: Vec<Change>,
    pub everything: bool,
}

/// Waits for the next change, then gathers those that follow within `span`; None once the bus
/// is gone.
pub async fn next_batch(
    receiver: &mut broadcast::Receiver<Change>,
    span: Duration,
) -> Option<Changes> {
    let mut batch = Changes {
        changes: vec![],
        everything: false,
    };
    let mut lost = 0;
    match receiver.recv().await {
        Ok(change) => batch.changes.push(change),
        Err(RecvError::Lagged(count)) => lost += count,
        Err(RecvError::Closed) => return None,
    }
    let deadline = tokio::time::Instant::now() + span;
    loop {
        match tokio::time::timeout_at(deadline, receiver.recv()).await {
            Err(_span_over) => break,
            Ok(Ok(change)) => batch.changes.push(change),
            Ok(Err(RecvError::Lagged(count))) => lost += count,
            Ok(Err(RecvError::Closed)) => break,
        }
    }
    if lost > 0 {
        batch.everything = true;
        tracing::warn!(target: logging::NOTIFICATION, event = CHANGES, lost, "changes were lost: the window reads everything again");
    }
    Some(batch)
}

/// The forwarder: sends the bus's changes to the window, a batch per span, until the bus is
/// gone. An event the window does not get is logged.
pub async fn forward<E: std::fmt::Display>(
    mut receiver: broadcast::Receiver<Change>,
    span: Duration,
    emit: impl Fn(Changes) -> Result<(), E>,
) {
    while let Some(batch) = next_batch(&mut receiver, span).await {
        logged_if_not_sent(emit(batch));
    }
}

/// Logs an event the window did not get: it reads again on its next load.
pub fn logged_if_not_sent<E: std::fmt::Display>(sent: Result<(), E>) {
    if let Err(error) = sent {
        tracing::warn!(target: logging::NOTIFICATION, %error, event = CHANGES, "a notification was not sent");
    }
}

#[cfg(test)]
#[path = "changes_tests.rs"]
mod tests;
