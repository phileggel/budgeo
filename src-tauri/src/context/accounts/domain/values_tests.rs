use super::*;

#[test]
fn test_acc015_amount_with_two_decimals_is_admitted_when_read() {
    // 12.50 euros and −12.50 euros, in hundred-thousandths of a euro.
    assert_eq!(
        serde_json::from_str::<Amount>("1250000").ok(),
        Some(Amount(1_250_000))
    );
    assert_eq!(
        serde_json::from_str::<Amount>("-1250000").ok(),
        Some(Amount(-1_250_000))
    );
}

#[test]
fn test_acc015_e1_amount_with_more_than_two_decimals_is_refused_when_read() {
    // ACC-015-E1's 1250.405 euros, 0.00001 euro, and a value that is no whole number of
    // units.
    assert!(serde_json::from_str::<Amount>("125040500").is_err());
    assert!(serde_json::from_str::<Amount>("-1").is_err());
    assert!(serde_json::from_str::<Amount>("12.5").is_err());
}

#[test]
fn test_acc010_e2_amounts_of_five_decimals_summed_keep_every_decimal() {
    // 0.33333 + 0.33333 + 0.33334 euro is one euro.
    let total: Amount = [Amount(33_333), Amount(33_333), Amount(33_334)]
        .into_iter()
        .sum();
    assert_eq!(total, Amount(100_000));
}

#[test]
fn test_amount_beyond_the_exact_range_of_a_number_is_refused_when_read() {
    // The largest amount of two decimals within the exact range of a `number`.
    let limit = ((1_i64 << 53) - 1) / 1000 * 1000;
    assert_eq!(
        serde_json::from_str::<Amount>(&limit.to_string()).ok(),
        Some(Amount(limit))
    );
    assert_eq!(
        serde_json::from_str::<Amount>(&(-limit).to_string()).ok(),
        Some(Amount(-limit))
    );
    assert!(serde_json::from_str::<Amount>(&(limit + 1000).to_string()).is_err());
    assert!(serde_json::from_str::<Amount>(&(-limit - 1000).to_string()).is_err());
}

#[test]
fn test_acc160_each_account_type_keeps_its_stored_code() {
    for account_type in [
        AccountType::Current,
        AccountType::Savings,
        AccountType::DeferredDebitCard,
        AccountType::Loan,
        AccountType::Investment,
        AccountType::Cash,
    ] {
        assert_eq!(
            AccountType::from_code(account_type.code()),
            Some(account_type)
        );
    }
}
