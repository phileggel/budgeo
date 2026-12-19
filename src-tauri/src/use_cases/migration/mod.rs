//! The migration of the former software's account groups, accounts, category tree, payees and
//! transactions (`core/migration.md`, IMP), through the accounts, categories, payees and
//! transactions contexts' public surfaces, on one unit of work. The exports' formats:
//! `reading/`.

mod accounts;
pub mod api;
mod error;
pub mod preview;
mod reading;
mod transfers;

use std::collections::{HashMap, HashSet};
use std::path::Path;

use jiff::civil::Date;
use serde::Serialize;
use specta::Type;

use crate::context::accounts::domain::{AccountId, Amount as AccountsAmount, Language};
use crate::context::accounts::repository::AccountsRepository;
use crate::context::accounts::service::{AccountsChange, AccountsService};
use crate::context::categories::domain::{
    CategoryId, CategoryTree, Fact as CategoriesFact, Kind, Place, name_key_of as category_name_key,
};
use crate::context::categories::error::{CategoriesError, Refusal as CategoriesRefusal};
use crate::context::categories::repository::CategoriesRepository;
use crate::context::categories::service::{CategoriesChange, CategoriesService};
use crate::context::payees::domain::{
    DefaultCategoryId, Fact as PayeesFact, PayeeBook, PayeeId, PayeeValues,
    name_key_of as payee_name_key, name_too_long as payee_name_too_long,
};
use crate::context::payees::error::{PayeesError, Refusal as PayeesRefusal};
use crate::context::payees::repository::PayeesRepository;
use crate::context::payees::service::{PayeesChange, PayeesService};
use crate::context::transactions::domain::{
    AccountId as TransactionsAccountId, Amount, CategoryId as TransactionsCategoryId,
    Language as TransactionsLanguage, NewTransaction, PayeeId as TransactionsPayeeId,
    TransactionId, TransactionLine, TransactionStatus,
    name_too_long as payment_method_name_too_long,
};
use crate::context::transactions::error::TransactionsError;
use crate::context::transactions::repository::TransactionsRepository;
use crate::context::transactions::service::{TransactionsMigration, TransactionsService};
use crate::logging;
use crate::unit_of_work::Storage;
use accounts::plan_accounts;
pub use error::{FolderProblem, MigrationError};
use preview::{Holdings, PreviewAccount, PreviewChoice, PreviewMove};
use reading::account_export::{AccountExport, ExportTransaction, FiledTransaction};
use reading::amounts::under_a_cent;
pub use reading::folder;
use reading::folder::{Folder, FolderContents, ReadExports, read_files, read_folder};
use reading::payee_export::ExportPayee;
use reading::reports::ReportCategory;

/// Why an account export, an account, an account group, a category or a payee was refused
/// (IMP-030, IMP-060, IMP-090, IMP-160, IMP-180, IMP-300).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum MigrationRefusalReason {
    Unreadable {
        line: u32,
    },
    /// The file could not be read at all.
    FileUnreadable,
    NotAnAccountExport,
    NameRepeated,
    /// An account export one of whose transactions cannot be brought: the line where the first
    /// such transaction starts (IMP-300).
    InvalidTransaction {
        line: u32,
    },
    NameEmpty,
    NameTooLong,
    /// An account of a refused account group (IMP-090).
    AccountGroupRefused,
    /// A category of the report whose name an earlier one has (IMP-160).
    CategoryNameRepeated,
    /// A category below level 4 (IMP-160).
    TooDeep,
    /// A category under a refused one (IMP-160).
    CategoryGroupRefused,
    /// A payee of the export whose name an earlier one has (IMP-180).
    PayeeNameRepeated,
    /// A payee's note past 2,000 characters (IMP-180).
    NoteTooLong,
}

/// One thing the migration refused: an account export by its own name (IMP-040), or an account, an
/// account group, a category or a payee by its name, as read; a category or a payee whose name
/// is empty also by its line (IMP-135).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct MigrationRefusal {
    pub what: String,
    pub at: Option<MigrationLine>,
    pub reason: MigrationRefusalReason,
}

/// Where a refused category or payee is: its line in its file, from 1 (IMP-135).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "file", rename_all = "snake_case")]
pub enum MigrationLine {
    CategoryReport { line: u32 },
    PayeeExport { line: u32 },
}

