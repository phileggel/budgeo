//! The transactions domain's values: the identities, the amount, the transaction status and
//! the facts its rules record.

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
    /// A transaction's identity.
    TransactionId
);
identity!(
    /// A payment method's identity.
    PaymentMethodId
);

macro_rules! held_identity {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);
    };
}

held_identity!(
    /// A transaction's account (TRX-130): the identity of an account, which another context
    /// (accounts) owns. The transactions domain holds it as it is given and never reads the
    /// account; whether it exists is checked by a use case.
    AccountId
);
held_identity!(
    /// A transaction's payee (PAY-060, PAY-070): the identity of a payee, which another
    /// context (payees) owns, held as it is given.
    PayeeId
);
held_identity!(
    /// A transaction's category (TRX-120): the identity of a category, which another context
    /// (categories) owns, held as it is given.
    CategoryId
);

/// A sum of money in euros with five decimals, as a whole number of hundred-thousandths of a
/// euro, positive, negative or zero (TRX-020, ACC-010). It stays in the core: what the window
/// reads carries the accounts domain's `Amount`, which a use case gives it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Amount(pub i64);

impl std::ops::Add for Amount {
    type Output = Amount;
    /// Saturates instead of overflowing, as the accounts domain's amounts do.
    fn add(self, other: Amount) -> Amount {
        Amount(self.0.saturating_add(other.0))
    }
}

/// Where a transaction stands against the bank (TRX-110).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TransactionStatus {
    #[default]
    Entered,
    Cleared,
    Reconciled,
}

impl TransactionStatus {
    /// The stored code, as serialised.
    pub fn code(self) -> &'static str {
        match self {
            TransactionStatus::Entered => "entered",
            TransactionStatus::Cleared => "cleared",
            TransactionStatus::Reconciled => "reconciled",
        }
    }

    /// The transaction status a stored code names.
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "entered" => Some(TransactionStatus::Entered),
            "cleared" => Some(TransactionStatus::Cleared),
            "reconciled" => Some(TransactionStatus::Reconciled),
            _ => None,
        }
    }
}

/// The interface's language, which names the first payment methods (TRX-010, as ACC-030 says).
/// The transactions domain's own: a use case gives it from the accounts domain's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Fr,
    En,
}

/// A fact a rule records. It is not stored: it names the change (the contract's Events).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
#[serde(rename = "TransactionFact")]
pub enum Fact {
    PaymentMethodCreated,
    PaymentMethodRenamed,
    PaymentMethodDeleted,
    /// IMP-210: once for each account that receives a transaction.
    TransactionsImported,
    /// IMP-310: once in an import that links at least one transfer.
    TransfersLinked,
    /// IMP-226: once for each account whose transactions are replaced.
    TransactionsReplaced,
    /// TRX-290, IMP-226: once for each transfer removed.
    TransferRemoved,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trx110_transaction_statuses_are_entered_cleared_and_reconciled() {
        for status in [
            TransactionStatus::Entered,
            TransactionStatus::Cleared,
            TransactionStatus::Reconciled,
        ] {
            let json = serde_json::to_string(&status).expect("serialisable");
            assert_eq!(json, format!("\"{}\"", status.code()));
            assert_eq!(TransactionStatus::from_code(status.code()), Some(status));
        }
        assert_eq!(TransactionStatus::from_code("pointed"), None);
    }

    #[test]
    fn test_trx020_amounts_add_without_overflowing() {
        assert_eq!(Amount(-1_250) + Amount(0) + Amount(4_000), Amount(2_750));
        assert_eq!(Amount(i64::MAX) + Amount(1), Amount(i64::MAX));
    }
}
