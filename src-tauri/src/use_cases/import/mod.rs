//! The import of the former software's account groups, accounts and category tree
//! (`core/import.md`, IMP), through the accounts and categories contexts' public surfaces, on
//! one unit of work. The exports' formats: `exports.rs`.

pub mod api;
mod exports;
pub mod folder;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use serde::Serialize;
use specta::Type;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::context::accounts::domain::{
    AccountBook, AccountGroupId, AccountId, Language, NewAccount, name_key_of,
};
use crate::context::accounts::error::{AccountsError, Refusal as AccountsRefusal};
use crate::context::accounts::repository::AccountsRepository;
use crate::context::accounts::service::{AccountsService, Publications};
use crate::context::categories::domain::{
    CategoryId, CategoryTree, Fact as CategoriesFact, Place, name_key_of as category_name_key,
};
use crate::context::categories::error::{CategoriesError, Refusal as CategoriesRefusal};
use crate::context::categories::repository::CategoriesRepository;
use crate::context::categories::service::CategoriesService;
use crate::logging;
use crate::unit_of_work::Storage;
use exports::{AccountExport, ExportRefusal, ReportCategory, ReportGroup};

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

/// Why an account export, an account, an account group or a category was refused (IMP-030,
/// IMP-060, IMP-090, IMP-160).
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
}

/// One thing the import refused: an account export by its file's name, or an account, an
/// account group or a category by its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct ImportRefusal {
    pub what: String,
    pub reason: ImportRefusalReason,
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
    pub refused: Vec<ImportRefusal>,
}

/// How far the import has gone: account exports gone through, of how many (IMP-140).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
pub struct ImportProgress {
    pub done: u32,
    pub count: u32,
}

/// An account export the import read, by its file.
struct Read {
    file: String,
    stem: String,
    export: Result<AccountExport, ExportRefusal>,
}

/// What the import reads in its folder (IMP-010).
struct Folder {
    files: Vec<Read>,
    report: Vec<ReportGroup>,
    categories: Vec<ReportCategory>,
}

/// Imports the account groups, the accounts and the category tree of the folder's exports
/// (IMP-010 to IMP-200): planned on the account book and the tree, then saved together on one
/// unit of work, or not at all.
pub async fn import_former_software<A: AccountsRepository, C: CategoriesRepository>(
    storage: &Storage,
    accounts: &AccountsService<A>,
    categories: &CategoriesService<C>,
    folder: &Path,
    language: Language,
    today: NaiveDate,
    progress: impl FnMut(ImportProgress),
) -> Result<ImportResult, ImportError> {
    let Folder {
        files,
        report,
        categories: report_categories,
    } = read_folder(folder)?;
    let mut result = ImportResult::default();
    let accounts_change = accounts
        .stage_plan(|book| {
            plan_accounts(book, files, report, language, today, progress, &mut result)
        })
        .await
        .map_err(|error| failed("the accounts cannot be planned", &error))?;
    let categories_change = categories
        .stage_plan(|tree| plan_categories(tree, report_categories, &mut result))
        .await
        .map_err(|error| failed("the categories cannot be planned", &error))?;
    let mut work = storage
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
    work.commit()
        .await
        .map_err(|error| failed("the import cannot be committed", &error))?;
    accounts_change.publish();
    categories_change.publish();
    Ok(result)
}

/// IMP-200: nothing was imported. The error's kind only: it holds no name or amount.
fn failed(what: &'static str, error: &dyn std::fmt::Debug) -> ImportError {
    tracing::error!(target: logging::IMPORT, error = ?error, "{what}");
    ImportError::StorageFailure
}

