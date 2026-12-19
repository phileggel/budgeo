//! Reading the account group report and the category report, both fixed-width text.

use crate::context::categories::domain::Kind;

/// One account group of the account group report, with the open accounts it lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReportGroup {
    pub name: String,
    pub accounts: Vec<String>,
}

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
#[path = "reports_tests.rs"]
mod tests;
