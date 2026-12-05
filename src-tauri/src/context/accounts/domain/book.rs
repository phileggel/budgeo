//! The account book: the aggregate that holds the account groups, banks, holders and
//! accounts, and applies the rules of `core/accounts.md` (ACC) to them.

use std::collections::HashMap;

use chrono::NaiveDate;
use serde::Deserialize;
use specta::Type;

use super::read::{
    AccountGroupOverview, AccountGroupSummary, AccountLists, AccountOverview, AccountsOverview,
    BankSummary, HolderSummary, Totals, TransactionSums,
};
use super::rules::{account_number_key, clean_account_number, clean_name, clean_note, name_key};
use super::values::{
    AccountGroupId, AccountId, AccountState, AccountType, Amount, BankId, Fact, HolderId,
};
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountGroup {
    pub(crate) id: AccountGroupId,
    pub(crate) name: String,
    pub(crate) position: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bank {
    pub(crate) id: BankId,
    pub(crate) name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    pub(crate) id: HolderId,
    pub(crate) name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub(crate) id: AccountId,
    pub(crate) name: String,
    pub(crate) account_group_id: AccountGroupId,
    pub(crate) position: u32,
    pub(crate) account_type: AccountType,
    pub(crate) bank_id: Option<BankId>,
    pub(crate) holder_ids: Vec<HolderId>,
    pub(crate) account_number: Option<String>,
    pub(crate) note: Option<String>,
    pub(crate) opening_date: NaiveDate,
    pub(crate) opening_balance: Amount,
    pub(crate) overdraft_limit: Option<Amount>,
    pub(crate) left_out_of_totals: bool,
    pub(crate) account_state: AccountState,
}

/// A new account; a value left out takes its ACC-150 default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub struct NewAccount {
    pub name: String,
    pub account_group_id: AccountGroupId,
    pub holder_ids: Vec<HolderId>,
    pub bank_id: Option<BankId>,
    pub account_type: Option<AccountType>,
    pub account_number: Option<String>,
    pub note: Option<String>,
    pub opening_date: Option<NaiveDate>,
    pub opening_balance: Option<Amount>,
    pub overdraft_limit: Option<Amount>,
    pub left_out_of_totals: Option<bool>,
}

/// Every value of an account the owner sets (`change_account`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub struct AccountValues {
    pub name: String,
    pub account_group_id: AccountGroupId,
    pub account_type: AccountType,
    pub bank_id: Option<BankId>,
    pub holder_ids: Vec<HolderId>,
    pub account_number: Option<String>,
    pub note: Option<String>,
    pub opening_date: NaiveDate,
    pub opening_balance: Amount,
    pub overdraft_limit: Option<Amount>,
    pub left_out_of_totals: bool,
}

/// A stored value the domain cannot hold, named by its table and column: the repository
/// reports it as a storage failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unrestorable(pub &'static str);

impl AccountGroup {
    /// An account group as stored; its position runs from 1 (ACC-060).
    pub fn restore(id: AccountGroupId, name: String, position: u32) -> Result<Self, Unrestorable> {
        if position == 0 {
            return Err(Unrestorable("account_group.position"));
        }
        Ok(Self { id, name, position })
    }
}

impl Bank {
    /// A bank as stored.
    pub fn restore(id: BankId, name: String) -> Self {
        Self { id, name }
    }
}

impl Holder {
    /// A holder as stored.
    pub fn restore(id: HolderId, name: String) -> Self {
        Self { id, name }
    }
}

impl Account {
    /// An account made of the values the owner sets and what the book decides: its
    /// identity, its position (from 1, ACC-060) and its account state.
    fn from_values(
        id: AccountId,
        position: u32,
        account_state: AccountState,
        values: AccountValues,
    ) -> Self {
        Self {
            id,
            name: values.name,
            account_group_id: values.account_group_id,
            position,
            account_type: values.account_type,
            bank_id: values.bank_id,
            holder_ids: values.holder_ids,
            account_number: values.account_number,
            note: values.note,
            opening_date: values.opening_date,
            opening_balance: values.opening_balance,
            overdraft_limit: values.overdraft_limit,
            left_out_of_totals: values.left_out_of_totals,
            account_state,
        }
    }

    /// An account as stored; its position runs from 1 (ACC-060).
    pub fn restore(
        id: AccountId,
        position: u32,
        account_state: AccountState,
        values: AccountValues,
    ) -> Result<Self, Unrestorable> {
        if position == 0 {
            return Err(Unrestorable("account.position"));
        }
        Ok(Self::from_values(id, position, account_state, values))
    }

