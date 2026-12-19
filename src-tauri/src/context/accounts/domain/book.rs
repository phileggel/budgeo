//! The account book: the aggregate that holds the account groups, banks, holders and
//! accounts, and applies the rules of `core/accounts.md` (ACC) to them.

use std::collections::HashMap;

use serde::Deserialize;
use specta::Type;

use super::account::Account;
use super::account_groups::AccountGroup;
use super::banks_and_holders::{Bank, Holder};
use super::read::{
    AccountGroupOverview, AccountGroupSummary, AccountLists, AccountOverview, AccountsOverview,
    BankSummary, HolderSummary, Totals, TransactionSums, ValuationOverview,
};
use super::rules::{clean_name, name_key};
use super::values::{AccountGroupId, AccountId, Fact, HolderId};
use crate::context::accounts::error::{AccountsError, EntityKind, Refusal};

/// What a change returns: its result and the facts it records, or why it is refused.
pub type Outcome<T> = Result<(T, Vec<Fact>), AccountsError>;

/// The interface's language, which names the first account groups and holder (ACC-030).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    Fr,
    En,
}

/// A stored value the domain cannot hold, named by its table and column: the repository
/// reports it as a storage failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unrestorable(pub &'static str);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountBook {
    pub(crate) account_groups: Vec<AccountGroup>,
    pub(crate) banks: Vec<Bank>,
    pub(crate) holders: Vec<Holder>,
    pub(crate) accounts: Vec<Account>,
}

/// One position among `count`, from 1 to `count` (ACC-060); any other is refused.
pub(super) fn check_position(position: u32, count: usize) -> Result<usize, AccountsError> {
    let index = (position as usize).wrapping_sub(1);
    if position == 0 || index >= count {
        return Err(AccountsError::PositionOutOfRange);
    }
    Ok(index)
}

pub(super) fn refused(refusal: Refusal) -> AccountsError {
    AccountsError::refused(refusal)
}

impl AccountBook {
    /// An account book as stored.
    pub fn restore(
        account_groups: Vec<AccountGroup>,
        banks: Vec<Bank>,
        holders: Vec<Holder>,
        accounts: Vec<Account>,
    ) -> Self {
        Self {
            account_groups,
            banks,
            holders,
            accounts,
        }
    }

    pub fn account(&self, id: &AccountId) -> Option<&Account> {
        self.accounts.iter().find(|account| &account.id == id)
    }

    pub(super) fn account_mut(&mut self, id: &AccountId) -> Result<&mut Account, AccountsError> {
        self.accounts
            .iter_mut()
            .find(|account| &account.id == id)
            .ok_or_else(|| AccountsError::not_found(EntityKind::Account))
    }

