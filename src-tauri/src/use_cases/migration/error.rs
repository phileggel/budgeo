//! Why the migration is refused or fails (the accounts contract's `MigrationError`).

use serde::Serialize;
use specta::Type;

use super::MigrationRefusal;
use super::answers::NewAccountRefusal;

/// Why the migration or its preview was refused before it changed anything (IMP-014, IMP-020,
/// IMP-022, IMP-365), or could not finish (IMP-200).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type, thiserror::Error)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum MigrationError {
    /// Every problem of the folder, with the account exports it holds, those of them that are
    /// refused, and what is refused (IMP-020).
    #[error("folder unusable: {problems:?}")]
    FolderUnusable {
        problems: Vec<FolderProblem>,
        account_export_count: u32,
        refused_export_count: u32,
        refused: Vec<MigrationRefusal>,
    },
    /// A file of the folder is no longer what the preview read, or no preview read it (IMP-022).
    #[error("folder changed")]
    FolderChanged,
    /// Budgeo is not empty, and the owner did not confirm that it is emptied (IMP-014).
    #[error("Budgeo is not empty")]
    NotEmpty,
    /// The name of a new account the owner gave is refused (IMP-365): every one of them.
    #[error("new account refused")]
    NewAccountRefused { refusals: Vec<NewAccountRefusal> },
    /// An answer names a move, an account, an account group or a category that the preview does
    /// not offer (IMP-360, IMP-365, IMP-370, IMP-390).
    #[error("unknown answer")]
    UnknownAnswer,
    /// No folder was chosen, or, for the owner's answers, no preview read the one chosen.
    #[error("no folder chosen")]
    NoFolderChosen,
    /// A creation or a removal failed, or the stored data could not be read: nothing changed
    /// (IMP-200).
    #[error("storage failure")]
    StorageFailure,
}

/// One thing that makes the folder unusable (IMP-020).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum FolderProblem {
    /// The folder does not exist or cannot be read.
    FolderUnreadable,
    NoAccountExport,
    /// It holds account exports, and the migration can bring none of them.
    NoUsableAccountExport,
    /// No account export the migration can bring holds a transaction.
    NoTransaction,
    NoAccountGroupReport,
    SeveralAccountGroupReports,
    /// The account group report has no column headings.
    AccountGroupReportUnreadable,
    NoCategoryReport,
    SeveralCategoryReports,
    /// The category report holds a line the migration cannot read.
    CategoryReportUnreadable,
    NoPayeeExport,
    SeveralPayeeExports,
    /// The payee export cannot be opened, or its content cannot be read.
    PayeeExportUnreadable,
    /// The folder's CSV files are not the payee export.
    NotAPayeeExport,
}
