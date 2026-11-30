//! What the transactions commands and use cases do: read the transactions and the payment
//! methods, apply a rule, save what changed, publish its facts (ADR-002).

use std::collections::HashMap;

use tokio::sync::Mutex;

use super::domain::{
    AccountId, Amount, CategoryId, Fact, Language, PayeeId, PaymentMethod, TransactionLine,
    TransactionSums,
};
use super::error::TransactionsError;
use super::repository::TransactionsRepository;
use crate::changes::{Change, ChangeBus};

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

    /// TRX-010, once: when no payment method has ever been created. Its facts touch no account.
    pub async fn prepare_payment_methods(
        &self,
        language: Language,
    ) -> Result<Vec<Fact>, TransactionsError> {
        let _writing = self.writing.lock().await;
        if self.repository.first_payment_methods_done().await? {
            return Ok(vec![]);
        }
        let before = self.repository.load_payment_methods().await?;
        let mut after = before.clone();
        let ((), facts) = after.first_start(language)?;
        self.repository
            .save_payment_methods(&before, &after, true)
            .await?;
        self.bus.publish(Change::Transactions {
            account_id: None,
            facts: facts.clone(),
        });
        Ok(facts)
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

    /// Tells the window that transactions of any account changed with no fact the spec
    /// records: a change for every account (no `account_id`, no fact), so that it reads every
    /// account's transactions again. The use case `payee_transactions` sends it when a merge
    /// moved a payee's transactions (TRX-070) and the payees could not be written after them,
    /// so that *payees merged* was never published.
    pub async fn publish_every_account_changed(&self) {
        let _writing = self.writing.lock().await;
        self.bus.publish(Change::Transactions {
            account_id: None,
            facts: vec![],
        });
    }

    /// TRX-070: every transaction of `payee` has `kept` instead, and nothing else of it
    /// changes. It records no fact: PAY-060 records *payees merged* and no other.
    pub async fn move_payee(
        &self,
        payee: &PayeeId,
        kept: &PayeeId,
    ) -> Result<(), TransactionsError> {
        let _writing = self.writing.lock().await;
        self.repository.move_payee(payee, kept).await
    }
}
