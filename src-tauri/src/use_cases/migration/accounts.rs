//! The migration of the account groups and the accounts (IMP-040 to IMP-090, IMP-140).

use std::collections::{HashMap, HashSet};

use jiff::civil::Date;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use super::answers::Investment;
use super::preview::PreviewAccount;
use super::reading::account_export::{AccountExport, FiledTransaction};
use super::reading::folder::{Folder, ReadExports};
use super::reading::reports::ReportGroup;
use super::{
    FolderProblem, MigrationProgress, MigrationRefusal, MigrationRefusalReason, MigrationResult,
};
use crate::context::accounts::domain::{
    AccountBook, AccountGroupId, AccountId, AccountType, Language, NewAccount, name_key_of,
};
use crate::context::accounts::error::{AccountsError, Refusal as AccountsRefusal};
use crate::context::accounts::service::Publications;

/// What the plan of the accounts gives the rest of the migration.
#[derive(Default)]
pub(super) struct PlannedAccounts {
    /// Each write's facts, in order, with the account they touch.
    pub publications: Publications,
    /// IMP-190's transactions.
    pub filed: Vec<FiledTransaction>,
    /// Each account export whose account was created, with that account, in the order the
    /// migration went through them (IMP-210).
    pub placed: Vec<(AccountId, AccountExport)>,
    /// Each account created, in that order, with its number of transactions (IMP-018).
    pub brought: Vec<PreviewAccount>,
    /// An answer gives a new account an account group the book does not hold (IMP-365).
    pub unknown_group: bool,
}

/// What the accounts are planned from: the folder's exports and report, and the accounts the owner
/// attached a wording to (IMP-360).
pub(super) struct GivenAccounts {
    pub read: ReadExports,
    pub report: Vec<ReportGroup>,
    pub investments: Vec<Investment>,
}

/// The accounts the migration would create from the folder, in its order, with the book that
/// holds them: one of its own, whose other account groups are those of the first start.
pub(super) fn tried(
    folder: &Folder,
    language: Language,
    today: Date,
) -> Result<(AccountBook, Vec<(AccountId, String)>), AccountsError> {
    let mut book = AccountBook::default();
    book.first_start(language);
    // What an account is created from: its transactions are not.
    let exports = folder.exports.iter().map(|export| AccountExport {
        name: export.name.clone(),
        earliest: export.earliest,
        ..AccountExport::default()
    });
    let given = GivenAccounts {
        read: ReadExports {
            exports: exports.collect(),
            refused: Vec::new(),
            refused_names: folder.refused_names.clone(),
        },
        report: folder.report.clone(),
        investments: Vec::new(),
    };
    let planned = plan_accounts(
        &mut book,
        given,
        language,
        today,
        |_| {},
        &mut MigrationResult::default(),
    )?;
    let placed = planned.placed.into_iter();
    Ok((book, placed.map(|(id, e)| (id, e.name)).collect()))
}

/// The account exports read that make the folder unusable (IMP-020).
pub(super) struct UnusableExports {
    pub problem: FolderProblem,
    /// The refusals to show: the exports', or also the accounts' and the account groups' (IMV-540).
    pub refused: Vec<MigrationRefusal>,
    /// How many of the exports the migration cannot bring (IMV-090).
    pub unplaced: usize,
}

