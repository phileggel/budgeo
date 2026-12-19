# Accounts contract

> Last updated by: `core/accounts.md` (ACC-010, ACC-015, ACC-030, ACC-165, ACC-167, ACC-325 to ACC-360, ACC-390 to ACC-420), `core/transactions.md` (TRX-010, TRX-245), `core/migration.md` (IMP-010 to IMP-395), `surfaces/frontend/migration.md` (IMV-020, IMV-070, IMV-420, IMV-510, IMV-540), `surfaces/frontend/accounts.md` (ACV-580 to ACV-730), `surfaces/frontend/transactions.md` (TRV-340), `surfaces/frontend/common.md` (UXC-190, UXC-320), ADR-002, #86, #94, #84, #85, #116, #117, #131, #143, #138, #139, #140, #141, #151, #150, #166, #155, #210, #216, #211

## Commands

| Command                     | Args                                                                                                        | Return             | Errors                                                                                                                                                                                                                                                                  |
| --------------------------- | ----------------------------------------------------------------------------------------------------------- | ------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `prepare_first_start`       | `language: Language`                                                                                        | `()`               | `StorageFailure`                                                                                                                                                                                                                                                        |
| `get_accounts`              | —                                                                                                           | `AccountsOverview` | `StorageFailure`                                                                                                                                                                                                                                                        |
| `get_account_lists`         | —                                                                                                           | `AccountLists`     | `StorageFailure`                                                                                                                                                                                                                                                        |
| `create_account_group`      | `name: String`                                                                                              | `AccountGroupId`   | `Refused` (ACC-020), `StorageFailure`                                                                                                                                                                                                                                   |
| `rename_account_group`      | `account_group_id: AccountGroupId`, `name: String`                                                          | `()`               | `Refused` (ACC-020), `NotFound` (ACC-310), `StorageFailure`                                                                                                                                                                                                             |
| `reorder_account_group`     | `account_group_id: AccountGroupId`, `position: u32`                                                         | `()`               | `PositionOutOfRange` (ACC-070), `NotFound` (ACC-310), `StorageFailure`                                                                                                                                                                                                  |
| `delete_account_group`      | `account_group_id: AccountGroupId`                                                                          | `()`               | `InUse` (ACC-080), `NotFound` (ACC-310), `StorageFailure`                                                                                                                                                                                                               |
| `create_bank`               | `name: String`                                                                                              | `BankId`           | `Refused` (ACC-020), `StorageFailure`                                                                                                                                                                                                                                   |
| `rename_bank`               | `bank_id: BankId`, `name: String`                                                                           | `()`               | `Refused` (ACC-020), `NotFound` (ACC-310), `StorageFailure`                                                                                                                                                                                                             |
| `delete_bank`               | `bank_id: BankId`                                                                                           | `()`               | `InUse` (ACC-110), `NotFound` (ACC-310), `StorageFailure`                                                                                                                                                                                                               |
| `create_holder`             | `name: String`                                                                                              | `HolderId`         | `Refused` (ACC-020), `StorageFailure`                                                                                                                                                                                                                                   |
| `rename_holder`             | `holder_id: HolderId`, `name: String`                                                                       | `()`               | `Refused` (ACC-020), `NotFound` (ACC-310), `StorageFailure`                                                                                                                                                                                                             |
| `delete_holder`             | `holder_id: HolderId`                                                                                       | `()`               | `InUse` (ACC-140), `NotFound` (ACC-310), `StorageFailure`                                                                                                                                                                                                               |
| `create_account`            | `account: NewAccount`                                                                                       | `AccountId`        | `Refused` (ACC-020, ACC-170 to ACC-200, ACC-310, ACC-390), the boundary's argument error (a host string, ACC-015), `StorageFailure`                                                                                                                                     |
| `change_account`            | `account_id: AccountId`, `account: AccountValues`                                                           | `()`               | `Refused` (ACC-020, ACC-165, ACC-170 to ACC-200, ACC-310, ACC-390), `NotFound` (ACC-310), the boundary's argument error (a host string, ACC-015), `StorageFailure`                                                                                                      |
| `check_account`             | `account_id: Option<AccountId>`, `account: AccountValues`                                                   | `()`               | `Refused` (ACC-020, ACC-165, ACC-170 to ACC-200, ACC-310, ACC-390), `NotFound` (ACC-310), the boundary's argument error (a host string, ACC-015), `StorageFailure`                                                                                                      |
| `reorder_account`           | `account_id: AccountId`, `position: u32`                                                                    | `()`               | `PositionOutOfRange` (ACC-230), `NotFound` (ACC-310), `StorageFailure`                                                                                                                                                                                                  |
| `close_account`             | `account_id: AccountId`                                                                                     | `()`               | `AlreadyClosed` (ACC-280), `NotFound` (ACC-310), `StorageFailure`                                                                                                                                                                                                       |
| `reopen_account`            | `account_id: AccountId`                                                                                     | `()`               | `AlreadyOpen` (ACC-290), `NotFound` (ACC-310), `StorageFailure`                                                                                                                                                                                                         |
| `set_valuation`             | `account_id: AccountId`, `amount: Amount`, `valuation_date: Date`                                           | `()`               | `Refused` (ACC-400), `NotFound` (ACC-310), the boundary's argument error (a host string, ACC-015), `StorageFailure`                                                                                                                                                     |
| `check_valuation`           | `account_id: AccountId`, `amount: Amount`                                                                   | `()`               | `Refused` (ACC-400), `NotFound` (ACC-310), the boundary's argument error (a host string, ACC-015), `StorageFailure`                                                                                                                                                     |
| `remove_valuation`          | `account_id: AccountId`                                                                                     | `()`               | `NotFound` (ACC-310), `StorageFailure`                                                                                                                                                                                                                                  |
| `choose_migration_folder`   | —                                                                                                           | `Option<String>`   | _Cannot fail: none when the owner chooses no folder (IMV-020)._                                                                                                                                                                                                         |
| `preview_migration`         | `language: Language`, `on_progress: Channel<MigrationProgress>`                                             | `MigrationPreview` | `NoFolderChosen` (IMV-070), `FolderUnusable` (IMP-020), `StorageFailure`                                                                                                                                                                                                |
| `preview_migration_answers` | `language: Language`, `answers: MigrationAnswers`                                                           | `MigrationPreview` | `NoFolderChosen` (IMV-070), `NewAccountRefused` (IMP-365), `UnknownAnswer` (IMP-360, IMP-365, IMP-370, IMP-390), the boundary's argument error (a host string), `StorageFailure`                                                                                        |
| `migrate_former_software`   | `language: Language`, `answers: MigrationAnswers`, `erase: bool`, `on_progress: Channel<MigrationProgress>` | `MigrationResult`  | `NoFolderChosen` (IMV-070), `FolderUnusable` (IMP-020), `FolderChanged` (IMP-022), `NotEmpty` (IMP-014), `NewAccountRefused` (IMP-365), `UnknownAnswer` (IMP-360, IMP-365, IMP-370, IMP-390), the boundary's argument error (a host string), `StorageFailure` (IMP-200) |

