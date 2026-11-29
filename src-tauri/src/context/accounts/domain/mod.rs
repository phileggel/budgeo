//! The accounts domain (`core/accounts.md`, ACC): its entities, values and rules.

mod book;
mod read;
mod rules;
mod values;

pub use book::{
    Account, AccountBook, AccountGroup, AccountValues, Bank, Holder, Language, NewAccount, Outcome,
    Unrestorable,
};
pub use read::{
    AccountGroupOverview, AccountGroupSummary, AccountLists, AccountOverview, AccountsOverview,
    BankSummary, HolderSummary, Totals,
};
pub use values::{
    AccountGroupId, AccountId, AccountState, AccountType, Amount, BankId, Fact, HolderId,
};