/// IMP-020, IMP-090: whether the account exports read make the folder unusable:
/// the migration can create the account of none of them, or those it can create have no
/// transaction. None when one brings a transaction. The names are tried on a book of their
/// own, whose account groups are those of the report, when it was read.
pub(super) fn unusable_exports(
    exports: &[AccountExport],
    report: &[ReportGroup],
    language: Language,
    today: Date,
) -> Option<UnusableExports> {
    let mut result = MigrationResult::default();
    let names: HashSet<String> = exports.iter().map(|e| name_key_of(&e.name)).collect();
    let of_an_export = |name: &str| names.contains(&name_key_of(name));
    let given = GivenAccounts {
        read: ReadExports {
            exports: exports.to_vec(),
            ..ReadExports::default()
        },
        report: report.to_vec(),
        investments: Vec::new(),
    };
    let planned = plan_accounts(
        &mut AccountBook::default(),
        given,
        language,
        today,
        |_| {},
        &mut result,
    );
    match planned {
        // An account the report lists with no export makes no export usable.
        Ok(planned) if !planned.placed.iter().any(|(_, e)| of_an_export(&e.name)) => {
            result.refused.retain(|refused| of_an_export(&refused.what));
            Some(UnusableExports {
                problem: FolderProblem::NoUsableAccountExport,
                refused: result.refused,
                unplaced: exports.len(),
            })
        }
        // An account with no export has no transaction. IMV-540 shows every refusal, an account
        // group's too: it can be why an export that holds transactions is not brought.
        Ok(planned)
            if planned
                .placed
                .iter()
                .all(|(_, e)| e.transactions.is_empty()) =>
        {
            let placed = planned.placed.iter();
            let placed = placed.filter(|(_, e)| of_an_export(&e.name)).count();
            Some(UnusableExports {
                problem: FolderProblem::NoTransaction,
                refused: result.refused,
                unplaced: exports.len() - placed,
            })
        }
        // A creation that failed is the migration's to report (IMP-200).
        _ => None,
    }
}

/// IMP-040 to IMP-090, IMP-140, IMP-360 on the account book, which holds no account.
pub(super) fn plan_accounts(
    book: &mut AccountBook,
    given: GivenAccounts,
    language: Language,
    today: Date,
    mut progress: impl FnMut(MigrationProgress),
    result: &mut MigrationResult,
) -> Result<PlannedAccounts, AccountsError> {
    let GivenAccounts {
        read:
            ReadExports {
                mut exports,
                refused,
                refused_names,
            },
        report,
        investments,
    } = given;
    let mut done = u32::try_from(refused.len()).unwrap_or(u32::MAX);
    let count = done.saturating_add(u32::try_from(exports.len()).unwrap_or(u32::MAX));
    if done > 0 {
        progress(MigrationProgress { done, count });
    }
    let mut step = || {
        done += 1;
        progress(MigrationProgress { done, count });
    };
    result.refused.extend(refused);
    let (new_investments, mut attached): (Vec<Investment>, Vec<Investment>) = investments
        .into_iter()
        .partition(|investment| investment.account_group.is_some());
    let mut plan = AccountsPlan {
        book,
        today,
        result,
        publications: Vec::new(),
        placed: Vec::new(),
        brought: Vec::new(),
        holding: HashSet::new(),
        failure: None,
    };
    // The migration reads account groups only: no balance, so no transaction sums.
    let mut groups: Vec<(AccountGroupId, String)> = plan
        .book
        .overview(&HashMap::new())
        .account_groups
        .into_iter()
        .map(|g| (g.account_group_id, g.name))
        .collect();

    // IMP-190: the transactions of the exports IMP-030, IMP-060 and IMP-300 do not refuse.
    let filed: Vec<FiledTransaction> = exports.iter().flat_map(AccountExport::filed).collect();

    // IMP-050, IMP-070: the report's account groups, then its accounts in its order;
    // a name the report lists twice is taken once.
    let mut listed_seen: HashSet<String> = HashSet::new();
    for ReportGroup {
        name,
        accounts: mut listed,
    } in report
    {
        listed.retain(|account| listed_seen.insert(name_key_of(account)));
        let group = match plan.group_named(&mut groups, &name) {
            Ok(group) => group,
            Err(reason) => {
                plan.refuse(name, reason);
                for account in listed {
                    if let Some(at) = position_of(&exports, &account) {
                        exports.remove(at);
                        step();
                    }
                    plan.refuse(account, MigrationRefusalReason::AccountGroupRefused);
                }
                continue;
            }
        };
        for account in listed {
            if let Some(at) = position_of(&exports, &account) {
                step();
                plan.place(exports.remove(at), &group, savings_by_name(&name));
            } else if let Some(at) = attached
                .iter()
                .position(|one| name_key_of(&one.export.name) == name_key_of(&account))
            {
                plan.place_investment(attached.remove(at).export, &group);
            } else if !refused_names.contains(&name_key_of(&account)) {
                // An account the report lists with no export in the folder has no transaction.
                let export = AccountExport {
                    name: account,
                    ..AccountExport::default()
                };
                plan.place(export, &group, savings_by_name(&name));
            }
        }
    }

    plan.place_unlisted(&mut groups, exports, language, step);
    let unknown_group = !plan.place_new(&groups, new_investments);
    if let Some(failure) = plan.failure {
        return Err(failure);
    }
    plan.result.account_groups = u32::try_from(plan.holding.len()).unwrap_or(u32::MAX);
    Ok(PlannedAccounts {
        publications: plan.publications,
        filed,
        placed: plan.placed,
        brought: plan.brought,
        unknown_group,
    })
}

