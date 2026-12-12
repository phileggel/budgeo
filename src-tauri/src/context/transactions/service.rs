//! What the transactions commands and use cases do: read the transactions and the payment
//! methods, apply a rule, save what changed, publish its facts (ADR-002).

use std::collections::{HashMap, HashSet};

use tokio::sync::{Mutex, MutexGuard};

use super::domain::{
    AccountId, Amount, CategoryId, Fact, Language, ListedTransaction, NewTransaction, Outcome,
    PayeeId, PaymentMethodBook, PaymentMethodId, PaymentMethodSummary, Transaction, TransactionId,
    TransactionSums, Transfer, name_key_of,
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

    /// TRX-190: every payment method, in the order Budgeo created them (TRX-010), with its
    /// transaction count (TRX-180).
    pub async fn payment_methods(&self) -> Result<Vec<PaymentMethodSummary>, TransactionsError> {
        let counts = self.repository.counts_by_payment_method().await?;
        let count = |id: &PaymentMethodId| counts.get(id).copied().unwrap_or(0);
        Ok(self
            .repository
            .load_payment_methods()
            .await?
            .summaries(count))
    }

    /// Applies `rule` to the payment methods under the writing lock, given the lock's
    /// `before`; saves them when it records a fact, and publishes the facts still under the
    /// lock, so they reach the bus in the order of the saves.
    async fn change_payment_methods<T>(
        &self,
        rule: impl AsyncFnOnce(&mut PaymentMethodBook) -> Outcome<T>,
    ) -> Outcome<T> {
        let _writing = self.writing.lock().await;
        let before = self.repository.load_payment_methods().await?;
        let mut after = before.clone();
        let (value, facts) = rule(&mut after).await?;
        if !facts.is_empty() {
            self.repository
                .save_payment_methods_alone(&before, &after)
                .await?;
            self.bus.publish(Change::Transactions {
                account_id: None,
                facts: facts.clone(),
            });
        }
        Ok((value, facts))
    }

    /// TRX-150.
    pub async fn create_payment_method(&self, name: &str) -> Outcome<PaymentMethodId> {
        self.change_payment_methods(async |book| book.create(name))
            .await
    }

    /// TRX-160, TRX-200, TRX-210.
    pub async fn rename_payment_method(&self, id: &PaymentMethodId, name: &str) -> Outcome<()> {
        self.change_payment_methods(async |book| book.rename(id, name))
            .await
    }

    /// TRX-170, TRX-210: its transactions counted under the writing lock (TRX-180), so none
    /// gets it between the count and the deletion.
    pub async fn delete_payment_method(&self, id: &PaymentMethodId) -> Outcome<()> {
        self.change_payment_methods(async |book| {
            book.known(id)?;
            let transaction_count = self.repository.count_of_payment_method(id).await?;
            book.delete(id, transaction_count)
        })
        .await
    }

    /// IMP-220: the accounts that have at least one transaction, read without the writing lock,
    /// so that a use case can read them before it takes the other contexts' locks.
    pub async fn accounts_with_transactions(
        &self,
    ) -> Result<HashSet<AccountId>, TransactionsError> {
        self.repository.accounts_with_transactions().await
    }

    /// IMP-225: the number of transactions each account has; an account with none is absent.
    pub async fn counts_by_account(&self) -> Result<HashMap<AccountId, u32>, TransactionsError> {
        self.repository.counts_by_account().await
    }

    /// The import's transactions, to fill: the payment methods and the accounts that have
    /// transactions, read under the writing lock, which it holds until published or dropped.
    pub async fn stage_import(&self) -> Result<TransactionsImport<'_, R>, TransactionsError> {
        let writing = self.writing.lock().await;
        let before = self.repository.load_payment_methods().await?;
        Ok(TransactionsImport {
            service: self,
            _writing: writing,
            after: before.clone(),
            before,
            with_transactions: self.repository.accounts_with_transactions().await?,
            transactions: Vec::new(),
            positions: HashMap::new(),
            transfers: Vec::new(),
            in_a_transfer: HashSet::new(),
            replacing: Vec::new(),
            removed: Vec::new(),
            receiving: Vec::new(),
            payment_method_facts: Vec::new(),
        })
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
    ) -> Result<(Vec<ListedTransaction>, TransactionSums), TransactionsError> {
        let listed = self.repository.listed(account, opening_balance).await?;
        let sums = TransactionSums::of(&listed);
        Ok((listed, sums))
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

    /// CAT-090: the number of transactions filed under a category (TRX-250).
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

/// The transactions an import brings, the transfers it links between them and the accounts whose
/// transactions it replaces, unsaved, under the writing lock (IMP-210 to IMP-260, IMP-226,
/// IMP-310):
/// the use case `import` fills it, saves it on its unit of work with the other domains'
/// changes, commits, then publishes it. Dropped, it saved nothing and publishes nothing.
pub struct TransactionsImport<'a, R> {
    service: &'a TransactionsService<R>,
    _writing: MutexGuard<'a, ()>,
    before: PaymentMethodBook,
    after: PaymentMethodBook,
    with_transactions: HashSet<AccountId>,
    transactions: Vec<Transaction>,
    /// Each transaction's place in `transactions`.
    positions: HashMap<TransactionId, usize>,
    transfers: Vec<Transfer>,
    /// The transactions of `transfers` (TRX-260).
    in_a_transfer: HashSet<TransactionId>,
    /// The accounts whose transactions are removed before the others are added (IMP-226).
    replacing: Vec<AccountId>,
    /// The transfers removed with them (TRX-290), each with the account its change names.
    removed: Vec<(Transfer, AccountId)>,
    /// The accounts that receive a transaction, each once, in the order they first do.
    receiving: Vec<AccountId>,
    payment_method_facts: Vec<Fact>,
}

