//! The value rules of TRX-090: how a payment method's name is kept, measured and compared (as
//! ACC-020 says; the transactions domain applies them itself, importing no other context).

use unicode_normalization::UnicodeNormalization;

use crate::context::transactions::error::Refusal;

const NAME_MAX: usize = 100;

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
    fn test_trx090_names_differing_by_case_only_have_the_same_key() {
        assert_eq!(name_key("Chèque Saule"), name_key("chèque saule"));
        assert_ne!(name_key("Cheque Saule"), name_key("Chèque Saule"));
    }
}
