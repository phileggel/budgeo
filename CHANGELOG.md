# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.9.0] - 2026-12-20

### Added

- the migration says what it needs, asks about the transfers and shows what it will bring
- an investment account shows what is paid in and the value the owner types
- Budgeo wears Cobalt, a cobalt band over each view, round buttons and its own fields, in light and dark

### Fixed

- the refused account exports are all counted when the folder lacks a file
- a category with no name no longer refuses the migration, it comes with a generated name
- the migration refuses a folder with no transaction, and no longer proposes To sort

## [0.8.0] - 2026-12-12

### Added

- running the import again offers to replace an account's transactions, and removes the transfers they were in
- the list shows each amount in a Debit or a Credit column, and leaves the payment method out when narrow
- the import links the two sides of a transfer, and the list names the account on its other side

## [0.7.0] - 2026-12-06

### Added

- the import brings a split transaction with its lines, and the list shows them under it
- the import brings every transaction of the former software's account exports

### Fixed

- the import names a refused account export without its file's extension
- the lists of accounts, payees and categories scroll to keep the selected item in sight

## [0.6.0] - 2026-12-05

### Added

- the owner folds the navigation away to a rail with Ctrl+B
- the import gives an account of a savings account group the type savings
- the import names the line of a category or payee refused for an empty name

### Fixed

- confirming the account dialog marks every field at fault at once
- running the import again brings back no account group the owner renamed
- deleting a category with transactions says why it stays
- the view accounts scrolls inside the window, every row drawn whole
- an account's name stays on one line in a narrow view of the accounts

## [0.5.0] - 2026-12-05

### Added

- the owner filters and sorts an account's transactions
- the owner keeps the list of payment methods
- the owner imports the payees of MS Comptes Bancaires with their note and default category
- the owner imports the category tree of MS Comptes Bancaires, all or nothing

## [0.4.0] - 2026-11-30

### Added

- the owner opens an account and sees its transactions with a running balance
- the owner keeps a list of payees, each with a default category, in a view of their own
- the owner imports the accounts of MS Comptes Bancaires from the window
- the owner creates an account without a holder

## [0.3.0] - 2026-11-29

### Added

- the owner organises categories as a tree of income and expenses, in a view of their own
- the accounts view answers the mouse for every key, and shows its keys in menus and the F1 help

### Fixed

- after a dialog closes, the focus is back where it was before it opened

## [0.2.0] - 2026-11-29

### Added

- Budgeo tells the owner a newer version is available and installs it on request
- the owner creates, groups, changes and closes accounts and sees their balances
- Budgeo has its own look, Graphite, in light and dark following Windows
