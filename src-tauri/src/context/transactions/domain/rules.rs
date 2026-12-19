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
#[path = "rules_tests.rs"]
mod tests;
