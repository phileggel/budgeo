//! The accounts domain (`core/accounts.md`, ACC): its entities, values and rules.

mod book;
mod emptying;
mod read;
mod rules;
mod values;

pub use book::{
    Account, AccountBook, AccountGroup, AccountValues, Bank, Holder, Language, NewAccount, Outcome,
    Unrestorable,
};
pub use read::{
    AccountGroupOverview, AccountGroupSummary, AccountLists, AccountOverview, AccountsOverview,
    BankSummary, HolderSummary, Totals, TransactionSums,
};
pub use rules::name_key_of;
pub use values::{
    AccountGroupId, AccountId, AccountState, AccountType, Amount, BankId, Fact, HolderId,
};
