//! The migration of the former software's account groups, accounts, category tree, payees and
//! transactions (`core/migration.md`, IMP), through the accounts, categories, payees and
//! transactions contexts' public surfaces, on one unit of work. The exports' formats:
//! `reading/`.

mod accounts;
pub mod api;
mod categories;
mod error;
mod payees;
pub mod preview;
mod reading;
mod result;
mod transactions;
mod transfers;

use std::collections::HashMap;
use std::path::Path;

use jiff::civil::Date;

use crate::context::accounts::domain::{AccountId, Language};
use crate::context::accounts::repository::AccountsRepository;
use crate::context::accounts::service::{AccountsChange, AccountsService};
use crate::context::categories::domain::{CategoryId, name_key_of as category_name_key};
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
use accounts::plan_accounts;
use categories::{plan_categories, plan_line_categories};
pub use error::{FolderProblem, MigrationError};
use payees::{default_categories, plan_payees, plan_transaction_payees};
use preview::{Holdings, PreviewAccount};
use reading::account_export::{AccountExport, FiledTransaction};
pub use reading::folder;
use reading::folder::{Folder, FolderContents, ReadExports, read_files, read_folder};
use reading::payee_export::ExportPayee;
use reading::reports::ReportCategory;
pub use result::{
    MigrationLine, MigrationProgress, MigrationRefusal, MigrationRefusalReason, MigrationResult,
};
use transactions::{Unlinked, bring_transactions, link_transfers};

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
    unlinked: Unlinked,
    /// What Budgeo holds, which the migration erases; none when it is empty.
    holdings: Option<Holdings>,
}

/// The migration planned on the account book, the tree, the payees and the transactions, in an
/// empty Budgeo: one that is not is planned as emptied when `erase` says so, and refused
/// otherwise (IMP-012 to IMP-016).
async fn stage<'a, A, C, P, T>(
    domains: &Domains<'a, A, C, P, T>,
    folder: Folder,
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
    let mut filed = Vec::new();
    let mut placed = Vec::new();
    let mut brought = Vec::new();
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
    } = folder;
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
            let exports = ReadExports {
                exports,
                refused,
                refused_names,
            };
            let planned = plan_accounts(
                book,
                exports,
                report,
                language,
                today,
                progress,
                &mut result,
            )?;
            filed = planned.filed;
            placed = planned.placed;
            brought = planned.brought;
            publications.extend(planned.publications);
            Ok(publications)
        })
        .await
        .map_err(|error| failed("the accounts cannot be planned", &error))?;
    let emptying = holdings.is_some();
    if emptying && !erase {
        return Err(MigrationError::NotEmpty);
    }
    let (categories, category_ids) =
        stage_categories(domains, emptying, report_categories, &placed, &mut result).await?;
    let (payees, payee_ids) = stage_payees(
        domains,
        emptying,
        export_payees,
        &filed,
        &placed,
        &category_ids,
        &mut result,
    )
    .await?;
    let (transactions, unlinked) = stage_transactions(
        domains,
        emptying.then_some(language),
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
        unlinked,
        holdings,
    })
}

/// The category tree planned: the report's categories, then those the transaction lines name,
/// with the identity of each by the key of its name.
async fn stage_categories<'a, A, C, P, T>(
    domains: &Domains<'a, A, C, P, T>,
    emptying: bool,
    report: Vec<ReportCategory>,
    placed: &[(AccountId, AccountExport)],
    result: &mut MigrationResult,
) -> Result<(CategoriesChange<'a, C, ()>, HashMap<String, CategoryId>), MigrationError>
where
    A: AccountsRepository,
    C: CategoriesRepository,
    P: PayeesRepository,
    T: TransactionsRepository,
{
    let mut category_ids = HashMap::new();
    let change = domains
        .categories
        .stage_plan(|tree| {
            let mut facts = if emptying { tree.empty() } else { Vec::new() };
            facts.extend(plan_categories(tree, report, result)?);
            facts.extend(plan_line_categories(tree, placed, result)?);
            category_ids = tree
                .categories()
                .iter()
                .map(|c| (category_name_key(&c.name), c.id.clone()))
                .collect();
            Ok(facts)
        })
        .await
        .map_err(|error| failed("the categories cannot be planned", &error))?;
    Ok((change, category_ids))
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
/// language of the payment methods created anew; the moves left in no transfer.
async fn stage_transactions<'a, A, C, P, T>(
    domains: &Domains<'a, A, C, P, T>,
    emptied: Option<Language>,
    placed: &[(AccountId, AccountExport)],
    category_ids: &HashMap<String, CategoryId>,
    payee_ids: &HashMap<String, PayeeId>,
    result: &mut MigrationResult,
) -> Result<(TransactionsMigration<'a, T>, Unlinked), MigrationError>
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
    let moves = bring_transactions(&mut transactions, placed, category_ids, payee_ids, result)
        .map_err(|error| failed("the transactions cannot be planned", &error))?;
    let unlinked = link_transfers(&mut transactions, &moves, result)
        .map_err(|error| failed("the transfers cannot be planned", &error))?;
    Ok((transactions, unlinked))
}

/// Migrates the account groups, the accounts, the category tree, the payees and the
/// transactions of the folder's exports (IMP-010 to IMP-320): planned, then saved together on
/// one unit of work, the emptying of Budgeo included when `erase` confirms it (IMP-014), or not
/// at all (IMP-200). `previewed` is what the preview read in the folder (IMP-022).
pub async fn migrate_former_software<A, C, P, T>(
    domains: Domains<'_, A, C, P, T>,
    folder: &Path,
    previewed: Option<&FolderContents>,
    language: Language,
    today: Date,
    erase: bool,
    progress: impl FnMut(MigrationProgress),
) -> Result<MigrationResult, MigrationError>
where
    A: AccountsRepository,
    C: CategoriesRepository,
    P: PayeesRepository,
    T: TransactionsRepository,
{
    let files = read_files(folder)?;
    if previewed != Some(&files.contents) {
        return Err(MigrationError::FolderChanged);
    }
    let folder = read_folder(files, language, today, |_| {})?;
    let staged = stage(&domains, folder, language, today, erase, progress).await?;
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
