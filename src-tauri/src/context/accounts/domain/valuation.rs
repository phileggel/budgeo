//! The valuation of an investment account: what it is worth at a date, which the owner types
//! (ACC-400 to ACC-420), and the balances that take it (ACC-325 to ACC-340).

use jiff::civil::Date;

use super::account::Account;
use super::book::{AccountBook, Outcome};
use super::read::{Totals, TransactionSums};
use super::values::{AccountId, AccountType, Amount, Fact};
use crate::context::accounts::error::{AccountsError, Refusal};

/// What an investment account is worth, at a date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Valuation {
    pub amount: Amount,
    pub valuation_date: Date,
    /// Where the transactions stood when Budgeo recorded the valuation: the sequence of the
    /// last one recorded, which tells those of the same date recorded after it (ACC-330).
    pub(super) last_sequence: i64,
}

impl Valuation {
    /// A valuation the owner types, recorded after the transaction of `last_sequence`;
    /// `AccountBook::set_valuation` holds ACC-400's limits.
    pub fn new(amount: Amount, valuation_date: Date, last_sequence: i64) -> Self {
        Self {
            amount,
            valuation_date,
            last_sequence,
        }
    }

    /// A valuation as it is stored.
    pub fn restore(amount: Amount, valuation_date: Date, last_sequence: i64) -> Self {
        Self::new(amount, valuation_date, last_sequence)
    }

    pub fn last_sequence(&self) -> i64 {
        self.last_sequence
    }
}

impl Account {
    /// ACC-325 to ACC-340: its real balance and its bank balance.
    pub fn balances(&self, sums: &TransactionSums) -> Totals {
        let balances = Totals::of_account(self.opening_balance, sums);
        if self.account_type != AccountType::Investment {
            return balances;
        }
        let paid_in = balances.real_balance;
        Totals {
            real_balance: match &self.valuation {
                Some(valuation) => valuation.amount + sums.later_than_valuation.unwrap_or_default(),
                None => paid_in,
            },
            bank_balance: paid_in,
        }
    }
}

impl AccountBook {
    /// ACC-400: whether this account may be given a valuation of this amount.
    pub fn check_valuation(&self, id: &AccountId, amount: Amount) -> Result<(), AccountsError> {
        let account = self.known_account(id)?;
        let mut refusals = Vec::new();
        if account.account_type != AccountType::Investment {
            refusals.push(Refusal::NotAnInvestment);
        }
        if amount < Amount(0) {
            refusals.push(Refusal::NegativeValuation);
        }
        if refusals.is_empty() {
            Ok(())
        } else {
            Err(AccountsError::Refused { refusals })
        }
    }

    /// ACC-400: gives an investment account a valuation, in place of the one it had.
    pub fn set_valuation(&mut self, id: &AccountId, valuation: Valuation) -> Outcome<()> {
        self.check_valuation(id, valuation.amount)?;
        let account = self.account_mut(id)?;
        let same = account.valuation.as_ref().is_some_and(|held| {
            (held.amount, held.valuation_date) == (valuation.amount, valuation.valuation_date)
        });
        if same {
            return Ok(((), vec![]));
        }
        account.valuation = Some(valuation);
        Ok(((), vec![Fact::ValuationChanged]))
    }

    /// ACC-410.
    pub fn remove_valuation(&mut self, id: &AccountId) -> Outcome<()> {
        let removed = self.account_mut(id)?.valuation.take();
        Ok((
            (),
            removed
                .map(|_| Fact::ValuationRemoved)
                .into_iter()
                .collect(),
        ))
    }

    /// Every valuation, with its account.
    pub fn valuations(&self) -> Vec<(AccountId, Valuation)> {
        self.accounts
            .iter()
            .filter_map(|account| Some((account.id.clone(), account.valuation.clone()?)))
            .collect()
    }
}

#[cfg(test)]
#[path = "valuation_tests.rs"]
mod tests;
