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

/// ACC-030, then TRX-010, each in its own write and each once: when its first ones were never
/// created. A failure of the second leaves the first done; the next start creates the payment
/// methods.
pub async fn prepare_first_start<A: AccountsRepository, T: TransactionsRepository>(
    accounts: &AccountsService<A>,
    transactions: &TransactionsService<T>,
    language: Language,
) -> Result<(), AccountsError> {
    accounts.prepare_first_start(language).await?;
    let language = match language {
        Language::Fr => TransactionsLanguage::Fr,
        Language::En => TransactionsLanguage::En,
    };
    transactions
        .prepare_payment_methods(language)
        .await
        .map_err(|_| AccountsError::StorageFailure)?;
    Ok(())
}
