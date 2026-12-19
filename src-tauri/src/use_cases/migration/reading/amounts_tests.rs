use super::*;

#[test]
fn test_imp230_amount_is_the_euro_value_as_given_with_up_to_five_decimals() {
    assert_eq!(units_of("15,24490"), Some(1_524_490));
    assert_eq!(units_of("15,2449"), Some(1_524_490));
    assert_eq!(units_of("500"), Some(50_000_000));
    assert_eq!(units_of("0,00001"), Some(1));
    assert_eq!(units_of("-3,5"), Some(-350_000));
    // IMP-300: more than five decimals, or no number.
    assert_eq!(units_of("15,244902"), None);
    assert_eq!(units_of(""), None);
    assert_eq!(units_of("douze"), None);
    assert_eq!(units_of("99999999999999999999"), None);
    // IMP-300: past the largest size of an amount.
    assert_eq!(units_of("90071992547,40991"), Some((1 << 53) - 1));
    assert_eq!(units_of("90071992547,40992"), None);
}
