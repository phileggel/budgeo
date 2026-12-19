//! Reading the account group report and the category report, both fixed-width text.

use std::collections::HashSet;

use crate::context::categories::domain::{DEEPEST, Kind, NAME_MAX, name_key_of};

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

/// A line of the category report's tree that has a name, a kind's or a category's.
#[derive(Clone)]
struct Named {
    /// How far the name is indented, which gives the line its level.
    indent: usize,
    name: String,
    kind: Kind,
}

/// The category report's categories, in its order; none when a line cannot be read (IMP-020).
/// Each page's lines below its column headings (the line that starts with `Libellé`) are the
/// tree, a deeper indentation one level down; the least indented lines are the two kinds
/// (`DÉPENSES`, `REVENUS`), not categories. A category with no name takes its name, its level and
/// its kind from the nearest line above that has one (IMP-155, IMP-157).
pub(crate) fn read_category_report(text: &str) -> Option<Vec<ReportCategory>> {
    let lines = tree_lines(text)?;
    let named = || lines.iter().flatten();
    let mut indents: Vec<usize> = named().map(|line| line.indent).collect();
    indents.sort_unstable();
    indents.dedup();
    let mut taken: HashSet<String> = named().map(|line| name_key_of(&line.name)).collect();
    let mut categories = Vec::new();
    // The level of the line above, and the nearest line above that has a name, with its level.
    let mut above: Option<u32> = None;
    let mut named_above: Option<(u32, Named)> = None;
    for line in lines {
        let (level, name, kind) = match line {
            Some(line) => {
                let level = u32::try_from(indents.iter().position(|i| *i == line.indent)?).ok()?;
                // A kind first, and never more than one level down from the line above.
                if level != 0 && above.is_none_or(|above| level > above + 1) {
                    return None;
                }
                named_above = Some((level, line.clone()));
                (level, line.name, line.kind)
            }
            None => {
                let (level, line) = named_above.as_ref()?;
                let beside = *level == DEEPEST;
                let level = if beside { *level } else { level + 1 };
                (level, generated_name(&line.name, &mut taken), line.kind)
            }
        };
        above = Some(level);
        if level > 0 {
            categories.push(ReportCategory { level, name, kind });
        }
    }
    Some(categories)
}

/// The lines of the category report's tree, across its pages, none for a category with no name.
/// A line starts with its name, up to its first run of two blanks, and ends with its kind,
/// `Dépense` or `Recette`; one that starts with its kind's word, and holds no other, has no name.
/// None of them when no page has column headings, or when a line has no kind.
fn tree_lines(text: &str) -> Option<Vec<Option<Named>>> {
    let mut tree = Vec::new();
    let mut headed = false;
    for page in text.split('\u{c}') {
        let mut lines = page.lines();
        if !lines.any(|line| line.trim_start().starts_with("Libellé")) {
            continue;
        }
        headed = true;
        for line in lines {
            let content = line.trim();
            if content.is_empty() || is_page_number(content) {
                continue;
            }
            let (name, rest) = content.split_once("  ").unwrap_or((content, ""));
            let name = name.trim();
            let Some(kind) = rest.split_whitespace().find_map(kind_of) else {
                kind_of(name)?;
                tree.push(None);
                continue;
            };
            tree.push(Some(Named {
                indent: line.len() - line.trim_start().len(),
                name: name.to_owned(),
                kind,
            }));
        }
    }
    headed.then_some(tree)
}

fn kind_of(word: &str) -> Option<Kind> {
    match word {
        "Dépense" => Some(Kind::Expense),
        "Recette" => Some(Kind::Income),
        _ => None,
    }
}

/// IMP-155: `above` and the first number that no category of `taken` has, which then holds it.
fn generated_name(above: &str, taken: &mut HashSet<String>) -> String {
    let mut number = 1;
    loop {
        let suffix = format!("_{number:02}");
        let mut name: String = above.chars().take(NAME_MAX - suffix.len()).collect();
        name.push_str(&suffix);
        if taken.insert(name_key_of(&name)) {
            return name;
        }
        number += 1;
    }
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
