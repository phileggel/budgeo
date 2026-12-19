//! Reading an account export: XML, one per account, whose `&` is left unescaped.

use jiff::civil::Date;
use quick_xml::Reader;
use quick_xml::events::Event;

use super::amounts::{Money, within_a_cent};

/// What the migration keeps of an account export (IMP-040, IMP-070, IMP-210).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct AccountExport {
    pub name: String,
    /// The transaction date of its earliest transaction; none when it holds no transaction.
    pub earliest: Option<Date>,
    /// Its transactions, in its order (IMP-215).
    pub transactions: Vec<ExportTransaction>,
}

impl AccountExport {
    /// The transactions IMP-190 counts: those with a payee and one part, less than a cent from
    /// the transaction's amount, which has a category: one transaction line of a category
    /// (IMP-290, IMP-295).
    pub fn filed(&self) -> impl Iterator<Item = FiledTransaction> + '_ {
        self.transactions
            .iter()
            .filter_map(|transaction| match transaction.parts.as_slice() {
                [part] if within_a_cent(part.amount, transaction.amount) => {
                    Some(FiledTransaction {
                        payee: transaction.payee.clone()?,
                        category: part.category.clone()?,
                    })
                }
                _ => None,
            })
    }
}

/// One transaction of an account export, as the export gives it (IMP-210).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ExportTransaction {
    /// The line where it starts in the export, from 1 (IMP-300).
    pub line: u32,
    /// None when the export gives none, or one it cannot read (IMP-300).
    pub date: Option<Date>,
    pub value_date: Option<Date>,
    /// None when blank (IMP-240).
    pub payee: Option<String>,
    /// None when blank (IMP-250).
    pub payment_method: Option<String>,
    /// In hundred-thousandths of a euro, negative when the money went out (IMP-230); none when
    /// the export gives none, more than five decimals, or a value past what Budgeo holds
    /// (IMP-300).
    pub amount: Option<i64>,
    /// The former software's two marks (IMP-260).
    pub checked: bool,
    pub reconciled: bool,
    pub cheque_number: Option<String>,
    pub note: Option<String>,
    /// The parts the export gives for it, in its order (IMP-290).
    pub parts: Vec<ExportPart>,
    /// Marked as a move between two accounts (IMP-310).
    pub between_accounts: bool,
}

/// One part of a transaction of an account export (IMP-290).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ExportPart {
    pub category: Option<String>,
    /// As a transaction's amount.
    pub amount: Option<i64>,
    pub note: Option<String>,
}

/// A transaction's payee name and its one category's name (IMP-190).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FiledTransaction {
    pub payee: String,
    pub category: String,
}

/// Why an account export is refused (IMP-030).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExportRefusal {
    Unreadable {
        line: u32,
    },
    /// The file could not be read at all.
    FileUnreadable,
    NotAnAccountExport,
}

/// Stands in for `&` while the XML is read: the former software never escapes it.
const AMPERSAND: char = '\u{e000}';