impl<R: TransactionsRepository> TransactionsImport<'_, R> {
    /// IMP-220: whether an account has at least one stored transaction.
    pub fn has_transactions(&self, account: &AccountId) -> bool {
        self.with_transactions.contains(account)
    }

    /// IMP-226: the account's transactions are removed, with every transfer one of them is in
    /// (TRX-290), before this import's are added. False, and nothing done, for an account with
    /// no transaction. A removed transfer's change names the account of the transaction it
    /// leaves, or of its outgoing one when both are removed.
    pub async fn replace(&mut self, account: &AccountId) -> Result<bool, TransactionsError> {
        if !self.with_transactions.remove(account) {
            return Ok(false);
        }
        let transfers = self
            .service
            .repository
            .transfers_of_account(account)
            .await?;
        for (transfer, outgoing_account, incoming_account) in transfers {
            if let Some((_, named)) = self
                .removed
                .iter_mut()
                .find(|(removed, _)| removed.outgoing == transfer.outgoing)
            {
                *named = outgoing_account;
                continue;
            }
            let left = if &outgoing_account == account {
                incoming_account
            } else {
                outgoing_account
            };
            self.removed.push((transfer, left));
        }
        self.replacing.push(account.clone());
        Ok(true)
    }

    /// IMP-250: the payment method that has this name (TRX-090), created when none has
    /// (TRX-150); none for a blank name.
    pub fn payment_method_named(
        &mut self,
        name: &str,
    ) -> Result<Option<PaymentMethodId>, TransactionsError> {
        let key = name_key_of(name);
        if key.is_empty() {
            return Ok(None);
        }
        let existing = self
            .after
            .payment_methods()
            .iter()
            .find(|p| name_key_of(&p.name) == key);
        if let Some(existing) = existing {
            return Ok(Some(existing.payment_method_id.clone()));
        }
        let (id, facts) = self.after.create(name)?;
        self.payment_method_facts.extend(facts);
        Ok(Some(id))
    }

    /// IMP-210: a transaction to bring, with TRX-140's limits; recorded in the order added
    /// (IMP-215). Its identity, by which `link` names it.
    pub fn add(&mut self, given: NewTransaction) -> Result<TransactionId, TransactionsError> {
        let transaction = Transaction::new(given)?;
        if !self.receiving.contains(&transaction.account_id) {
            self.receiving.push(transaction.account_id.clone());
        }
        let id = transaction.id.clone();
        self.positions.insert(id.clone(), self.transactions.len());
        self.transactions.push(transaction);
        Ok(id)
    }

    /// IMP-310: a transfer of two transactions this import brings, with TRX-260's and TRX-270's
    /// limits.
    pub fn link(
        &mut self,
        outgoing: &TransactionId,
        incoming: &TransactionId,
    ) -> Result<(), TransactionsError> {
        let added = |id: &TransactionId| self.positions.get(id).map(|&at| &self.transactions[at]);
        let transfer = Transfer::link(added(outgoing), added(incoming), |id| {
            self.in_a_transfer.contains(id)
        })?;
        self.in_a_transfer.insert(transfer.outgoing.clone());
        self.in_a_transfer.insert(transfer.incoming.clone());
        self.transfers.push(transfer);
        Ok(())
    }

    /// Writes the replacings, the payment methods created, the transactions and the transfers on
    /// `work`.
    pub async fn save_in(&self, work: &mut UnitOfWork) -> Result<(), TransactionsError> {
        let repository = &self.service.repository;
        for account in &self.replacing {
            repository
                .remove_account_transactions_in(work, account)
                .await?;
        }
        repository
            .save_payment_methods(work, &self.before, &self.after, false)
            .await?;
        repository.add_in(work, &self.transactions).await?;
        repository.add_transfers_in(work, &self.transfers).await
    }

    /// Once saved: publishes *transactions replaced* once for each account whose transactions
    /// were replaced (IMP-226), *transfer removed* once for each transfer removed (TRX-290),
    /// *payment method created* for the payment methods created, then *transactions imported*
    /// once for each account that received a transaction (IMP-210), then *transfers linked*
    /// once when a transfer was linked (IMP-310).
    pub fn publish(self) -> Vec<(Option<AccountId>, Vec<Fact>)> {
        let mut published = Vec::new();
        for account in self.replacing {
            published.push((Some(account), vec![Fact::TransactionsReplaced]));
        }
        for (_, account) in self.removed {
            published.push((Some(account), vec![Fact::TransferRemoved]));
        }
        if !self.payment_method_facts.is_empty() {
            published.push((None, self.payment_method_facts));
        }
        for account in self.receiving {
            published.push((Some(account), vec![Fact::TransactionsImported]));
        }
        if !self.transfers.is_empty() {
            published.push((None, vec![Fact::TransfersLinked]));
        }
        for (account_id, facts) in &published {
            self.service.bus.publish(Change::Transactions {
                account_id: account_id.clone(),
                facts: facts.clone(),
            });
        }
        published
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