- `prepare_first_start` applies ACC-030, then TRX-010 (`transactions-contract.md`): it is the
  use case `first_start`'s. The frontend calls it when Budgeo starts, before `get_accounts`
  (ACV-010), with the interface's language. _It cannot be refused (no `refused`): ACC-030 and
  TRX-010 name no failure; each, once it has run, does nothing and records no fact, so
  nothing is published._ The two are saved together or not at all: when either cannot be
  written, neither is, nothing is published, it fails with `storage_failure`, and the next
  start creates both.
- _`create_account`, `check_account`, `change_account`, `set_valuation` and `check_valuation`: an amount with more than two
  decimals (ACC-015), an amount beyond 2^53 − 1 hundred-thousandths of a euro either way, or
  an unknown field is rejected before the command runs, as the
  boundary's argument error: the call rejects with the host's message (a string), not an
  `AccountsError`, and the command records nothing. The frontend refuses more than two decimals first
  (UXC-320)._
- A command whose target does not exist fails with `not_found` before any value is checked;
  `refused` then lists at most one refusal per value. For `holder_ids`, the first that holds
  of `holder_repeated`, `holder_unknown`; an empty list is admitted (ACC-200).
- A rename to the current name, or a reorder to the current position, is accepted and
  records nothing (ACC-320).
- `get_accounts` reads ACC-060 and ACC-325 to ACC-360; `get_account_lists` reads ACC-060
  and ACC-370. `get_accounts` is the use case `account_balances`'s: its balances come from
  each account's transactions (ACC-325 to ACC-340; `transactions-contract.md`).
- `check_account`, `change_account` and `set_valuation` are the use case `account_balances`'s
  too: they need the account's transactions, whether one is plain (ACC-165) and which are
  recorded before the valuation (ACC-330).
- `create_account` applies ACC-150 to ACC-200, and ACC-167 to an investment; a value sent as `null` takes its ACC-150
  default, applied by the core.
- `check_account` checks the values as `create_account` (no `account_id`) or `change_account`
  (an `account_id`) would, and saves and records nothing (UXC-190, ACC-390). _An unreadable
  opening balance or opening date is sent as any value the boundary admits (ACC-240,
  ACC-250); an unreadable overdraft limit as none (ACC-190, UXC-190)._
