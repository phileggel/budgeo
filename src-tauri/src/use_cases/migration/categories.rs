//! The migration of the category tree: the report's categories, then those the transaction lines
//! name, then those of the lines that have none (IMP-150, IMP-160, IMP-280, IMP-285).

use std::collections::{HashMap, HashSet};

use super::reading::account_export::AccountExport;
use super::reading::account_export::Becomes;
use super::reading::reports::ReportCategory;
use super::transactions::{CategoryIds, export_lines};
use super::{MigrationLine, MigrationRefusal, MigrationRefusalReason, MigrationResult};
use crate::context::accounts::domain::{AccountId, Language};
use crate::context::categories::domain::{
    CategoryId, CategoryTree, Fact as CategoriesFact, Kind, Place, name_key_of as category_name_key,
};
use crate::context::categories::error::{CategoriesError, Refusal as CategoriesRefusal};

/// IMP-150, IMP-160 on the category tree: the report's categories matched by name, or created
/// at their place, in its order; their facts.
pub(super) fn plan_categories(
    tree: &mut CategoryTree,
    report: Vec<ReportCategory>,
    result: &mut MigrationResult,
) -> Result<Vec<CategoriesFact>, CategoriesError> {
    let mut existing: HashMap<String, CategoryId> = tree
        .categories()
        .iter()
        .map(|c| (category_name_key(&c.name), c.id.clone()))
        .collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut facts = Vec::new();
    // The category each level above holds; none when it was refused.
    let mut above: Vec<Option<CategoryId>> = Vec::new();
    for ReportCategory {
        level,
        name,
        kind,
        line,
    } in report
    {
        let at = MigrationLine::CategoryReport { line };
        above.truncate(usize::try_from(level.saturating_sub(1)).unwrap_or(usize::MAX));
        // IMP-160: every category of the report counts as one before the next, refused or not.
        let key = category_name_key(&name);
        let repeated = !seen.insert(key.clone());
        let place = match above.last() {
            None => Place::Top { kind },
            Some(Some(group)) => Place::Under {
                category_id: group.clone(),
            },
            Some(None) => {
                result.refused.push(MigrationRefusal::placed(
                    name,
                    at,
                    MigrationRefusalReason::CategoryGroupRefused,
                ));
                above.push(None);
                continue;
            }
        };
        if repeated {
            result.refused.push(MigrationRefusal::placed(
                name,
                at,
                MigrationRefusalReason::CategoryNameRepeated,
            ));
            above.push(None);
            continue;
        }
        if let Some(id) = existing.get(&key) {
            above.push(Some(id.clone()));
            continue;
        }
        let refused = |reason| MigrationRefusal::placed(name.clone(), at, reason);
        match tree.create(&name, &place) {
            Ok((id, created)) => {
                facts.extend(created);
                result.categories_created += 1;
                existing.insert(key, id.clone());
                above.push(Some(id));
            }
            Err(CategoriesError::TooDeep) => {
                result
                    .refused
                    .push(refused(MigrationRefusalReason::TooDeep));
                above.push(None);
            }
            Err(CategoriesError::Refused { refusals })
                if refusals.contains(&CategoriesRefusal::NameTooLong) =>
            {
                result
                    .refused
                    .push(refused(MigrationRefusalReason::NameTooLong));
                above.push(None);
            }
            Err(CategoriesError::Refused { refusals })
                if refusals.contains(&CategoriesRefusal::NameEmpty) =>
            {
                result
                    .refused
                    .push(refused(MigrationRefusalReason::NameEmpty));
                above.push(None);
            }
            Err(error) => return Err(error),
        }
    }
    Ok(facts)
}

/// IMP-280 on the category tree, after the report's categories: a category that a transaction
/// line names and that does not exist is created at the top of the kind its first naming
/// line's amount gives; a name CAT-010 refuses creates none.
pub(super) fn plan_line_categories(
    tree: &mut CategoryTree,
    bringing: &[(AccountId, AccountExport)],
    result: &mut MigrationResult,
) -> Result<Vec<CategoriesFact>, CategoriesError> {
    let mut seen: HashSet<String> = tree
        .categories()
        .iter()
        .map(|c| category_name_key(&c.name))
        .collect();
    let mut facts = Vec::new();
    let lines = bringing
        .iter()
        .flat_map(|(_, export)| &export.transactions)
        .flat_map(export_lines);
    for line in lines {
        let Some(name) = line.category else {
            continue;
        };
        if !seen.insert(category_name_key(name)) {
            continue;
        }
        let kind = if line.amount > 0 {
            Kind::Income
        } else {
            Kind::Expense
        };
        match tree.create(name, &Place::Top { kind }) {
            Ok((_, created)) => {
                facts.extend(created);
                result.categories_created += 1;
            }
            Err(CategoriesError::Refused { .. }) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(facts)
}

/// IMP-285: the names of the two default categories, set as ACC-030 sets names: the expenses',
/// then the income's.
pub(super) fn other_names(language: Language) -> (&'static str, &'static str) {
    match language {
        Language::Fr => ("Autres dépenses", "Autres revenus"),
        Language::En => ("Other expenses", "Other income"),
    }
}

/// What the plan of the default categories gives: their facts and every category's identity,
/// or that the owner gave a category Budgeo will not hold (IMP-370).
pub(super) enum OtherCategories {
    Planned(Vec<CategoriesFact>, CategoryIds),
    UnknownAnswer,
}

/// IMP-285 on the category tree, after every other category: each default category that a line
/// needs, found by its name or created at the top of its kind.
pub(super) fn plan_other_categories(
    tree: &mut CategoryTree,
    bringing: &[(AccountId, AccountExport)],
    language: Language,
    result: &mut MigrationResult,
) -> Result<OtherCategories, CategoriesError> {
    let mut ids = CategoryIds {
        named: tree
            .categories()
            .iter()
            .map(|c| (category_name_key(&c.name), c.id.clone()))
            .collect(),
        ..CategoryIds::default()
    };
    let (mut expenses, mut income) = (false, false);
    for transaction in bringing.iter().flat_map(|(_, export)| &export.transactions) {
        let Becomes::Plain { category: given } = &transaction.becomes else {
            continue;
        };
        if let Some(name) = given
            && !ids.named.contains_key(&category_name_key(name))
        {
            return Ok(OtherCategories::UnknownAnswer);
        }
        for line in export_lines(transaction) {
            let named = line
                .category
                .or(given.as_deref())
                .is_some_and(|name| ids.named.contains_key(&category_name_key(name)));
            if !named {
                let needed = if line.amount > 0 {
                    &mut income
                } else {
                    &mut expenses
                };
                *needed = true;
            }
        }
    }
    let mut facts = Vec::new();
    let mut other = |needed: bool, name: &str, kind: Kind| {
        if !needed {
            return Ok(None);
        }
        if let Some(id) = ids.named.get(&category_name_key(name)) {
            return Ok(Some(id.clone()));
        }
        let (id, created) = tree.create(name, &Place::Top { kind })?;
        facts.extend(created);
        result.categories_created += 1;
        Ok::<_, CategoriesError>(Some(id))
    };
    let (expenses_name, income_name) = other_names(language);
    let other_expenses = other(expenses, expenses_name, Kind::Expense)?;
    let other_income = other(income, income_name, Kind::Income)?;
    ids.other_expenses = other_expenses;
    ids.other_income = other_income;
    Ok(OtherCategories::Planned(facts, ids))
}
