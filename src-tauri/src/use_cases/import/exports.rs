//! Reading the former software's exports (`accounts-contract.md` § The former software's
//! exports): an account export (XML, one per account), the account group report and the
//! category report (fixed-width text), and the payee export (CSV). All are in Windows-1252,
//! whatever their declaration says, and the XML leaves `&` unescaped.

use chrono::NaiveDate;
use quick_xml::Reader;
use quick_xml::events::Event;

use crate::context::categories::domain::Kind;

/// What the import keeps of an account export (IMP-040, IMP-070).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AccountExport {
    pub name: String,
    /// The transaction date of its earliest transaction; none when it holds no transaction.
    pub earliest: Option<NaiveDate>,
    /// The transactions IMP-190 counts: those with a payee and one category, no split lines.
    pub filed: Vec<FiledTransaction>,
}

/// A transaction's payee name and its one category's name (IMP-190).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FiledTransaction {
    pub payee: String,
    pub category: String,
}

/// One payee of the payee export, in its order (IMP-170).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExportPayee {
    pub name: String,
    /// None when its note is blank.
    pub note: Option<String>,
    /// The category code of its default category; none when it has none.
    pub code: Option<String>,
    /// The line where its row starts, from 1 (IMP-135).
    pub line: u32,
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
const CATEGORY_REPORT_TITLE: &str = "Liste des rubriques";

