//! The value rules of PAY-010 and PAY-030: how a name and a note are kept, when they are
//! refused (as ACC-020 and ACC-180 say; the payees domain applies them itself, importing no
//! other context).

use unicode_normalization::UnicodeNormalization;

use crate::context::payees::error::Refusal;

const NAME_MAX: usize = 100;
const NOTE_MAX: usize = 2000;

/// A text in its composed form (NFC): a letter typed with a separate accent becomes the one
/// accented letter, so it counts as one character and compares as itself (ACC-020).
fn composed(raw: &str) -> String {
    raw.nfc().collect()
}

/// PAY-010, as ACC-020 keeps names: composed, without leading and trailing blanks, at most
/// 100 characters.
pub(crate) fn clean_name(raw: &str) -> Result<String, Refusal> {
    // Far past 100 characters once its blanks are gone, whatever their encoding: refused
    // before any work on it.
    if raw.trim_matches(char::is_whitespace).len() > NAME_MAX * 16 {
        return Err(Refusal::NameTooLong);
    }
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

/// PAY-010, as ACC-020 compares names: ignoring case; an accent still counts.
pub(crate) fn name_key(name: &str) -> String {
    name.to_lowercase()
}

/// PAY-010's key of a name as typed: composed and without its leading and trailing blanks,
/// as the book keeps it, then compared ignoring case.
pub fn name_key_of(raw: &str) -> String {
    name_key(composed(raw).trim_matches(char::is_whitespace))
}

/// Whether PAY-010 refuses a name for its length.
pub fn name_too_long(raw: &str) -> bool {
    clean_name(raw) == Err(Refusal::NameTooLong)
}

/// PAY-030, as ACC-180 keeps a note: as the owner writes it, at most 2,000 characters; blank
/// means none.
pub(crate) fn clean_note(raw: Option<&str>) -> Result<Option<String>, Refusal> {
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
    let note = composed(raw);
    if note.chars().count() > NOTE_MAX {
        return Err(Refusal::NoteTooLong);
    }
    Ok(Some(note))
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
