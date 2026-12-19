//! What the accounts domain gives to read: the overview with its balances and totals, and the
//! lists with their account counts (ACC-060, ACC-330 to ACC-370).

use jiff::civil::Date;
use serde::Serialize;
use specta::Type;

use super::values::{
    AccountGroupId, AccountId, AccountState, AccountType, Amount, BankId, HolderId,
};

/// The sums of an account's transactions, which the transactions domain gives (through the use
/// case `account_balances`): of all of them (ACC-330), and of its reconciled ones (ACC-340),
/// whatever their transaction dates. An account with none has zero for both.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TransactionSums {
    pub all_transactions: Amount,
    pub reconciled_transactions: Amount,
    /// Of those later than the account's valuation; none when no transaction is, or when it
    /// has no valuation.
    pub later_than_valuation: Option<Amount>,
}

/// The real balance and the bank balance of a set of accounts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Type)]
pub struct Totals {
    pub real_balance: Amount,
    pub bank_balance: Amount,
}

impl Totals {
    /// The balances of an account that is not an investment: its opening balance plus all its
    /// transactions (ACC-330), and plus its reconciled ones (ACC-340), whatever their dates.
    pub fn of_account(opening_balance: Amount, sums: &TransactionSums) -> Totals {
        Totals {
            real_balance: opening_balance + sums.all_transactions,
            bank_balance: opening_balance + sums.reconciled_transactions,
        }
    }
}

/// An account as the overview shows it, with its balances (ACC-330, ACC-340).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct AccountOverview {
    pub account_id: AccountId,
    pub name: String,
    pub account_group_id: AccountGroupId,
    pub position: u32,
    pub account_type: AccountType,
    pub bank_id: Option<BankId>,
    pub holder_ids: Vec<HolderId>,
    pub account_number: Option<String>,
    pub note: Option<String>,
    pub opening_date: Date,
    pub opening_balance: Amount,
    pub overdraft_limit: Option<Amount>,
    pub left_out_of_totals: bool,
    pub account_state: AccountState,
    pub valuation: Option<ValuationOverview>,
    pub real_balance: Amount,
    pub bank_balance: Amount,
}

/// An investment account's valuation as the overview shows it (ACC-400).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct ValuationOverview {
    pub amount: Amount,
    pub valuation_date: Date,
    /// Whether a transaction is later than the valuation, which the real balance adds to it
    /// (ACC-330).
    pub has_later_transactions: bool,
    /// The real balance less the paid-in amount (ACC-325, ACC-330).
    pub difference: Amount,
}

/// An account group with its total and its accounts, closed ones included (ACC-350).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct AccountGroupOverview {
    pub account_group_id: AccountGroupId,
    pub name: String,
    pub position: u32,
    pub account_group_total: Totals,
    pub accounts: Vec<AccountOverview>,
}

/// Every account group by position, and the overall total (ACC-360).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct AccountsOverview {
    pub account_groups: Vec<AccountGroupOverview>,
    pub overall_total: Totals,
}

/// An account group in the lists, with its account count (ACC-370).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct AccountGroupSummary {
    pub account_group_id: AccountGroupId,
    pub name: String,
    pub position: u32,
    pub account_count: u32,
}

/// A bank in the lists, with its account count (ACC-370).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct BankSummary {
    pub bank_id: BankId,
    pub name: String,
    pub account_count: u32,
}

/// A holder in the lists, with its account count (ACC-370).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct HolderSummary {
    pub holder_id: HolderId,
    pub name: String,
    pub account_count: u32,
}

/// The account groups, banks and holders the owner keeps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct AccountLists {
    pub account_groups: Vec<AccountGroupSummary>,
    pub banks: Vec<BankSummary>,
    pub holders: Vec<HolderSummary>,
}
