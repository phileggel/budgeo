# Payees contract

> Last updated by: `core/payees.md` (PAY-060, PAY-070, PAY-090, PAY-110), `core/transactions.md` (TRX-070), `core/migration.md` (IMP-016, IMP-020, IMP-170, IMP-190, IMP-240), #86, #94, #84, #85, #151, #166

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
  interface's language. A default category that no category has reads as none: a payee holds
  a category's identity with no link the database keeps between the two domains.
- `get_payees`, `create_payee` and `change_payee` are the use case `payee_categories`'s (they
  read the categories: to read a default category that no category has as none, and to
  refuse a default category that does not exist, PAY-020, PAY-100); `get_payees` also counts
  each payee's transactions (PAY-090, `transactions-contract.md`). `merge_payee` and
  `delete_payee` are the use case `payee_transactions`'s (they read or move the
  transactions).
- `change_payee` takes every value of the payee and applies together (PAY-050) each one that
  differs, each recording its own fact; one refused value applies none. A change that leaves
  the payee as it was is admitted and records no fact (PAY-080).
- `merge_payee` merges `payee_id` into `kept_payee_id`: every transaction of the payee merged
  has the payee kept, and nothing else of it changes (TRX-070); the payee kept keeps its name,
  default category and note, the payee merged is deleted (PAY-060). Only `payees_merged` is
  recorded. A refused merge moves no transaction. The transactions and the payees are saved
  together or not at all: when either cannot be written, nothing changes, nothing is
  published, and the command fails with `storage_failure`.
- `delete_payee` counts the payee's transactions, in every account, open or closed (PAY-090),
  and fails with `has_transactions` when there is one or more (PAY-070).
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
  (the README, § Across domains). Its facts touch no account: the window reads the payees
  again, and, for `payees_merged` only, every account's transactions, which hold a payee by
  its identity.
- **`PayeeFact`** (`Fact` in the core): one of the event names below.

## The former software's payee export

What the migration (`core/migration.md`, IMP; `use_cases/migration/`, its command in the accounts
contract) reads for the payees. In Windows-1252.

- **Which file**: a file whose name ends in `.csv` (any case) whose first line names its
  columns, separated by `;` and each in double quotes or not, among them `Code`, `Lib` and
  `Rub` (IMP-020).
- **Refused folders** (IMP-020): no `.csv` file is `no_payee_export`; several payee exports
  are `several_payee_exports`. With `.csv` files and no payee export among them, one that
  cannot be opened makes it `payee_export_unreadable`, else `not_a_payee_export`.
- **Its rows**: each row after the first is a payee, in the export's order; a blank row is
  none. A field in double quotes may hold `;` and line breaks, and `""` is a quote in it. A
  payee's name is its `Lib`, its note its `Rmq` (blank, or no such column: none), and the
  category code of its default category its `Rub` (blank: none) (IMP-170, IMP-190).
- **Unreadable** (IMP-020, `payee_export_unreadable`): a quote left open, or a row whose
  fields are not as many as the first line's columns.

## Events

A fact is not stored: it names a change, in the tests and on the change bus (ADR-002).

| Event                            | Recorded when (rule) |
| -------------------------------- | -------------------- |
| `payee_created`                  | PAY-040, IMP-240     |
| `payee_renamed`                  | PAY-050              |
| `payee_default_category_changed` | PAY-050, CAT-090     |
| `payee_note_changed`             | PAY-050              |
| `payees_merged`                  | PAY-060              |
| `payee_deleted`                  | PAY-070              |
| `budgeo_emptied`                 | IMP-016              |

## Changelog

- 2026-11-30 — created, from `core/payees.md` (PAY-010 to PAY-110) and `core/categories.md`
  (CAT-090) (#19).
- 2026-11-30 — `merge_payee` and `delete_payee` become the use case `payee_transactions`'s,
  same names and arguments: a merge moves the payee merged's transactions to the payee kept,
  a payee that transactions have is not deleted, and `get_payees` counts each payee's
  transactions; a merge whose payees cannot be written after its transactions moved still
  has the window read them again, from `core/payees.md` (PAY-060, PAY-070, PAY-090) and
  `core/transactions.md` (TRX-070) (#86).
- 2026-12-04 — `merge_payee` saves the transactions and the payees together or not at all: a
  merge whose payees cannot be written no longer tells the window that the transactions
  moved. `get_payees` keeps reading an unknown default category as none, for another reason.
  From `core/payees.md` (PAY-060, PAY-110) and `core/transactions.md` (TRX-070) (#94).
- 2026-12-05 — the former software's payee export, which the import requires, from
  `core/import.md` (IMP-020) (#84).
- 2026-12-05 — what the import reads of the payee export's rows, from `core/import.md`
  (IMP-020, IMP-170, IMP-190) (#85).
- 2026-12-12 — `payee_created` cites IMP-240, the import's creation of a transaction's payee,
  from `core/import.md` (IMP-240) (#151).
- 2026-12-19 — the import is the migration (`accounts-contract.md`), and empties Budgeo first:
  the event `budgeo_emptied`, from `core/migration.md` (IMP-016) (#166).
