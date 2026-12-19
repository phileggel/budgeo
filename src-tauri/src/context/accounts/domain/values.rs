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
    /// IMP-016: recorded by each domain, which then holds nothing the owner made.
    BudgeoEmptied,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_acc015_amount_with_two_decimals_is_admitted_when_read() {
        // 12.50 euros and −12.50 euros, in hundred-thousandths of a euro.
        assert_eq!(
            serde_json::from_str::<Amount>("1250000").ok(),
            Some(Amount(1_250_000))
        );
        assert_eq!(
            serde_json::from_str::<Amount>("-1250000").ok(),
            Some(Amount(-1_250_000))
        );
    }

    #[test]
    fn test_acc015_e1_amount_with_more_than_two_decimals_is_refused_when_read() {
        // ACC-015-E1's 1250.405 euros, 0.00001 euro, and a value that is no whole number of
        // units.
        assert!(serde_json::from_str::<Amount>("125040500").is_err());
        assert!(serde_json::from_str::<Amount>("-1").is_err());
        assert!(serde_json::from_str::<Amount>("12.5").is_err());
    }

    #[test]
    fn test_acc010_e2_amounts_of_five_decimals_summed_keep_every_decimal() {
        // 0.33333 + 0.33333 + 0.33334 euro is one euro.
        let total: Amount = [Amount(33_333), Amount(33_333), Amount(33_334)]
            .into_iter()
            .sum();
        assert_eq!(total, Amount(100_000));
    }

    #[test]
    fn test_amount_beyond_the_exact_range_of_a_number_is_refused_when_read() {
        // The largest amount of two decimals within the exact range of a `number`.
        let limit = ((1_i64 << 53) - 1) / 1000 * 1000;
        assert_eq!(
            serde_json::from_str::<Amount>(&limit.to_string()).ok(),
            Some(Amount(limit))
        );
        assert_eq!(
            serde_json::from_str::<Amount>(&(-limit).to_string()).ok(),
            Some(Amount(-limit))
        );
        assert!(serde_json::from_str::<Amount>(&(limit + 1000).to_string()).is_err());
        assert!(serde_json::from_str::<Amount>(&(-limit - 1000).to_string()).is_err());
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
