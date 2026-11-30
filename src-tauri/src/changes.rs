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
mod tests {
    use super::*;
    use crate::context::accounts::domain::Fact;
    use crate::logging::captured;

    fn accounts(facts: Vec<Fact>) -> Change {
        Change::Accounts {
            account_id: None,
            facts,
        }
    }

    #[test]
    fn test_notification_that_cannot_be_sent_is_logged() {
        let log = captured(|| logged_if_not_sent(Err::<(), _>("no window")));
        assert!(log.contains("notification"), "{log}");
        assert!(log.contains("changes"), "{log}");
    }

    #[test]
    fn test_notification_sent_logs_nothing() {
        assert_eq!(captured(|| logged_if_not_sent(Ok::<(), &str>(()))), "");
    }

    #[tokio::test]
    async fn test_changes_published_within_a_span_travel_as_one_batch() {
        let bus = ChangeBus::default();
        let mut receiver = bus.subscribe();
        bus.publish(accounts(vec![Fact::AccountCreated]));
        bus.publish(accounts(vec![Fact::AccountRenamed]));
        let batch = next_batch(&mut receiver, SPAN).await.unwrap();
        assert_eq!(
            batch,
            Changes {
                changes: vec![
                    accounts(vec![Fact::AccountCreated]),
                    accounts(vec![Fact::AccountRenamed]),
                ],
                everything: false,
            }
        );
    }

    #[tokio::test]
    async fn test_changes_lost_by_a_slow_forwarder_ask_to_read_everything() {
        let bus = ChangeBus::default();
        let mut receiver = bus.subscribe();
        for _ in 0..CAPACITY + 10 {
            bus.publish(accounts(vec![Fact::AccountRenamed]));
        }
        let batch = next_batch(&mut receiver, SPAN).await.unwrap();
        assert!(batch.everything);
    }

    #[tokio::test]
    async fn test_forwarder_sends_each_batch_until_the_bus_is_gone() {
        let bus = ChangeBus::default();
        let receiver = bus.subscribe();
        let sent = std::sync::Mutex::new(vec![]);
        bus.publish(accounts(vec![Fact::BankCreated]));
        drop(bus);
        forward(receiver, SPAN, |batch| {
            sent.lock()
                .map(|mut all| all.push(batch))
                .map_err(|_| "poisoned")
        })
        .await;
        let sent = sent.into_inner().expect("not poisoned");
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].changes, vec![accounts(vec![Fact::BankCreated])]);
    }

    #[tokio::test]
    async fn test_changes_bus_gone_ends_the_forwarder() {
        let bus = ChangeBus::default();
        let mut receiver = bus.subscribe();
        drop(bus);
        assert_eq!(next_batch(&mut receiver, SPAN).await, None);
    }

    #[test]
    fn test_changes_serialise_with_their_domain() {
        let change = accounts(vec![Fact::BankCreated]);
        let json = serde_json::to_string(&change).expect("serialisable");
        assert_eq!(
            json,
            r#"{"domain":"accounts","account_id":null,"facts":["bank_created"]}"#
        );
        let change = Change::Payees {
            facts: vec![crate::context::payees::domain::Fact::PayeesMerged],
        };
        let json = serde_json::to_string(&change).expect("serialisable");
        assert_eq!(json, r#"{"domain":"payees","facts":["payees_merged"]}"#);
    }

    #[test]
    fn test_changes_carry_the_identity_of_the_account_they_touch() {
        let change = Change::Accounts {
            account_id: Some(AccountId("compte-tilleul".to_owned())),
            facts: vec![Fact::AccountClosed],
        };
        let json = serde_json::to_string(&change).expect("serialisable");
        assert_eq!(
            json,
            r#"{"domain":"accounts","account_id":"compte-tilleul","facts":["account_closed"]}"#
        );
        let change = Change::Transactions {
            account_id: None,
            facts: vec![TransactionsFact::PaymentMethodCreated],
        };
        let json = serde_json::to_string(&change).expect("serialisable");
        assert_eq!(
            json,
            r#"{"domain":"transactions","account_id":null,"facts":["payment_method_created"]}"#
        );
    }
}
