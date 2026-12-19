use super::*;

#[test]
fn test_trx110_transaction_statuses_are_entered_cleared_and_reconciled() {
    for status in [
        TransactionStatus::Entered,
        TransactionStatus::Cleared,
        TransactionStatus::Reconciled,
    ] {
        let json = serde_json::to_string(&status).expect("serialisable");
        assert_eq!(json, format!("\"{}\"", status.code()));
        assert_eq!(TransactionStatus::from_code(status.code()), Some(status));
    }
    assert_eq!(TransactionStatus::from_code("pointed"), None);
}

#[test]
fn test_trx020_amounts_add_without_overflowing() {
    assert_eq!(Amount(-1_250) + Amount(0) + Amount(4_000), Amount(2_750));
    assert_eq!(Amount(i64::MAX) + Amount(1), Amount(i64::MAX));
}