/// The account book as the migration changes it, with its result and its facts.
struct AccountsPlan<'a> {
    book: &'a mut AccountBook,
    today: Date,
    result: &'a mut MigrationResult,
    publications: Publications,
    placed: Vec<(AccountId, AccountExport)>,
    brought: Vec<PreviewAccount>,
    /// The account groups that hold an account created (IMP-130).
    holding: HashSet<AccountGroupId>,
    /// A creation that failed: the migration stops (IMP-200).
    failure: Option<AccountsError>,
}

impl AccountsPlan<'_> {
    fn refuse(&mut self, what: String, reason: MigrationRefusalReason) {
        self.result
            .refused
            .push(MigrationRefusal::named(what, reason));
    }

    /// The reason of a refused creation; a creation that failed is kept to stop the migration.
    fn reason(&mut self, error: AccountsError) -> MigrationRefusalReason {
        account_reason(error).unwrap_or_else(|failure| {
            self.failure.get_or_insert(failure);
            MigrationRefusalReason::NameEmpty
        })
    }

    /// IMP-050: the existing account group of that name, the first in position, or a new one.
    fn group_named(
        &mut self,
        groups: &mut Vec<(AccountGroupId, String)>,
        name: &str,
    ) -> Result<AccountGroupId, MigrationRefusalReason> {
        let key = group_key(name);
        if let Some((id, _)) = groups.iter().find(|(_, n)| group_key(n) == key) {
            return Ok(id.clone());
        }
        let (id, facts) = match self.book.create_account_group(name) {
            Ok(created) => created,
            Err(error) => return Err(self.reason(error)),
        };
        self.publications.push((None, facts));
        groups.push((id.clone(), name.to_owned()));
        Ok(id)
    }

    /// IMP-070: the account of an export, created in its group, with its account type when
    /// IMP-075 gives one (ACC-150's default otherwise); none when it is refused.
    fn create(
        &mut self,
        export: &AccountExport,
        group: &AccountGroupId,
        account_type: Option<AccountType>,
    ) -> Option<AccountId> {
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
                self.publications.push((Some(id.clone()), facts));
                self.result.accounts_created += 1;
                self.holding.insert(group.clone());
                self.brought.push(PreviewAccount {
                    account_name: export.name.clone(),
                    transaction_count: u32::try_from(export.transactions.len()).unwrap_or(u32::MAX),
                });
                Some(id)
            }
            Err(error) => {
                let reason = self.reason(error);
                self.refuse(export.name.clone(), reason);
                None
            }
        }
    }

    /// An account created in its group, with what its export brings; nothing when it is refused.
    fn place(
        &mut self,
        export: AccountExport,
        group: &AccountGroupId,
        account_type: Option<AccountType>,
    ) -> bool {
        let Some(id) = self.create(&export, group, account_type) else {
            return false;
        };
        self.placed.push((id, export));
        true
    }

    /// IMP-360: an account the owner attached a wording to.
    fn place_investment(&mut self, export: AccountExport, group: &AccountGroupId) {
        let name = export.name.clone();
        if self.place(export, group, Some(AccountType::Investment)) {
            self.result.investments.push(name);
        }
    }

    /// IMP-360: the new accounts the owner gave, each in the account group of its name; false
    /// when one has none.
    fn place_new(
        &mut self,
        groups: &[(AccountGroupId, String)],
        investments: Vec<Investment>,
    ) -> bool {
        let mut known = true;
        for Investment {
            export,
            account_group,
        } in investments
        {
            let key = account_group.as_deref().map(group_key);
            let group = groups.iter().find(|(_, name)| Some(group_key(name)) == key);
            match group {
                Some((group, _)) => self.place_investment(export, group),
                None => known = false,
            }
        }
        known
    }

    /// IMP-080: the accounts the report does not list, closed in To sort, by name.
    fn place_unlisted(
        &mut self,
        groups: &mut Vec<(AccountGroupId, String)>,
        mut exports: Vec<AccountExport>,
        language: Language,
        mut step: impl FnMut(),
    ) {
        exports.sort_by(|a, b| alphabetical(&a.name, &b.name));
        let mut to_sort: Option<AccountGroupId> = None;
        for export in exports {
            step();
            let group = match &to_sort {
                Some(group) => group.clone(),
                None => match self.group_named(groups, to_sort_name(language)) {
                    Ok(group) => {
                        to_sort = Some(group.clone());
                        group
                    }
                    Err(_) => {
                        self.refuse(export.name, MigrationRefusalReason::AccountGroupRefused);
                        continue;
                    }
                },
            };
            if let Some(id) = self.create(&export, &group, None) {
                match self.book.close_account(&id) {
                    Ok(((), facts)) => {
                        self.publications.push((Some(id.clone()), facts));
                        self.result.accounts_to_sort += 1;
                        self.placed.push((id, export));
                    }
                    // An account just created is open: ACC-280 admits its closing. Were it refused,
                    // the migration would stop (IMP-200).
                    Err(error) => {
                        self.failure.get_or_insert(error);
                    }
                }
            }
        }
    }
}

