# Payees contract

> Last updated by: `core/payees.md` (PAY-010 to PAY-110), `core/categories.md` (CAT-090)

## Commands

| Command        | Args                                          | Return              | Errors                                                                                                                                         |
| -------------- | --------------------------------------------- | ------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------- |
| `get_payees`   | —                                             | `Vec<PayeeSummary>` | `StorageFailure`                                                                                                                               |
| `create_payee` | `payee: PayeeValues`                          | `PayeeId`           | `Refused` (PAY-010, PAY-020, PAY-030, PAY-040, PAY-100), the boundary's argument error (a host string), `StorageFailure`                       |
| `change_payee` | `payee_id: PayeeId`, `payee: PayeeValues`     | `()`                | `Refused` (PAY-010, PAY-020, PAY-030, PAY-050, PAY-100), `NotFound` (PAY-100), the boundary's argument error (a host string), `StorageFailure` |
| `merge_payee`  | `payee_id: PayeeId`, `kept_payee_id: PayeeId` | `()`                | `MergedIntoItself` (PAY-060), `NotFound` (PAY-100), `StorageFailure`                                                                           |
| `delete_payee` | `payee_id: PayeeId`                           | `()`                | `HasTransactions` (PAY-070, PAY-090), `NotFound` (PAY-100), `StorageFailure`                                                                   |

- `get_payees` reads PAY-110: every payee with its default category, its note and its
  transaction count (PAY-090), sorted by name ignoring case; the window orders them in the
  interface's language. A default category that no category has reads as none: a category
  deleted whose payees could not be written after it (`delete_category`,
  `categories-contract.md`) leaves none on them. A `change_payee` that sends none then clears
  it, recording `payee_default_category_changed`.
- `get_payees`, `create_payee` and `change_payee` are the use case `payee_categories`'s (they
  read the categories: to read a default category that no category has as none, and to
  refuse a default category that does not exist, PAY-020, PAY-100); the other commands are
  the payees context's.
- `change_payee` takes every value of the payee and applies together (PAY-050) each one that
  differs, each recording its own fact; one refused value applies none. A change that leaves
  the payee as it was is admitted and records no fact (PAY-080).
- `merge_payee` merges `payee_id` into `kept_payee_id`: the payee kept keeps its name,
  default category and note, the payee merged is deleted (PAY-060).
- No transaction exists yet (#86): the transaction count is 0 for every payee, so
  `delete_payee` refuses no deletion with `has_transactions` and a merge moves no transaction
  (TRX-070), until transactions are kept.
- `delete_category` (`categories-contract.md`) also records `payee_default_category_changed`
  for each payee whose default category it was (CAT-090).
- _A command fails with `not_found` before anything else is checked: `merge_payee` checks
  both payees, then whether they are the same (`merged_into_itself`)._

## Shared types

- **`PayeeId`**: a payee's identity, a `String` (a UUID the core makes).
- **`DefaultCategoryId`**: a payee's default category, a category's identity
  (`CategoryId`, `categories-contract.md`) as the payees domain holds it, a `String`.
- **`PayeeValues`**: every value of a payee the owner sets: `name: String` (PAY-010),
  `default_category_id: Option<DefaultCategoryId>` (none: the payee has no default category,
  PAY-020), `note: Option<String>` (none, or blank: the payee has no note, PAY-030). An unknown
  field is rejected before the command runs, as the boundary's argument error (a host string).
- **`PayeeSummary`**: a payee as the window reads it: `payee_id: PayeeId`, `name: String`,
  `default_category_id: Option<DefaultCategoryId>` (none: no default category),
  `note: Option<String>` (none: no note), `transaction_count: u32` (PAY-090).
- **`PayeeRefusal`** (`Refusal` in the core): `name_empty`, `name_too_long`, `name_taken`
  (PAY-010), `default_category_unknown` (PAY-020, PAY-100), `note_too_long` (PAY-030).
- **`PayeesError`**, by its `code`:
  - `refused`, with `refusals: Vec<PayeeRefusal>`, every refused value at once (PAY-040,
    PAY-050);
  - `not_found`: the payee, or the payee kept, does not exist (PAY-100);
  - `merged_into_itself` (PAY-060);
  - `has_transactions`, with `transaction_count: u32` (PAY-070, PAY-090);
  - `storage_failure`: the database could not be read or written, or holds a value the core
    cannot read.
- **`Change`**, its variant for this domain: `{ domain: "payees", facts: Vec<PayeeFact> }`
  (the README, § Across domains).
- **`PayeeFact`** (`Fact` in the core): one of the event names below.

## Events

A fact is not stored: it names a change, in the tests and on the change bus (ADR-002).

| Event                            | Recorded when (rule) |
| -------------------------------- | -------------------- |
| `payee_created`                  | PAY-040              |
| `payee_renamed`                  | PAY-050              |
| `payee_default_category_changed` | PAY-050, CAT-090     |
| `payee_note_changed`             | PAY-050              |
| `payees_merged`                  | PAY-060              |
| `payee_deleted`                  | PAY-070              |

## Changelog

- 2026-11-30 — created, from `core/payees.md` (PAY-010 to PAY-110) and `core/categories.md`
  (CAT-090) (#19).
