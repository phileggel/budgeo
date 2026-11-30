//! The payees domain's commands: none needs the payees alone (`docs/contracts/payees-contract.md`).
//! `get_payees`, `create_payee` and `change_payee` are the use case `payee_categories`'s;
//! `merge_payee` and `delete_payee` the use case `payee_transactions`'s.

use super::domain::Outcome;
use super::error::PayeesError;
use super::repository::SqlitePayeesRepository;
use super::service::PayeesService;

/// The payees service the window's commands share.
pub type Payees = PayeesService<SqlitePayeesRepository>;

/// A command's result; its facts reach the window through the change bus (ADR-002).
pub(crate) fn without_facts<T>(outcome: Outcome<T>) -> Result<T, PayeesError> {
    Ok(outcome?.0)
}
