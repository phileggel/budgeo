//! The migration of the former software's account groups, accounts, category tree, payees and
//! transactions (`core/migration.md`, IMP), through the accounts, categories, payees and
//! transactions contexts' public surfaces, on one unit of work. The exports' formats:
//! `reading/`.

mod accounts;
pub mod answers;
pub mod api;
mod categories;
mod error;
mod payees;
pub mod preview;
mod reading;
mod result;
mod transactions;
mod transfers;
pub mod wordings;

use std::collections::HashMap;
use std::path::Path;

use jiff::civil::Date;

use crate::context::accounts::domain::{AccountId, Language};
use crate::context::accounts::repository::AccountsRepository;
use crate::context::accounts::service::{AccountsChange, AccountsService};
use crate::context::categories::domain::{CategoryId, CategoryTree};
use crate::context::categories::repository::CategoriesRepository;
use crate::context::categories::service::{CategoriesChange, CategoriesService};
use crate::context::payees::domain::{PayeeId, name_key_of as payee_name_key};
use crate::context::payees::repository::PayeesRepository;
use crate::context::payees::service::{PayeesChange, PayeesService};
use crate::context::transactions::domain::Language as TransactionsLanguage;
use crate::context::transactions::error::TransactionsError;
use crate::context::transactions::repository::TransactionsRepository;
use crate::context::transactions::service::{TransactionsMigration, TransactionsService};
use crate::logging;
use crate::unit_of_work::Storage;
use accounts::{GivenAccounts, PlannedAccounts, plan_accounts};
use answers::{Investment, MigrationAnswers, settle};
use categories::{OtherCategories, plan_categories, plan_line_categories, plan_other_categories};
pub use error::{FolderProblem, MigrationError};
use payees::{default_categories, plan_payees, plan_transaction_payees};
use preview::{Holdings, PreviewAccount, PreviewCategory};
use reading::account_export::{AccountExport, FiledTransaction};
pub use reading::folder;
use reading::folder::{Folder, ReadExports, ReadFolder, read_files};
use reading::payee_export::ExportPayee;
use reading::reports::ReportCategory;
use result::count_of;
pub use result::{
    MigrationLine, MigrationProgress, MigrationRefusal, MigrationRefusalReason, MigrationResult,
};
use transactions::{CategoryIds, bring_transactions};

/// What the migration writes on: the storage and the services of the domains it brings.
pub struct Domains<'a, A, C, P, T> {
    pub storage: &'a Storage,
    pub accounts: &'a AccountsService<A>,
    pub categories: &'a CategoriesService<C>,
    pub payees: &'a PayeesService<P>,
    pub transactions: &'a TransactionsService<T>,
}

/// What the migration would save, under the domains' writing locks: `migrate_former_software`
/// saves it, the preview drops it.
struct Staged<'a, A, C, P, T> {
    accounts: AccountsChange<'a, A>,
    categories: CategoriesChange<'a, C, ()>,
    payees: PayeesChange<'a, P, ()>,
    transactions: TransactionsMigration<'a, T>,
    result: MigrationResult,
    /// Each account created, with its number of transactions.
    brought: Vec<PreviewAccount>,
    /// The account groups and the categories Budgeo would hold.
    account_groups: Vec<String>,
    category_list: Vec<PreviewCategory>,
    /// What Budgeo holds, which the migration erases; none when it is empty.
    holdings: Option<Holdings>,
}

/// What the owner asks to migrate, and how.
#[derive(Clone, Copy)]
pub struct MigrationRequest<'a> {
    pub folder: &'a Path,
    /// What the preview read in the folder; none when none read it (IMP-022).
    pub previewed: Option<&'a ReadFolder>,
    /// The owner's, about the moves of the folder (IMP-330 to IMP-390).
    pub answers: &'a MigrationAnswers,
    /// The owner confirms that a Budgeo that is not empty is emptied first (IMP-014).
    pub erase: bool,
}

/// What the migration brings, once the owner's answers are applied.
struct Bringing {
    folder: Folder,
    investments: Vec<Investment>,
}