/// One category of the category report, in the report's order (IMP-150).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReportCategory {
    /// 1 at the top of its kind, 2 under a category of level 1, and so on.
    pub level: u32,
    pub name: String,
    /// The kind the report gives it.
    pub kind: Kind,
    /// Its line in the report, from 1 across the pages (IMP-135).
    pub line: u32,
}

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
            filed: Vec::new(),
        });
    }
    let guarded = text.replace('&', &AMPERSAND.to_string());
    let mut reader = Reader::from_str(&guarded);
    reader.config_mut().trim_text(true);
    let mut path: Vec<String> = Vec::new();
    let mut name: Option<String> = None;
    let mut earliest: Option<NaiveDate> = None;
    let mut filed: Vec<FiledTransaction> = Vec::new();
    // The transaction being read: its payee, its split lines, and the last one's category.
    let mut payee: Option<String> = None;
    let mut lines = 0;
    let mut category: Option<String> = None;
    let line_at = |position: u64| line_of(&guarded, position);
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                let tag = element.name().as_ref().to_owned();
                if path.is_empty() && tag != "EXTRAIT" {
                    return Err(ExportRefusal::NotAnAccountExport);
                }
                if tag == "OPERATIONS" {
                    (payee, lines, category) = (None, 0, None);
                } else if tag == "LIGNEVENTILATION" {
                    lines += 1;
                }
                path.push(tag);
            }
            Ok(Event::Empty(element)) => {
                if path.is_empty() && element.name().as_ref() != "EXTRAIT" {
                    return Err(ExportRefusal::NotAnAccountExport);
                }
            }
            Ok(Event::End(_)) => {
                if path.pop().as_deref() == Some("OPERATIONS")
                    && lines == 1
                    && let (Some(payee), Some(category)) = (payee.take(), category.take())
                {
                    filed.push(FiledTransaction { payee, category });
                }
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
                let value_of = || Some(value.trim().to_owned()).filter(|v| !v.is_empty());
                if ends(&["OPERATIONS", "TIERS"]) {
                    payee = value_of();
                } else if ends(&["LIGNEVENTILATION", "RUBRIQUE"]) {
                    category = value_of();
                } else if ends(&["OPERATIONS", "COMPTE", "LIBELLE"]) && name.is_none() {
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
        filed,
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
/// None when no page has column headings (IMP-020).
pub(crate) fn read_account_group_report(text: &str) -> Option<Vec<ReportGroup>> {
    let mut groups: Vec<ReportGroup> = Vec::new();
    let mut headed = false;
    for page in text.split('\u{c}') {
        let lines: Vec<&str> = page.lines().collect();
        let Some(heading) = lines
            .iter()
            .position(|line| line.trim_start().starts_with("Libellé"))
        else {
            continue;
        };
        headed = true;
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
    headed.then_some(groups)
}

/// Whether a text is the category report: a line reads its title.
pub(crate) fn is_category_report(text: &str) -> bool {
    text.lines()
        .any(|line| line.trim() == CATEGORY_REPORT_TITLE)
}

/// The category report's categories, in its order; none when a line cannot be read (IMP-020).
/// Each page's lines below its column headings (the line that starts with `Libellé`) are the
/// tree, a deeper indentation one level down; the least indented lines are the two kinds
/// (`DÉPENSES`, `REVENUS`), not categories. A line ends with its kind, `Dépense` or `Recette`,
/// and starts with its name, up to its first run of two blanks.
pub(crate) fn read_category_report(text: &str) -> Option<Vec<ReportCategory>> {
    let mut rows: Vec<(usize, String, Kind, u32)> = Vec::new();
    let mut headed = false;
    // The line a page starts on: a form feed starts a page, not a line.
    let mut first: u32 = 1;
    for page in text.split('\u{c}') {
        let start = first;
        first = first.saturating_add(u32::try_from(page.matches('\n').count()).unwrap_or(u32::MAX));
        let lines: Vec<&str> = page.lines().collect();
        let Some(heading) = lines
            .iter()
            .position(|line| line.trim_start().starts_with("Libellé"))
        else {
            continue;
        };
        headed = true;
        for (index, line) in lines.iter().enumerate().skip(heading + 1) {
            let content = line.trim();
            if content.is_empty() || is_page_number(content) {
                continue;
            }
            let indent = line.len() - line.trim_start().len();
            let (name, rest) = content.split_once("  ").unwrap_or((content, ""));
            let kind = rest.split_whitespace().find_map(|word| match word {
                "Dépense" => Some(Kind::Expense),
                "Recette" => Some(Kind::Income),
                _ => None,
            })?;
            let number = start.saturating_add(u32::try_from(index).unwrap_or(u32::MAX));
            rows.push((indent, name.trim().to_owned(), kind, number));
        }
    }
    if !headed {
        return None;
    }
    let mut indents: Vec<usize> = rows.iter().map(|(indent, _, _, _)| *indent).collect();
    indents.sort_unstable();
    indents.dedup();
    let mut categories = Vec::new();
    let mut deepest = None;
    for (indent, name, kind, line) in rows {
        let level = u32::try_from(indents.iter().position(|i| *i == indent)?).ok()?;
        // A kind first, and never more than one level down from the line above.
        if level != 0 && deepest.is_none_or(|above: u32| level > above + 1) {
            return None;
        }
        deepest = Some(level);
        if level > 0 {
            categories.push(ReportCategory {
                level,
                name,
                kind,
                line,
            });
        }
    }
    Some(categories)
}

/// A page's number at its foot.
fn is_page_number(content: &str) -> bool {
    content
        .strip_prefix("Page ")
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// The payee export's payees, in its order; none when its text cannot be read (IMP-020): a
/// quote left open, or a row whose fields are not as many as the first line's columns. Its
/// fields are separated by `;`; a field in double quotes holds `;`, line breaks and `""`
/// for a quote. A payee's name is the column `Lib`, its note `Rmq` (none without the column),
/// its category code `Rub`.
pub(crate) fn read_payee_export(text: &str) -> Option<Vec<ExportPayee>> {
    let mut rows = csv_rows(text)?.into_iter();
    let (_, columns) = rows.next()?;
    let at = |name: &str| columns.iter().position(|c| c.trim() == name);
    let (name, note, code) = (at("Lib")?, at("Rmq"), at("Rub")?);
    let filled = |field: &str| Some(field.trim().to_owned()).filter(|f| !f.is_empty());
    rows.filter(|(_, row)| !(row.len() == 1 && row[0].trim().is_empty()))
        .map(|(line, mut row)| {
            (row.len() == columns.len()).then(|| ExportPayee {
                note: note
                    .map(|at| std::mem::take(&mut row[at]))
                    .filter(|n| !n.trim().is_empty()),
                code: filled(&row[code]),
                name: std::mem::take(&mut row[name]),
                line,
            })
        })
        .collect()
}

/// The rows of a CSV text, each the line it starts on (from 1) and its fields; none when a
/// quote is left open.
fn csv_rows(text: &str) -> Option<Vec<(u32, Vec<String>)>> {
    let mut rows = Vec::new();
    // The line being read, and the one the row being read starts on.
    let (mut line, mut row_line): (u32, u32) = (1, 1);
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    // Whether the row being read has begun: a row of one quoted empty field still counts.
    let mut started = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        started = c != '\n';
        if c == '\n' {
            line = line.saturating_add(1);
        }
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            (true, '"') => quoted = false,
            (true, c) => field.push(c),
            (false, '"') if field.is_empty() => quoted = true,
            (false, ';') => row.push(std::mem::take(&mut field)),
            (false, '\r') if chars.peek() == Some(&'\n') => {}
            (false, '\n') => {
                row.push(std::mem::take(&mut field));
                rows.push((row_line, std::mem::take(&mut row)));
                row_line = line;
            }
            (false, c) => field.push(c),
        }
    }
    if quoted {
        return None;
    }
    if started || !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push((row_line, row));
    }
    Some(rows)
}

/// Whether a text is the payee export: its first line names the columns `Code`, `Lib` and
/// `Rub`, separated by `;`, each in double quotes or not.
pub(crate) fn is_payee_export(text: &str) -> bool {
    let columns: Vec<&str> = text
        .lines()
        .next()
        .unwrap_or_default()
        .split(';')
        .map(|column| column.trim().trim_matches('"'))
        .collect();
    ["Code", "Lib", "Rub"]
        .iter()
        .all(|column| columns.contains(column))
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
                filed: Vec::new(),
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
                filed: Vec::new(),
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
        assert_eq!(
            read_account_group_report(text),
            Some(vec![
                ReportGroup {
                    name: "Non classé".to_owned(),
                    accounts: vec!["Compte  joint".to_owned()],
                },
                ReportGroup {
                    name: "Epargne".to_owned(),
                    accounts: vec!["Livret A".to_owned()],
                },
            ])
        );
    }

    /// A category report as the former software prints it, on two pages (invented names).
    const CATEGORY_REPORT: &str = "  Dossier : X   Edition du 04/12/2026\r\n             Liste des rubriques\r\n  Libellé        Abrév.      Catégorie  Affect.\r\n  DÉPENSES                    Dépense    Oui\r\n       Maison                 Dépense    Oui\r\n            Loyer  du mois    Dépense    Oui\r\n                 Charges      Dépense    Oui\r\n            Énergie           Dépense    Oui\r\n                         Page 1\r\n\u{c}  Dossier : X   Edition du 04/12/2026\r\n  Libellé     Abrév.   Catégorie  Affect.\r\n  REVENUS                Recette    Oui\r\n       Salaire           Recette    Oui\r\n                         Page 2\r\n";

    #[test]
    fn test_imp150_category_report_gives_the_tree_in_its_order_across_pages() {
        assert!(is_category_report(CATEGORY_REPORT));
        assert!(!is_account_group_report(CATEGORY_REPORT));
        // IMP-135: each category's line in the report, counted from 1 across its pages.
        let category = |level, name: &str, kind, line| ReportCategory {
            level,
            name: name.to_owned(),
            kind,
            line,
        };
        assert_eq!(
            read_category_report(CATEGORY_REPORT),
            Some(vec![
                category(1, "Maison", Kind::Expense, 5),
                category(2, "Loyer", Kind::Expense, 6),
                category(3, "Charges", Kind::Expense, 7),
                category(2, "Énergie", Kind::Expense, 8),
                category(1, "Salaire", Kind::Income, 13),
            ])
        );
    }

    #[test]
    fn test_imp020_category_report_with_a_line_it_cannot_read_is_refused() {
        let no_kind =
            CATEGORY_REPORT.replace("Énergie           Dépense", "Énergie           ???????");
        assert_eq!(read_category_report(&no_kind), None);
        let no_heading = "             Liste des rubriques\r\n  DÉPENSES   Dépense\r\n";
        assert_eq!(read_category_report(no_heading), None);
        let skips_a_level = "  Libellé   Catégorie\r\n  DÉPENSES   Dépense\r\n            Loyer   Dépense\r\n       Maison   Dépense\r\n                 Charges   Dépense\r\n";
        assert_eq!(read_category_report(skips_a_level), None);
    }

    #[test]
    fn test_imp020_account_group_report_with_no_column_headings_is_refused() {
        let text = "  Dossier : X\r\n      Détail des soldes par classeur\r\n  En Euros\r\n";
        assert!(is_account_group_report(text));
        assert_eq!(read_account_group_report(text), None);
    }

    #[test]
    fn test_imp020_payee_export_is_known_by_its_columns() {
        assert!(is_payee_export(
            "Code;Lib;Abrev;Rub;Rmq\r\n1;Boulangerie;;12;\r\n"
        ));
        assert!(!is_payee_export("Nom;Adresse\r\n"));
        assert!(!is_payee_export(""));
    }

    #[test]
    fn test_imp190_export_keeps_the_transactions_with_a_payee_and_one_category() {
        let operation = |payee: &str, categories: &[&str]| {
            let lines: String = categories
                .iter()
                .map(|c| format!("<LIGNEVENTILATION><RUBRIQUE>{c}</RUBRIQUE></LIGNEVENTILATION>"))
                .collect();
            format!(
                "<OPERATIONS><COMPTE><LIBELLE>Courant</LIBELLE></COMPTE><TIERS>{payee}</TIERS>\
                 <VENTILATION>{lines}</VENTILATION></OPERATIONS>"
            )
        };
        let text = format!(
            "<EXTRAIT>{}{}{}{}</EXTRAIT>",
            operation("Durand & Fils", &["Loyer"]),
            operation("Boulangerie", &["Courses", "Loisirs"]),
            operation("", &["Courses"]),
            operation("Boulangerie", &[]),
        );
        let export = read_account_export("x", &text).unwrap();
        assert_eq!(
            export.filed,
            [FiledTransaction {
                payee: "Durand & Fils".to_owned(),
                category: "Loyer".to_owned(),
            }]
        );
    }

    #[test]
    fn test_imp170_payee_export_gives_name_note_and_code_in_its_order() {
        let text = "\"Code\";\"Lib\";\"Rub\";\"Rmq\"\r\n\"1\";\"Durand; Fils\";\"12\";\"Livre le \"\"mardi\"\"\r\nà midi\"\r\n\"2\";\"Boulangerie\";\"\";\"\"\r\n";
        assert!(is_payee_export(text));
        assert_eq!(
            read_payee_export(text),
            Some(vec![
                ExportPayee {
                    name: "Durand; Fils".to_owned(),
                    note: Some("Livre le \"mardi\"\r\nà midi".to_owned()),
                    code: Some("12".to_owned()),
                    line: 2,
                },
                // IMP-135: the line where its row starts, after a note of two lines.
                ExportPayee {
                    name: "Boulangerie".to_owned(),
                    note: None,
                    code: None,
                    line: 4,
                },
            ])
        );
    }

    #[test]
    fn test_imp170_payee_export_without_notes_and_a_last_row_without_its_line_break() {
        assert_eq!(
            read_payee_export("Code;Lib;Rub\r\n1;Boulangerie;\"\""),
            Some(vec![ExportPayee {
                name: "Boulangerie".to_owned(),
                note: None,
                code: None,
                line: 2,
            }])
        );
        assert_eq!(csv_rows("\"\""), Some(vec![(1, vec![String::new()])]));
        // IMP-135: a blank row still counts as a line.
        assert_eq!(
            read_payee_export("Code;Lib;Rub\r\n\r\n1;Boulangerie;\r\n").map(|p| p[0].line),
            Some(3)
        );
    }

    #[test]
    fn test_imp020_payee_export_with_a_row_it_cannot_read_is_refused() {
        assert_eq!(read_payee_export("Code;Lib;Rub;Rmq\r\n1;A;2\r\n"), None);
        assert_eq!(read_payee_export("Code;Lib;Rub;Rmq\r\n1;\"A;2;\r\n"), None);
    }

    #[test]
    fn test_decode_reads_windows_1252() {
        assert_eq!(decode(&[0x80, b' ', 0xe9]), "€ é");
    }
}
