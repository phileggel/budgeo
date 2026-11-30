//! The payees domain (`core/payees.md`, PAY): the payees, each with its default category and
//! its note. Its public surface: the commands, the service, the repository, the domain's types.
//! What spans payees and categories (a default category that must exist, a category deleted)
//! is the use case `payee_categories`'s.

pub mod api;
pub mod domain;
pub mod error;
pub mod repository;
pub mod service;