/// IMP-090: a name ACC-020 refuses gives its reason. Any other refusal is a creation that
/// failed, which stops the migration (IMP-200).
fn account_reason(error: AccountsError) -> Result<MigrationRefusalReason, AccountsError> {
    match &error {
        AccountsError::Refused { refusals } if refusals.contains(&AccountsRefusal::NameTooLong) => {
            Ok(MigrationRefusalReason::NameTooLong)
        }
        AccountsError::Refused { refusals } if refusals.contains(&AccountsRefusal::NameEmpty) => {
            Ok(MigrationRefusalReason::NameEmpty)
        }
        _ => Err(error),
    }
}

/// UXC-140's alphabetical order: letters first, an accented letter beside its letter, case
/// and accents deciding only between names otherwise the same.
pub(super) fn alphabetical(a: &str, b: &str) -> std::cmp::Ordering {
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

/// IMV-420: the account group a new investment starts with, the last one other than To sort; To
/// sort when there is no other. Empty with no account group, when no wording is asked about.
pub(super) fn proposed_group(account_groups: &[String], language: Language) -> String {
    let to_sort = group_key(to_sort_name(language));
    let others = account_groups.iter().rev();
    let mut others = others.filter(|group| group_key(group) != to_sort);
    let proposed = others.next().or(account_groups.last());
    proposed.cloned().unwrap_or_default()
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
pub(super) fn group_key(name: &str) -> String {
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

#[cfg(test)]
#[path = "accounts_tests.rs"]
mod tests;