/// An account export: its account's name, its earliest transaction date and its transactions.
/// An export that holds nothing is the account `stem` (its file's name) with no transaction.
pub(crate) fn read_account_export(stem: &str, text: &str) -> Result<AccountExport, ExportRefusal> {
    if text.trim().is_empty() {
        return Ok(AccountExport {
            name: stem.to_owned(),
            ..AccountExport::default()
        });
    }
    let guarded = text.replace('&', &AMPERSAND.to_string());
    let mut reader = Reader::from_str(&guarded);
    // Each value is trimmed where it is read, except a note, kept as given (TRX-100, ACC-180).
    reader.config_mut().trim_text(false);
    // `<OPERATIONS/>` is a transaction that gives nothing (IMP-300).
    reader.config_mut().expand_empty_elements = true;
    let mut rooted = false;
    let mut path: Vec<String> = Vec::new();
    let mut name: Option<String> = None;
    let mut transactions: Vec<ExportTransaction> = Vec::new();
    // The transaction and the part being read, each with its value and its direction.
    let mut transaction = ExportTransaction::default();
    let mut money = Money::default();
    let mut part = ExportPart::default();
    let mut part_money = Money::default();
    let line_at = |position: u64| line_of(&guarded, position);
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                let tag = element.name().as_ref().to_owned();
                if path.is_empty() && tag != "EXTRAIT" {
                    return Err(ExportRefusal::NotAnAccountExport);
                }
                rooted = true;
                if tag == "OPERATIONS" {
                    transaction = ExportTransaction {
                        line: line_at(reader.buffer_position()),
                        ..ExportTransaction::default()
                    };
                    money = Money::default();
                } else if tag == "LIGNEVENTILATION" {
                    part = ExportPart::default();
                    part_money = Money::default();
                }
                path.push(tag);
            }
            Ok(Event::End(_)) => match path.pop().as_deref() {
                Some("LIGNEVENTILATION") => {
                    part.amount = part_money.amount();
                    transaction.parts.push(std::mem::take(&mut part));
                }
                Some("OPERATIONS") => {
                    transaction.amount = money.amount();
                    transactions.push(std::mem::take(&mut transaction));
                }
                _ => {}
            },
            Ok(Event::Text(content)) => {
                let value = content.as_ref().replace(AMPERSAND, "&");
                let ends = |tail: &[&str]| {
                    path.len() >= tail.len()
                        && path[path.len() - tail.len()..]
                            .iter()
                            .zip(tail)
                            .all(|(a, b)| a == b)
                };
                let filled = || Some(value.trim().to_owned()).filter(|v| !v.is_empty());
                let note = || Some(value.clone()).filter(|v| !v.trim().is_empty());
                let day = || Date::strptime("%d/%m/%Y", value.trim()).ok();
                if ends(&["OPERATIONS", "TIERS"]) {
                    transaction.payee = filled();
                } else if ends(&["OPERATIONS", "COMPTE", "LIBELLE"]) {
                    if name.is_none() {
                        name = Some(value.trim().to_owned());
                    }
                } else if ends(&["OPERATIONS", "DATES", "OPERATION"]) {
                    transaction.date = day();
                } else if ends(&["OPERATIONS", "DATES", "VALEUR"]) {
                    transaction.value_date = day();
                } else if ends(&["OPERATIONS", "RAPPROCHEMENT", "POINTAGE"]) {
                    transaction.checked = value.trim() == "1";
                } else if ends(&["OPERATIONS", "RAPPROCHEMENT", "RAPPROCHEMENT"]) {
                    transaction.reconciled = value.trim() == "1";
                } else if ends(&["OPERATIONS", "TYPE"]) {
                    transaction.between_accounts = value.trim() == "V";
                } else if ends(&["OPERATIONS", "SENS"]) {
                    money.out = value.trim() == "D";
                } else if ends(&["OPERATIONS", "MONTANTS", "DEVISEDOSSIER"]) {
                    money.value = Some(value.trim().to_owned());
                } else if ends(&["OPERATIONS", "MODEPAIEMENT"]) {
                    transaction.payment_method = filled();
                } else if ends(&["OPERATIONS", "NUMEROCHEQUE"]) {
                    transaction.cheque_number = filled();
                } else if ends(&["OPERATIONS", "NATURE"]) {
                    transaction.note = note();
                } else if ends(&["LIGNEVENTILATION", "RUBRIQUE"]) {
                    part.category = filled();
                } else if ends(&["LIGNEVENTILATION", "SENS"]) {
                    part_money.out = value.trim() == "D";
                } else if ends(&["LIGNEVENTILATION", "MONTANTS", "DEVISEDOSSIER"]) {
                    part_money.value = Some(value.trim().to_owned());
                } else if ends(&["LIGNEVENTILATION", "NATURE"]) {
                    part.note = note();
                }
            }
            Ok(Event::Eof) if !rooted => return Err(ExportRefusal::NotAnAccountExport),
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(_) => {
                return Err(ExportRefusal::Unreadable {
                    line: line_at(reader.error_position()),
                });
            }
        }
    }
    if !path.is_empty() {
        return Err(ExportRefusal::Unreadable {
            line: line_at(u64::try_from(guarded.len()).unwrap_or(u64::MAX)),
        });
    }
    Ok(AccountExport {
        name: name.unwrap_or_else(|| stem.to_owned()),
        earliest: transactions.iter().filter_map(|t| t.date).min(),
        transactions,
    })
}

/// The line, counted from 1, that holds a byte of the text.
fn line_of(text: &str, position: u64) -> u32 {
    let end = usize::try_from(position)
        .unwrap_or(text.len())
        .min(text.len());
    let newlines = text.as_bytes()[..end]
        .iter()
        .filter(|b| **b == b'\n')
        .count();
    u32::try_from(newlines)
        .unwrap_or(u32::MAX)
        .saturating_add(1)
}

#[cfg(test)]
#[path = "account_export_tests.rs"]
mod tests;
