//! The value rules of ACC-020 and ACC-170 to ACC-190: how a value is kept, when it is refused.

use unicode_normalization::UnicodeNormalization;

use crate::context::accounts::error::Refusal;

const NAME_MAX: usize = 100;
const ACCOUNT_NUMBER_MAX: usize = 50;
const NOTE_MAX: usize = 2000;

/// A text in its composed form (NFC): a letter typed with a separate accent becomes the one
/// accented letter, so it counts as one character and compares as itself (ACC-020).
fn composed(raw: &str) -> String {
    raw.nfc().collect()
}

/// ACC-020: a name without its leading and trailing blanks, at most 100 characters.
pub(crate) fn clean_name(raw: &str) -> Result<String, Refusal> {
    let raw = composed(raw);
    let name = raw.trim_matches(char::is_whitespace);
    if name.is_empty() {
        return Err(Refusal::NameEmpty);
    }
    if name.chars().count() > NAME_MAX {
        return Err(Refusal::NameTooLong);
    }
    Ok(name.to_owned())
}

/// ACC-020: two names are the same ignoring case; an accent still counts.
pub(crate) fn name_key(name: &str) -> String {
    name.to_lowercase()
}

/// ACC-020's key of a name as given: kept as ACC-020 keeps it, then compared ignoring case.
/// Two names with the same key are the same name.
pub fn name_key_of(raw: &str) -> String {
    name_key(composed(raw).trim_matches(char::is_whitespace))
}

/// ACC-170: an account number without its leading and trailing blanks, at most 50
/// characters; empty means none.
pub(crate) fn clean_account_number(raw: Option<&str>) -> Result<Option<String>, Refusal> {
    let Some(raw) = raw.map(composed) else {
        return Ok(None);
    };
    let number = raw.trim_matches(char::is_whitespace);
    if number.is_empty() {
        return Ok(None);
    }
    if number.chars().count() > ACCOUNT_NUMBER_MAX {
        return Err(Refusal::AccountNumberTooLong);
    }
    Ok(Some(number.to_owned()))
}

/// ACC-170: two account numbers are the same ignoring case and spaces.
pub(crate) fn account_number_key(number: &str) -> String {
    number
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// ACC-180: a note as the owner writes it, at most 2,000 characters; blank means none.
pub(crate) fn clean_note(raw: Option<&str>) -> Result<Option<String>, Refusal> {
    let Some(note) = raw.map(composed) else {
        return Ok(None);
    };
    if note.trim_matches(char::is_whitespace).is_empty() {
        return Ok(None);
    }
    if note.chars().count() > NOTE_MAX {
        return Err(Refusal::NoteTooLong);
    }
    Ok(Some(note))
}

#[cfg(test)]
mod tests {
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
}
