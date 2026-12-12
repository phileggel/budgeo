//! The import of the former software's account groups, accounts, category tree, payees and
//! transactions (`core/import.md`, IMP), through the accounts, categories, payees and
//! transactions contexts' public surfaces, on one unit of work. The exports' formats:
//! `exports.rs`.

pub mod api;
mod exports;
pub mod folder;
mod transfers;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use serde::Serialize;
use specta::Type;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::context::accounts::domain::{
    AccountBook, AccountGroupId, AccountId, AccountType, Amount as AccountsAmount, Language,
    NewAccount, name_key_of,
};
use crate::context::accounts::error::{AccountsError, Refusal as AccountsRefusal};
use crate::context::accounts::repository::AccountsRepository;
use crate::context::accounts::service::{AccountsService, Publications};
use crate::context::categories::domain::{
    CategoryId, CategoryTree, Fact as CategoriesFact, Kind, Place, name_key_of as category_name_key,
};
use crate::context::categories::error::{CategoriesError, Refusal as CategoriesRefusal};
use crate::context::categories::repository::CategoriesRepository;
use crate::context::categories::service::CategoriesService;
use crate::context::payees::domain::{
    DefaultCategoryId, Fact as PayeesFact, PayeeBook, PayeeId, PayeeValues,
    name_key_of as payee_name_key, name_too_long as payee_name_too_long,
};
use crate::context::payees::error::{PayeesError, Refusal as PayeesRefusal};
use crate::context::payees::repository::PayeesRepository;
use crate::context::payees::service::PayeesService;
use crate::context::transactions::domain::{
    AccountId as TransactionsAccountId, Amount, CategoryId as TransactionsCategoryId,
    NewTransaction, PayeeId as TransactionsPayeeId, TransactionId, TransactionLine,
    TransactionStatus, name_too_long as payment_method_name_too_long,
};
use crate::context::transactions::error::TransactionsError;
use crate::context::transactions::repository::TransactionsRepository;
use crate::context::transactions::service::{TransactionsImport, TransactionsService};
use crate::logging;
use crate::unit_of_work::Storage;
use exports::{
    AccountExport, ExportPayee, ExportRefusal, ExportTransaction, FiledTransaction, ReportCategory,
    ReportGroup, under_a_cent,
};

/// Why the import was refused before it changed anything (IMP-020), or could not finish
/// (IMP-200).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type, thiserror::Error)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum ImportError {
    /// The folder does not exist or cannot be read (IMP-020).
    #[error("folder unreadable")]
    FolderUnreadable,
    /// IMP-020.
    #[error("no account export")]
    NoAccountExport,
    /// IMP-020.
    #[error("no account group report")]
    NoAccountGroupReport,
    /// IMP-020.
    #[error("several account group reports")]
    SeveralAccountGroupReports,
    /// The account group report has no column headings (IMP-020).
    #[error("account group report unreadable")]
    AccountGroupReportUnreadable,
    /// IMP-020.
    #[error("no category report")]
    NoCategoryReport,
    /// IMP-020.
    #[error("several category reports")]
    SeveralCategoryReports,
    /// The category report holds a line the import cannot read (IMP-020).
    #[error("category report unreadable")]
    CategoryReportUnreadable,
    /// IMP-020.
    #[error("no payee export")]
    NoPayeeExport,
    /// IMP-020.
    #[error("several payee exports")]
    SeveralPayeeExports,
    /// The payee export cannot be opened (IMP-020).
    #[error("payee export unreadable")]
    PayeeExportUnreadable,
    /// The folder's one CSV file is not the payee export (IMP-020).
    #[error("not a payee export")]
    NotAPayeeExport,
    /// No folder was chosen before the import (IMV-120).
    #[error("no folder chosen")]
    NoFolderChosen,
    /// A creation failed, or the stored data could not be read: nothing was imported
    /// (IMP-200).
    #[error("storage failure")]
    StorageFailure,
}

/// Why an account export, an account, an account group, a category or a payee was refused
/// (IMP-030, IMP-060, IMP-090, IMP-160, IMP-180, IMP-300).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum ImportRefusalReason {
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

/// One thing the import refused: an account export by its own name (IMP-040), or an account, an
/// account group, a category or a payee by its name, as read; a category or a payee whose name
/// is empty also by its line (IMP-135).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct ImportRefusal {
    pub what: String,
    pub at: Option<ImportLine>,
    pub reason: ImportRefusalReason,
}

/// Where a refused category or payee is: its line in its file, from 1 (IMP-135).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "file", rename_all = "snake_case")]
pub enum ImportLine {
    CategoryReport { line: u32 },
    PayeeExport { line: u32 },
}

impl ImportRefusal {
    /// An account export, an account or an account group refused: named by its name alone.
    fn named(what: String, reason: ImportRefusalReason) -> Self {
        Self {
            what,
            at: None,
            reason,
        }
    }

    /// A category or a payee refused: by its line too when its name is empty (IMP-135).
    fn placed(what: String, line: ImportLine, reason: ImportRefusalReason) -> Self {
        let at = what.trim().is_empty().then_some(line);
        Self { what, at, reason }
    }
}