impl MigrationRefusal {
    /// An account export, an account or an account group refused: named by its name alone.
    fn named(what: String, reason: MigrationRefusalReason) -> Self {
        Self {
            what,
            at: None,
            reason,
        }
    }

    /// A category or a payee refused: by its line too when its name is empty (IMP-135).
    fn placed(what: String, line: MigrationLine, reason: MigrationRefusalReason) -> Self {
        let at = what.trim().is_empty().then_some(line);
        Self { what, at, reason }
    }
}

/// The migration result (IMP-130).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Type)]
pub struct MigrationResult {
    /// The accounts created, open or closed.
    pub accounts_created: u32,
    /// Those of them in To sort, closed (IMP-080).
    pub accounts_to_sort: u32,
    /// The account groups that hold an account created.
    pub account_groups: u32,
    pub categories_created: u32,
    pub payees_created: u32,
    pub transactions_created: u32,
    /// IMP-310, IMP-320.
    pub transfers_created: u32,
    /// The transactions marked as a move between two accounts that are in no transfer.
    pub moves_left_plain: u32,
    pub refused: Vec<MigrationRefusal>,
}

/// How far the preview or the migration has gone: account exports gone through, of how many
/// (IMP-140).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
pub struct MigrationProgress {
    pub done: u32,
    pub count: u32,
}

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
    let mut category_ids = HashMap::new();
    let categories = domains
        .categories
        .stage_plan(|tree| {
            let mut facts = if emptying { tree.empty() } else { Vec::new() };
            facts.extend(plan_categories(tree, report_categories, &mut result)?);
            facts.extend(plan_line_categories(tree, &placed, &mut result)?);
            category_ids = tree
                .categories()
                .iter()
                .map(|c| (category_name_key(&c.name), c.id.clone()))
                .collect();
            Ok(facts)
        })
        .await
        .map_err(|error| failed("the categories cannot be planned", &error))?;
    let defaults = default_categories(&export_payees, &filed, &category_ids);
    let mut payee_ids = HashMap::new();
    let payees = domains
        .payees
        .stage_plan(|book| {
            let mut facts = if emptying { book.empty() } else { Vec::new() };
            facts.extend(plan_payees(
                book,
                export_payees,
                &defaults,
                &category_ids,
                &mut result,
            )?);
            facts.extend(plan_transaction_payees(book, &placed, &mut result)?);
            payee_ids = book
                .payees()
                .iter()
                .map(|p| (payee_name_key(&p.name), p.id.clone()))
                .collect();
            Ok(facts)
        })
        .await
        .map_err(|error| failed("the payees cannot be planned", &error))?;
    let mut transactions = domains
        .transactions
        .stage_migration(emptying.then_some(match language {
            Language::Fr => TransactionsLanguage::Fr,
            Language::En => TransactionsLanguage::En,
        }))
        .await
        .map_err(|error| match error {
            TransactionsError::HasTransactions { .. } => MigrationError::NotEmpty,
            error => failed("the transactions cannot be read", &error),
        })?;
    let moves = bring_transactions(
        &mut transactions,
        &placed,
        &category_ids,
        &payee_ids,
        &mut result,
    )
    .map_err(|error| failed("the transactions cannot be planned", &error))?;
    let unlinked = link_transfers(&mut transactions, &moves, &mut result)
        .map_err(|error| failed("the transfers cannot be planned", &error))?;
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

/// IMP-300: the line of the first transaction of an account export that cannot be brought:
/// one with no transaction date, with an amount or a part's amount the migration cannot keep, one
/// TRX-140 refuses, or one whose payee's or payment method's name PAY-010 or TRX-090 refuses
/// for its length.
fn invalid_transaction(export: &AccountExport) -> Option<u32> {
    let refused = |t: &ExportTransaction| {
        let (Some(transaction_date), Some(amount)) = (t.date, t.amount) else {
            return true;
        };
        if t.parts.iter().any(|part| part.amount.is_none()) {
            return true;
        }
        // The identities are not known yet: TRX-140 checks the values alone.
        let given = NewTransaction {
            account_id: TransactionsAccountId(String::new()),
            transaction_date,
            value_date: t.value_date,
            payee_id: None,
            payment_method_id: None,
            amount: Amount(amount),
            transaction_status: TransactionStatus::Entered,
            cheque_number: t.cheque_number.clone(),
            note: t.note.clone(),
            lines: export_lines(t)
                .into_iter()
                .map(|line| TransactionLine {
                    category_id: None,
                    amount: Amount(line.amount),
                    note: line.note.map(str::to_owned),
                })
                .collect(),
        };
        given.check().is_err()
            || t.payee.as_deref().is_some_and(payee_name_too_long)
            || t.payment_method
                .as_deref()
                .is_some_and(payment_method_name_too_long)
    };
    export
        .transactions
        .iter()
        .find(|t| refused(t))
        .map(|t| t.line)
}