- `change_account` takes every value of the account dialog and applies together (ACC-380)
  each one that differs: the name by ACC-210, the account group by ACC-220, the opening
  balance by ACC-240, the opening date by ACC-250, the account details by ACC-260, left out
  of totals by ACC-270; a closed account alike (ACC-300). An overdraft limit given with the
  account type investment is dropped, never refused (ACC-167); an account that stops being an
  investment loses its valuation (ACC-420). A value that does not differ
  records nothing (ACC-320); `holder_ids` compare as a set, so a new order alone is no
  change. Its facts come in the order renamed, moved, opening balance, opening date,
  details, valuation removed, totals; one `account_details_changed` however many details differ.
- `set_valuation` applies ACC-400; it replaces the valuation held, and records nothing when it
  is the same. `remove_valuation` applies ACC-410. `check_valuation` checks the amount as
  `set_valuation` would, and saves and records nothing: the window asks it when the date typed
  cannot be read (UXC-190).

- `choose_migration_folder` opens the system's folder chooser; the folder chosen becomes the
  migration's, and `preview_migration` and `migrate_former_software` read that folder and no
  other (backend rules: a path from outside is read only where the owner chose it); none: the
  owner chose no folder, and the folder held stays as it was (IMV-020). It is held until
  Budgeo closes. No command gives it back: the dialog opens with no folder (IMV-070).
- `preview_migration` reads the chosen folder and plans its migration as if Budgeo were empty
  when it is not (IMP-016); it saves nothing and publishes nothing (IMP-018). It sends one
  `MigrationProgress` for each account export read (IMP-140). The core then holds what it read
  and a digest of each file, until another folder is chosen.
- `preview_migration_answers` plans what `preview_migration` read with the owner's answers so
  far, whole each time (IMP-018, IMP-330 to IMP-395): it reads no file, saves nothing and sends
  no progress. It fails with `no_folder_chosen` when no preview read the folder chosen.
- `migrate_former_software` reads the folder again, and fails with `folder_changed` when a file
  it reads is not the one the preview read, or when no preview read the folder (IMP-022): so a report gone since the
  preview is `folder_changed`, and only a folder that can no longer be read is
  `folder_unusable`. It
  then fails with `not_empty` when Budgeo holds an account or a transaction and `erase` is
  false (IMP-012, IMP-014). `erase` is the owner's confirmation; it removes nothing from an
  empty Budgeo (IMP-016). `answers` are the owner's, as the last preview took them.
  The migration applies IMP-016 to IMP-395 through the rules of `prepare_first_start` (after an
  emptying), `create_account_group`, `create_account`, `close_account`, `create_category`,
  `create_payee` and `create_payment_method`, and TRX-140's, TRX-260's and TRX-270's, and
  records their facts, `budgeo_emptied`, `transactions_migrated` and `transfers_linked`, and no
  other (IMP-120); a payee's default category is the category its category code designates once
  the categories are planned (IMP-190); `language` names the account group To sort (IMP-080),
  and what the first start creates, as ACC-030 and TRX-010 say. Each account export brought
  sends a `MigrationProgress` (IMP-140).
  It saves the emptying and everything it creates on one unit of work, then publishes their
  facts: a removal, a creation or a save that fails leaves Budgeo as it was, publishes nothing,
  and returns `storage_failure`; so does Budgeo closing before the end (IMP-200).

## Shared types

- **`Channel<T>`**: the host's channel from the core to the window, which the frontend makes
  (`Channel` of `@tauri-apps/api/core`) and listens to; each message is one `T`.
- **`MigrationProgress`**: `done: u32`, `count: u32`, account exports gone through of how many
  the folder holds (IMP-140).
- **`MigrationPreview`** (IMP-018): `accounts: Vec<PreviewAccount>`, each account the migration
  would create, in the order it would; `result: MigrationResult`, what it would give;
  `account_export_count: u32`, the account exports the folder holds, and
  `refused_export_count: u32`, those of them that are refused (IMP-020, IMP-030);
  `transfers_linked: u32`, the transfers between two accounts of the folder;
  `choices: Vec<PreviewChoice>`, the moves the owner is asked about (IMP-390), and
  `wordings: Vec<PreviewWording>` (IMP-340), both with those already answered;
  `listed_accounts: Vec<String>`, the accounts a wording can be attached to (IMP-360);
  `account_groups: Vec<String>`, in order (IMP-365), `proposed_account_group: String`, the one of
  them a new investment starts with (IMV-420), and
  `categories: Vec<PreviewCategory>`, in the tree's order (IMP-370), those Budgeo would hold;
  `other_expenses: String` and `other_income: String`, the names of IMP-285's categories; `holdings: Option<Holdings>`, none when Budgeo is empty (IMP-012).
- **`PreviewAccount`**: `account_name: String`, `transaction_count: u32`.
- **`PreviewMove`**: a transaction as the owner recognises it: `position: u32`, its place among
  the moves of the folder, by which an answer names it; `account_name: String`,
  `transaction_date: Date`, `amount: Amount`, `payee_name: Option<String>`,
  `note: Option<String>`, none when the account export gives none.
