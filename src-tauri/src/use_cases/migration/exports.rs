//! Reading the former software's exports (`accounts-contract.md` § The former software's
//! exports): an account export (XML, one per account), the account group report and the
//! category report (fixed-width text), and the payee export (CSV). All are in Windows-1252,
//! whatever their declaration says, and the XML leaves `&` unescaped.

use jiff::civil::Date;
use quick_xml::Reader;
use quick_xml::events::Event;

use crate::context::categories::domain::Kind;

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

/// A value and the direction read beside it, until both are known.
#[derive(Default)]
struct Money {
    value: Option<String>,
    out: bool,
}

impl Money {
    /// IMP-230: the euro value as given, in hundred-thousandths of a euro, with its own sign,
    /// turned when the money went out.
    fn amount(&self) -> Option<i64> {
        let units = units_of(self.value.as_deref()?)?;
        if self.out {
            units.checked_neg()
        } else {
            Some(units)
        }
    }
}

/// Whether a difference between amounts, in hundred-thousandths of a euro, is under a cent:
/// the last transaction line takes it (IMP-295).
pub(crate) fn under_a_cent(difference: i128) -> bool {
    difference.abs() < 1_000
}

/// Whether two amounts the export gives are less than a cent apart (IMP-295).
fn within_a_cent(a: Option<i64>, b: Option<i64>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => under_a_cent(i128::from(a) - i128::from(b)),
        _ => false,
    }
}

/// The largest size of an amount Budgeo holds, in hundred-thousandths of a euro: past it, an
/// account export is refused (IMP-300).
const AMOUNT_MAX: i64 = (1 << 53) - 1;

/// A decimal number of euros, its decimals after a comma or a point, as hundred-thousandths of
/// a euro; none when it is no number, has more than five decimals, or is past what Budgeo
/// holds.
fn units_of(text: &str) -> Option<i64> {
    let text = text.trim();
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (whole, decimals) = digits.split_once([',', '.']).unwrap_or((digits, ""));
    let all_digits = |part: &str| part.chars().all(|c| c.is_ascii_digit());
    if whole.is_empty() || !all_digits(whole) || !all_digits(decimals) || decimals.len() > 5 {
        return None;
    }
    let whole: i64 = whole.parse().ok()?;
    let padded = format!("{decimals:0<5}");
    let decimals: i64 = padded.parse().ok()?;
    let units = whole.checked_mul(100_000)?.checked_add(decimals)?;
    if units > AMOUNT_MAX {
        return None;
    }
    // A value given with its sign keeps it; the direction beside it applies on top
    // (`Money::amount`).
    Some(if negative { -units } else { units })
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
#[path = "exports_tests.rs"]
mod tests;
