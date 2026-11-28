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

/// A sum of money in euros, as a whole number of cents (ACC-010). It crosses to TypeScript
/// as a `number` (an integer type stands in for `i64`, which Specta would make a `bigint`).
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Type,
)]
#[serde(transparent)]
#[specta(transparent)]
pub struct Amount(#[specta(type = i32)] pub i64);

impl std::ops::Add for Amount {
    type Output = Amount;
    /// Saturates instead of overflowing: no sum of amounts the frontend can send (at most
    /// 2^53 cents each) comes near `i64`'s bounds.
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_acc010_amount_with_a_fraction_of_a_cent_is_refused_when_read() {
        assert!(serde_json::from_str::<Amount>("12.5").is_err());
        assert_eq!(
            serde_json::from_str::<Amount>("-1250").unwrap(),
            Amount(-1250)
        );
    }

    #[test]
    fn test_acc160_each_account_type_keeps_its_stored_code() {
        for account_type in [
            AccountType::Current,
            AccountType::Savings,
            AccountType::DeferredDebitCard,
            AccountType::Loan,
            AccountType::Investment,
            AccountType::Cash,
        ] {
            assert_eq!(
                AccountType::from_code(account_type.code()),
                Some(account_type)
            );
        }
    }
}