- **`PreviewChoice`**: `transaction: PreviewMove`, `candidates: Vec<PreviewMove>` (IMP-310,
  IMP-315), none left out when another answer takes it, and `suggestion: Option<u32>`, the
  position of the candidate suggested, none when none is (IMP-395).
- **`PreviewWording`** (IMP-340): `wording: String`, empty for the transactions with neither payee
  nor note; `transaction_count: u32`; `outgoing: Amount`, zero or less, and `incoming: Amount`,
  zero or more, the sums of each direction; `suggestion: Option<String>`, the name of the
  account suggested, none when none is (IMP-350).
- **`PreviewCategory`**: `name: String`, `kind: CategoryKind`, `path: Vec<String>`, the names from
  the top of its kind down to its own. `CategoryKind` is the categories contract's.
- **`MigrationAnswers`**: `matches: Vec<MatchAnswer>`, `wordings: Vec<WordingAnswer>` and
  `new_accounts: Vec<NewInvestment>`; none of them is needed, and one about a wording that no
  one-sided move has is left out. Its types take no field they do not know.
- **`MatchAnswer`** (IMP-390): `position: u32`, the move asked about; `other_side: Option<u32>`,
  the position of the candidate chosen, none when the owner says none of them is.
- **`WordingAnswer`**: `wording: String`, `becomes: WordingBecomes`.
- **`WordingBecomes`**, by its `kind`: `listed_account` with `account_name: String`, and
  `new_account` with `new_account: u32`, its index in `new_accounts`, from 0 (IMP-360); `plain`
  with `outgoing_category: Option<String>` and `incoming_category: Option<String>`, categories
  by name, none for the one of IMP-285 (IMP-370).
- **`NewInvestment`** (IMP-360): `name: String`, `account_group: String`, by its name; created only
  when a wording is attached to it.
- **`Holdings`**: `account_count: u32`, open and closed, and `transaction_count: u32`, what
  Budgeo holds and a confirmed migration removes.
- **`MigrationResult`** (IMP-130): `accounts_created: u32`, `accounts_to_sort: u32` (of those
  created, the ones in To sort and closed), `investments: Vec<String>` (the names of those that
  are investment accounts, IMP-360), `account_groups: u32` (those that hold an account
  created), `categories_created: u32`, `payees_created: u32`, `transactions_created: u32`,
  `transfers_created: u32`, `moves_left_plain: u32` (the transactions marked as a move between
  two accounts that became an expense or an income), `refused: Vec<MigrationRefusal>`.
- **`MigrationRefusal`**: `what: String`, an account export by its file's name without its
  extension (IMP-040, IMP-135), or an account, an account group, a category or a payee by its
  name; `at: Option<MigrationLine>`, set for a payee whose name is empty, none otherwise
  (IMP-135); `reason: MigrationRefusalReason`.
- **`MigrationLine`**, by its `file`: `payee_export` with `line: u32`, the line where a payee's row starts in
  the payee export (IMP-135).
- **`MigrationRefusalReason`**, by its `code`: `unreadable` with `line: u32`, `file_unreadable`,
  `not_an_account_export` (IMP-030), `name_repeated` (IMP-060), `invalid_transaction` with
  `line: u32`, the line where the export's first such transaction starts (IMP-300), `name_empty`,
  `name_too_long` (IMP-090, IMP-160, IMP-180), `account_group_refused` (IMP-090),
  `category_name_repeated`, `too_deep`, `category_group_refused` (IMP-160),
  `payee_name_repeated`, `note_too_long` (IMP-180).
- **`MigrationError`**, by its `code`:
  - `no_folder_chosen`: the dialog opens with no folder, and none was chosen since
    (IMV-070), or, for `preview_migration_answers`, no preview read the one chosen (for
    `migrate_former_software`, that is `folder_changed`);
  - `folder_unusable`, with `problems: Vec<FolderProblem>`, every one of them (IMP-020),
    `account_export_count: u32`, the account exports the folder holds,
    `refused_export_count: u32`, those of them that are refused, and `refused:
    Vec<MigrationRefusal>`, why, for every one of them, whatever the problems; empty
    when the folder cannot be read or holds no account export; with `no_transaction`, the
    accounts and the account groups refused too (IMV-540);
  - `folder_changed` (IMP-022); `not_empty` (IMP-014);
  - `new_account_refused`, with `refusals: Vec<NewAccountRefusal>`, every refused one of those
    a wording is attached to (IMP-365);
  - `unknown_answer`: an answer names a move, an account, an account group or a category that the
    preview does not offer, or two answers use the same transaction;
  - `storage_failure`: the stored data could not be read or written, and nothing changed
    (IMP-200).
