use super::*;
use crate::context::accounts::{domain, error};
use crate::logging::captured;
use crate::newer_version;

#[test]
fn test_failed_start_is_logged() {
    let error = sqlx::Error::Protocol("near 'Banque Zéphyr-4711'".to_owned());
    let log = captured(|| logged_start_failure("database", &error));
    assert!(log.contains("start"), "{log}");
    assert!(log.contains("database"), "{log}");
    assert!(!log.contains("Zéphyr"), "{log}");
}

/// Writes the frontend's copy of the backend's types (`just generate-types`); the
/// harness fails when the committed copy differs.
#[test]
fn export_bindings() {
    let types = specta::Types::default()
        .register::<crate::AppInfo>()
        .register::<domain::Language>()
        .register::<domain::NewAccount>()
        .register::<domain::AccountValues>()
        .register::<domain::AccountsOverview>()
        .register::<domain::AccountLists>()
        .register::<domain::AccountGroupId>()
        .register::<domain::AccountId>()
        .register::<domain::BankId>()
        .register::<domain::HolderId>()
        .register::<error::AccountsError>()
        .register::<crate::changes::Changes>()
        .register::<crate::context::categories::domain::CategoryNode>()
        .register::<crate::context::categories::domain::Place>()
        .register::<crate::context::categories::error::CategoriesError>()
        .register::<crate::context::payees::domain::PayeeSummary>()
        .register::<crate::context::payees::domain::PayeeValues>()
        .register::<crate::context::payees::domain::PayeeId>()
        .register::<crate::context::payees::domain::DefaultCategoryId>()
        .register::<crate::context::payees::error::PayeesError>()
        .register::<crate::context::transactions::domain::PaymentMethodSummary>()
        .register::<crate::context::transactions::error::TransactionsError>()
        .register::<crate::use_cases::account_transactions::AccountTransactions>()
        .register::<newer_version::NewerVersion>()
        .register::<newer_version::DownloadProgress>()
        .register::<newer_version::NewerVersionError>()
        .register::<crate::use_cases::migration::MigrationResult>()
        .register::<crate::use_cases::migration::preview::MigrationPreview>()
        .register::<crate::use_cases::migration::answers::MigrationAnswers>()
        .register::<crate::use_cases::migration::MigrationProgress>()
        .register::<crate::use_cases::migration::MigrationError>();
    specta_typescript::Typescript::default()
        .export_to("../src/bindings.ts", &types, specta_serde::Format)
        .expect("the bindings are written");
}