/// A transaction line as the migration brings it (IMP-290).
struct LineOf<'a> {
    category: Option<&'a str>,
    amount: i64,
    note: Option<&'a str>,
}

/// IMP-290, IMP-295: the transaction lines of a transaction of an account export: one for each
/// part, in their order, or one of its amount, with no category and no note, for a transaction
/// with no part. When the parts do not add up to the amount, the last one takes a difference
/// under a cent, and a line with no category and no note is added for a larger one.
fn export_lines(transaction: &ExportTransaction) -> Vec<LineOf<'_>> {
    let amount = transaction.amount.unwrap_or_default();
    let mut lines: Vec<LineOf<'_>> = transaction
        .parts
        .iter()
        .map(|part| LineOf {
            category: part.category.as_deref(),
            amount: part.amount.unwrap_or_default(),
            note: part.note.as_deref(),
        })
        .collect();
    let given: i128 = lines.iter().map(|line| i128::from(line.amount)).sum();
    let difference = i128::from(amount) - given;
    // Defensive: the amounts are capped at 2^53 (`units_of`), so only a thousand parts or more
    // could pass `i64`; their lines are then left as they are, and TRX-230 refuses them.
    let Ok(difference) = i64::try_from(difference) else {
        return lines;
    };
    match lines.last_mut() {
        None => lines.push(LineOf {
            category: None,
            amount,
            note: None,
        }),
        Some(_) if difference == 0 => {}
        Some(last) if under_a_cent(i128::from(difference)) => last.amount += difference,
        Some(_) => lines.push(LineOf {
            category: None,
            amount: difference,
            note: None,
        }),
    }
    lines
}

/// IMP-280 on the category tree, after the report's categories: a category that a transaction
/// line names and that does not exist is created at the top of the kind its first naming
/// line's amount gives; a name CAT-010 refuses creates none.
fn plan_line_categories(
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

/// IMP-240 on the payees, after the payee export's: a payee that a transaction names and that
/// does not exist is created with that name alone.
fn plan_transaction_payees(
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

/// A transaction the migration brought that its account export marks as a move between two
/// accounts (IMP-310).
struct Brought<'a> {
    id: TransactionId,
    account: &'a AccountId,
    account_name: &'a str,
    date: Date,
    amount: i64,
    plain_line: bool,
    payee: Option<&'a str>,
    note: Option<&'a str>,
}

impl Brought<'_> {
    fn shown(&self) -> PreviewMove {
        PreviewMove {
            account_name: self.account_name.to_owned(),
            transaction_date: self.date,
            amount: AccountsAmount(self.amount),
            payee_name: self.payee.map(str::to_owned),
            note: self.note.map(str::to_owned),
        }
    }
}

