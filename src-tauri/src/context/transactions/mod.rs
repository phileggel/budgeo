//! The transactions domain (`core/transactions.md`, TRX): the transactions of the owner's
//! accounts and their payment methods. Its public surface: the commands, the service, the
//! repository, the domain's types. What spans transactions and another domain (an account's
//! balances and its transactions, a payee merged or deleted, a category deleted) is a use
//! case's.

pub mod api;
pub mod domain;
pub mod error;
pub mod repository;
pub mod service;
