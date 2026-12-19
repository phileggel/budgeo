use super::*;

#[test]
fn test_acc020_name_with_blanks_around_is_kept_without_them() {
    assert_eq!(clean_name("\t Livret A \u{a0}"), Ok("Livret A".to_owned()));
}

#[test]
fn test_acc020_name_of_blanks_only_is_refused() {
    assert_eq!(clean_name(" \t "), Err(Refusal::NameEmpty));
}

#[test]
fn test_acc020_name_of_100_accented_characters_is_admitted() {
    assert!(clean_name(&"é".repeat(100)).is_ok());
}

#[test]
fn test_acc020_letter_with_a_separate_accent_counts_as_one_character() {
    let decomposed = "e\u{301}".repeat(100);
    assert_eq!(clean_name(&decomposed), Ok("é".repeat(100)));
}

#[test]
fn test_acc020_name_typed_with_a_separate_accent_compares_as_the_accented_letter() {
    let name = clean_name("E\u{301}pargne").unwrap();
    assert_eq!(name_key(&name), name_key("épargne"));
}

#[test]
fn test_acc020_name_of_101_characters_is_refused() {
    assert_eq!(clean_name(&"a".repeat(101)), Err(Refusal::NameTooLong));
}

#[test]
fn test_acc020_names_differing_by_case_share_a_key_and_by_accent_do_not() {
    assert_eq!(name_key("Épargne"), name_key("éPARGNE"));
    assert_ne!(name_key("Epargne"), name_key("Épargne"));
}

#[test]
fn test_acc170_empty_account_number_means_none() {
    assert_eq!(clean_account_number(Some("  ")), Ok(None));
}

#[test]
fn test_acc170_account_number_of_51_characters_is_refused() {
    assert_eq!(
        clean_account_number(Some(&"1".repeat(51))),
        Err(Refusal::AccountNumberTooLong)
    );
}

#[test]
fn test_acc170_account_numbers_differing_by_case_and_spaces_share_a_key() {
    assert_eq!(
        account_number_key("FR76 1234 abcd"),
        account_number_key("fr761234ABCD")
    );
}

#[test]
fn test_acc180_note_is_kept_as_written() {
    assert_eq!(
        clean_note(Some("  à revoir \n")),
        Ok(Some("  à revoir \n".to_owned()))
    );
}

#[test]
fn test_acc180_blank_note_means_none() {
    assert_eq!(clean_note(Some(" \n\t")), Ok(None));
}

#[test]
fn test_acc180_note_of_2001_characters_is_refused() {
    assert_eq!(
        clean_note(Some(&"n".repeat(2001))),
        Err(Refusal::NoteTooLong)
    );
}