    /// A name ACC-020 admits among `others`, the names of the same kind but its own.
    pub(super) fn admit_name<'a>(
        raw: &str,
        mut others: impl Iterator<Item = &'a str>,
    ) -> Result<String, Refusal> {
        let name = clean_name(raw)?;
        let key = name_key(&name);
        if others.any(|other| name_key(other) == key) {
            return Err(Refusal::NameTaken);
        }
        Ok(name)
    }

    /// ACC-030: the first account groups and holder, named in the interface's language; a
    /// book that already holds an account group or a holder gets none.
    pub fn first_start(&mut self, language: Language) -> Vec<Fact> {
        if !self.account_groups.is_empty() || !self.holders.is_empty() {
            return vec![];
        }
        let (groups, holder) = match language {
            Language::Fr => (
                [
                    "Courant",
                    "Épargne court terme",
                    "Épargne moyen terme",
                    "Épargne long terme",
                ],
                "Moi",
            ),
            Language::En => (
                [
                    "Current",
                    "Short-term savings",
                    "Medium-term savings",
                    "Long-term savings",
                ],
                "Me",
            ),
        };
        let mut facts = Vec::new();
        for (index, name) in groups.into_iter().enumerate() {
            self.account_groups.push(AccountGroup {
                id: AccountGroupId::new(),
                name: name.to_owned(),
                position: index as u32 + 1,
            });
            facts.push(Fact::AccountGroupCreated);
        }
        self.holders.push(Holder {
            id: HolderId::new(),
            name: holder.to_owned(),
        });
        facts.push(Fact::HolderCreated);
        facts
    }

    /// ACC-060, ACC-330 to ACC-360, given the sums of each account's transactions; an
    /// account `sums` lacks has none.
    pub fn overview(&self, sums: &HashMap<AccountId, TransactionSums>) -> AccountsOverview {
        let sums_of = |account: &Account| sums.get(&account.id).copied().unwrap_or_default();
        let mut groups: Vec<&AccountGroup> = self.account_groups.iter().collect();
        groups.sort_by_key(|group| group.position);
        let mut overall = Totals::default();
        let account_groups = groups
            .into_iter()
            .map(|group| {
                let mut accounts: Vec<&Account> = self
                    .accounts
                    .iter()
                    .filter(|account| account.account_group_id == group.id)
                    .collect();
                accounts.sort_by_key(|account| account.position);
                let mut total = Totals::default();
                for account in accounts.iter().filter(|a| a.counts_in_totals()) {
                    let sums = sums_of(account);
                    let balances = account.balances(&sums);
                    total.real_balance = total.real_balance + balances.real_balance;
                    total.bank_balance = total.bank_balance + balances.bank_balance;
                }
                overall.real_balance = overall.real_balance + total.real_balance;
                overall.bank_balance = overall.bank_balance + total.bank_balance;
                AccountGroupOverview {
                    account_group_id: group.id.clone(),
                    name: group.name.clone(),
                    position: group.position,
                    account_group_total: total,
                    accounts: accounts
                        .into_iter()
                        .map(|account| overview_of(account, &sums_of(account)))
                        .collect(),
                }
            })
            .collect();
        AccountsOverview {
            account_groups,
            overall_total: overall,
        }
    }

    /// ACC-060, ACC-370.
    pub fn lists(&self) -> AccountLists {
        let count = |test: &dyn Fn(&Account) -> bool| {
            self.accounts.iter().filter(|account| test(account)).count() as u32
        };
        let mut groups: Vec<&AccountGroup> = self.account_groups.iter().collect();
        groups.sort_by_key(|group| group.position);
        AccountLists {
            account_groups: groups
                .into_iter()
                .map(|group| AccountGroupSummary {
                    account_group_id: group.id.clone(),
                    name: group.name.clone(),
                    position: group.position,
                    account_count: count(&|a| a.account_group_id == group.id),
                })
                .collect(),
            banks: self
                .banks
                .iter()
                .map(|bank| BankSummary {
                    bank_id: bank.id.clone(),
                    name: bank.name.clone(),
                    account_count: count(&|a| a.bank_id.as_ref() == Some(&bank.id)),
                })
                .collect(),
            holders: self
                .holders
                .iter()
                .map(|holder| HolderSummary {
                    holder_id: holder.id.clone(),
                    name: holder.name.clone(),
                    account_count: count(&|a| a.holder_ids.contains(&holder.id)),
                })
                .collect(),
        }
    }
}

fn overview_of(account: &Account, sums: &TransactionSums) -> AccountOverview {
    let balances = account.balances(sums);
    AccountOverview {
        account_id: account.id.clone(),
        name: account.name.clone(),
        account_group_id: account.account_group_id.clone(),
        position: account.position,
        account_type: account.account_type,
        bank_id: account.bank_id.clone(),
        holder_ids: account.holder_ids.clone(),
        account_number: account.account_number.clone(),
        note: account.note.clone(),
        opening_date: account.opening_date,
        opening_balance: account.opening_balance,
        overdraft_limit: account.overdraft_limit,
        left_out_of_totals: account.left_out_of_totals,
        account_state: account.account_state,
        valuation: account
            .valuation
            .as_ref()
            .map(|valuation| ValuationOverview {
                amount: valuation.amount,
                valuation_date: valuation.valuation_date,
                has_later_transactions: sums.later_than_valuation.is_some(),
                difference: balances.real_balance - balances.bank_balance,
            }),
        real_balance: balances.real_balance,
        bank_balance: balances.bank_balance,
    }
}

#[cfg(test)]
#[path = "book_tests.rs"]
mod tests;
