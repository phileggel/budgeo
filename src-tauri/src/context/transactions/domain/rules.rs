//! The value rules of TRX-030, TRX-090 and TRX-100: how a payment method's name, a cheque number
//! and a note are kept, measured and compared (as ACC-020 and ACC-180 say; the transactions
//! domain applies them itself, importing no other context).

use unicode_normalization::UnicodeNormalization;

use crate::context::transactions::error::Refusal;

const NAME_MAX: usize = 100;
const CHEQUE_NUMBER_MAX: usize = 20;
const NOTE_MAX: usize = 2000;

/// TRX-090, as ACC-020 keeps names: composed (a letter typed with a separate accent counts as
/// one character), without leading and trailing blanks, at most 100 characters.
pub(crate) fn clean_name(raw: &str) -> Result<String, Refusal> {
    // Far past 100 characters once its blanks are gone, whatever their encoding: refused
    // before any work on it.
    if raw.trim_matches(char::is_whitespace).len() > NAME_MAX * 16 {
        return Err(Refusal::NameTooLong);
    }
    let raw: String = raw.nfc().collect();
    let name = raw.trim_matches(char::is_whitespace);
    if name.is_empty() {
        return Err(Refusal::NameEmpty);
    }
    if name.chars().count() > NAME_MAX {
        return Err(Refusal::NameTooLong);
    }
    Ok(name.to_owned())
}

/// TRX-090, as ACC-020 compares names: ignoring case; an accent still counts.
pub(crate) fn name_key(name: &str) -> String {
    name.to_lowercase()
}

/// TRX-090's key of a name as given: composed and without its leading and trailing blanks, as
/// the book keeps it, then compared ignoring case.
pub fn name_key_of(raw: &str) -> String {
    let raw: String = raw.nfc().collect();
    name_key(raw.trim_matches(char::is_whitespace))
}

/// Whether TRX-090 refuses a payment method's name for its length.
pub fn name_too_long(raw: &str) -> bool {
    clean_name(raw) == Err(Refusal::NameTooLong)
}

/// TRX-030: a cheque number kept composed, without its leading and trailing blanks, at most 20
/// characters; one empty without them is no cheque number.
pub fn clean_cheque_number(raw: Option<&str>) -> Result<Option<String>, Refusal> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    // Far past 20 characters once its blanks are gone, whatever their encoding.
    if raw.trim_matches(char::is_whitespace).len() > CHEQUE_NUMBER_MAX * 16 {
        return Err(Refusal::ChequeNumberTooLong);
    }
    let raw: String = raw.nfc().collect();
    let number = raw.trim_matches(char::is_whitespace);
    if number.is_empty() {
        return Ok(None);
    }
    if number.chars().count() > CHEQUE_NUMBER_MAX {
        return Err(Refusal::ChequeNumberTooLong);
    }
    Ok(Some(number.to_owned()))
}

/// TRX-100 and TRX-245, as ACC-180 keeps a note: as it is given, at most 2,000 characters; a
/// blank one means none.
pub fn clean_note(raw: Option<&str>) -> Result<Option<String>, Refusal> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    if raw.trim_matches(char::is_whitespace).is_empty() {
        return Ok(None);
    }
    // Far past 2,000 characters whatever their encoding: refused before any work on it.
    if raw.len() > NOTE_MAX * 16 {
        return Err(Refusal::NoteTooLong);
    }
    let note: String = raw.nfc().collect();
    if note.chars().count() > NOTE_MAX {
        return Err(Refusal::NoteTooLong);
    }
    Ok(Some(note))
}

#[cfg(test)]
mod tests {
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
}
