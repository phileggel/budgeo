//! The banks and the holders of the account book (ACC-090 to ACC-140).

use super::book::{AccountBook, Outcome, refused};
use super::values::{BankId, Fact, HolderId};
use crate::context::accounts::error::{AccountsError, EntityKind};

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

impl AccountBook {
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

    pub(super) fn bank_index(&self, id: &BankId) -> Result<usize, AccountsError> {
        self.banks
            .iter()
            .position(|bank| &bank.id == id)
            .ok_or_else(|| AccountsError::not_found(EntityKind::Bank))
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

    pub(super) fn holder_index(&self, id: &HolderId) -> Result<usize, AccountsError> {
        self.holders
            .iter()
            .position(|holder| &holder.id == id)
            .ok_or_else(|| AccountsError::not_found(EntityKind::Holder))
    }
}