/// The migration planned on the account book, the tree, the payees and the transactions, in an
/// empty Budgeo: one that is not is planned as emptied when `erase` says so, and refused
/// otherwise (IMP-012 to IMP-016).
async fn stage<'a, A, C, P, T>(
    domains: &Domains<'a, A, C, P, T>,
    bringing: Bringing,
    language: Language,
    today: Date,
    erase: bool,
    progress: impl FnMut(MigrationProgress),
) -> Result<Staged<'a, A, C, P, T>, MigrationError>
where
    A: AccountsRepository,
    C: CategoriesRepository,
    P: PayeesRepository,
    T: TransactionsRepository,
{
    let mut result = MigrationResult::default();
    let mut planned = PlannedAccounts::default();
    let mut account_groups = Vec::new();
    let mut holdings = None;
    // Read before the other domains' locks, which come before the transactions' (backend
    // rules); read again under the transactions' lock (`stage_migration`).
    let transaction_count = domains
        .transactions
        .transaction_count()
        .await
        .map_err(|error| failed("the transactions cannot be read", &error))?;
    let Folder {
        exports,
        refused,
        refused_names,
        report,
        categories: report_categories,
        payees: export_payees,
        account_export_count: _,
    } = bringing.folder;
    let investments = bringing.investments;
    let accounts = domains
        .accounts
        .stage_plan(|book| {
            let mut publications = Vec::new();
            holdings = Holdings::of(book, transaction_count);
            if holdings.is_some() {
                if !erase {
                    return Ok(publications);
                }
                publications.push((None, book.empty(language)));
            }
            let given = GivenAccounts {
                read: ReadExports {
                    exports,
                    refused,
                    refused_names,
                },
                report,
                investments,
            };
            planned = plan_accounts(book, given, language, today, progress, &mut result)?;
            publications.append(&mut planned.publications);
            let groups = book.lists().account_groups.into_iter();
            account_groups = groups.map(|group| group.name).collect();
            Ok(publications)
        })
        .await
        .map_err(|error| failed("the accounts cannot be planned", &error))?;
    let emptying = holdings.is_some();
    if emptying && !erase {
        return Err(MigrationError::NotEmpty);
    }
    if planned.unknown_group {
        return Err(MigrationError::UnknownAnswer);
    }
    let PlannedAccounts {
        filed,
        placed,
        brought,
        ..
    } = planned;
    let emptied = emptying.then_some(language);
    let (categories, category_ids, category_list) = stage_categories(
        domains,
        emptying,
        report_categories,
        &placed,
        language,
        &mut result,
    )
    .await?;
    let (payees, payee_ids) = stage_payees(
        domains,
        emptying,
        export_payees,
        &filed,
        &placed,
        &category_ids.named,
        &mut result,
    )
    .await?;
    let transactions = stage_transactions(
        domains,
        emptied,
        &placed,
        &category_ids,
        &payee_ids,
        &mut result,
    )
    .await?;
    Ok(Staged {
        accounts,
        categories,
        payees,
        transactions,
        result,
        brought,
        account_groups,
        category_list,
        holdings,
    })
}

/// The category tree planned: the report's categories, those the transaction lines name, then
/// those of the lines that name none (IMP-285); the identity of each, and the tree as the owner
/// reads it.
async fn stage_categories<'a, A, C, P, T>(
    domains: &Domains<'a, A, C, P, T>,
    emptying: bool,
    report: Vec<ReportCategory>,
    placed: &[(AccountId, AccountExport)],
    language: Language,
    result: &mut MigrationResult,
) -> Result<
    (
        CategoriesChange<'a, C, ()>,
        CategoryIds,
        Vec<PreviewCategory>,
    ),
    MigrationError,
>
where
    A: AccountsRepository,
    C: CategoriesRepository,
    P: PayeesRepository,
    T: TransactionsRepository,
{
    let mut planned = None;
    let mut list = Vec::new();
    let change = domains
        .categories
        .stage_plan(|tree| {
            let mut facts = if emptying { tree.empty() } else { Vec::new() };
            facts.extend(plan_categories(tree, report, result)?);
            facts.extend(plan_line_categories(tree, placed, result)?);
            match plan_other_categories(tree, placed, language, result)? {
                OtherCategories::Planned(others, ids) => {
                    facts.extend(others);
                    planned = Some(ids);
                }
                OtherCategories::UnknownAnswer => {}
            }
            list = category_list(tree);
            Ok(facts)
        })
        .await
        .map_err(|error| failed("the categories cannot be planned", &error))?;
    let category_ids = planned.ok_or(MigrationError::UnknownAnswer)?;
    Ok((change, category_ids, list))
}

fn category_list(tree: &CategoryTree) -> Vec<PreviewCategory> {
    let nodes = tree.nodes().into_iter();
    nodes
        .map(|node| PreviewCategory {
            name: node.name,
            kind: node.kind,
            path: node.path,
        })
        .collect()
}