/// The import result (IMP-130).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Type)]
pub struct ImportResult {
    pub created_open: u32,
    pub created_to_sort: u32,
    pub already_there: u32,
    pub account_groups_created: u32,
    pub categories_created: u32,
    pub categories_already_there: u32,
    pub payees_created: u32,
    pub payees_created_with_default_category: u32,
    pub payees_already_there: u32,
    /// IMP-210.
    pub transactions_imported: u32,
    /// The accounts that received a transaction (IMP-210).
    pub accounts_with_imported_transactions: u32,
    /// The accounts whose transactions were already there and left as they are (IMP-220).
    pub accounts_with_transactions_already_there: u32,
    /// The accounts whose transactions were replaced (IMP-226).
    pub accounts_with_transactions_replaced: u32,
    /// IMP-310.
    pub transfers_linked: u32,
    /// The moves between two accounts with no candidate (IMP-330).
    pub transactions_with_no_other_side: u32,
    /// The moves between two accounts not linked though they have a candidate, in the order
    /// the import brought them (IMP-330).
    pub not_linked: Vec<NotLinkedTransaction>,
    pub refused: Vec<ImportRefusal>,
}

/// A move between two accounts that the import did not link though it has a candidate
/// (IMP-130, IMP-330).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct NotLinkedTransaction {
    /// Its account's name.
    pub account_name: String,
    pub transaction_date: NaiveDate,
    pub amount: AccountsAmount,
    /// Its number of candidates (IMP-310).
    pub candidates: u32,
}

/// An account the import asks about (IMP-225, IMV-250).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct ReplaceOffer {
    pub account_id: AccountId,
    pub account_name: String,
    /// The number of transactions the account has.
    pub transaction_count: u32,
    /// The number of transactions its account export holds.
    pub export_transaction_count: u32,
}

/// How far the import has gone: account exports gone through, of how many (IMP-140).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
pub struct ImportProgress {
    pub done: u32,
    pub count: u32,
}

/// An account export the import read, by its own name: its file's name without its extension
/// (IMP-040).
struct Read {
    stem: String,
    export: Result<AccountExport, ExportRefusal>,
}

/// What the import reads in its folder (IMP-010).
struct Folder {
    files: Vec<Read>,
    report: Vec<ReportGroup>,
    categories: Vec<ReportCategory>,
    payees: Vec<ExportPayee>,
}

/// What the import writes on: the storage and the services of the domains it brings.
pub struct Domains<'a, A, C, P, T> {
    pub storage: &'a Storage,
    pub accounts: &'a AccountsService<A>,
    pub categories: &'a CategoriesService<C>,
    pub payees: &'a PayeesService<P>,
    pub transactions: &'a TransactionsService<T>,
}

/// IMP-225: the accounts the import of the folder asks about, in the alphabetical order of their
/// names (UXC-140): those that exist and have at least one transaction, whose account export
/// is not refused. The accounts are planned as the import plans them, and nothing is saved.
pub async fn replace_offers<A, C, P, T>(
    domains: Domains<'_, A, C, P, T>,
    folder: &Path,
    language: Language,
    today: NaiveDate,
    progress: impl FnMut(ImportProgress),
) -> Result<Vec<ReplaceOffer>, ImportError>
where
    A: AccountsRepository,
    C: CategoriesRepository,
    P: PayeesRepository,
    T: TransactionsRepository,
{
    let Folder { files, report, .. } = read_folder(folder)?;
    let counts = domains
        .transactions
        .counts_by_account()
        .await
        .map_err(|error| failed("the transactions cannot be read", &error))?;
    let mut offers = Vec::new();
    // The plan is dropped unsaved: it only says which accounts the import would bring into.
    let _unsaved = domains
        .accounts
        .stage_plan(|book| {
            let mut result = ImportResult::default();
            let planned =
                plan_accounts(book, files, report, language, today, progress, &mut result)?;
            for (id, export) in planned.placed {
                let Some(&transaction_count) = counts.get(&TransactionsAccountId(id.0.clone()))
                else {
                    continue;
                };
                let Some(account) = book.account(&id) else {
                    // The plan placed it in the book: never absent.
                    tracing::error!(target: logging::IMPORT, "a planned account is not in the book");
                    continue;
                };
                offers.push(ReplaceOffer {
                    account_name: account.name.clone(),
                    account_id: id,
                    transaction_count,
                    export_transaction_count: u32::try_from(export.transactions.len())
                        .unwrap_or(u32::MAX),
                });
            }
            Ok(Vec::new())
        })
        .await
        .map_err(|error| failed("the accounts cannot be planned", &error))?;
    offers.sort_by(|a, b| alphabetical(&a.account_name, &b.account_name));
    Ok(offers)
}

