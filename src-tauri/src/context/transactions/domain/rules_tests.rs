use super::*;

#[test]
fn test_trx090_name_with_blanks_around_is_kept_without_them() {
    assert_eq!(
        clean_name(" \u{a0}Carte Ginkgo\t"),
        Ok("Carte Ginkgo".to_owned())
    );
}

#[test]
fn test_trx090_name_of_blanks_only_is_refused() {
    assert_eq!(clean_name(" \t\u{a0}"), Err(Refusal::NameEmpty));
}

#[test]
fn test_trx090_name_of_100_accented_letters_typed_apart_is_admitted() {
    let kept = clean_name(&"e\u{301}".repeat(100));
    assert_eq!(kept.as_ref().map(|n| n.chars().count()), Ok(100));
}

#[test]
fn test_trx090_name_of_101_characters_is_refused() {
    assert_eq!(clean_name(&"m".repeat(101)), Err(Refusal::NameTooLong));
}

#[test]
fn test_trx030_cheque_number_with_blanks_around_is_kept_without_them() {
    assert_eq!(
        clean_cheque_number(Some(" 0004512\t")),
        Ok(Some("0004512".to_owned()))
    );
}

#[test]
fn test_trx030_cheque_number_of_blanks_only_is_none() {
    assert_eq!(clean_cheque_number(Some(" \u{a0}")), Ok(None));
    assert_eq!(clean_cheque_number(None), Ok(None));
}

#[test]
fn test_trx030_cheque_number_of_21_characters_is_refused() {
    assert_eq!(
        clean_cheque_number(Some(&"7".repeat(20))),
        Ok(Some("7".repeat(20)))
    );
    assert_eq!(
        clean_cheque_number(Some(&"7".repeat(21))),
        Err(Refusal::ChequeNumberTooLong)
    );
}

#[test]
fn test_trx100_note_is_kept_as_given_and_a_blank_one_is_none() {
    assert_eq!(
        clean_note(Some(" Loyer de mars\n")),
        Ok(Some(" Loyer de mars\n".to_owned()))
    );
    assert_eq!(clean_note(Some(" \n")), Ok(None));
}

#[test]
fn test_trx100_note_of_2001_characters_is_refused() {
    assert_eq!(
        clean_note(Some(&"n".repeat(2000))).map(|n| n.is_some()),
        Ok(true)
    );
    assert_eq!(
        clean_note(Some(&"n".repeat(2001))),
        Err(Refusal::NoteTooLong)
    );
}

#[test]
fn test_trx090_name_of_101_characters_is_too_long_and_an_empty_one_is_not() {
    assert!(name_too_long(&"m".repeat(101)));
    assert!(!name_too_long(" "));
    assert_eq!(name_key_of(" Carte Ginkgo "), name_key("carte ginkgo"));
}

#[test]
fn test_trx090_names_differing_by_case_only_have_the_same_key() {
    assert_eq!(name_key("Chèque Saule"), name_key("chèque saule"));
    assert_ne!(name_key("Cheque Saule"), name_key("Chèque Saule"));
}