    /// The values the owner set, as the account dialog edits them.
    pub fn values(&self) -> AccountValues {
        AccountValues {
            name: self.name.clone(),
            account_group_id: self.account_group_id.clone(),
            account_type: self.account_type,
            bank_id: self.bank_id.clone(),
            holder_ids: self.holder_ids.clone(),
            account_number: self.account_number.clone(),
            note: self.note.clone(),
            opening_date: self.opening_date,
            opening_balance: self.opening_balance,
            overdraft_limit: self.overdraft_limit,
            left_out_of_totals: self.left_out_of_totals,
        }
    }

    /// ACC-330: the opening balance plus all its transactions, whatever their dates.
    pub fn real_balance(&self, sums: &TransactionSums) -> Amount {
        Totals::of_account(self.opening_balance, sums).real_balance
    }

    /// ACC-340: the opening balance plus its reconciled transactions, whatever their dates.
    pub fn bank_balance(&self, sums: &TransactionSums) -> Amount {
        Totals::of_account(self.opening_balance, sums).bank_balance
    }

    /// ACC-350, ACC-360: an open account not left out of totals counts in them.
    fn counts_in_totals(&self) -> bool {
        self.account_state == AccountState::Open && !self.left_out_of_totals
    }

    fn details(&self) -> Details<'_> {
        let mut holders: Vec<&HolderId> = self.holder_ids.iter().collect();
        holders.sort();
        (
            self.account_type,
            self.bank_id.as_ref(),
            holders,
            self.account_number.as_deref(),
            self.note.as_deref(),
            self.overdraft_limit,
        )
    }
}

/// The account details (ACC-260), holders compared as a set.
type Details<'a> = (
    AccountType,
    Option<&'a BankId>,
    Vec<&'a HolderId>,
    Option<&'a str>,
    Option<&'a str>,
    Option<Amount>,
);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountBook {
    pub(crate) account_groups: Vec<AccountGroup>,
    pub(crate) banks: Vec<Bank>,
    pub(crate) holders: Vec<Holder>,
    pub(crate) accounts: Vec<Account>,
}

/// One position among `count`, from 1 to `count` (ACC-060); any other is refused.
fn check_position(position: u32, count: usize) -> Result<usize, AccountsError> {
    let index = (position as usize).wrapping_sub(1);
    if position == 0 || index >= count {
        return Err(AccountsError::PositionOutOfRange);
    }
    Ok(index)
}