/// Imports the account groups, the accounts, the category tree, the payees and the
/// transactions of the folder's exports (IMP-010 to IMP-330): planned on the account book, the
/// tree, the payees and the transactions, then saved together on one unit of work, or not at
/// all. The transactions of the accounts of `replaced` that the import asks about are replaced
/// (IMP-226); those of the others it asks about are left as they are (IMP-220).
pub async fn import_former_software<A, C, P, T>(
    domains: Domains<'_, A, C, P, T>,
    folder: &Path,
    language: Language,
    today: NaiveDate,
    replaced: &[AccountId],
    progress: impl FnMut(ImportProgress),
) -> Result<ImportResult, ImportError>
where
    A: AccountsRepository,
    C: CategoriesRepository,
    P: PayeesRepository,
    T: TransactionsRepository,
{
    let Folder {
        files,
        report,
        categories: report_categories,
        payees: export_payees,
    } = read_folder(folder)?;
    let mut result = ImportResult::default();
    let mut filed = Vec::new();
    let mut placed = Vec::new();
    // The accounts' names, which the moves' notes may hold, and the not linked show (IMP-320,
    // IMP-330).
    let mut account_names: HashMap<TransactionsAccountId, String> = HashMap::new();
    let accounts_change = domains
        .accounts
        .stage_plan(|book| {
            let planned =
                plan_accounts(book, files, report, language, today, progress, &mut result)?;
            filed = planned.filed;
            placed = planned.placed;
            account_names = placed
                .iter()
                .filter_map(|(id, _)| {
                    let account = book.account(id)?;
                    Some((TransactionsAccountId(id.0.clone()), account.name.clone()))
                })
                .collect();
            Ok(planned.publications)
        })
        .await
        .map_err(|error| failed("the accounts cannot be planned", &error))?;
    // IMP-220: an account that has transactions keeps them; the others receive their export's.
    // Read before the categories' and the payees' locks, which come before the transactions'
    // (backend rules); read again under the transactions' lock (`bring_transactions`).
    let with_transactions = domains
        .transactions
        .accounts_with_transactions()
        .await
        .map_err(|error| failed("the transactions cannot be read", &error))?;
    // IMP-226: an account the owner replaces is brought as one with no transaction.
    let mut bringing: Vec<(TransactionsAccountId, AccountExport)> = Vec::new();
    let mut replacing = Vec::new();
    for (account, export) in placed {
        let chosen = replaced.contains(&account);
        let account = TransactionsAccountId(account.0);
        if with_transactions.contains(&account) && !chosen {
            result.accounts_with_transactions_already_there += 1;
            continue;
        }
        if chosen {
            replacing.push(account.clone());
        }
        bringing.push((account, export));
    }
    let mut category_ids = HashMap::new();
    let categories_change = domains
        .categories
        .stage_plan(|tree| {
            let mut facts = plan_categories(tree, report_categories, &mut result)?;
            facts.extend(plan_line_categories(tree, &bringing, &mut result)?);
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
    let payees_change = domains
        .payees
        .stage_plan(|book| {
            let mut facts =
                plan_payees(book, export_payees, &defaults, &category_ids, &mut result)?;
            facts.extend(plan_transaction_payees(book, &bringing, &mut result)?);
            payee_ids = book
                .payees()
                .iter()
                .map(|p| (payee_name_key(&p.name), p.id.clone()))
                .collect();
            Ok(facts)
        })
        .await
        .map_err(|error| failed("the payees cannot be planned", &error))?;
    let mut import = domains
        .transactions
        .stage_import()
        .await
        .map_err(|error| failed("the transactions cannot be read", &error))?;
    for account in &replacing {
        let had_transactions = import
            .replace(account)
            .await
            .map_err(|error| failed("the transfers to remove cannot be read", &error))?;
        if had_transactions {
            result.accounts_with_transactions_replaced += 1;
        }
    }
    let brought = bring_transactions(
        &mut import,
        &bringing,
        &category_ids,
        &payee_ids,
        &mut result,
    )
    .map_err(|error| failed("the transactions cannot be planned", &error))?;
    link_transfers(&mut import, &brought, &account_names, &mut result)
        .map_err(|error| failed("the transfers cannot be planned", &error))?;
    let mut work = domains
        .storage
        .begin()
        .await
        .map_err(|error| failed("the import cannot begin", &error))?;
    accounts_change
        .save_in(&mut work)
        .await
        .map_err(|error| failed("the accounts cannot be saved", &error))?;
    categories_change
        .save_in(&mut work)
        .await
        .map_err(|error| failed("the categories cannot be saved", &error))?;
    payees_change
        .save_in(&mut work)
        .await
        .map_err(|error| failed("the payees cannot be saved", &error))?;
    import
        .save_in(&mut work)
        .await
        .map_err(|error| failed("the transactions cannot be saved", &error))?;
    work.commit()
        .await
        .map_err(|error| failed("the import cannot be committed", &error))?;
    accounts_change.publish();
    categories_change.publish();
    payees_change.publish();
    import.publish();
    Ok(result)
}

/// IMP-300: the line of the first transaction of an account export that cannot be brought:
/// one with no transaction date, with an amount or a part's amount the import cannot keep, one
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

/// A transaction line as the import brings it (IMP-290).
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
    bringing: &[(TransactionsAccountId, AccountExport)],
    result: &mut ImportResult,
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
    bringing: &[(TransactionsAccountId, AccountExport)],
    result: &mut ImportResult,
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

/// A transaction the import brought that its account export marks as a move between two
/// accounts (IMP-310).
struct Brought<'a> {
    id: TransactionId,
    account: &'a TransactionsAccountId,
    date: NaiveDate,
    amount: i64,
    plain_line: bool,
    note: Option<&'a str>,
}

/// IMP-210 to IMP-260, IMP-290: each transaction of the exports to bring, in their order, with
/// its payee, its payment method and its transaction lines. The moves between two accounts it
/// brought, in that order (IMP-310).
fn bring_transactions<'a, T: TransactionsRepository>(
    import: &mut TransactionsImport<'_, T>,
    bringing: &'a [(TransactionsAccountId, AccountExport)],
    category_ids: &HashMap<String, CategoryId>,
    payee_ids: &HashMap<String, PayeeId>,
    result: &mut ImportResult,
) -> Result<Vec<Brought<'a>>, TransactionsError> {
    let mut brought = Vec::new();
    for (account, export) in bringing {
        // IMP-220: an account that received a transaction since the first read keeps them.
        if import.has_transactions(account) {
            result.accounts_with_transactions_already_there += 1;
            continue;
        }
        let mut received = false;
        for transaction in &export.transactions {
            // IMP-300 refused the export of a transaction with no date or no amount.
            let (Some(transaction_date), Some(amount)) = (transaction.date, transaction.amount)
            else {
                continue;
            };
            let payment_method_id = match &transaction.payment_method {
                Some(name) => import.payment_method_named(name)?,
                None => None,
            };
            let payee_id = transaction
                .payee
                .as_deref()
                .and_then(|name| payee_ids.get(&payee_name_key(name)))
                .map(|id| TransactionsPayeeId(id.0.clone()));
            let lines = export_lines(transaction)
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
            let plain_line = matches!(lines.as_slice(), [line] if line.category_id.is_none());
            // IMP-260.
            let transaction_status = if transaction.reconciled {
                TransactionStatus::Reconciled
            } else if transaction.checked {
                TransactionStatus::Cleared
            } else {
                TransactionStatus::Entered
            };
            let id = import.add(NewTransaction {
                account_id: account.clone(),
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
                    date: transaction_date,
                    amount,
                    plain_line,
                    note: transaction.note.as_deref(),
                });
            }
            result.transactions_imported += 1;
            received = true;
        }
        if received {
            result.accounts_with_imported_transactions += 1;
        }
    }
    Ok(brought)
}

