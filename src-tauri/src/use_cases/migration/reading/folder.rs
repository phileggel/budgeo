//! The migration's folder: the one the owner chose, which the migration reads and no other, and
//! what its files held when the preview read them (IMP-022).

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use jiff::civil::Date;

use super::account_export::{AccountExport, ExportRefusal, read_account_export};
use super::decode;
use super::payee_export::{ExportPayee, is_payee_export, read_payee_export};
use super::reports::{
    ReportCategory, ReportGroup, is_account_group_report, is_category_report,
    read_account_group_report, read_category_report,
};
use crate::context::accounts::domain::{Language, name_key_of};
use crate::logging;
use crate::use_cases::migration::accounts::tried_exports;
use crate::use_cases::migration::transactions::invalid_transaction;
use crate::use_cases::migration::{
    FolderProblem, MigrationError, MigrationProgress, MigrationRefusal, MigrationRefusalReason,
    count_of,
};

/// What the migration's files held, by file name: a digest of each, none for a file that could
/// not be opened. It lives no longer than Budgeo runs, so the digest need not outlive it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderContents(BTreeMap<OsString, Option<u64>>);

impl FolderContents {
    pub(super) fn add(&mut self, name: OsString, bytes: Option<&[u8]>) {
        let digest = bytes.map(|bytes| {
            let mut hasher = DefaultHasher::new();
            bytes.hash(&mut hasher);
            hasher.finish()
        });
        self.0.insert(name, digest);
    }
}

/// The folder the owner chose last, with what its last preview read; none of either at first.
#[derive(Default)]
pub struct MigrationFolder(Mutex<Chosen>);

#[derive(Default, Clone)]
struct Chosen {
    folder: Option<PathBuf>,
    previewed: Option<Arc<ReadFolder>>,
}

impl MigrationFolder {
    fn lock(&self) -> MutexGuard<'_, Chosen> {
        // A panic while a folder was being set leaves a whole path or none: still usable.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Another folder, or the same one chosen again: its preview is to be read.
    pub(crate) fn choose(&self, folder: PathBuf) {
        *self.lock() = Chosen {
            folder: Some(folder),
            previewed: None,
        };
    }

    pub(crate) fn chosen(&self) -> Option<PathBuf> {
        self.lock().folder.clone()
    }

    /// What the preview of `folder` read, unless the owner chose another one meanwhile.
    pub(crate) fn previewed(&self, folder: &PathBuf, read: ReadFolder) {
        let mut chosen = self.lock();
        if chosen.folder.as_ref() == Some(folder) {
            chosen.previewed = Some(Arc::new(read));
        }
    }

    /// The folder to migrate with what its preview read; none of the latter when it has none.
    pub(crate) fn to_migrate(&self) -> Option<(PathBuf, Option<Arc<ReadFolder>>)> {
        let chosen = self.lock().clone();
        Some((chosen.folder?, chosen.previewed))
    }
}

/// An account export the migration read, by its own name: its file's name without its extension
/// (IMP-040).
struct Read {
    stem: String,
    /// The account's name the export gives, when it can be found.
    given: Option<String>,
    export: Result<AccountExport, ExportRefusal>,
}

/// What the migration reads in its folder (IMP-010): every account export it can read, the
/// others refused.
#[derive(Clone)]
pub(in crate::use_cases::migration) struct Folder {
    pub exports: Vec<AccountExport>,
    pub refused: Vec<MigrationRefusal>,
    /// The names of the accounts whose export is refused, as ACC-020 compares them (IMP-030,
    /// IMP-300).
    pub refused_names: HashSet<String>,
    pub report: Vec<ReportGroup>,
    pub categories: Vec<ReportCategory>,
    pub payees: Vec<ExportPayee>,
    /// The account exports the folder holds, those refused among them.
    pub account_export_count: u32,
}

/// What the preview read in the folder: what its files held, and what the migration then brings.
#[derive(Clone)]
pub struct ReadFolder {
    pub(in crate::use_cases::migration) contents: FolderContents,
    pub(in crate::use_cases::migration) folder: Folder,
}

/// The folder's account exports: those read, and those IMP-030, IMP-060 and IMP-300 refuse.
#[derive(Default)]
pub(in crate::use_cases::migration) struct ReadExports {
    pub exports: Vec<AccountExport>,
    pub refused: Vec<MigrationRefusal>,
    pub refused_names: HashSet<String>,
}