fn refused(refusal: Refusal) -> AccountsError {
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

    fn account_mut(&mut self, id: &AccountId) -> Result<&mut Account, AccountsError> {
        self.accounts
            .iter_mut()
            .find(|account| &account.id == id)
            .ok_or_else(|| AccountsError::not_found(EntityKind::Account))
    }

    fn group_index(&self, id: &AccountGroupId) -> Result<usize, AccountsError> {
        self.account_groups
            .iter()
            .position(|group| &group.id == id)
            .ok_or_else(|| AccountsError::not_found(EntityKind::AccountGroup))
    }

    fn bank_index(&self, id: &BankId) -> Result<usize, AccountsError> {
        self.banks
            .iter()
            .position(|bank| &bank.id == id)
            .ok_or_else(|| AccountsError::not_found(EntityKind::Bank))
    }

    fn holder_index(&self, id: &HolderId) -> Result<usize, AccountsError> {
        self.holders
            .iter()
            .position(|holder| &holder.id == id)
            .ok_or_else(|| AccountsError::not_found(EntityKind::Holder))
    }

    /// A name ACC-020 admits among `others`, the names of the same kind but its own.
    fn admit_name<'a>(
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

    /// ACC-060: the account groups' positions run from 1 with no gap, in their order.
    fn renumber_groups(&mut self) {
        self.account_groups.sort_by_key(|group| group.position);
        for (index, group) in self.account_groups.iter_mut().enumerate() {
            group.position = index as u32 + 1;
        }
    }

    /// ACC-060: an account group's accounts' positions run from 1 with no gap.
    fn renumber_accounts(&mut self, group: &AccountGroupId) {
        let mut members: Vec<&mut Account> = self
            .accounts
            .iter_mut()
            .filter(|account| &account.account_group_id == group)
            .collect();
        members.sort_by_key(|account| account.position);
        for (index, account) in members.into_iter().enumerate() {
            account.position = index as u32 + 1;
        }
    }

    fn accounts_in_group(&self, group: &AccountGroupId) -> usize {
        self.accounts
            .iter()
            .filter(|account| &account.account_group_id == group)
            .count()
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

    /// ACC-040.
    pub fn create_account_group(&mut self, name: &str) -> Outcome<AccountGroupId> {
        let name = Self::admit_name(name, self.account_groups.iter().map(|g| g.name.as_str()))
            .map_err(refused)?;
        let id = AccountGroupId::new();
        self.account_groups.push(AccountGroup {
            id: id.clone(),
            name,
            position: self.account_groups.len() as u32 + 1,
        });
        Ok((id, vec![Fact::AccountGroupCreated]))
    }

    /// ACC-050.
    pub fn rename_account_group(&mut self, id: &AccountGroupId, name: &str) -> Outcome<()> {
        let index = self.group_index(id)?;
        let name = Self::admit_name(
            name,
            self.account_groups
                .iter()
                .filter(|g| &g.id != id)
                .map(|g| g.name.as_str()),
        )
        .map_err(refused)?;
        let group = &mut self.account_groups[index];
        if group.name == name {
            return Ok(((), vec![]));
        }
        group.name = name;
        Ok(((), vec![Fact::AccountGroupRenamed]))
    }

    /// ACC-070.
    pub fn reorder_account_group(&mut self, id: &AccountGroupId, position: u32) -> Outcome<()> {
        let index = self.group_index(id)?;
        let target = check_position(position, self.account_groups.len())?;
        self.account_groups.sort_by_key(|group| group.position);
        let from = self
            .account_groups
            .iter()
            .position(|group| &group.id == id)
            .unwrap_or(index);
        if from == target {
            return Ok(((), vec![]));
        }
        let group = self.account_groups.remove(from);
        self.account_groups.insert(target, group);
        for (index, group) in self.account_groups.iter_mut().enumerate() {
            group.position = index as u32 + 1;
        }
        Ok(((), vec![Fact::AccountGroupsReordered]))
    }

    /// ACC-080.
    pub fn delete_account_group(&mut self, id: &AccountGroupId) -> Outcome<()> {
        let index = self.group_index(id)?;
        let used = self.accounts_in_group(id);
        if used > 0 {
            return Err(AccountsError::InUse {
                account_count: used as u32,
            });
        }
        self.account_groups.remove(index);
        self.renumber_groups();
        Ok(((), vec![Fact::AccountGroupDeleted]))
    }

    /// ACC-090.
    pub fn create_bank(&mut self, name: &str) -> Outcome<BankId> {
        let name =
            Self::admit_name(name, self.banks.iter().map(|b| b.name.as_str())).map_err(refused)?;
        let id = BankId::new();
        self.banks.push(Bank {
            id: id.clone(),
            name,
        });
        Ok((id, vec![Fact::BankCreated]))
    }

    /// ACC-100.
    pub fn rename_bank(&mut self, id: &BankId, name: &str) -> Outcome<()> {
        let index = self.bank_index(id)?;
        let name = Self::admit_name(
            name,
            self.banks
                .iter()
                .filter(|b| &b.id != id)
                .map(|b| b.name.as_str()),
        )
        .map_err(refused)?;
        let bank = &mut self.banks[index];
        if bank.name == name {
            return Ok(((), vec![]));
        }
        bank.name = name;
        Ok(((), vec![Fact::BankRenamed]))
    }

    /// ACC-110.
    pub fn delete_bank(&mut self, id: &BankId) -> Outcome<()> {
        let index = self.bank_index(id)?;
        let used = self
            .accounts
            .iter()
            .filter(|account| account.bank_id.as_ref() == Some(id))
            .count();
        if used > 0 {
            return Err(AccountsError::InUse {
                account_count: used as u32,
            });
        }
        self.banks.remove(index);
        Ok(((), vec![Fact::BankDeleted]))
    }

    /// ACC-120.
    pub fn create_holder(&mut self, name: &str) -> Outcome<HolderId> {
        let name = Self::admit_name(name, self.holders.iter().map(|h| h.name.as_str()))
            .map_err(refused)?;
        let id = HolderId::new();
        self.holders.push(Holder {
            id: id.clone(),
            name,
        });
        Ok((id, vec![Fact::HolderCreated]))
    }

    /// ACC-130.
    pub fn rename_holder(&mut self, id: &HolderId, name: &str) -> Outcome<()> {
        let index = self.holder_index(id)?;
        let name = Self::admit_name(
            name,
            self.holders
                .iter()
                .filter(|h| &h.id != id)
                .map(|h| h.name.as_str()),
        )
        .map_err(refused)?;
        let holder = &mut self.holders[index];
        if holder.name == name {
            return Ok(((), vec![]));
        }
        holder.name = name;
        Ok(((), vec![Fact::HolderRenamed]))
    }

    /// ACC-140.
    pub fn delete_holder(&mut self, id: &HolderId) -> Outcome<()> {
        let index = self.holder_index(id)?;
        let used = self
            .accounts
            .iter()
            .filter(|account| account.holder_ids.contains(id))
            .count();
        if used > 0 {
            return Err(AccountsError::InUse {
                account_count: used as u32,
            });
        }
        self.holders.remove(index);
        Ok(((), vec![Fact::HolderDeleted]))
    }

    /// The values of an account as kept, or every refused value at once (ACC-020, ACC-170
    /// to ACC-200, ACC-310, ACC-390). `own` is the account being changed, if any.
    fn admit_values(
        &self,
        values: AccountValues,
        own: Option<&AccountId>,
    ) -> Result<AccountValues, AccountsError> {
        let others = || self.accounts.iter().filter(move |a| Some(&a.id) != own);
        let mut refusals = Vec::new();
        let name = Self::admit_name(&values.name, others().map(|a| a.name.as_str()))
            .map_err(|r| refusals.push(r))
            .ok();
        if self.group_index(&values.account_group_id).is_err() {
            refusals.push(Refusal::AccountGroupUnknown);
        }
        if let Some(bank) = &values.bank_id
            && self.bank_index(bank).is_err()
        {
            refusals.push(Refusal::BankUnknown);
        }
        // ACC-200: an account may have no holder.
        if values
            .holder_ids
            .iter()
            .enumerate()
            .any(|(i, h)| values.holder_ids[..i].contains(h))
        {
            refusals.push(Refusal::HolderRepeated);
        } else if values
            .holder_ids
            .iter()
            .any(|h| self.holder_index(h).is_err())
        {
            refusals.push(Refusal::HolderUnknown);
        }
        let account_number = match clean_account_number(values.account_number.as_deref()) {
            Ok(Some(number)) => {
                let key = account_number_key(&number);
                if others().any(|a| {
                    a.account_number
                        .as_deref()
                        .map(account_number_key)
                        .is_some_and(|other| other == key)
                }) {
                    refusals.push(Refusal::AccountNumberTaken);
                }
                Some(number)
            }
            Ok(None) => None,
            Err(refusal) => {
                refusals.push(refusal);
                None
            }
        };
        let note = clean_note(values.note.as_deref())
            .map_err(|r| refusals.push(r))
            .ok()
            .flatten();
        if values
            .overdraft_limit
            .is_some_and(|limit| limit < Amount(0))
        {
            refusals.push(Refusal::NegativeOverdraftLimit);
        }
        match name {
            Some(name) if refusals.is_empty() => Ok(AccountValues {
                name,
                account_number,
                note,
                ..values
            }),
            _ => Err(AccountsError::Refused { refusals }),
        }
    }

    /// UXC-190: an account's values checked as creating it (`own` none) or changing it would,
    /// every refused value at once (ACC-390); nothing is kept and no fact recorded.
    pub fn check_account(
        &self,
        own: Option<&AccountId>,
        values: AccountValues,
    ) -> Result<(), AccountsError> {
        if let Some(id) = own
            && self.account(id).is_none()
        {
            return Err(AccountsError::not_found(EntityKind::Account));
        }
        self.admit_values(values, own).map(|_| ())
    }

    /// ACC-150: a new account, open and last in its account group.
    pub fn create_account(&mut self, new: NewAccount, today: NaiveDate) -> Outcome<AccountId> {
        let values = AccountValues {
            name: new.name,
            account_group_id: new.account_group_id,
            account_type: new.account_type.unwrap_or_default(),
            bank_id: new.bank_id,
            holder_ids: new.holder_ids,
            account_number: new.account_number,
            note: new.note,
            opening_date: new.opening_date.unwrap_or(today),
            opening_balance: new.opening_balance.unwrap_or_default(),
            overdraft_limit: new.overdraft_limit,
            left_out_of_totals: new.left_out_of_totals.unwrap_or(false),
        };
        let values = self.admit_values(values, None)?;
        let id = AccountId::new();
        let position = self.accounts_in_group(&values.account_group_id) as u32 + 1;
        self.accounts.push(Account::from_values(
            id.clone(),
            position,
            AccountState::Open,
            values,
        ));
        Ok((id, vec![Fact::AccountCreated]))
    }

    /// ACC-210 to ACC-270, ACC-300, ACC-320, ACC-380: every value that differs is applied,
    /// together, each recording its fact.
    pub fn change_account(&mut self, id: &AccountId, values: AccountValues) -> Outcome<()> {
        let before = self
            .account(id)
            .cloned()
            .ok_or_else(|| AccountsError::not_found(EntityKind::Account))?;
        let values = self.admit_values(values, Some(id))?;
        let mut after = Account::from_values(
            before.id.clone(),
            before.position,
            before.account_state,
            values,
        );
        let mut facts = Vec::new();
        if after.name != before.name {
            facts.push(Fact::AccountRenamed);
        }
        let moved = after.account_group_id != before.account_group_id;
        if moved {
            after.position = self.accounts_in_group(&after.account_group_id) as u32 + 1;
            facts.push(Fact::AccountMoved);
        }
        if after.opening_balance != before.opening_balance {
            facts.push(Fact::OpeningBalanceChanged);
        }
        if after.opening_date != before.opening_date {
            facts.push(Fact::OpeningDateChanged);
        }
        if after.details() != before.details() {
            facts.push(Fact::AccountDetailsChanged);
        }
        if after.left_out_of_totals != before.left_out_of_totals {
            facts.push(if after.left_out_of_totals {
                Fact::AccountLeftOutOfTotals
            } else {
                Fact::AccountCountedInTotals
            });
        }
        if after.holder_ids != before.holder_ids && after.details() == before.details() {
            after.holder_ids = before.holder_ids.clone();
        }
        *self.account_mut(id)? = after;
        if moved {
            self.renumber_accounts(&before.account_group_id);
        }
        Ok(((), facts))
    }

    /// ACC-230.
    pub fn reorder_account(&mut self, id: &AccountId, position: u32) -> Outcome<()> {
        let group = self
            .account(id)
            .map(|account| account.account_group_id.clone())
            .ok_or_else(|| AccountsError::not_found(EntityKind::Account))?;
        let mut members: Vec<AccountId> = {
            let mut accounts: Vec<&Account> = self
                .accounts
                .iter()
                .filter(|account| account.account_group_id == group)
                .collect();
            accounts.sort_by_key(|account| account.position);
            accounts
                .into_iter()
                .map(|account| account.id.clone())
                .collect()
        };
        let target = check_position(position, members.len())?;
        let from = members
            .iter()
            .position(|member| member == id)
            .unwrap_or(target);
        if from == target {
            return Ok(((), vec![]));
        }
        let moving = members.remove(from);
        members.insert(target, moving);
        for account in self.accounts.iter_mut() {
            if let Some(index) = members.iter().position(|member| member == &account.id) {
                account.position = index as u32 + 1;
            }
        }
        Ok(((), vec![Fact::AccountsReordered]))
    }

    /// ACC-280.
    pub fn close_account(&mut self, id: &AccountId) -> Outcome<()> {
        let account = self.account_mut(id)?;
        if account.account_state == AccountState::Closed {
            return Err(AccountsError::AlreadyClosed);
        }
        account.account_state = AccountState::Closed;
        Ok(((), vec![Fact::AccountClosed]))
    }

    /// ACC-290.
    pub fn reopen_account(&mut self, id: &AccountId) -> Outcome<()> {
        let account = self.account_mut(id)?;
        if account.account_state == AccountState::Open {
            return Err(AccountsError::AlreadyOpen);
        }
        account.account_state = AccountState::Open;
        Ok(((), vec![Fact::AccountReopened]))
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
                    total.real_balance = total.real_balance + account.real_balance(&sums);
                    total.bank_balance = total.bank_balance + account.bank_balance(&sums);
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

    /// An account's opening balance, from which its running balances start (TRX-050); an
    /// unknown account is refused (ACC-310).
    pub fn opening_balance(&self, id: &AccountId) -> Result<Amount, AccountsError> {
        self.account(id)
            .map(|account| account.opening_balance)
            .ok_or_else(|| AccountsError::not_found(EntityKind::Account))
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
        real_balance: account.real_balance(sums),
        bank_balance: account.bank_balance(sums),
    }
}

#[cfg(test)]
#[path = "book_tests.rs"]
mod tests;
