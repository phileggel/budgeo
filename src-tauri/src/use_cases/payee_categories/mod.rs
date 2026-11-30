//! What spans payees and categories (`core/payees.md`, `core/categories.md`), through the two
//! contexts' public surfaces: a payee's default category must exist (PAY-020, PAY-100), and a
//! category deleted leaves the payees whose default category it was with none (CAT-090). The
//! payees it reads take their transaction counts (PAY-090) from its caller; a category that
//! transactions are filed under is not deleted (CAT-090), through the transactions context's
//! public surface.

pub mod api;

use std::collections::{HashMap, HashSet};

use tokio::sync::Mutex;

use crate::context::categories::domain::CategoryId;
use crate::context::categories::error::CategoriesError;
use crate::context::categories::repository::CategoriesRepository;
use crate::context::categories::service::CategoriesService;
use crate::context::payees::domain::{
    DefaultCategoryId, Outcome as PayeeOutcome, PayeeId, PayeeSummary, PayeeValues,
};
use crate::context::payees::error::PayeesError;
use crate::context::payees::repository::PayeesRepository;
use crate::context::payees::service::PayeesService;
use crate::context::transactions::domain::CategoryId as TransactionsCategoryId;
use crate::context::transactions::repository::TransactionsRepository;
use crate::context::transactions::service::TransactionsService;
use crate::logging;

/// The use case's state: one of its changes at a time, so that a category cannot be deleted
/// between the check that it exists and the save of the payee that names it.
#[derive(Default)]
pub struct PayeeCategories {
    writing: Mutex<()>,
}

/// The default categories a payee may have: every category, of either kind and at any level
/// (PAY-020). The categories are only read: a failure to read them is a storage failure.
async fn existing_categories<C: CategoriesRepository>(
    categories: &CategoriesService<C>,
) -> Result<HashSet<DefaultCategoryId>, PayeesError> {
    let tree = categories
        .categories()
        .await
        .map_err(|_| PayeesError::StorageFailure)?;
    Ok(tree
        .into_iter()
        .map(|node| DefaultCategoryId(node.category_id.0))
        .collect())
}

impl PayeeCategories {
    /// PAY-110, each payee with its transaction count (PAY-090), as the transactions domain
    /// counts them. A default category that no category has reads as none: a category deleted
    /// whose payees could not be written after it (`delete_category`) leaves none on them, and
    /// changing such a payee clears it.
    pub async fn payees<C: CategoriesRepository, P: PayeesRepository, T: TransactionsRepository>(
        &self,
        categories: &CategoriesService<C>,
        payees: &PayeesService<P>,
        transactions: &TransactionsService<T>,
    ) -> Result<Vec<PayeeSummary>, PayeesError> {
        // PAY-090: the counts from the transactions; their failure was logged where it failed.
        let transaction_counts = transactions
            .transaction_counts()
            .await
            .map_err(|_| PayeesError::StorageFailure)?;
        let existing = existing_categories(categories).await?;
        let counts: HashMap<PayeeId, u32> = transaction_counts
            .iter()
            .map(|(payee, count)| (PayeeId(payee.0.clone()), *count))
            .collect();
        let mut summaries = payees.payees(&counts).await?;
        for summary in &mut summaries {
            if summary
                .default_category_id
                .as_ref()
                .is_some_and(|category| !existing.contains(category))
            {
                summary.default_category_id = None;
            }
        }
        Ok(summaries)
    }

    /// PAY-040, a default category that exists (PAY-020, PAY-100).
    pub async fn create_payee<C: CategoriesRepository, P: PayeesRepository>(
        &self,
        categories: &CategoriesService<C>,
        payees: &PayeesService<P>,
        values: PayeeValues,
    ) -> PayeeOutcome<PayeeId> {
        let _writing = self.writing.lock().await;
        let existing = existing_categories(categories).await?;
        payees.create_payee(values, &existing).await
    }

    /// PAY-050, PAY-080, a default category that exists (PAY-020, PAY-100).
    pub async fn change_payee<C: CategoriesRepository, P: PayeesRepository>(
        &self,
        categories: &CategoriesService<C>,
        payees: &PayeesService<P>,
        id: &PayeeId,
        values: PayeeValues,
    ) -> PayeeOutcome<()> {
        let _writing = self.writing.lock().await;
        let existing = existing_categories(categories).await?;
        payees.change_payee(id, values, &existing).await
    }

    /// CAT-090: the category deleted by the categories domain's rules, given the number of
    /// transactions filed under it, then the payees whose default category it was left with
    /// none, each recording *payee default category changed*. A refused deletion changes no
    /// payee.
    ///
    /// The two writes are two transactions, one per domain (the owner's choice, #19): when the
    /// payees cannot be written after the category is deleted, the deletion stays, the command
    /// fails with a storage failure, and the payees that still hold the category read it as
    /// none (`payees`).
    pub async fn delete_category<
        C: CategoriesRepository,
        P: PayeesRepository,
        T: TransactionsRepository,
    >(
        &self,
        categories: &CategoriesService<C>,
        payees: &PayeesService<P>,
        transactions: &TransactionsService<T>,
        id: &CategoryId,
    ) -> Result<(), CategoriesError> {
        let _writing = self.writing.lock().await;
        let filed = transactions
            .transaction_count_of_category(&TransactionsCategoryId(id.0.clone()))
            .await
            .map_err(|_| CategoriesError::StorageFailure)?;
        categories.delete_category(id, filed).await?;
        payees
            .clear_default_category(&DefaultCategoryId(id.0.clone()))
            .await
            .map_err(|_| {
                tracing::error!(
                    target: logging::STORAGE,
                    category_id = %id.0,
                    "a category was deleted, its payees still have it as default category"
                );
                CategoriesError::StorageFailure
            })?;
        Ok(())
    }
}