/// IMP-040: the account's name in an export, even one damaged further on.
fn name_given(text: &str) -> Option<String> {
    let (_, account) = text.split_once("<COMPTE>")?;
    let (_, name) = account.split_once("<LIBELLE>")?;
    Some(name.split_once("</LIBELLE>")?.0.trim().to_owned())
}

/// IMP-030, IMP-060, IMP-300: the exports read, the refused and the repeated set aside.
fn set_aside(files: Vec<Read>) -> ReadExports {
    let mut read = ReadExports::default();
    let mut seen: HashSet<String> = HashSet::new();
    for Read {
        stem,
        given,
        export,
    } in files
    {
        let reason = match export {
            Err(refusal) => {
                read.refused_names.insert(name_key_of(&stem));
                read.refused_names.extend(given.as_deref().map(name_key_of));
                match refusal {
                    ExportRefusal::Unreadable { line } => {
                        MigrationRefusalReason::Unreadable { line }
                    }
                    ExportRefusal::NotAnAccountExport => MigrationRefusalReason::NotAnAccountExport,
                    ExportRefusal::FileUnreadable => MigrationRefusalReason::FileUnreadable,
                }
            }
            Ok(export) if !seen.insert(name_key_of(&export.name)) => {
                MigrationRefusalReason::NameRepeated
            }
            Ok(export) => match invalid_transaction(&export) {
                Some(line) => {
                    read.refused_names.insert(name_key_of(&stem));
                    read.refused_names.insert(name_key_of(&export.name));
                    MigrationRefusalReason::InvalidTransaction { line }
                }
                None => {
                    read.exports.push(export);
                    continue;
                }
            },
        };
        // IMP-135: a refused account export is named by its own name.
        read.refused.push(MigrationRefusal::named(stem, reason));
    }
    read
}

/// The folder's files as they were on the disk at one moment.
pub(in crate::use_cases::migration) struct Files {
    /// Each file's path, its extension in lower case and its content, none when it could not be
    /// opened; by path.
    pub files: Vec<(PathBuf, String, Option<Vec<u8>>)>,
    pub contents: FolderContents,
}

/// IMP-010: the folder's `.xml`, `.txt` and `.csv` files, read once.
pub(in crate::use_cases::migration) fn read_files(folder: &Path) -> Result<Files, MigrationError> {
    // backend-rules: a path from outside is canonicalised, and read only where it points.
    let folder = std::fs::canonicalize(folder).map_err(unreadable_folder)?;
    let mut read = Files {
        files: Vec::new(),
        contents: FolderContents::default(),
    };
    for entry in std::fs::read_dir(&folder).map_err(unreadable_folder)? {
        let path = entry.map_err(unreadable_folder)?.path();
        let extension = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if !path.is_file() || !["xml", "txt", "csv"].contains(&extension.as_str()) {
            continue;
        }
        let bytes = std::fs::read(&path)
            .inspect_err(|error| {
                tracing::warn!(target: logging::MIGRATION, kind = ?error.kind(), extension, "a file of the folder cannot be read");
            })
            .ok();
        read.contents.add(
            path.file_name().unwrap_or_default().to_owned(),
            bytes.as_deref(),
        );
        read.files.push((path, extension, bytes));
    }
    read.files.sort();
    Ok(read)
}

