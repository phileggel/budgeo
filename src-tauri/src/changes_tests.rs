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
