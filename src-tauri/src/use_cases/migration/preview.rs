//! The migration's preview (IMP-018): what it would bring, and what Budgeo holds, saving nothing.

use std::path::Path;

use jiff::civil::Date;
use serde::Serialize;
use specta::Type;

use super::reading::folder::{FolderContents, read_files, read_folder};
use super::{Domains, MigrationError, MigrationProgress, MigrationResult, stage};
use crate::context::accounts::domain::{AccountBook, Amount, Language};
use crate::context::accounts::repository::AccountsRepository;
use crate::context::categories::repository::CategoriesRepository;
use crate::context::payees::repository::PayeesRepository;
use crate::context::transactions::repository::TransactionsRepository;

/// What the migration of the folder would do (IMP-018).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct MigrationPreview {
    /// Each account it would create, in the order it would, closed ones last.
    pub accounts: Vec<PreviewAccount>,
    /// The result it would have.
    pub result: MigrationResult,
    /// The moves between two accounts whose other side is in no account it brings (IMP-330).
    pub one_sided: Vec<PreviewMove>,
    /// The moves between two accounts that several transactions could match (IMP-390).
    pub several: Vec<PreviewChoice>,
    /// What Budgeo holds and the migration would erase; none when Budgeo is empty (IMP-012).
    pub holdings: Option<Holdings>,
}

/// An account the migration would create.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PreviewAccount {
    pub account_name: String,
    pub transaction_count: u32,
}

/// A transaction the exports mark as a move between two accounts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PreviewMove {
    pub account_name: String,
    pub transaction_date: Date,
    pub amount: Amount,
    pub payee_name: Option<String>,
    pub note: Option<String>,
}

/// A move between two accounts, and the transactions that could be its other side (IMP-310).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PreviewChoice {
    pub transaction: PreviewMove,
    pub candidates: Vec<PreviewMove>,
}

/// What a Budgeo that is not empty holds (IMP-012).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
pub struct Holdings {
    pub account_count: u32,
    pub transaction_count: u32,
}

impl Holdings {
    /// None when Budgeo is empty (IMP-012).
    pub(super) fn of(book: &AccountBook, transaction_count: u32) -> Option<Self> {
        (!book.is_budgeo_empty(transaction_count)).then(|| Self {
            account_count: u32::try_from(book.account_count()).unwrap_or(u32::MAX),
            transaction_count,
        })
    }
}

/// Reads the folder and plans its migration, in a Budgeo emptied when it is not empty, and saves
/// nothing (IMP-018); with what its files held, which the migration compares (IMP-022).
pub async fn preview_migration<A, C, P, T>(
    domains: Domains<'_, A, C, P, T>,
    folder: &Path,
    language: Language,
    today: Date,
    progress: impl FnMut(MigrationProgress),
) -> Result<(MigrationPreview, FolderContents), MigrationError>
where
    A: AccountsRepository,
    C: CategoriesRepository,
    P: PayeesRepository,
    T: TransactionsRepository,
{
    let files = read_files(folder)?;
    let contents = files.contents.clone();
    let folder = read_folder(files, language, today, progress)?;
    // The plan is dropped unsaved.
    let staged = stage(&domains, folder, language, today, true, |_| {}).await?;
    let preview = MigrationPreview {
        accounts: staged.brought,
        result: staged.result,
        one_sided: staged.unlinked.one_sided,
        several: staged.unlinked.several,
        holdings: staged.holdings,
    };
    Ok((preview, contents))
}