/// The payees planned: the payee export's, then those the transactions name, with the identity
/// of each by the key of its name.
async fn stage_payees<'a, A, C, P, T>(
    domains: &Domains<'a, A, C, P, T>,
    emptying: bool,
    export: Vec<ExportPayee>,
    filed: &[FiledTransaction],
    placed: &[(AccountId, AccountExport)],
    category_ids: &HashMap<String, CategoryId>,
    result: &mut MigrationResult,
) -> Result<(PayeesChange<'a, P, ()>, HashMap<String, PayeeId>), MigrationError>
where
    A: AccountsRepository,
    C: CategoriesRepository,
    P: PayeesRepository,
    T: TransactionsRepository,
{
    let defaults = default_categories(&export, filed, category_ids);
    let mut payee_ids = HashMap::new();
    let change = domains
        .payees
        .stage_plan(|book| {
            let mut facts = if emptying { book.empty() } else { Vec::new() };
            facts.extend(plan_payees(book, export, &defaults, category_ids, result)?);
            facts.extend(plan_transaction_payees(book, placed, result)?);
            payee_ids = book
                .payees()
                .iter()
                .map(|p| (payee_name_key(&p.name), p.id.clone()))
                .collect();
            Ok(facts)
        })
        .await
        .map_err(|error| failed("the payees cannot be planned", &error))?;
    Ok((change, payee_ids))
}

/// The transactions and the transfers planned, after Budgeo is emptied when `emptied` gives the
/// language of the payment methods created anew.
async fn stage_transactions<'a, A, C, P, T>(
    domains: &Domains<'a, A, C, P, T>,
    emptied: Option<Language>,
    placed: &[(AccountId, AccountExport)],
    category_ids: &CategoryIds,
    payee_ids: &HashMap<String, PayeeId>,
    result: &mut MigrationResult,
) -> Result<TransactionsMigration<'a, T>, MigrationError>
where
    A: AccountsRepository,
    C: CategoriesRepository,
    P: PayeesRepository,
    T: TransactionsRepository,
{
    let mut transactions = domains
        .transactions
        .stage_migration(emptied.map(|language| match language {
            Language::Fr => TransactionsLanguage::Fr,
            Language::En => TransactionsLanguage::En,
        }))
        .await
        .map_err(|error| match error {
            TransactionsError::HasTransactions { .. } => MigrationError::NotEmpty,
            error => failed("the transactions cannot be read", &error),
        })?;
    bring_transactions(&mut transactions, placed, category_ids, payee_ids, result)
        .map_err(|error| failed("the transactions cannot be planned", &error))?;
    Ok(transactions)
}

/// Migrates the account groups, the accounts, the category tree, the payees and the
/// transactions of the folder's exports (IMP-010 to IMP-390): planned, then saved together on
/// one unit of work, the emptying of Budgeo included when `erase` confirms it (IMP-014), or not
/// at all (IMP-200).
pub async fn migrate_former_software<A, C, P, T>(
    domains: Domains<'_, A, C, P, T>,
    request: MigrationRequest<'_>,
    language: Language,
    today: Date,
    progress: impl FnMut(MigrationProgress),
) -> Result<MigrationResult, MigrationError>
where
    A: AccountsRepository,
    C: CategoriesRepository,
    P: PayeesRepository,
    T: TransactionsRepository,
{
    let MigrationRequest {
        folder,
        previewed,
        answers,
        erase,
    } = request;
    let files = read_files(folder)?;
    let previewed = previewed
        .filter(|read| read.contents == files.contents)
        .ok_or(MigrationError::FolderChanged)?;
    let settled = settle(previewed.folder.clone(), answers, language, today)?;
    let bringing = Bringing {
        folder: settled.folder,
        investments: settled.investments,
    };
    let staged = stage(&domains, bringing, language, today, erase, progress).await?;
    let mut work = domains
        .storage
        .begin()
        .await
        .map_err(|error| failed("the migration cannot begin", &error))?;
    staged
        .accounts
        .save_in(&mut work)
        .await
        .map_err(|error| failed("the accounts cannot be saved", &error))?;
    staged
        .categories
        .save_in(&mut work)
        .await
        .map_err(|error| failed("the categories cannot be saved", &error))?;
    staged
        .payees
        .save_in(&mut work)
        .await
        .map_err(|error| failed("the payees cannot be saved", &error))?;
    staged
        .transactions
        .save_in(&mut work)
        .await
        .map_err(|error| failed("the transactions cannot be saved", &error))?;
    work.commit()
        .await
        .map_err(|error| failed("the migration cannot be committed", &error))?;
    staged.accounts.publish();
    staged.categories.publish();
    staged.payees.publish();
    staged.transactions.publish();
    Ok(staged.result)
}

/// IMP-200: nothing was migrated. The error's kind only: it holds no name or amount.
fn failed(what: &'static str, error: &dyn logging::Failure) -> MigrationError {
    tracing::error!(target: logging::MIGRATION, error = %logging::failure_kind(error), "{what}");
    MigrationError::StorageFailure
}
