//! The migration of the payees: the payee export's, then those the transactions name (IMP-170 to
//! IMP-190, IMP-240).

use std::collections::{HashMap, HashSet};

use super::reading::account_export::{AccountExport, FiledTransaction};
use super::reading::payee_export::ExportPayee;
use super::{MigrationLine, MigrationRefusal, MigrationRefusalReason, MigrationResult};
use crate::context::accounts::domain::AccountId;
use crate::context::categories::domain::{CategoryId, name_key_of as category_name_key};
use crate::context::payees::domain::{
    DefaultCategoryId, Fact as PayeesFact, PayeeBook, PayeeValues, name_key_of as payee_name_key,
};
use crate::context::payees::error::{PayeesError, Refusal as PayeesRefusal};

/// IMP-190: the category each category code designates: the name its payees' transactions
/// are filed under most, when a category has it after the migration; none for a tie.
pub(super) fn default_categories(
    payees: &[ExportPayee],
    filed: &[FiledTransaction],
    category_ids: &HashMap<String, CategoryId>,
) -> HashMap<String, CategoryId> {
    let mut codes_of: HashMap<String, Vec<&str>> = HashMap::new();
    for payee in payees {
        if let Some(code) = &payee.code {
            codes_of
                .entry(payee_name_key(&payee.name))
                .or_default()
                .push(code);
        }
    }
    let mut counts: HashMap<&str, HashMap<String, u32>> = HashMap::new();
    for transaction in filed {
        for code in codes_of
            .get(&payee_name_key(&transaction.payee))
            .into_iter()
            .flatten()
        {
            *counts
                .entry(code)
                .or_default()
                .entry(category_name_key(&transaction.category))
                .or_default() += 1;
        }
    }
    counts
        .into_iter()
        .filter_map(|(code, names)| {
            let most = names.values().max()?;
            let mut first = names.iter().filter(|(_, count)| *count == most);
            let (name, _) = first.next()?;
            if first.next().is_some() {
                return None;
            }
            Some((code.to_owned(), category_ids.get(name)?.clone()))
        })
        .collect()
}

/// IMP-170, IMP-180 on the payees: the export's payees matched by name, or created with their
/// note and their default category, in its order; their facts.
pub(super) fn plan_payees(
    book: &mut PayeeBook,
    payees: Vec<ExportPayee>,
    defaults: &HashMap<String, CategoryId>,
    category_ids: &HashMap<String, CategoryId>,
    result: &mut MigrationResult,
) -> Result<Vec<PayeesFact>, PayeesError> {
    let existing: HashSet<String> = book
        .payees()
        .iter()
        .map(|p| payee_name_key(&p.name))
        .collect();
    let categories: HashSet<DefaultCategoryId> = category_ids
        .values()
        .map(|id| DefaultCategoryId(id.0.clone()))
        .collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut facts = Vec::new();
    for ExportPayee {
        name,
        note,
        code,
        line,
    } in payees
    {
        let at = MigrationLine::PayeeExport { line };
        let key = payee_name_key(&name);
        if !seen.insert(key.clone()) {
            result.refused.push(MigrationRefusal::placed(
                name,
                at,
                MigrationRefusalReason::PayeeNameRepeated,
            ));
            continue;
        }
        if existing.contains(&key) {
            continue;
        }
        let default_category_id = code
            .and_then(|code| defaults.get(&code))
            .map(|id| DefaultCategoryId(id.0.clone()));
        let values = PayeeValues {
            name: name.clone(),
            default_category_id,
            note,
        };
        match book.create(values, &categories) {
            Ok((_, created)) => {
                facts.extend(created);
                result.payees_created += 1;
            }
            Err(PayeesError::Refused { refusals }) => {
                let reason = if refusals.contains(&PayeesRefusal::NameTooLong) {
                    MigrationRefusalReason::NameTooLong
                } else if refusals.contains(&PayeesRefusal::NameEmpty) {
                    MigrationRefusalReason::NameEmpty
                } else if refusals.contains(&PayeesRefusal::NoteTooLong) {
                    MigrationRefusalReason::NoteTooLong
                } else {
                    return Err(PayeesError::Refused { refusals });
                };
                result
                    .refused
                    .push(MigrationRefusal::placed(name, at, reason));
            }
            Err(error) => return Err(error),
        }
    }
    Ok(facts)
}

/// IMP-240 on the payees, after the payee export's: a payee that a transaction names and that
/// does not exist is created with that name alone.
pub(super) fn plan_transaction_payees(
    book: &mut PayeeBook,
    bringing: &[(AccountId, AccountExport)],
    result: &mut MigrationResult,
) -> Result<Vec<PayeesFact>, PayeesError> {
    let mut existing: HashSet<String> = book
        .payees()
        .iter()
        .map(|p| payee_name_key(&p.name))
        .collect();
    let mut facts = Vec::new();
    let names = bringing
        .iter()
        .flat_map(|(_, export)| &export.transactions)
        .filter_map(|transaction| transaction.payee.as_deref());
    for name in names {
        if !existing.insert(payee_name_key(name)) {
            continue;
        }
        let values = PayeeValues {
            name: name.to_owned(),
            default_category_id: None,
            note: None,
        };
        let (_, created) = book.create(values, &HashSet::new())?;
        facts.extend(created);
        result.payees_created += 1;
    }
    Ok(facts)
}
