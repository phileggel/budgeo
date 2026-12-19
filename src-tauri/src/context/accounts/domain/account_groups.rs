//! The account groups of the account book (ACC-040 to ACC-080).

use super::book::{AccountBook, Outcome, Unrestorable, check_position, refused};
use super::values::{AccountGroupId, Fact};
use crate::context::accounts::error::{AccountsError, EntityKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountGroup {
    pub(crate) id: AccountGroupId,
    pub(crate) name: String,
    pub(crate) position: u32,
}

impl AccountGroup {
    /// An account group as stored; its position runs from 1 (ACC-060).
    pub fn restore(id: AccountGroupId, name: String, position: u32) -> Result<Self, Unrestorable> {
        if position == 0 {
            return Err(Unrestorable("account_group.position"));
        }
        Ok(Self { id, name, position })
    }
}

impl AccountBook {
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

    pub(super) fn group_index(&self, id: &AccountGroupId) -> Result<usize, AccountsError> {
        self.account_groups
            .iter()
            .position(|group| &group.id == id)
            .ok_or_else(|| AccountsError::not_found(EntityKind::AccountGroup))
    }

    /// ACC-060: the account groups' positions run from 1 with no gap, in their order.
    fn renumber_groups(&mut self) {
        self.account_groups.sort_by_key(|group| group.position);
        for (index, group) in self.account_groups.iter_mut().enumerate() {
            group.position = index as u32 + 1;
        }
    }

    pub(super) fn accounts_in_group(&self, group: &AccountGroupId) -> usize {
        self.accounts
            .iter()
            .filter(|account| &account.account_group_id == group)
            .count()
    }
}