/// IMP-030 to IMP-090, IMP-140 on the account book: each write's facts, in order, with the
/// account they touch.
fn plan_accounts(
    book: &mut AccountBook,
    files: Vec<Read>,
    report: Vec<ReportGroup>,
    language: Language,
    today: NaiveDate,
    mut progress: impl FnMut(ImportProgress),
    result: &mut ImportResult,
) -> Result<Publications, AccountsError> {
    let mut plan = AccountsPlan {
        book,
        today,
        result,
        publications: Vec::new(),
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
    let mut existing: HashSet<String> = overview
        .account_groups
        .iter()
        .flat_map(|g| g.accounts.iter().map(|a| name_key_of(&a.name)))
        .collect();

    // IMP-030, IMP-060: the exports read, the refused and the repeated set aside.
    let mut exports: Vec<(String, AccountExport)> = Vec::new();
    let mut refused_stems: HashSet<String> = HashSet::new();
    let mut seen: HashSet<String> = HashSet::new();
    for read in files {
        match read.export {
            Err(refusal) => {
                refused_stems.insert(name_key_of(&read.stem));
                plan.refuse(
                    read.file,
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
                plan.refuse(read.file, ImportRefusalReason::NameRepeated);
                step();
            }
            Ok(export) => exports.push((read.file, export)),
        }
    }

    // IMP-050, IMP-070: the report's account groups, then its accounts in its order; a name
    // the report lists twice is taken once.
    let mut listed_seen: HashSet<String> = HashSet::new();
    for ReportGroup {
        name,
        accounts: listed,
    } in report
    {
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
            let export = match position_of(&exports, &account) {
                Some(at) => {
                    step();
                    exports.remove(at).1
                }
                None if refused_stems.contains(&name_key_of(&account)) => continue,
                None => AccountExport {
                    name: account,
                    earliest: None,
                },
            };
            if plan.create(&export, &group, &mut existing).is_some() {
                plan.result.created_open += 1;
            }
        }
    }

    // IMP-080: the accounts the report does not list, closed in To sort, by name.
    exports.sort_by(|(_, a), (_, b)| alphabetical(&a.name, &b.name));
    let mut to_sort: Option<AccountGroupId> = None;
    for (_, export) in exports {
        step();
        if existing.contains(&name_key_of(&export.name)) {
            plan.result.already_there += 1;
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
        if let Some(id) = plan.create(&export, &group, &mut existing) {
            match plan.book.close_account(&id) {
                Ok(((), facts)) => {
                    plan.publications.push((Some(id), facts));
                    plan.result.created_to_sort += 1;
                }
                // An account just created is open: ACC-280 admits its closing. Were it refused,
                // the import would stop (IMP-200).
                Err(error) => {
                    plan.failure.get_or_insert(error);
                }
            }
        }
    }
    match plan.failure {
        Some(failure) => Err(failure),
        None => Ok(plan.publications),
    }
}

/// The account book as the import changes it, with its result and its facts.
struct AccountsPlan<'a> {
    book: &'a mut AccountBook,
    today: NaiveDate,
    result: &'a mut ImportResult,
    publications: Publications,
    /// A creation that failed: the import stops (IMP-200).
    failure: Option<AccountsError>,
}

impl AccountsPlan<'_> {
    fn refuse(&mut self, what: String, reason: ImportRefusalReason) {
        self.result.refused.push(ImportRefusal { what, reason });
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

    /// IMP-060, IMP-070: an account created in its group, or none when it is already there or
    /// refused.
    fn create(
        &mut self,
        export: &AccountExport,
        group: &AccountGroupId,
        existing: &mut HashSet<String>,
    ) -> Option<AccountId> {
        let key = name_key_of(&export.name);
        if existing.contains(&key) {
            self.result.already_there += 1;
            return None;
        }
        let account = NewAccount {
            name: export.name.clone(),
            account_group_id: group.clone(),
            holder_ids: vec![],
            opening_date: Some(export.earliest.unwrap_or(self.today)),
            ..NewAccount::default()
        };
        match self.book.create_account(account, self.today) {
            Ok((id, facts)) => {
                existing.insert(key);
                self.publications.push((Some(id.clone()), facts));
                Some(id)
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
    for ReportCategory { level, name, kind } in report {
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
                result.refused.push(ImportRefusal {
                    what: name,
                    reason: ImportRefusalReason::CategoryGroupRefused,
                });
                above.push(None);
                continue;
            }
        };
        if repeated {
            result.refused.push(ImportRefusal {
                what: name,
                reason: ImportRefusalReason::CategoryNameRepeated,
            });
            above.push(None);
            continue;
        }
        if let Some(id) = existing.get(&key) {
            result.categories_already_there += 1;
            above.push(Some(id.clone()));
            continue;
        }
        let refused = |reason| ImportRefusal {
            what: name.clone(),
            reason,
        };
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

/// IMP-050: an account group's key: ACC-020's, a letter with an accent counting as the letter
/// without it.
fn group_key(name: &str) -> String {
    name_key_of(name)
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect()
}

/// The export of a listed account, compared as ACC-020 says (IMP-040).
fn position_of(exports: &[(String, AccountExport)], account: &str) -> Option<usize> {
    let key = name_key_of(account);
    exports
        .iter()
        .position(|(_, e)| name_key_of(&e.name) == key)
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
    payee_export(&csv)?;
    xml.sort();
    let files: Vec<Read> = xml
        .into_iter()
        .map(|path| {
            let file = name_of(&path, Path::file_name);
            let stem = name_of(&path, Path::file_stem);
            let export = match std::fs::read(&path) {
                Ok(bytes) => exports::read_account_export(&stem, &exports::decode(&bytes)),
                Err(error) => {
                    tracing::warn!(target: logging::IMPORT, kind = ?error.kind(), "an account export cannot be read");
                    Err(ExportRefusal::FileUnreadable)
                }
            };
            Read { file, stem, export }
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
    })
}

/// IMP-020: the folder's one payee export among its `.csv` files, known by its columns. With
/// none: a CSV file that cannot be opened makes it unreadable, else one that is not it makes it
/// not a payee export.
fn payee_export(csv: &[PathBuf]) -> Result<(), ImportError> {
    let mut found = 0;
    let mut unopened = false;
    for path in csv {
        match std::fs::read(path) {
            Ok(bytes) if exports::is_payee_export(&exports::decode(&bytes)) => found += 1,
            Ok(_) => {}
            Err(error) => {
                tracing::warn!(target: logging::IMPORT, kind = ?error.kind(), "a CSV file of the folder cannot be read");
                unopened = true;
            }
        }
    }
    match (found, csv.is_empty(), unopened) {
        (1, _, _) => Ok(()),
        (0, true, _) => Err(ImportError::NoPayeeExport),
        (0, false, true) => Err(ImportError::PayeeExportUnreadable),
        (0, false, false) => Err(ImportError::NotAPayeeExport),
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
