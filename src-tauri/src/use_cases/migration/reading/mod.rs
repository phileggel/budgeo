//! Reading the former software's exports (`accounts-contract.md` § The former software's
//! exports), apart from what writes into Budgeo. All are in Windows-1252, whatever their
//! declaration says. `folder.rs` asks `accounts.rs` and `transactions.rs` which exports they
//! could not bring, so that a folder is refused before anything is planned (IMP-020, IMP-300).

pub(super) mod account_export;
pub(super) mod amounts;
pub mod folder;
pub(super) mod payee_export;
pub(super) mod reports;

/// A file of the former software as text.
pub(crate) fn decode(bytes: &[u8]) -> String {
    encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned()
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