/// IMP-010, IMP-020: the folder's account exports, by file name, its one account group report,
/// its one category report and its one payee export; every problem at once when it cannot be
/// used. `progress` says how many account exports were read (IMP-140).
pub(in crate::use_cases::migration) fn read_folder(
    files: Files,
    language: Language,
    today: Date,
    mut progress: impl FnMut(MigrationProgress),
) -> Result<Folder, MigrationError> {
    let mut xml = Vec::new();
    let mut csv: Vec<Option<String>> = Vec::new();
    let mut reports: Vec<String> = Vec::new();
    let mut category_reports: Vec<String> = Vec::new();
    for (path, extension, bytes) in files.files {
        if extension == "xml" {
            xml.push((path, bytes));
            continue;
        }
        let text = bytes.as_deref().map(decode);
        match text {
            text if extension == "csv" => csv.push(text),
            Some(text) if is_account_group_report(&text) => reports.push(text),
            Some(text) if is_category_report(&text) => category_reports.push(text),
            _ => {}
        }
    }
    let mut problems = Vec::new();
    let count = count_of(xml.len());
    let mut done = 0;
    let read: Vec<Read> = xml
        .into_iter()
        .map(|(path, bytes)| {
            let stem = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default();
            let text = bytes.as_deref().map(decode);
            let export = match &text {
                Some(text) => read_account_export(&stem, text),
                None => Err(ExportRefusal::FileUnreadable),
            };
            let given = text.as_deref().and_then(name_given);
            done += 1;
            progress(MigrationProgress { done, count });
            Read {
                stem,
                given,
                export,
            }
        })
        .collect();
    // XML files none of which is an account export: the folder holds none.
    let no_export = read
        .iter()
        .all(|read| read.export == Err(ExportRefusal::NotAnAccountExport));
    let ReadExports {
        exports,
        mut refused,
        refused_names,
    } = set_aside(read);
    let report = one_of(
        &reports,
        read_account_group_report,
        [
            FolderProblem::NoAccountGroupReport,
            FolderProblem::SeveralAccountGroupReports,
            FolderProblem::AccountGroupReportUnreadable,
        ],
    );
    let tried = tried_exports(
        &exports,
        report.as_deref().unwrap_or_default(),
        language,
        today,
    );
    if no_export {
        problems.push(FolderProblem::NoAccountExport);
    } else {
        problems.extend(tried.problem);
    }
    let categories = one_of(
        &category_reports,
        read_category_report,
        [
            FolderProblem::NoCategoryReport,
            FolderProblem::SeveralCategoryReports,
            FolderProblem::CategoryReportUnreadable,
        ],
    );
    let payees = payee_export(&csv);
    problems.extend(report.as_ref().err());
    problems.extend(categories.as_ref().err());
    problems.extend(payees.as_ref().err());
    match (report, categories, payees) {
        (Ok(report), Ok(categories), Ok(payees)) if problems.is_empty() => Ok(Folder {
            exports,
            refused,
            refused_names,
            report,
            categories,
            payees,
            account_export_count: count,
        }),
        _ if no_export => Err(MigrationError::FolderUnusable {
            problems,
            account_export_count: 0,
            refused_export_count: 0,
            refused: Vec::new(),
        }),
        _ => {
            let refused_export_count = count_of(refused.len() + tried.unplaced);
            refused.extend(tried.refused);
            Err(MigrationError::FolderUnusable {
                problems,
                account_export_count: count,
                refused_export_count,
                refused,
            })
        }
    }
}

/// IMP-020: the folder's one report of a kind, read; the problem when it is missing, when there
/// are several, or when it cannot be read, in this order.
fn one_of<R>(
    found: &[String],
    read: fn(&str) -> Option<R>,
    [missing, several, unreadable]: [FolderProblem; 3],
) -> Result<R, FolderProblem> {
    match found {
        [] => Err(missing),
        [one] => read(one).ok_or(unreadable),
        _ => Err(several),
    }
}

/// IMP-020: the payees of the folder's one payee export among its `.csv` files, known by its
/// columns. With none: a CSV file that cannot be opened makes it unreadable, else one that is
/// not it makes it not a payee export. Its content that cannot be read makes it unreadable.
fn payee_export(csv: &[Option<String>]) -> Result<Vec<ExportPayee>, FolderProblem> {
    let found: Vec<String> = csv
        .iter()
        .flatten()
        .filter(|text| is_payee_export(text))
        .cloned()
        .collect();
    let missing = if csv.is_empty() {
        FolderProblem::NoPayeeExport
    } else if csv.contains(&None) {
        FolderProblem::PayeeExportUnreadable
    } else {
        FolderProblem::NotAPayeeExport
    };
    one_of(
        &found,
        read_payee_export,
        [
            missing,
            FolderProblem::SeveralPayeeExports,
            FolderProblem::PayeeExportUnreadable,
        ],
    )
}

/// IMP-020: the folder cannot be read; the log says why, never where (the path names the
/// owner's files).
fn unreadable_folder(error: std::io::Error) -> MigrationError {
    tracing::warn!(target: logging::MIGRATION, kind = ?error.kind(), "the migration's folder cannot be read");
    MigrationError::FolderUnusable {
        problems: vec![FolderProblem::FolderUnreadable],
        account_export_count: 0,
        refused_export_count: 0,
        refused: Vec::new(),
    }
}

#[cfg(test)]
#[path = "folder_tests.rs"]
mod tests;
