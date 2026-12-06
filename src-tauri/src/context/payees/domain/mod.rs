//! The payees domain (`core/payees.md`, PAY): its entity, values and rules.

mod book;
mod rules;
mod values;

pub use book::{Outcome, Payee, PayeeBook, PayeeSummary, PayeeValues};
pub use rules::{name_key_of, name_too_long};
pub use values::{DefaultCategoryId, Fact, PayeeId};
