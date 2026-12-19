//! The accounts domain (`core/accounts.md`, ACC): its entities, values and rules.

mod account;
mod account_groups;
mod banks_and_holders;
mod book;
mod emptying;
mod read;
mod rules;
mod valuation;
mod values;

pub use account::{Account, AccountValues, NewAccount};
pub use account_groups::AccountGroup;
pub use banks_and_holders::{Bank, Holder};
pub use book::{AccountBook, Language, Outcome, Unrestorable};
pub use read::{
    AccountGroupOverview, AccountGroupSummary, AccountLists, AccountOverview, AccountsOverview,
    BankSummary, HolderSummary, Totals, TransactionSums, ValuationOverview,
};
pub use rules::name_key_of;
pub use valuation::Valuation;
pub use values::{
    AccountGroupId, AccountId, AccountState, AccountType, Amount, BankId, Fact, HolderId,
};
