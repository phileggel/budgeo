use super::*;

#[test]
fn test_pay010_name_with_blanks_around_is_kept_without_them() {
    assert_eq!(
        clean_name("\t Boulangerie Brindille \u{a0}"),
        Ok("Boulangerie Brindille".to_owned())
    );
}

#[test]
fn test_pay010_name_of_blanks_only_is_refused() {
    assert_eq!(clean_name(" \u{a0}\t"), Err(Refusal::NameEmpty));
}

#[test]
fn test_pay010_name_of_100_accented_letters_typed_apart_is_admitted() {
    // "é" typed as "e" and a combining accent: one character once composed.
    let name = "e\u{301}".repeat(100);
    let kept = clean_name(&name);
    assert_eq!(kept.as_ref().map(|n| n.chars().count()), Ok(100));
}

#[test]
fn test_pay010_name_of_101_characters_is_refused() {
    assert_eq!(clean_name(&"p".repeat(101)), Err(Refusal::NameTooLong));
}

#[test]
fn test_pay010_names_differing_by_case_only_have_the_same_key() {
    assert_eq!(name_key("Épicerie Lune"), name_key("épicerie lune"));
    assert_ne!(name_key("Epicerie Lune"), name_key("Épicerie Lune"));
}

#[test]
fn test_pay030_note_is_kept_as_written() {
    assert_eq!(
        clean_note(Some("  livre le mardi \n")),
        Ok(Some("  livre le mardi \n".to_owned()))
    );
}

#[test]
fn test_pay030_blank_note_means_none() {
    assert_eq!(clean_note(Some(" \n\t")), Ok(None));
    assert_eq!(clean_note(None), Ok(None));
}

#[test]
fn test_pay030_note_of_2001_characters_is_refused() {
    assert_eq!(
        clean_note(Some(&"n".repeat(2001))),
        Err(Refusal::NoteTooLong)
    );
    assert_eq!(
        clean_note(Some(&"n".repeat(2000))).map(|n| n.map(|n| n.len())),
        Ok(Some(2000))
    );
}
