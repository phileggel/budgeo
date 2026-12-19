//! The accounts of the account book: an account, its values, and the rules that create and change it
//! (ACC-150 to ACC-290, ACC-380, ACC-390).

use jiff::civil::Date;
use serde::Deserialize;
use specta::Type;

use super::book::{AccountBook, Outcome, Unrestorable, check_position};
use super::rules::{account_number_key, clean_account_number, clean_note};
use super::valuation::Valuation;
use super::values::{
    AccountGroupId, AccountId, AccountState, AccountType, Amount, BankId, Fact, HolderId,
};
use crate::context::accounts::error::{AccountsError, EntityKind, Refusal};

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
    pub opening_date: Option<Date>,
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
    pub opening_date: Date,
    pub opening_balance: Amount,
    pub overdraft_limit: Option<Amount>,
    pub left_out_of_totals: bool,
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
    pub(crate) opening_date: Date,
    pub(crate) opening_balance: Amount,
    pub(crate) overdraft_limit: Option<Amount>,
    pub(crate) left_out_of_totals: bool,
    pub(crate) account_state: AccountState,
    /// Only an investment account has one (ACC-400, ACC-420).
    pub(crate) valuation: Option<Valuation>,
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
            valuation: None,
        }
    }

    /// An account as stored; its position runs from 1 (ACC-060), and only an investment has a
    /// valuation (ACC-420).
    pub fn restore(
        id: AccountId,
        position: u32,
        account_state: AccountState,
        values: AccountValues,
        valuation: Option<Valuation>,
    ) -> Result<Self, Unrestorable> {
        if position == 0 {
            return Err(Unrestorable("account.position"));
        }
        if valuation.is_some() && values.account_type != AccountType::Investment {
            return Err(Unrestorable("valuation.account_id"));
        }
        Ok(Self {
            valuation,
            ..Self::from_values(id, position, account_state, values)
        })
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

    /// The balance it starts with (TRX-050).
    pub fn opening_balance(&self) -> Amount {
        self.opening_balance
    }

    pub fn valuation(&self) -> Option<&Valuation> {
        self.valuation.as_ref()
    }

    /// ACC-350, ACC-360: an open account not left out of totals counts in them.
    pub(super) fn counts_in_totals(&self) -> bool {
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

impl AccountBook {
    /// The values of an account as kept, or every refused value at once (ACC-020, ACC-170
    /// to ACC-200, ACC-310, ACC-390). `own` is the account being changed, if any;
    /// `holds_plain_transactions`, whether it holds one (ACC-165).
    fn admit_values(
        &self,
        mut values: AccountValues,
        own: Option<&AccountId>,
        holds_plain_transactions: bool,
    ) -> Result<AccountValues, AccountsError> {
        let others = || self.accounts.iter().filter(move |a| Some(&a.id) != own);
        let mut refusals = Vec::new();
        if values.account_type == AccountType::Investment {
            // ACC-167: an investment has no overdraft limit, whatever is given.
            values.overdraft_limit = None;
            let was_one = own
                .and_then(|id| self.account(id))
                .is_some_and(|a| a.account_type == AccountType::Investment);
            if holds_plain_transactions && !was_one {
                refusals.push(Refusal::HoldsPlainTransactions);
            }
        }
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
        holds_plain_transactions: bool,
    ) -> Result<(), AccountsError> {
        if let Some(id) = own
            && self.account(id).is_none()
        {
            return Err(AccountsError::not_found(EntityKind::Account));
        }
        self.admit_values(values, own, holds_plain_transactions)
            .map(|_| ())
    }

    /// ACC-150: a new account, open and last in its account group.
    pub fn create_account(&mut self, new: NewAccount, today: Date) -> Outcome<AccountId> {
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
        let values = self.admit_values(values, None, false)?;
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
    /// together, each recording its fact. `holds_plain_transactions` says whether the account
    /// holds one, which an investment does not (ACC-165).
    pub fn change_account(
        &mut self,
        id: &AccountId,
        values: AccountValues,
        holds_plain_transactions: bool,
    ) -> Outcome<()> {
        let before = self
            .account(id)
            .cloned()
            .ok_or_else(|| AccountsError::not_found(EntityKind::Account))?;
        let values = self.admit_values(values, Some(id), holds_plain_transactions)?;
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
        // ACC-420: only an investment keeps its valuation.
        if after.account_type == AccountType::Investment {
            after.valuation = before.valuation.clone();
        } else if before.valuation.is_some() {
            facts.push(Fact::ValuationRemoved);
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

    /// ACC-060: an account group's accounts' positions run from 1 with no gap.
    pub(super) fn renumber_accounts(&mut self, group: &AccountGroupId) {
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

    /// An account by its identity; an unknown one is refused (ACC-310).
    pub fn known_account(&self, id: &AccountId) -> Result<&Account, AccountsError> {
        self.account(id)
            .ok_or_else(|| AccountsError::not_found(EntityKind::Account))
    }
}
