//! Budgeo's first start (`core/accounts.md` ACC-030, `core/transactions.md` TRX-010), through
//! the accounts and transactions contexts' public surfaces: the first account groups and
//! holder, then the first payment methods, each once and in the interface's language.

pub mod api;

use crate::context::accounts::domain::Language;
use crate::context::accounts::error::AccountsError;
use crate::context::accounts::repository::AccountsRepository;
use crate::context::accounts::service::AccountsService;
use crate::context::transactions::domain::Language as TransactionsLanguage;
use crate::context::transactions::repository::TransactionsRepository;
use crate::context::transactions::service::TransactionsService;
use crate::unit_of_work::Storage;

/// ACC-030 and TRX-010, each once (when its first ones were never created), saved together or
/// not at all: a failure leaves neither, and the next start creates both.
pub async fn prepare_first_start<A: AccountsRepository, T: TransactionsRepository>(
    storage: &Storage,
    accounts: &AccountsService<A>,
    transactions: &TransactionsService<T>,
    language: Language,
) -> Result<(), AccountsError> {
    let storage_failure = |_| AccountsError::StorageFailure;
    let first_account_groups = accounts.stage_first_start(language).await?;
    let language = match language {
        Language::Fr => TransactionsLanguage::Fr,
        Language::En => TransactionsLanguage::En,
    };
    let first_payment_methods = transactions
        .stage_payment_methods(language)
        .await
        .map_err(storage_failure)?;
    let mut work = storage.begin().await.map_err(AccountsError::from)?;
    first_account_groups.save_in(&mut work).await?;
    first_payment_methods
        .save_in(&mut work)
        .await
        .map_err(storage_failure)?;
    work.commit().await.map_err(AccountsError::from)?;
    first_account_groups.publish();
    first_payment_methods.publish();
    Ok(())
}