/// IMP-210 to IMP-260, IMP-290: each transaction of the exports to bring, in their order, with
/// its payee, its payment method and its transaction lines. The moves between two accounts it
/// brought, in that order (IMP-310).
fn bring_transactions<'a, T: TransactionsRepository>(
    migration: &mut TransactionsMigration<'_, T>,
    bringing: &'a [(AccountId, AccountExport)],
    category_ids: &HashMap<String, CategoryId>,
    payee_ids: &HashMap<String, PayeeId>,
    result: &mut MigrationResult,
) -> Result<Vec<Brought<'a>>, TransactionsError> {
    let mut brought = Vec::new();
    for (account, export) in bringing {
        for transaction in &export.transactions {
            // IMP-300 refused the export of a transaction with no date or no amount.
            let (Some(transaction_date), Some(amount)) = (transaction.date, transaction.amount)
            else {
                continue;
            };
            let payment_method_id = match &transaction.payment_method {
                Some(name) => migration.payment_method_named(name)?,
                None => None,
            };
            let payee_id = transaction
                .payee
                .as_deref()
                .and_then(|name| payee_ids.get(&payee_name_key(name)))
                .map(|id| TransactionsPayeeId(id.0.clone()));
            let lines = export_lines(transaction);
            // IMP-310: the category the export gives counts, even one CAT-010 refuses.
            let plain_line = matches!(lines.as_slice(), [line] if line.category.is_none());
            let lines = lines
                .into_iter()
                .map(|line| TransactionLine {
                    category_id: line
                        .category
                        .and_then(|name| category_ids.get(&category_name_key(name)))
                        .map(|id| TransactionsCategoryId(id.0.clone())),
                    amount: Amount(line.amount),
                    note: line.note.map(str::to_owned),
                })
                .collect::<Vec<_>>();
            // IMP-260.
            let transaction_status = if transaction.reconciled {
                TransactionStatus::Reconciled
            } else if transaction.checked {
                TransactionStatus::Cleared
            } else {
                TransactionStatus::Entered
            };
            let id = migration.add(NewTransaction {
                account_id: TransactionsAccountId(account.0.clone()),
                transaction_date,
                value_date: transaction.value_date,
                payee_id,
                payment_method_id,
                amount: Amount(amount),
                transaction_status,
                cheque_number: transaction.cheque_number.clone(),
                note: transaction.note.clone(),
                lines,
            })?;
            if transaction.between_accounts {
                brought.push(Brought {
                    id,
                    account,
                    account_name: &export.name,
                    date: transaction_date,
                    amount,
                    plain_line,
                    payee: transaction.payee.as_deref(),
                    note: transaction.note.as_deref(),
                });
            }
            result.transactions_created += 1;
        }
    }
    Ok(brought)
}

/// The moves between two accounts the migration brings and links into no transfer (IMP-018).
#[derive(Default)]
struct Unlinked {
    /// Those with no candidate (IMP-330).
    one_sided: Vec<PreviewMove>,
    /// Those with a candidate, and their candidates (IMP-390).
    several: Vec<PreviewChoice>,
}

/// IMP-310 to IMP-330: the transfers among the moves the migration brings, linked with
/// TRX-260's and TRX-270's limits; the others with their candidates.
fn link_transfers<T: TransactionsRepository>(
    migration: &mut TransactionsMigration<'_, T>,
    brought: &[Brought<'_>],
    result: &mut MigrationResult,
) -> Result<Unlinked, TransactionsError> {
    let moves: Vec<transfers::Move<'_>> = brought
        .iter()
        .map(|one| transfers::Move {
            account: one.account,
            date: one.date,
            amount: one.amount,
            plain_line: one.plain_line,
        })
        .collect();
    let links = transfers::link_moves(&moves);
    for &(outgoing, incoming) in &links.linked {
        migration.link(&brought[outgoing].id, &brought[incoming].id)?;
    }
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    result.transfers_created = count(links.linked.len());
    result.moves_left_plain = count(brought.len() - 2 * links.linked.len());
    Ok(Unlinked {
        one_sided: links
            .one_sided
            .iter()
            .map(|&at| brought[at].shown())
            .collect(),
        several: links
            .several
            .iter()
            .map(|(at, candidates)| PreviewChoice {
                transaction: brought[*at].shown(),
                candidates: candidates.iter().map(|&at| brought[at].shown()).collect(),
            })
            .collect(),
    })
}

/// IMP-200: nothing was migrated. The error's kind only: it holds no name or amount.
fn failed(what: &'static str, error: &dyn logging::Failure) -> MigrationError {
    tracing::error!(target: logging::MIGRATION, error = %logging::failure_kind(error), "{what}");
    MigrationError::StorageFailure
}

/// IMP-150, IMP-160 on the category tree: the report's categories matched by name, or created
/// at their place, in its order; their facts.
fn plan_categories(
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

/// IMP-190: the category each category code designates: the name its payees' transactions
/// are filed under most, when a category has it after the migration; none for a tie.
fn default_categories(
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
fn plan_payees(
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

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
