//! Reading the former software's exports (`accounts-contract.md` § The former software's
//! exports): an account export (XML, one per account) and the account group report
//! (fixed-width text). Both are in Windows-1252, whatever their declaration says, and the XML
//! leaves `&` unescaped.

use chrono::NaiveDate;
use quick_xml::Reader;
use quick_xml::events::Event;

/// What the import keeps of an account export (IMP-040, IMP-070).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AccountExport {
    pub name: String,
    /// The transaction date of its earliest transaction; none when it holds no transaction.
    pub earliest: Option<NaiveDate>,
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

/// One account group of the account group report, with the open accounts it lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReportGroup {
    pub name: String,
    pub accounts: Vec<String>,
}

/// Stands in for `&` while the XML is read: the former software never escapes it.
const AMPERSAND: char = '\u{e000}';
const REPORT_TITLE: &str = "Détail des soldes par classeur";

/// A file of the former software as text.
pub(crate) fn decode(bytes: &[u8]) -> String {
    encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned()
}

/// An account export: its account's name and its earliest transaction date. An export that
/// holds nothing is the account `stem` (its file's name) with no transaction.
pub(crate) fn read_account_export(stem: &str, text: &str) -> Result<AccountExport, ExportRefusal> {
    if text.trim().is_empty() {
        return Ok(AccountExport {
            name: stem.to_owned(),
            earliest: None,
        });
    }
    let guarded = text.replace('&', &AMPERSAND.to_string());
    let mut reader = Reader::from_str(&guarded);
    reader.config_mut().trim_text(true);
    let mut path: Vec<String> = Vec::new();
    let mut name: Option<String> = None;
    let mut earliest: Option<NaiveDate> = None;
    let line_at = |position: u64| line_of(&guarded, position);
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                let tag = element.name().as_ref().to_owned();
                if path.is_empty() && tag != "EXTRAIT" {
                    return Err(ExportRefusal::NotAnAccountExport);
                }
                path.push(tag);
            }
            Ok(Event::Empty(element)) => {
                if path.is_empty() && element.name().as_ref() != "EXTRAIT" {
                    return Err(ExportRefusal::NotAnAccountExport);
                }
            }
            Ok(Event::End(_)) => {
                path.pop();
            }
            Ok(Event::Text(content)) => {
                let value = content.as_ref().replace(AMPERSAND, "&");
                let ends = |tail: &[&str]| {
                    path.len() >= tail.len()
                        && path[path.len() - tail.len()..]
                            .iter()
                            .zip(tail)
                            .all(|(a, b)| a == b)
                };
                if ends(&["OPERATIONS", "COMPTE", "LIBELLE"]) && name.is_none() {
                    name = Some(value.trim().to_owned());
                } else if ends(&["OPERATIONS", "DATES", "OPERATION"])
                    && let Ok(date) = NaiveDate::parse_from_str(value.trim(), "%d/%m/%Y")
                {
                    earliest = Some(earliest.map_or(date, |e| e.min(date)));
                }
            }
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
        earliest,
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

/// Whether a text is the account group report.
pub(crate) fn is_account_group_report(text: &str) -> bool {
    text.lines().any(|line| line.trim() == REPORT_TITLE)
}

/// The account groups of the report, in its order, each with its accounts in its order. A
/// page with no account group's name above its column headings goes on with the one before.
pub(crate) fn read_account_group_report(text: &str) -> Vec<ReportGroup> {
    let mut groups: Vec<ReportGroup> = Vec::new();
    for page in text.split('\u{c}') {
        let lines: Vec<&str> = page.lines().collect();
        let Some(heading) = lines
            .iter()
            .position(|line| line.trim_start().starts_with("Libellé"))
        else {
            continue;
        };
        let above = lines[..heading]
            .iter()
            .rev()
            .map(|line| line.trim())
            .find(|line| !line.is_empty());
        match above {
            Some(name)
                if !name.starts_with("Dossier :") && name != REPORT_TITLE && name != "En Euros" =>
            {
                groups.push(ReportGroup {
                    name: name.to_owned(),
                    accounts: Vec::new(),
                });
            }
            _ if !groups.is_empty() => {}
            _ => continue,
        }
        let Some(group) = groups.last_mut() else {
            continue;
        };
        for line in &lines[heading + 1..] {
            let line = line.trim();
            if line.starts_with("Total") {
                break;
            }
            if !line.is_empty() {
                group.accounts.push(without_amount(line).to_owned());
            }
        }
    }
    groups
}

/// An account's line of the report without its balance, the last column.
fn without_amount(line: &str) -> &str {
    match line.rfind("  ") {
        Some(split)
            if line[split..].chars().any(|c| c.is_ascii_digit()) && line[split..].contains(',') =>
        {
            line[..split].trim_end()
        }
        _ => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_imp040_export_gives_its_account_name_and_earliest_date() {
        let text = "<EXTRAIT><OPERATIONS><COMPTE><LIBELLE>Joint & co</LIBELLE></COMPTE>\
            <DATES><OPERATION>14/03/2019</OPERATION></DATES></OPERATIONS>\
            <OPERATIONS><COMPTE><LIBELLE>Joint & co</LIBELLE></COMPTE>\
            <DATES><OPERATION>02/01/2015</OPERATION></DATES></OPERATIONS></EXTRAIT>";
        assert_eq!(
            read_account_export("fichier", text),
            Ok(AccountExport {
                name: "Joint & co".to_owned(),
                earliest: NaiveDate::from_ymd_opt(2015, 1, 2),
            })
        );
    }

    #[test]
    fn test_imp040_empty_export_is_named_by_its_file() {
        assert_eq!(
            read_account_export("Compte titres", " \n"),
            Ok(AccountExport {
                name: "Compte titres".to_owned(),
                earliest: None,
            })
        );
    }

    #[test]
    fn test_imp030_broken_export_gives_its_line() {
        let refused = read_account_export("x", "<EXTRAIT>\n<A>\n</B></EXTRAIT>");
        assert_eq!(refused, Err(ExportRefusal::Unreadable { line: 3 }));
    }

    #[test]
    fn test_imp030_other_xml_is_not_an_account_export() {
        let refused = read_account_export("x", "<?xml version=\"1.0\"?><CARNET/>");
        assert_eq!(refused, Err(ExportRefusal::NotAnAccountExport));
    }

    #[test]
    fn test_imp010_report_gives_groups_and_accounts_across_pages() {
        let text = "  Dossier : X   Edition du 30/11/2026\r\n      Détail des soldes par classeur\r\n  En Euros\r\n     Non classé\r\n  Libellé     Solde réel\r\n  Compte  joint        1\u{a0}234,56\r\n  Total   1\u{a0}234,56\r\n\u{c}  Dossier : X  Edition du 30/11/2026\r\n     Epargne\r\n  Libellé   Solde réel\r\n  Livret A        -3,00\r\n  Total   -3,00\r\n";
        assert!(is_account_group_report(text));
        let groups = read_account_group_report(text);
        assert_eq!(
            groups,
            [
                ReportGroup {
                    name: "Non classé".to_owned(),
                    accounts: vec!["Compte  joint".to_owned()],
                },
                ReportGroup {
                    name: "Epargne".to_owned(),
                    accounts: vec!["Livret A".to_owned()],
                },
            ]
        );
    }

    #[test]
    fn test_decode_reads_windows_1252() {
        assert_eq!(decode(&[0x80, b' ', 0xe9]), "€ é");
    }
}