/// IMP-310 to IMP-330: the transfers among the moves the import brought, linked with
/// TRX-260's and TRX-270's limits; the others counted or listed.
fn link_transfers<T: TransactionsRepository>(
    import: &mut TransactionsImport<'_, T>,
    brought: &[Brought<'_>],
    account_names: &HashMap<TransactionsAccountId, String>,
    result: &mut ImportResult,
) -> Result<(), TransactionsError> {
    let name_of =
        |account: &TransactionsAccountId| account_names.get(account).map_or("", String::as_str);
    let moves: Vec<transfers::Move<'_>> = brought
        .iter()
        .map(|one| transfers::Move {
            account: one.account,
            account_name: name_of(one.account),
            date: one.date,
            amount: one.amount,
            plain_line: one.plain_line,
            note: one.note,
        })
        .collect();
    let links = transfers::link_moves(&moves);
    for &(outgoing, incoming) in &links.linked {
        import.link(&brought[outgoing].id, &brought[incoming].id)?;
    }
    result.transfers_linked = u32::try_from(links.linked.len()).unwrap_or(u32::MAX);
    result.transactions_with_no_other_side =
        u32::try_from(links.no_other_side.len()).unwrap_or(u32::MAX);
    result.not_linked = links
        .not_linked
        .iter()
        .map(|&(at, candidates)| NotLinkedTransaction {
            account_name: name_of(brought[at].account).to_owned(),
            transaction_date: brought[at].date,
            amount: AccountsAmount(brought[at].amount),
            candidates,
        })
        .collect();
    Ok(())
}

/// IMP-200: nothing was imported. The error's kind only: it holds no name or amount.
fn failed(what: &'static str, error: &dyn std::fmt::Debug) -> ImportError {
    tracing::error!(target: logging::IMPORT, error = ?error, "{what}");
    ImportError::StorageFailure
}

/// What the plan of the accounts gives the rest of the import.
struct PlannedAccounts {
    /// Each write's facts, in order, with the account they touch.
    publications: Publications,
    /// IMP-190's transactions.
    filed: Vec<FiledTransaction>,
    /// Each account export whose account exists or was created, with that account, in the
    /// order the import went through them (IMP-210, IMP-220).
    placed: Vec<(AccountId, AccountExport)>,
}

/// IMP-030 to IMP-090, IMP-140, IMP-300 on the account book.
fn plan_accounts(
    book: &mut AccountBook,
    files: Vec<Read>,
    report: Vec<ReportGroup>,
    language: Language,
    today: NaiveDate,
    mut progress: impl FnMut(ImportProgress),
    result: &mut ImportResult,
) -> Result<PlannedAccounts, AccountsError> {
    let mut plan = AccountsPlan {
        book,
        today,
        result,
        publications: Vec::new(),
        placed: Vec::new(),
        failure: None,
    };
    let count = u32::try_from(files.len()).unwrap_or(u32::MAX);
    let mut done = 0;
    let mut step = || {
        done += 1;
        progress(ImportProgress { done, count });
    };
    // The import reads names and account groups only: no balance, so no transaction sums.
    let overview = plan.book.overview(&HashMap::new());
    let mut groups: Vec<(AccountGroupId, String)> = overview
        .account_groups
        .iter()
        .map(|g| (g.account_group_id.clone(), g.name.clone()))
        .collect();
    let mut existing: HashMap<String, AccountId> = overview
        .account_groups
        .iter()
        .flat_map(|g| {
            g.accounts
                .iter()
                .map(|a| (name_key_of(&a.name), a.account_id.clone()))
        })
        .collect();

    // IMP-030, IMP-060, IMP-300: the exports read, the refused and the repeated set aside.
    let mut exports: Vec<AccountExport> = Vec::new();
    let mut refused_stems: HashSet<String> = HashSet::new();
    let mut seen: HashSet<String> = HashSet::new();
    for read in files {
        match read.export {
            Err(refusal) => {
                refused_stems.insert(name_key_of(&read.stem));
                // IMP-135: a refused account export is named by its own name.
                plan.refuse(
                    read.stem,
                    match refusal {
                        ExportRefusal::Unreadable { line } => {
                            ImportRefusalReason::Unreadable { line }
                        }
                        ExportRefusal::NotAnAccountExport => {
                            ImportRefusalReason::NotAnAccountExport
                        }
                        ExportRefusal::FileUnreadable => ImportRefusalReason::FileUnreadable,
                    },
                );
                step();
            }
            Ok(export) if !seen.insert(name_key_of(&export.name)) => {
                plan.refuse(read.stem, ImportRefusalReason::NameRepeated);
                step();
            }
            Ok(export) => match invalid_transaction(&export) {
                // IMP-300: its account is not created, and an existing one stays as it is.
                Some(line) => {
                    refused_stems.insert(name_key_of(&read.stem));
                    refused_stems.insert(name_key_of(&export.name));
                    plan.refuse(read.stem, ImportRefusalReason::InvalidTransaction { line });
                    step();
                }
                None => exports.push(export),
            },
        }
    }

    // IMP-190: the transactions of the exports IMP-030, IMP-060 and IMP-300 do not refuse.
    let filed: Vec<FiledTransaction> = exports.iter().flat_map(AccountExport::filed).collect();

    // IMP-050, IMP-055, IMP-070: the report's account groups, then its accounts in its order;
    // a name the report lists twice is taken once.
    let mut listed_seen: HashSet<String> = HashSet::new();
    for ReportGroup {
        name,
        accounts: listed,
    } in report
    {
        // IMP-055, before IMP-090: an account group that does not exist and whose listed
        // accounts all exist is not created; its accounts stay where they are.
        let missing = !groups.iter().any(|(_, n)| group_key(n) == group_key(&name));
        if missing
            && !listed.is_empty()
            && listed
                .iter()
                .all(|a| existing.contains_key(&name_key_of(a)))
        {
            for account in listed {
                if !listed_seen.insert(name_key_of(&account)) {
                    continue;
                }
                // As below: an account whose export was refused is not counted.
                match position_of(&exports, &account) {
                    Some(at) => {
                        let export = exports.remove(at);
                        if let Some(id) = existing.get(&name_key_of(&account)) {
                            plan.placed.push((id.clone(), export));
                        }
                        step();
                    }
                    None if refused_stems.contains(&name_key_of(&account)) => continue,
                    None => {}
                }
                plan.result.already_there += 1;
            }
            continue;
        }
        let group = match plan.group_named(&mut groups, &name) {
            Ok(group) => group,
            Err(reason) => {
                plan.refuse(name, reason);
                for account in listed {
                    if let Some(at) = position_of(&exports, &account) {
                        exports.remove(at);
                        step();
                    }
                    plan.refuse(account, ImportRefusalReason::AccountGroupRefused);
                }
                continue;
            }
        };
        for account in listed {
            if !listed_seen.insert(name_key_of(&account)) {
                continue;
            }
            // An account the report lists with no export in the folder has no transaction.
            let (export, exported) = match position_of(&exports, &account) {
                Some(at) => {
                    step();
                    (exports.remove(at), true)
                }
                None if refused_stems.contains(&name_key_of(&account)) => continue,
                None => (
                    AccountExport {
                        name: account,
                        ..AccountExport::default()
                    },
                    false,
                ),
            };
            let account = plan.create(&export, &group, savings_by_name(&name), &mut existing);
            if let Some((id, created)) = account {
                if created {
                    plan.result.created_open += 1;
                }
                if exported {
                    plan.placed.push((id, export));
                }
            }
        }
    }

    // IMP-080: the accounts the report does not list, closed in To sort, by name.
    exports.sort_by(|a, b| alphabetical(&a.name, &b.name));
    let mut to_sort: Option<AccountGroupId> = None;
    for export in exports {
        step();
        if let Some(id) = existing.get(&name_key_of(&export.name)) {
            plan.result.already_there += 1;
            plan.placed.push((id.clone(), export));
            continue;
        }
        let group = match &to_sort {
            Some(group) => group.clone(),
            None => match plan.group_named(&mut groups, to_sort_name(language)) {
                Ok(group) => {
                    to_sort = Some(group.clone());
                    group
                }
                Err(_) => {
                    plan.refuse(export.name, ImportRefusalReason::AccountGroupRefused);
                    continue;
                }
            },
        };
        if let Some((id, _)) = plan.create(&export, &group, None, &mut existing) {
            match plan.book.close_account(&id) {
                Ok(((), facts)) => {
                    plan.publications.push((Some(id.clone()), facts));
                    plan.result.created_to_sort += 1;
                    plan.placed.push((id, export));
                }
                // An account just created is open: ACC-280 admits its closing. Were it refused,
                // the import would stop (IMP-200).
                Err(error) => {
                    plan.failure.get_or_insert(error);
                }
            }
        }
    }
    if let Some(failure) = plan.failure {
        return Err(failure);
    }
    Ok(PlannedAccounts {
        publications: plan.publications,
        filed,
        placed: plan.placed,
    })
}

/// The account book as the import changes it, with its result and its facts.
struct AccountsPlan<'a> {
    book: &'a mut AccountBook,
    today: NaiveDate,
    result: &'a mut ImportResult,
    publications: Publications,
    placed: Vec<(AccountId, AccountExport)>,
    /// A creation that failed: the import stops (IMP-200).
    failure: Option<AccountsError>,
}

