//! The import of the former software's account groups and accounts (`core/import.md`, IMP),
//! through the accounts context's public surface. The exports' formats: `exports.rs`.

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
    AccountGroupId, AccountId, Language, NewAccount, name_key_of,
};
use crate::context::accounts::error::{AccountsError, Refusal};
use crate::context::accounts::repository::AccountsRepository;
use crate::context::accounts::service::AccountsService;
use crate::logging;
use exports::{AccountExport, ExportRefusal, ReportGroup};

/// Why the import was refused before it changed anything (IMP-020), or stopped (IMP-100).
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
    /// No folder was chosen before the import (IMV-120).
    #[error("no folder chosen")]
    NoFolderChosen,
    /// The accounts could not be read; nothing was created (IMP-100).
    #[error("storage failure")]
    StorageFailure,
}

/// Why an account export, an account or an account group was refused (IMP-030, IMP-060,
/// IMP-090), or not created (IMP-100).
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
    CreationFailed,
}

/// One thing the import refused: an account export by its file's name, or an account or
/// account group by its name.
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

/// Imports the account groups and accounts of the folder's exports (IMP-010 to IMP-140).
pub async fn import_former_software<R: AccountsRepository>(
    accounts: &AccountsService<R>,
    folder: &Path,
    language: Language,
    today: NaiveDate,
    mut progress: impl FnMut(ImportProgress),
) -> Result<ImportResult, ImportError> {
    let (files, report) = read_folder(folder)?;
    let count = u32::try_from(files.len()).unwrap_or(u32::MAX);
    let mut done = 0;
    let mut step = |progress: &mut dyn FnMut(ImportProgress)| {
        done += 1;
        progress(ImportProgress { done, count });
    };
    // The import reads names and account groups only: no balance, so no transaction sums.
    let overview = accounts.accounts(&HashMap::new()).await.map_err(|error| {
        tracing::error!(target: logging::IMPORT, error = ?error, "the accounts cannot be read");
        ImportError::StorageFailure
    })?;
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
    let mut result = ImportResult::default();
    // IMP-020: XML files none of which is an account export: the folder holds none.
    if files
        .iter()
        .all(|read| read.export == Err(ExportRefusal::NotAnAccountExport))
    {
        return Err(ImportError::NoAccountExport);
    }

    // IMP-030, IMP-060: the exports read, the refused and the repeated set aside.
    let mut exports: Vec<(String, AccountExport)> = Vec::new();
    let mut refused_stems: HashSet<String> = HashSet::new();
    let mut seen: HashSet<String> = HashSet::new();
    for read in files {
        match read.export {
            Err(refusal) => {
                refused_stems.insert(name_key_of(&read.stem));
                result.refused.push(ImportRefusal {
                    what: read.file,
                    reason: match refusal {
                        ExportRefusal::Unreadable { line } => {
                            ImportRefusalReason::Unreadable { line }
                        }
                        ExportRefusal::NotAnAccountExport => {
                            ImportRefusalReason::NotAnAccountExport
                        }
                        ExportRefusal::FileUnreadable => ImportRefusalReason::FileUnreadable,
                    },
                });
                step(&mut progress);
            }
            Ok(export) if !seen.insert(name_key_of(&export.name)) => {
                result.refused.push(ImportRefusal {
                    what: read.file,
                    reason: ImportRefusalReason::NameRepeated,
                });
                step(&mut progress);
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
        let group = match group_named(accounts, &mut groups, &name, &mut result).await {
            Ok(group) => group,
            Err(reason) => {
                result.refused.push(ImportRefusal {
                    what: name,
                    reason: reason.clone(),
                });
                for account in listed {
                    if let Some(at) = position_of(&exports, &account) {
                        exports.remove(at);
                        step(&mut progress);
                    }
                    result.refused.push(ImportRefusal {
                        what: account,
                        reason: reason.clone(),
                    });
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
                    step(&mut progress);
                    exports.remove(at).1
                }
                None if refused_stems.contains(&name_key_of(&account)) => continue,
                None => AccountExport {
                    name: account,
                    earliest: None,
                },
            };
            if create(accounts, &export, &group, today, &mut existing, &mut result)
                .await
                .is_some()
            {
                result.created_open += 1;
            }
        }
    }

    // IMP-080: the accounts the report does not list, closed in To sort, by name.
    exports.sort_by(|(_, a), (_, b)| alphabetical(&a.name, &b.name));
    let mut to_sort: Option<AccountGroupId> = None;
    for (_, export) in exports {
        step(&mut progress);
        if existing.contains(&name_key_of(&export.name)) {
            result.already_there += 1;
            continue;
        }
        let group = match &to_sort {
            Some(group) => group.clone(),
            None => {
                let name = to_sort_name(language);
                match group_named(accounts, &mut groups, name, &mut result).await {
                    Ok(group) => {
                        to_sort = Some(group.clone());
                        group
                    }
                    Err(reason) => {
                        result.refused.push(ImportRefusal {
                            what: export.name,
                            reason,
                        });
                        continue;
                    }
                }
            }
        };
        if let Some(id) = create(accounts, &export, &group, today, &mut existing, &mut result).await
        {
            match accounts.close_account(&id).await {
                Ok(_) => result.created_to_sort += 1,
                Err(error) => {
                    tracing::error!(target: logging::IMPORT, error = ?error, "an imported account cannot be closed");
                    result.refused.push(ImportRefusal {
                        what: export.name,
                        reason: ImportRefusalReason::CreationFailed,
                    });
                }
            }
        }
    }
    Ok(result)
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

/// IMP-050: the existing account group of that name, the first in position, or a new one.
async fn group_named<R: AccountsRepository>(
    accounts: &AccountsService<R>,
    groups: &mut Vec<(AccountGroupId, String)>,
    name: &str,
    result: &mut ImportResult,
) -> Result<AccountGroupId, ImportRefusalReason> {
    let key = group_key(name);
    if let Some((id, _)) = groups.iter().find(|(_, n)| group_key(n) == key) {
        return Ok(id.clone());
    }
    match accounts.create_account_group(name).await {
        Ok((id, _)) => {
            result.account_groups_created += 1;
            groups.push((id.clone(), name.to_owned()));
            Ok(id)
        }
        Err(error) => Err(reason_of(&error)),
    }
}

/// IMP-060, IMP-070: an account created in its group, or none when it is already there or
/// refused.
async fn create<R: AccountsRepository>(
    accounts: &AccountsService<R>,
    export: &AccountExport,
    group: &AccountGroupId,
    today: NaiveDate,
    existing: &mut HashSet<String>,
    result: &mut ImportResult,
) -> Option<AccountId> {
    let key = name_key_of(&export.name);
    if existing.contains(&key) {
        result.already_there += 1;
        return None;
    }
    let account = NewAccount {
        name: export.name.clone(),
        account_group_id: group.clone(),
        holder_ids: vec![],
        opening_date: Some(export.earliest.unwrap_or(today)),
        ..NewAccount::default()
    };
    match accounts.create_account(account, today).await {
        Ok((id, _)) => {
            existing.insert(key);
            Some(id)
        }
        Err(error) => {
            result.refused.push(ImportRefusal {
                what: export.name.clone(),
                reason: reason_of(&error),
            });
            None
        }
    }
}

/// IMP-090: a name ACC-020 refuses gives its reason; any other failure is a creation that
/// failed (IMP-100).
fn reason_of(error: &AccountsError) -> ImportRefusalReason {
    match error {
        AccountsError::Refused { refusals } if refusals.contains(&Refusal::NameEmpty) => {
            ImportRefusalReason::NameEmpty
        }
        AccountsError::Refused { refusals } if refusals.contains(&Refusal::NameTooLong) => {
            ImportRefusalReason::NameTooLong
        }
        // The repository logged it where it failed.
        AccountsError::StorageFailure => ImportRefusalReason::CreationFailed,
        _ => {
            // The error's kind only: an `AccountsError` holds no name or amount.
            tracing::warn!(target: logging::IMPORT, error = ?error, "an account or an account group is not created");
            ImportRefusalReason::CreationFailed
        }
    }
}

/// IMP-010, IMP-020: the folder's account exports, read, by file name, and its one account
/// group report.
fn read_folder(folder: &Path) -> Result<(Vec<Read>, Vec<ReportGroup>), ImportError> {
    // backend-rules: a path from outside is canonicalised, and read only where it points.
    let folder = std::fs::canonicalize(folder).map_err(unreadable_folder)?;
    let entries = std::fs::read_dir(&folder).map_err(unreadable_folder)?;
    let mut xml: Vec<PathBuf> = Vec::new();
    let mut reports: Vec<String> = Vec::new();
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
            "txt" => match std::fs::read(&path) {
                Ok(bytes) => {
                    let text = exports::decode(&bytes);
                    if exports::is_account_group_report(&text) {
                        reports.push(text);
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
        [one] => exports::read_account_group_report(one),
        _ => return Err(ImportError::SeveralAccountGroupReports),
    };
    xml.sort();
    let files = xml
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
    Ok((files, report))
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
