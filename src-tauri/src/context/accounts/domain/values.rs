//! The accounts domain's values: identities, amounts, kinds and the facts its rules record.

use serde::{Deserialize, Serialize};
use specta::Type;

macro_rules! identity {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type)]
        #[serde(transparent)]
        #[specta(transparent)]
        pub struct $name(pub String);

        impl $name {
            /// A new identity, never used before.
            pub fn new() -> Self {
                Self(uuid::Uuid::new_v4().to_string())
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }
    };
}

identity!(
    /// An account group's identity.
    AccountGroupId
);
identity!(
    /// A bank's identity.
    BankId
);
identity!(
    /// A holder's identity.
    HolderId
);
identity!(
    /// An account's identity.
    AccountId
);

/// A sum of money in euros with five decimals, as a whole number of hundred-thousandths of a
/// euro (ACC-010). It crosses to TypeScript as a `number` (an integer type stands in for
/// `i64`, which Specta would make a `bigint`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Type)]
#[serde(transparent)]
#[specta(transparent)]
pub struct Amount(#[specta(type = i32)] pub i64);

/// How many of an amount's units make one cent.
const UNITS_PER_CENT: i64 = 1000;

/// The most units an amount read from the frontend may hold either way: a `number` is exact
/// only up to 2^53 − 1.
const EXACT_UNITS: u64 = (1 << 53) - 1;

/// Read from the frontend: an amount the owner gives, of two decimals at most (ACC-015),
/// within the exact range of a `number`; anything else is the boundary's argument error, not
/// a refusal.
impl<'de> Deserialize<'de> for Amount {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let units = i64::deserialize(deserializer)?;
        if units.unsigned_abs() > EXACT_UNITS {
            return Err(serde::de::Error::custom(
                "an amount beyond 2^53 - 1 hundred-thousandths of a euro either way",
            ));
        }
        if units % UNITS_PER_CENT != 0 {
            return Err(serde::de::Error::custom(
                "an amount with more than two decimals",
            ));
        }
        Ok(Amount(units))
    }
}

impl std::ops::Sub for Amount {
    type Output = Amount;
    /// Saturates, as the sum does.
    fn sub(self, other: Amount) -> Amount {
        Amount(self.0.saturating_sub(other.0))
    }
}

impl std::ops::Add for Amount {
    type Output = Amount;
    /// Saturates instead of overflowing: no sum of amounts the frontend can send (at most
    /// 2^53 units each) comes near `i64`'s bounds.
    fn add(self, other: Amount) -> Amount {
        Amount(self.0.saturating_add(other.0))
    }
}

impl std::iter::Sum for Amount {
    fn sum<I: Iterator<Item = Amount>>(iter: I) -> Amount {
        iter.fold(Amount(0), |total, amount| total + amount)
    }
}

/// What kind of account it is (ACC-160).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum AccountType {
    #[default]
    Current,
    Savings,
    DeferredDebitCard,
    Loan,
    Investment,
    Cash,
}

impl AccountType {
    /// The stored code, as serialised.
    pub fn code(self) -> &'static str {
        match self {
            AccountType::Current => "current",
            AccountType::Savings => "savings",
            AccountType::DeferredDebitCard => "deferred_debit_card",
            AccountType::Loan => "loan",
            AccountType::Investment => "investment",
            AccountType::Cash => "cash",
        }
    }

    /// The account type a stored code names.
    pub fn from_code(code: &str) -> Option<Self> {
        Some(match code {
            "current" => AccountType::Current,
            "savings" => AccountType::Savings,
            "deferred_debit_card" => AccountType::DeferredDebitCard,
            "loan" => AccountType::Loan,
            "investment" => AccountType::Investment,
            "cash" => AccountType::Cash,
            _ => return None,
        })
    }
}

/// Whether the owner still uses an account.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum AccountState {
    #[default]
    Open,
    Closed,
}

impl AccountState {
    pub fn code(self) -> &'static str {
        match self {
            AccountState::Open => "open",
            AccountState::Closed => "closed",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "open" => Some(AccountState::Open),
            "closed" => Some(AccountState::Closed),
            _ => None,
        }
    }
}

/// A fact a rule records. It is not stored: it names the change (the contract's Events).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Fact {
    AccountGroupCreated,
    AccountGroupRenamed,
    AccountGroupsReordered,
    AccountGroupDeleted,
    BankCreated,
    BankRenamed,
    BankDeleted,
    HolderCreated,
    HolderRenamed,
    HolderDeleted,
    AccountCreated,
    AccountRenamed,
    AccountMoved,
    AccountsReordered,
    OpeningBalanceChanged,
    OpeningDateChanged,
    AccountDetailsChanged,
    AccountLeftOutOfTotals,
    AccountCountedInTotals,
    AccountClosed,
    AccountReopened,
    ValuationChanged,
    ValuationRemoved,
    /// IMP-016: recorded by each domain, which then holds nothing the owner made.
    BudgeoEmptied,
}

#[cfg(test)]
#[path = "values_tests.rs"]
mod tests;