impl AccountsPlan<'_> {
    fn refuse(&mut self, what: String, reason: ImportRefusalReason) {
        self.result.refused.push(ImportRefusal::named(what, reason));
    }

    /// The reason of a refused creation; a creation that failed is kept to stop the import.
    fn reason(&mut self, error: AccountsError) -> ImportRefusalReason {
        account_reason(error).unwrap_or_else(|failure| {
            self.failure.get_or_insert(failure);
            ImportRefusalReason::NameEmpty
        })
    }

    /// IMP-050: the existing account group of that name, the first in position, or a new one.
    fn group_named(
        &mut self,
        groups: &mut Vec<(AccountGroupId, String)>,
        name: &str,
    ) -> Result<AccountGroupId, ImportRefusalReason> {
        let key = group_key(name);
        if let Some((id, _)) = groups.iter().find(|(_, n)| group_key(n) == key) {
            return Ok(id.clone());
        }
        let (id, facts) = match self.book.create_account_group(name) {
            Ok(created) => created,
            Err(error) => return Err(self.reason(error)),
        };
        self.publications.push((None, facts));
        self.result.account_groups_created += 1;
        groups.push((id.clone(), name.to_owned()));
        Ok(id)
    }

    /// IMP-060, IMP-070: the account of an export, and whether it was created: created in its
    /// group, with its account type when IMP-075 gives one (ACC-150's default otherwise), or
    /// the one already there; none when it is refused.
    fn create(
        &mut self,
        export: &AccountExport,
        group: &AccountGroupId,
        account_type: Option<AccountType>,
        existing: &mut HashMap<String, AccountId>,
    ) -> Option<(AccountId, bool)> {
        let key = name_key_of(&export.name);
        if let Some(id) = existing.get(&key) {
            self.result.already_there += 1;
            return Some((id.clone(), false));
        }
        let account = NewAccount {
            name: export.name.clone(),
            account_group_id: group.clone(),
            holder_ids: vec![],
            account_type,
            opening_date: Some(export.earliest.unwrap_or(self.today)),
            ..NewAccount::default()
        };
        match self.book.create_account(account, self.today) {
            Ok((id, facts)) => {
                existing.insert(key, id.clone());
                self.publications.push((Some(id.clone()), facts));
                Some((id, true))
            }
            Err(error) => {
                let reason = self.reason(error);
                self.refuse(export.name.clone(), reason);
                None
            }
        }
    }
}