- **`NewAccountRefusal`** (IMP-365): `new_account: u32`, its index in `new_accounts`, from 0, and
  `refusal: Refusal`, why ACC-020 refuses its name.
- **`FolderProblem`** (IMP-020): `folder_unreadable`, `no_account_export`,
  `no_usable_account_export`, `no_transaction`, `no_account_group_report`, `several_account_group_reports`,
  `account_group_report_unreadable`, `no_category_report`, `several_category_reports`,
  `category_report_unreadable`, `no_payee_export`, `several_payee_exports`,
  `payee_export_unreadable`, `not_a_payee_export`.
- **`AccountGroupId`, `BankId`, `HolderId`, `AccountId`**: `struct AccountGroupId(String)`,
  `struct BankId(String)`, `struct HolderId(String)`, `struct AccountId(String)`, each an
  identity the core makes (a UUID), never reused; a `string` in TypeScript.
- **`Amount`**: `Amount(i64)`, euros with five decimals as a signed whole number of
  hundred-thousandths of a euro (ACC-010): `1250000` is 12.50 euros; exported to TypeScript
  as a `number`. Read from the frontend, it admits a multiple of 1000
  (ACC-015), from −(2^53 − 1) to 2^53 − 1, the exact range of a `number`;
  another value or one beyond is rejected by the boundary, not as a `Refusal` (UXC-320 on the
  frontend); beyond the bound the view shows UXC-280. A sum the core sends back is not
  bounded: one beyond 2^53 − 1 is not exact in TypeScript.
- **`Date`**: `jiff::civil::Date`, sent as `YYYY-MM-DD`; a `string` in TypeScript.
- **`Language`**: `fr`, `en`; the frontend sends `en` for any other interface language
  (ACC-030).
- **`AccountType`**: `current`, `savings`, `deferred_debit_card`, `loan`, `investment`,
  `cash` (ACC-160).
- **`AccountState`**: `open`, `closed`.
- **`EntityKind`**: `account_group`, `bank`, `holder`, `account`.
- **`NewAccount`**: `name: String`, `account_group_id: AccountGroupId`, `holder_ids:
  Vec<HolderId>`, `bank_id: Option<BankId>` (none: no bank); and, each `null` for its
  ACC-150 default (the TypeScript type requires every key), `account_type:
  Option<AccountType>`, `account_number: Option<String>`, `note: Option<String>`,
  `opening_date: Option<Date>`, `opening_balance: Option<Amount>`, `overdraft_limit:
  Option<Amount>`, `left_out_of_totals: Option<bool>`.
- **`AccountValues`**: every value of an account the owner sets: `name: String`,
  `account_group_id: AccountGroupId`, `account_type: AccountType`,
  `bank_id: Option<BankId>` (none: no bank), `holder_ids: Vec<HolderId>`,
  `account_number: Option<String>` (none: no account number), `note: Option<String>` (none:
  no note), `opening_date: Date`, `opening_balance: Amount`,
  `overdraft_limit: Option<Amount>` (none: not given), `left_out_of_totals: bool`.
- **`AccountOverview`**: `account_id: AccountId`, `name: String` (ACC-020),
  `account_group_id: AccountGroupId`, `position: u32`, `account_type: AccountType`,
  `bank_id: Option<BankId>` (none: no bank), `holder_ids: Vec<HolderId>`,
  `account_number: Option<String>` (ACC-170; none: no account number),
  `note: Option<String>` (ACC-180; none: no note), `opening_date: Date`,
  `opening_balance: Amount`, `overdraft_limit: Option<Amount>` (none: not given),
  `left_out_of_totals: bool`, `account_state: AccountState`,
  `valuation: Option<ValuationOverview>` (none: not an investment, or no valuation),
  `real_balance: Amount` (ACC-330), `bank_balance: Amount` (ACC-340; for an investment, its
  paid-in amount, ACC-325).
- **`ValuationOverview`** (ACC-400): `amount: Amount`, `valuation_date: Date`,
  `has_later_transactions: bool` (a transaction is later than the valuation, ACC-330),
  `difference: Amount`, the real balance less the paid-in amount (TRV-340).
- **`Totals`**: `real_balance: Amount`, `bank_balance: Amount`.
- **`AccountGroupOverview`**: `account_group_id: AccountGroupId`, `name: String`,
  `position: u32`, `account_group_total: Totals` (ACC-350),
  `accounts: Vec<AccountOverview>` by position, closed ones included.
- **`AccountsOverview`**: `account_groups: Vec<AccountGroupOverview>` by position,
  `overall_total: Totals` (ACC-360).
- **`AccountGroupSummary`**: `account_group_id: AccountGroupId`, `name: String`,
  `position: u32`, `account_count: u32` (ACC-370).
- **`BankSummary`**: `bank_id: BankId`, `name: String`, `account_count: u32`;
  **`HolderSummary`**: `holder_id: HolderId`, `name: String`, `account_count: u32` (ACC-370).
