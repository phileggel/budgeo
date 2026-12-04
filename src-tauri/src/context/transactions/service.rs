//! What the transactions commands and use cases do: read the transactions and the payment
//! methods, apply a rule, save what changed, publish its facts (ADR-002).

use std::collections::HashMap;

use tokio::sync::{Mutex, MutexGuard};

use super::domain::{
    AccountId, Amount, CategoryId, Fact, Language, PayeeId, PaymentMethod, PaymentMethodBook,
    TransactionLine, TransactionSums,
};
use super::error::TransactionsError;
use super::repository::TransactionsRepository;
use crate::changes::{Change, ChangeBus};
use crate::unit_of_work::UnitOfWork;

/// The transactions domain's service: one change at a time, its facts published once saved.
pub struct TransactionsService<R> {
    repository: R,
    writing: Mutex<()>,
    bus: ChangeBus,
}

impl<R: TransactionsRepository> TransactionsService<R> {
    pub fn new(repository: R, bus: ChangeBus) -> Self {
        Self {
            repository,
            writing: Mutex::new(()),
            bus,
        }
    }

    /// TRX-010 unsaved, under the writing lock: the use case `first_start` saves it with the
    /// first account groups (ACC-030). Once it has run, the change writes nothing.
    pub async fn stage_payment_methods(
        &self,
        language: Language,
    ) -> Result<TransactionsChange<'_, R>, TransactionsError> {
        let writing = self.writing.lock().await;
        let mut change = TransactionsChange {
            service: self,
            _writing: writing,
            write: Write::Nothing,
            facts: vec![],
        };
        if self.repository.first_payment_methods_done().await? {
            return Ok(change);
        }
        let before = self.repository.load_payment_methods().await?;
        let mut after = before.clone();
        let ((), facts) = after.first_start(language)?;
        change.write = Write::FirstPaymentMethods { before, after };
        change.facts = facts;
        Ok(change)
    }

    /// The payment methods, in the order Budgeo created them (TRX-010).
    pub async fn payment_methods(&self) -> Result<Vec<PaymentMethod>, TransactionsError> {
        Ok(self
            .repository
            .load_payment_methods()
            .await?
            .payment_methods()
            .to_vec())
    }

    /// The sums of each account's transactions (ACC-330, ACC-340); an account with none is
    /// absent.
    pub async fn sums_by_account(
        &self,
    ) -> Result<HashMap<AccountId, TransactionSums>, TransactionsError> {
        self.repository.sums_by_account().await
    }

    /// TRX-080 for an account that exists (the use case checks it, ACC-310): its transactions
    /// in transaction order (TRX-040), each with its running balance from the account's opening
    /// balance (TRX-050), and their sums (ACC-330, ACC-340), all from one read.
    pub async fn account_transactions(
        &self,
        account: &AccountId,
        opening_balance: Amount,
    ) -> Result<(Vec<TransactionLine>, TransactionSums), TransactionsError> {
        let lines = self.repository.lines(account, opening_balance).await?;
        let sums = TransactionSums::of(&lines);
        Ok((lines, sums))
    }

    /// PAY-090: each payee's transaction count; a payee with none is absent.
    pub async fn transaction_counts(&self) -> Result<HashMap<PayeeId, u32>, TransactionsError> {
        self.repository.counts_by_payee().await
    }

    /// PAY-090: one payee's transaction count.
    pub async fn transaction_count_of_payee(
        &self,
        payee: &PayeeId,
    ) -> Result<u32, TransactionsError> {
        self.repository.count_of_payee(payee).await
    }

    /// CAT-090: the number of transactions filed under a category.
    pub async fn transaction_count_of_category(
        &self,
        category: &CategoryId,
    ) -> Result<u32, TransactionsError> {
        self.repository.count_of_category(category).await
    }

    /// TRX-070 unsaved, under the writing lock: every transaction of `payee` has `kept`
    /// instead, and nothing else of it changes. It records no fact: PAY-060 records *payees
    /// merged* and no other. The use case `payee_transactions` saves it with the merge.
    pub async fn stage_move_payee(
        &self,
        payee: &PayeeId,
        kept: &PayeeId,
    ) -> TransactionsChange<'_, R> {
        TransactionsChange {
            service: self,
            _writing: self.writing.lock().await,
            write: Write::MovePayee {
                payee: payee.clone(),
                kept: kept.clone(),
            },
            facts: vec![],
        }
    }
}

/// What a change of the transactions writes.
enum Write {
    Nothing,
    FirstPaymentMethods {
        before: PaymentMethodBook,
        after: PaymentMethodBook,
    },
    MovePayee {
        payee: PayeeId,
        kept: PayeeId,
    },
}

/// A change of the transactions or the payment methods that their rules admitted, not yet
/// saved: a use case saves it on its unit of work with the other domains' changes, commits,
/// then publishes it (`docs/backend-rules.md` § Contexts and use cases). It holds the
/// transactions' writing lock until it is published or dropped; dropped, it saved nothing and
/// publishes nothing.
pub struct TransactionsChange<'a, R> {
    service: &'a TransactionsService<R>,
    _writing: MutexGuard<'a, ()>,
    write: Write,
    facts: Vec<Fact>,
}

impl<R: TransactionsRepository> TransactionsChange<'_, R> {
    /// Writes the change on `work`.
    pub async fn save_in(&self, work: &mut UnitOfWork) -> Result<(), TransactionsError> {
        let repository = &self.service.repository;
        match &self.write {
            Write::Nothing => Ok(()),
            Write::FirstPaymentMethods { before, after } => {
                repository
                    .save_payment_methods(work, before, after, true)
                    .await
            }
            Write::MovePayee { payee, kept } => repository.move_payee(work, payee, kept).await,
        }
    }

    /// Once the change is saved: publishes its facts, which touch no one account.
    pub fn publish(self) -> Vec<Fact> {
        if !self.facts.is_empty() {
            self.service.bus.publish(Change::Transactions {
                account_id: None,
                facts: self.facts.clone(),
            });
        }
        self.facts
    }
}