/// IMP-090: a name ACC-020 refuses gives its reason. Any other refusal is a creation that
/// failed, which stops the import (IMP-200).
fn account_reason(error: AccountsError) -> Result<ImportRefusalReason, AccountsError> {
    match &error {
        AccountsError::Refused { refusals } if refusals.contains(&AccountsRefusal::NameTooLong) => {
            Ok(ImportRefusalReason::NameTooLong)
        }
        AccountsError::Refused { refusals } if refusals.contains(&AccountsRefusal::NameEmpty) => {
            Ok(ImportRefusalReason::NameEmpty)
        }
        _ => Err(error),
    }
}

/// IMP-150, IMP-160 on the category tree: the report's categories matched by name, or created
/// at their place, in its order; their facts.
fn plan_categories(
    tree: &mut CategoryTree,
    report: Vec<ReportCategory>,
    result: &mut ImportResult,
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
        let at = ImportLine::CategoryReport { line };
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
                result.refused.push(ImportRefusal::placed(
                    name,
                    at,
                    ImportRefusalReason::CategoryGroupRefused,
                ));
                above.push(None);
                continue;
            }
        };
        if repeated {
            result.refused.push(ImportRefusal::placed(
                name,
                at,
                ImportRefusalReason::CategoryNameRepeated,
            ));
            above.push(None);
            continue;
        }
        if let Some(id) = existing.get(&key) {
            result.categories_already_there += 1;
            above.push(Some(id.clone()));
            continue;
        }
        let refused = |reason| ImportRefusal::placed(name.clone(), at, reason);
        match tree.create(&name, &place) {
            Ok((id, created)) => {
                facts.extend(created);
                result.categories_created += 1;
                existing.insert(key, id.clone());
                above.push(Some(id));
            }
            Err(CategoriesError::TooDeep) => {
                result.refused.push(refused(ImportRefusalReason::TooDeep));
                above.push(None);
            }
            Err(CategoriesError::Refused { refusals })
                if refusals.contains(&CategoriesRefusal::NameTooLong) =>
            {
                result
                    .refused
                    .push(refused(ImportRefusalReason::NameTooLong));
                above.push(None);
            }
            Err(CategoriesError::Refused { refusals })
                if refusals.contains(&CategoriesRefusal::NameEmpty) =>
            {
                result.refused.push(refused(ImportRefusalReason::NameEmpty));
                above.push(None);
            }
            Err(error) => return Err(error),
        }
    }
    Ok(facts)
}