- **`AccountLists`**: `account_groups: Vec<AccountGroupSummary>` by position,
  `banks: Vec<BankSummary>`, `holders: Vec<HolderSummary>`, unordered (the frontend orders
  them, UXC-140).
- **`Refusal`**: one refused value, by its code: `name_empty`, `name_too_long`,
  `name_taken` (ACC-020), `account_number_too_long`, `account_number_taken` (ACC-170),
  `note_too_long` (ACC-180), `negative_overdraft_limit` (ACC-190),
  `holder_repeated` (ACC-200), `account_group_unknown`, `bank_unknown`, `holder_unknown`
  (ACC-310), `holds_plain_transactions` (ACC-165), `not_an_investment`, `negative_valuation`
  (ACC-400).
- **`AccountsError`**, by its `code`:
  - `refused`, with `refusals: Vec<Refusal>`, every refused value at once (ACC-390);
  - `not_found`, with `kind: EntityKind`: the command's target does not exist (ACC-310);
  - `in_use`, with `account_count: u32` (ACC-080, ACC-110, ACC-140);
  - `position_out_of_range` (ACC-070, ACC-230), `already_closed` (ACC-280), `already_open`
    (ACC-290);
  - `storage_failure`: the database could not be read or written, or holds a value the core
    cannot read.
- **`Change`**, its variant for this domain: `{ domain: "accounts", account_id:
  Option<AccountId>, facts: Vec<Fact> }`, the facts of one saved write, in the order recorded
  (the README, § Across domains). `account_id` is the account the write created or changed
  (`create_account`, `change_account`, `reorder_account`, `close_account`, `reopen_account`,
  `set_valuation`, `remove_valuation`,
  and the migration's creations and closings); none when it touched no account (an account
  group, a bank, a holder, the first start, the emptying of IMP-016). The window reads the accounts again whole, and
  the transactions (`get_account_transactions`) of that account only.
- **`Fact`**: one of the event names below.

## The former software's exports

What the migration (`core/migration.md`, IMP; `use_cases/migration/`) reads in the folder the owner
chooses. Every file is in Windows-1252, whatever an XML declaration says.

- **An account export**: a file whose name ends in `.xml` (any case). Its root is `EXTRAIT`;
  another root, or a file that is not blank and has none, is not an account export (IMP-030). Each transaction is an `OPERATIONS`
  element; the account's name is the text of the first `OPERATIONS/COMPTE/LIBELLE`, and a
  transaction date the text of `OPERATIONS/DATES/OPERATION`, as `DD/MM/YYYY` (IMP-040,
  IMP-070); a transaction with none, or one in another form, refuses its export (IMP-300). A `&` is never escaped: it is read as itself.
  A file that holds only blanks is the account with no transaction; it, and an `EXTRAIT` with
  no `OPERATIONS/COMPTE/LIBELLE` (whose transaction dates still count), take as the account's
  name the file's name without its extension, the export's own name of IMP-040.
  What a transaction of an account export gives: the transactions contract, § The former
  software's account export.
- **Refused exports** (IMP-030): a file that cannot be opened is `file_unreadable`; one that
  cannot be parsed is `unreadable` at the line where parsing stopped; one with another root,
  or none, is `not_an_account_export`. When every `.xml` file has another root, the folder holds no
  account export (IMP-020). An export with a transaction that cannot be brought is
  `invalid_transaction` at the line where the first such transaction starts (IMP-300): no
  transaction date; an amount, or a part's amount, missing, that is no number, with more than
  five decimals, or past `Amount`'s range; a cheque number or a note TRX-030 or TRX-100
  refuses, or a part's note TRX-245 refuses; a payee's or a payment method's name too long (PAY-010, TRX-090).
- **The account group report**: a file whose name ends in `.txt` (any case) holding a line
  that reads `Détail des soldes par classeur`; a `.txt` file that cannot be opened is not
  one (IMP-020). One with no column headings on any page is
  `account_group_report_unreadable` (IMP-020). Its pages are separated by a form feed. On a page, the last line above the
  column headings (the line that starts with `Libellé`) names the account group, unless it is
  the page's heading (`Dossier : …`, the title, `En Euros`): the page then goes on with the
  account group before, and a first page with none is skipped. Each line below the
  headings, up to the line starting with `Total`, is an account: its name, then its balance,
  the last column, after the line's last run of two blanks or more when what follows holds a
  digit and a comma (IMP-010).
- **The category report** and **the payee export**: their sections in the categories and
  payees contracts.

## Events

A fact is not stored: it names a change, in the tests and on the change bus. The service
publishes the facts of each saved write as a `Change`, whoever made it; the forwarder started in
`lib.rs` sends them to the window as the event `changes` (ADR-002).

