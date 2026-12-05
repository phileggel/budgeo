//! The transactions domain (`core/transactions.md`, TRX): its entities, values and rules.

mod payment_methods;
mod rules;
mod transaction;
mod values;

pub use payment_methods::{Outcome, PaymentMethod, PaymentMethodBook, PaymentMethodSummary};
pub use transaction::{Transaction, TransactionLine, TransactionSums};
pub use values::{
    AccountId, Amount, CategoryId, Fact, Language, PayeeId, PaymentMethodId, TransactionId,
    TransactionStatus,
};