/// UXC-140's alphabetical order: letters first, an accented letter beside its letter, case
/// and accents deciding only between names otherwise the same.
fn alphabetical(a: &str, b: &str) -> std::cmp::Ordering {
    group_key(a)
        .cmp(&group_key(b))
        .then_with(|| a.to_lowercase().cmp(&b.to_lowercase()))
        .then_with(|| a.cmp(b))
}

/// The account groups' name for the accounts to sort, set as ACC-030 sets names (IMP-080).
fn to_sort_name(language: Language) -> &'static str {
    match language {
        Language::Fr => "À classer",
        Language::En => "To sort",
    }
}

/// IMP-075: the account type savings when an account group's name in the report holds one
/// of its words, compared as IMP-050 compares names, even inside a longer word; none otherwise.
fn savings_by_name(group: &str) -> Option<AccountType> {
    const SAVINGS_WORDS: [&str; 2] = ["épargne", "savings"];
    let key = group_key(group);
    SAVINGS_WORDS
        .iter()
        .any(|word| key.contains(&group_key(word)))
        .then_some(AccountType::Savings)
}

/// IMP-050: an account group's key: ACC-020's, a letter with an accent counting as the letter
/// without it.
fn group_key(name: &str) -> String {
    name_key_of(name)
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}

/// The export of a listed account, compared as ACC-020 says (IMP-040).
fn position_of(exports: &[AccountExport], account: &str) -> Option<usize> {
    let key = name_key_of(account);
    exports.iter().position(|e| name_key_of(&e.name) == key)
}

/// IMP-190: the category each category code designates: the name its payees' transactions
/// are filed under most, when a category has it after the import; none for a tie.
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
    result: &mut ImportResult,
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
        let at = ImportLine::PayeeExport { line };
        let key = payee_name_key(&name);
        if !seen.insert(key.clone()) {
            result.refused.push(ImportRefusal::placed(
                name,
                at,
                ImportRefusalReason::PayeeNameRepeated,
            ));
            continue;
        }
        if existing.contains(&key) {
            result.payees_already_there += 1;
            continue;
        }
        let default_category_id = code
            .and_then(|code| defaults.get(&code))
            .map(|id| DefaultCategoryId(id.0.clone()));
        let with_default_category = default_category_id.is_some();
        let values = PayeeValues {
            name: name.clone(),
            default_category_id,
            note,
        };
        match book.create(values, &categories) {
            Ok((_, created)) => {
                facts.extend(created);
                result.payees_created += 1;
                if with_default_category {
                    result.payees_created_with_default_category += 1;
                }
            }
            Err(PayeesError::Refused { refusals }) => {
                let reason = if refusals.contains(&PayeesRefusal::NameTooLong) {
                    ImportRefusalReason::NameTooLong
                } else if refusals.contains(&PayeesRefusal::NameEmpty) {
                    ImportRefusalReason::NameEmpty
                } else if refusals.contains(&PayeesRefusal::NoteTooLong) {
                    ImportRefusalReason::NoteTooLong
                } else {
                    return Err(PayeesError::Refused { refusals });
                };
                result.refused.push(ImportRefusal::placed(name, at, reason));
            }
            Err(error) => return Err(error),
        }
    }
    Ok(facts)
}