| Event                        | Recorded when (rule) |
| ---------------------------- | -------------------- |
| `account_group_created`      | ACC-030, ACC-040     |
| `account_group_renamed`      | ACC-050              |
| `account_groups_reordered`   | ACC-070              |
| `account_group_deleted`      | ACC-080              |
| `bank_created`               | ACC-090              |
| `bank_renamed`               | ACC-100              |
| `bank_deleted`               | ACC-110              |
| `holder_created`             | ACC-030, ACC-120     |
| `holder_renamed`             | ACC-130              |
| `holder_deleted`             | ACC-140              |
| `account_created`            | ACC-150              |
| `account_renamed`            | ACC-210              |
| `account_moved`              | ACC-220              |
| `accounts_reordered`         | ACC-230              |
| `opening_balance_changed`    | ACC-240              |
| `opening_date_changed`       | ACC-250              |
| `account_details_changed`    | ACC-260              |
| `account_left_out_of_totals` | ACC-270              |
| `account_counted_in_totals`  | ACC-270              |
| `account_closed`             | ACC-280              |
| `account_reopened`           | ACC-290              |
| `valuation_changed`          | ACC-400              |
| `valuation_removed`          | ACC-410, ACC-420     |
| `budgeo_emptied`             | IMP-016              |

## Changelog

