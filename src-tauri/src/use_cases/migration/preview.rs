//! The migration's preview (IMP-018): what it would bring, and what Budgeo holds, saving nothing.

use std::collections::HashSet;
use std::path::Path;

use jiff::civil::Date;
use serde::Serialize;
use specta::Type;

use super::accounts::proposed_group;
use super::answers::{MigrationAnswers, Settled, place, settle};
use super::categories::other_names;
use super::reading::folder::{ReadFolder, read_files, read_folder};
use super::transfers::Move;
use super::wordings::PreviewWording;
use super::{Bringing, Domains, MigrationError, MigrationProgress, MigrationResult, stage};
use crate::context::accounts::domain::{AccountBook, Amount, Language, name_key_of};
use crate::context::accounts::repository::AccountsRepository;
use crate::context::categories::domain::Kind;
use crate::context::categories::repository::CategoriesRepository;
use crate::context::payees::repository::PayeesRepository;
use crate::context::transactions::repository::TransactionsRepository;

/// What the migration of the folder would do with the owner's answers so far (IMP-018), and what
/// it asks them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct MigrationPreview {
    /// The account exports the folder holds, and those of them that are refused.
    pub account_export_count: u32,
    pub refused_export_count: u32,
    /// Each account it would create, in the order it would.
    pub accounts: Vec<PreviewAccount>,
    /// The result it would have.
    pub result: MigrationResult,
    /// The transfers between two accounts of the folder, among those of `result`.
    pub transfers_linked: u32,
    /// The moves that could have several other sides, answered or not (IMP-390).
    pub choices: Vec<PreviewChoice>,
    /// The wordings of the moves with no other side, answered or not (IMP-340).
    pub wordings: Vec<PreviewWording>,
    /// The accounts of the account group report a wording can be attached to (IMP-360).
    pub listed_accounts: Vec<String>,
    /// The account groups Budgeo would hold, in order (IMP-365).
    pub account_groups: Vec<String>,
    /// The one of them a new investment starts with (IMV-420).
    pub proposed_account_group: String,
    /// The categories Budgeo would hold, in the tree's order (IMP-370).
    pub categories: Vec<PreviewCategory>,
    /// The names of IMP-285's categories, whether Budgeo would hold them or not.
    pub other_expenses: String,
    pub other_income: String,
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
    /// Its place among them, by which an answer names it.
    pub position: u32,
    pub account_name: String,
    pub transaction_date: Date,
    pub amount: Amount,
    pub payee_name: Option<String>,
    pub note: Option<String>,
}

impl PreviewMove {
    pub(super) fn of(moves: &[Move<'_>], at: usize) -> Self {
        let one = &moves[at];
        Self {
            position: place(at),
            account_name: one.account_name.to_owned(),
            transaction_date: one.date,
            amount: Amount(one.amount),
            payee_name: one.payee.map(str::to_owned),
            note: one.note.map(str::to_owned),
        }
    }
}

/// A move between two accounts, and the transactions that could be its other side (IMP-390).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PreviewChoice {
    pub transaction: PreviewMove,
    pub candidates: Vec<PreviewMove>,
    /// The position of the candidate suggested (IMP-395).
    pub suggestion: Option<u32>,
}

/// A category Budgeo would hold after the migration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PreviewCategory {
    pub name: String,
    pub kind: Kind,
    /// The names from the top of its kind down to its own.
    pub path: Vec<String>,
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

/// Reads the folder and plans its migration with no answer (IMP-018); with what it read, which
/// the owner's answers are then planned on and the migration compares (IMP-022).
pub async fn preview_migration<A, C, P, T>(
    domains: Domains<'_, A, C, P, T>,
    folder: &Path,
    language: Language,
    today: Date,
    progress: impl FnMut(MigrationProgress),
) -> Result<(MigrationPreview, ReadFolder), MigrationError>
where
    A: AccountsRepository,
    C: CategoriesRepository,
    P: PayeesRepository,
    T: TransactionsRepository,
{
    let files = read_files(folder)?;
    let contents = files.contents.clone();
    let folder = read_folder(files, language, today, progress)?;
    let read = ReadFolder { contents, folder };
    let preview = preview_answers(
        domains,
        &read,
        &MigrationAnswers::default(),
        language,
        today,
    )
    .await?;
    Ok((preview, read))
}

/// Plans the migration of what the preview read with the owner's answers, in a Budgeo emptied
/// when it is not empty, and saves nothing (IMP-018).
pub async fn preview_answers<A, C, P, T>(
    domains: Domains<'_, A, C, P, T>,
    read: &ReadFolder,
    answers: &MigrationAnswers,
    language: Language,
    today: Date,
) -> Result<MigrationPreview, MigrationError>
where
    A: AccountsRepository,
    C: CategoriesRepository,
    P: PayeesRepository,
    T: TransactionsRepository,
{
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let account_export_count = read.folder.account_export_count;
    let settled = settle(read.folder.clone(), answers, language, today)?;
    let Settled {
        folder,
        investments,
        choices,
        wordings,
        listed_accounts,
        linked_count,
    } = settled;
    let bringing = Bringing {
        folder,
        investments,
    };
    // The plan is dropped unsaved.
    let staged = stage(&domains, bringing, language, today, true, |_| {}).await?;
    // Those refused as they were read, then those whose account is (IMP-030, IMP-090).
    let brought: HashSet<String> = staged
        .brought
        .iter()
        .map(|account| name_key_of(&account.account_name))
        .collect();
    let exports = read.folder.exports.iter();
    let unplaced = exports.filter(|export| !brought.contains(&name_key_of(&export.name)));
    let refused_export_count = count(read.folder.refused.len() + unplaced.count());
    let (other_expenses, other_income) = other_names(language);
    Ok(MigrationPreview {
        account_export_count,
        refused_export_count,
        accounts: staged.brought,
        result: staged.result,
        transfers_linked: count(linked_count),
        choices,
        wordings,
        listed_accounts,
        proposed_account_group: proposed_group(&staged.account_groups, language),
        account_groups: staged.account_groups,
        categories: staged.category_list,
        other_expenses: other_expenses.to_owned(),
        other_income: other_income.to_owned(),
        holdings: staged.holdings,
    })
}