/// IMP-010, IMP-020: the folder's account exports, read, by file name, its one account group
/// report and its one category report, read, and its one payee export, recognised.
fn read_folder(folder: &Path) -> Result<Folder, ImportError> {
    // backend-rules: a path from outside is canonicalised, and read only where it points.
    let folder = std::fs::canonicalize(folder).map_err(unreadable_folder)?;
    let entries = std::fs::read_dir(&folder).map_err(unreadable_folder)?;
    let mut xml: Vec<PathBuf> = Vec::new();
    let mut csv: Vec<PathBuf> = Vec::new();
    let mut reports: Vec<String> = Vec::new();
    let mut category_reports: Vec<String> = Vec::new();
    for entry in entries {
        let path = entry.map_err(unreadable_folder)?.path();
        if !path.is_file() {
            continue;
        }
        let extension = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        match extension.as_str() {
            "xml" => xml.push(path),
            "csv" => csv.push(path),
            "txt" => match std::fs::read(&path) {
                Ok(bytes) => {
                    let text = exports::decode(&bytes);
                    if exports::is_account_group_report(&text) {
                        reports.push(text);
                    } else if exports::is_category_report(&text) {
                        category_reports.push(text);
                    }
                }
                Err(error) => {
                    tracing::warn!(target: logging::IMPORT, kind = ?error.kind(), "a text file of the folder cannot be read");
                }
            },
            _ => {}
        }
    }
    if xml.is_empty() {
        return Err(ImportError::NoAccountExport);
    }
    let report = match reports.as_slice() {
        [] => return Err(ImportError::NoAccountGroupReport),
        [one] => exports::read_account_group_report(one)
            .ok_or(ImportError::AccountGroupReportUnreadable)?,
        _ => return Err(ImportError::SeveralAccountGroupReports),
    };
    let categories = match category_reports.as_slice() {
        [] => return Err(ImportError::NoCategoryReport),
        [one] => exports::read_category_report(one).ok_or(ImportError::CategoryReportUnreadable)?,
        _ => return Err(ImportError::SeveralCategoryReports),
    };
    let payees = payee_export(&csv)?;
    xml.sort();
    let files: Vec<Read> = xml
        .into_iter()
        .map(|path| {
            let stem = name_of(&path, Path::file_stem);
            let export = match std::fs::read(&path) {
                Ok(bytes) => exports::read_account_export(&stem, &exports::decode(&bytes)),
                Err(error) => {
                    tracing::warn!(target: logging::IMPORT, kind = ?error.kind(), "an account export cannot be read");
                    Err(ExportRefusal::FileUnreadable)
                }
            };
            Read { stem, export }
        })
        .collect();
    // IMP-020: XML files none of which is an account export: the folder holds none.
    if files
        .iter()
        .all(|read| read.export == Err(ExportRefusal::NotAnAccountExport))
    {
        return Err(ImportError::NoAccountExport);
    }
    Ok(Folder {
        files,
        report,
        categories,
        payees,
    })
}

/// IMP-020: the payees of the folder's one payee export among its `.csv` files, known by its
/// columns. With none: a CSV file that cannot be opened makes it unreadable, else one that is
/// not it makes it not a payee export. Its content that cannot be read makes it unreadable.
fn payee_export(csv: &[PathBuf]) -> Result<Vec<ExportPayee>, ImportError> {
    let mut found = Vec::new();
    let mut unopened = false;
    for path in csv {
        match std::fs::read(path) {
            Ok(bytes) => {
                let text = exports::decode(&bytes);
                if exports::is_payee_export(&text) {
                    found.push(text);
                }
            }
            Err(error) => {
                tracing::warn!(target: logging::IMPORT, kind = ?error.kind(), "a CSV file of the folder cannot be read");
                unopened = true;
            }
        }
    }
    match (found.as_slice(), csv.is_empty(), unopened) {
        ([one], _, _) => exports::read_payee_export(one).ok_or(ImportError::PayeeExportUnreadable),
        ([], true, _) => Err(ImportError::NoPayeeExport),
        ([], false, true) => Err(ImportError::PayeeExportUnreadable),
        ([], false, false) => Err(ImportError::NotAPayeeExport),
        _ => Err(ImportError::SeveralPayeeExports),
    }
}

/// IMP-020: the folder cannot be read; the log says why, never where (the path names the
/// owner's files).
fn unreadable_folder(error: std::io::Error) -> ImportError {
    tracing::warn!(target: logging::IMPORT, kind = ?error.kind(), "the import's folder cannot be read");
    ImportError::FolderUnreadable
}

fn name_of<'a>(path: &'a Path, part: fn(&'a Path) -> Option<&'a std::ffi::OsStr>) -> String {
    part(path)
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::use_cases::import::exports::ExportPart;

    fn of(amount: i64, parts: &[(&str, i64)]) -> ExportTransaction {
        ExportTransaction {
            amount: Some(amount),
            parts: parts
                .iter()
                .map(|(category, amount)| ExportPart {
                    category: Some((*category).to_owned()),
                    amount: Some(*amount),
                    note: None,
                })
                .collect(),
            ..ExportTransaction::default()
        }
    }

    fn amounts(transaction: &ExportTransaction) -> Vec<(Option<&str>, i64)> {
        export_lines(transaction)
            .into_iter()
            .map(|line| (line.category, line.amount))
            .collect()
    }

    #[test]
    fn test_imp295_a_difference_of_999_goes_to_the_last_line_and_1000_is_added() {
        let under = of(
            -10_000_000,
            &[("Courses", -4_000_000), ("Livres", -5_999_001)],
        );
        assert_eq!(
            amounts(&under),
            [(Some("Courses"), -4_000_000), (Some("Livres"), -6_000_000)]
        );
        let above = of(1_000_000, &[("Remboursement", 999_999)]);
        assert_eq!(amounts(&above), [(Some("Remboursement"), 1_000_000)]);
        let cent = of(-10_000_000, &[("Courses", -9_999_000)]);
        assert_eq!(
            amounts(&cent),
            [(Some("Courses"), -9_999_000), (None, -1_000)]
        );
    }

    #[test]
    fn test_imp290_imp295_a_part_of_the_other_sign_is_kept_and_no_part_gives_one_line() {
        let refund = of(-5_000_000, &[("Courses", -6_200_000), ("Avoir", 1_200_000)]);
        assert_eq!(
            amounts(&refund),
            [(Some("Courses"), -6_200_000), (Some("Avoir"), 1_200_000)]
        );
        assert_eq!(amounts(&of(0, &[])), [(None, 0)]);
    }
}