- 2026-11-28 — created, from `core/accounts.md` (ACC-010 to ACC-390).
- 2026-11-29 — the boundary's argument error, the order of `not_found` and `refused`,
  `Amount`'s admitted range, `NewAccount`'s `null` defaults, from `core/accounts.md`
  (ACC-010, ACC-150, ACC-310, ACC-390) (#54).
- 2026-11-29 — the notification `accounts-changed` (`AccountsChanged`) gives way to the
  change bus (`Change`, the README's `Changes` and event `changes`), from ADR-002 for the
  facts of `core/accounts.md` (ACC-030 to ACC-290) (#57).
- 2026-11-29 — the boundary's argument error named in `create_account`'s and
  `change_account`'s Errors; the claim on the owner's amounts dropped, from `core/accounts.md`
  (ACC-010) (#57).
- 2026-11-30 — an account may have no holder: `no_holder` dropped from `Refusal`, an empty
  `holder_ids` admitted, from `core/accounts.md` (ACC-150, ACC-200) (#83).
- 2026-11-30 — the former software's exports, read by the import, from `core/import.md`
  (IMP-010, IMP-020, IMP-030, IMP-040, IMP-070) (#83).
- 2026-11-30 — the import's commands `get_import_folder`, `choose_import_folder` and
  `import_former_software`, with their types, from `core/import.md` (IMP-010 to IMP-140) and
  `surfaces/frontend/import.md` (IMV-020, IMV-040, IMV-070, IMV-120) (#83).
- 2026-11-30 — `get_accounts` becomes the use case `account_balances`'s, same name and return,
  its balances and totals from the transactions, from `core/accounts.md` (ACC-330 to
  ACC-360) (#86).
- 2026-11-30 — `prepare_first_start` becomes the use case `first_start`'s, same name and
  arguments, and also creates the first payment methods, from `core/transactions.md`
  (TRX-010) (#86).
- 2026-11-30 — `Change` carries `account_id`, the account its facts touch, from ADR-002 (#86).
- 2026-12-04 — `prepare_first_start` saves ACC-030 and TRX-010 together or not at all, from
  `core/accounts.md` (ACC-030) and `core/transactions.md` (TRX-010) (#94).
- 2026-12-05 — the import also brings the category tree, all or nothing: the category report
  and the payee export are required, new `ImportError` codes and `ImportRefusalReason` codes,
  `categories_created` and `categories_already_there`; `creation_failed` gives way to
  `storage_failure`, from `core/import.md` (IMP-010, IMP-020, IMP-090, IMP-110 to IMP-160,
  IMP-200) and `surfaces/frontend/import.md` (IMV-050, IMV-150) (#84).
- 2026-12-05 — the import also brings the payees, with their note and the default category
  their category code designates: `payees_created`, `payees_created_with_category`,
  `payees_already_there`, `payee_name_repeated`, `note_too_long`, and what an account export
  gives IMP-190, from `core/import.md` (IMP-110 to IMP-130, IMP-170 to IMP-200) and
  `surfaces/frontend/import.md` (IMV-100, IMV-110) (#85).
- 2026-12-05 — `payees_created_with_category` renamed `payees_created_with_default_category`,
  as the glossary names it, from `core/import.md` (IMP-130).
- 2026-12-05 — `ImportRefusal.at` and `ImportLine` added, from `core/import.md` (IMP-130,
  IMP-135) and `surfaces/frontend/import.md` (IMV-160) (#116).
- 2026-12-05 — `check_account` added, from `surfaces/frontend/conventions.md` (UXC-190) and
  `core/accounts.md` (ACC-390) (#117).
- 2026-12-06 — `ImportRefusal.what` names an account export by its file's name without its
  extension, from `core/import.md` (IMP-040, IMP-135) (#131).
- 2026-12-06 — the import also brings the transactions: `transactions_imported`,
  `accounts_with_imported_transactions`, `accounts_with_transactions_already_there`,
  `invalid_transaction`, and what an account export gives a transaction, from `core/import.md`
  (IMP-120, IMP-130, IMP-190, IMP-210 to IMP-290, IMP-300) and `surfaces/frontend/import.md` (IMV-100,
  IMV-110, IMV-170) (#138).
- 2026-12-06 — `Amount` holds euros with five decimals, as hundred-thousandths of a euro, in
  place of whole cents, and the boundary admits multiples of 1000 only, from
  `core/accounts.md` (ACC-010, ACC-015) (#143).
- 2026-12-06 — a transaction with several parts, or whose parts do not add up to its amount,
  brings its transaction lines, from `core/import.md` (IMP-290, IMP-295) (#139).
- 2026-12-11 — the import links the transfers: `transfers_linked`,
  `transactions_with_no_other_side`, `not_linked` and `NotLinkedTransaction`, the transactions
  contract's event `transfers_linked`, and the move an account export marks, from `core/import.md` (IMP-120,
  IMP-130, IMP-310 to IMP-330) and `surfaces/frontend/import.md` (IMV-180 to IMV-200) (#140).
- 2026-12-12 — the import asks before it replaces an account's transactions: the command
  `get_replace_offers` and `ReplaceOffer`, `import_former_software`'s `replaced`,
  `accounts_with_transactions_replaced`, and the transactions contract's events
  `transactions_replaced` and `transfer_removed`, from `core/import.md` (IMP-060, IMP-110 to
  IMP-130, IMP-220 to IMP-227), `core/transactions.md` (TRX-290) and
  `surfaces/frontend/import.md` (IMV-210 to IMV-290) (#141).
- 2026-12-12 — an amount refused past `Amount`'s range cites IMP-300, not ACC-015; what a
  transaction of an account export gives moves to the transactions contract, a pointer kept
  here, from `core/import.md` (IMP-300) (#151).
- 2026-12-12 — `Date` is `jiff::civil::Date`, its form unchanged (#150).
- 2026-12-19 — the import becomes the migration, in one shot, into an empty Budgeo:
  `choose_migration_folder`, `preview_migration` and `migrate_former_software` with its `erase`
  replace `get_import_folder`, `choose_import_folder`, `get_replace_offers` and
  `import_former_software`; `MigrationPreview`, its types and `FolderProblem` added; the types
  `Import*` renamed `Migration*`; `ReplaceOffer` and `NotLinkedTransaction` removed; the result
  counts what was created only; every problem of the folder at once; the event
  `budgeo_emptied`; a part's note TRX-245 refuses named in `invalid_transaction` (IMP-300), from `core/migration.md` (IMP-012 to IMP-022, IMP-120, IMP-130, IMP-320,
  IMP-330) and `surfaces/frontend/migration.md` (IMV-070) (#166).
- 2026-12-19 — the valuation of an investment account: `set_valuation`, `check_valuation`,
  `remove_valuation` and `ValuationOverview` added, `AccountOverview` gains `valuation`; the
  refusals `holds_plain_transactions`, `not_an_investment` and `negative_valuation`; the events
  `valuation_changed` and `valuation_removed`; an investment has no overdraft limit, from
  `core/accounts.md` (ACC-165, ACC-167, ACC-325 to ACC-340, ACC-400 to ACC-420) (#155).
- 2026-12-19 — the owner's answers: `preview_migration_answers` added, `migrate_former_software`
  takes `answers`; `MigrationAnswers`, `PreviewWording`, `PreviewCategory` and their types added;
  `MigrationPreview` gains the exports' counts, `transfers_linked`, `wordings`, what an answer can
  name and IMP-285's categories, its `several` becomes `choices` and its `one_sided` is
  removed; `MigrationResult` gains `investments`; the refusals `new_account_refused` and
  `unknown_answer`, from `core/migration.md` (IMP-285, IMP-315, IMP-330 to IMP-395) and
  `surfaces/frontend/migration.md` (IMV-510) (#210).
- 2026-12-19 — `FolderProblem` gains `no_transaction`, `folder_unusable`
  gains `refused_export_count`, and `MigrationPreview` gains `proposed_account_group`, from `core/migration.md` (IMP-020) and
  `surfaces/frontend/migration.md` (IMV-420, IMV-540) (#216).
- 2026-12-19 — `MigrationLine` loses `category_report`: a category with no name is given one, from
  `core/migration.md` (IMP-135, IMP-155) (#211).
