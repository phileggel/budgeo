# Transactions contract

> Last updated by: `core/transactions.md` (TRX-010 to TRX-290), `core/migration.md` (IMP-016, IMP-190, IMP-210, IMP-230, IMP-250, IMP-260, IMP-290 to IMP-320, IMP-360, IMP-390), `core/accounts.md` (ACC-165, ACC-310, ACC-325 to ACC-340), `surfaces/frontend/transactions.md` (TRV-010, TRV-060, TRV-080, TRV-160, TRV-190, TRV-240 to TRV-270), `surfaces/frontend/accounts.md` (ACV-160, ACV-170, ACV-530, ACV-540, ACV-550), #86, #94, #88, #138, #139, #140, #141, #151, #166, #155, #210

## Commands

| Command                    | Args                                                 | Return                      | Errors                                                                                                                                   |
| -------------------------- | ---------------------------------------------------- | --------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `get_account_transactions` | `account_id: AccountId`                              | `AccountTransactions`       | `AccountNotFound` (TRX-080, ACC-310), the boundary's argument error (a host string), `StorageFailure`                                    |
| `get_payment_methods`      | —                                                    | `Vec<PaymentMethodSummary>` | `StorageFailure`                                                                                                                         |
| `create_payment_method`    | `name: String`                                       | `PaymentMethodId`           | `Refused` (TRX-090), the boundary's argument error (a host string), `StorageFailure`                                                     |
| `rename_payment_method`    | `payment_method_id: PaymentMethodId`, `name: String` | `()`                        | `Refused` (TRX-090), `PaymentMethodNotFound` (TRX-210), the boundary's argument error (a host string), `StorageFailure`                  |
| `delete_payment_method`    | `payment_method_id: PaymentMethodId`                 | `()`                        | `HasTransactions` (TRX-170, TRX-180), `PaymentMethodNotFound` (TRX-210), the boundary's argument error (a host string), `StorageFailure` |

- `get_account_transactions` reads TRX-080, with TRX-040 and TRX-050, and the account's
  balances (ACC-325 to ACC-340), from one read of its transactions. It is the use case
  `account_transactions`'s: the accounts domain checks that the account exists (ACC-310) and
  gives its opening balance and its valuation; the transactions domain gives the transactions
  and, read apart, the sum of those later than the valuation (ACC-330). An account with
  no transaction has an empty list.
- A command's argument that is not of its type is rejected before the command runs, as the
  boundary's argument error: the call rejects with the host's message (a string), not a
  `TransactionsError`.
- A transaction's category is its transaction lines' (TRX-120, TRX-220 to TRX-250);
  `AccountTransaction` carries its lines, in their order (TRX-225).
- A transaction in a transfer carries its side and the account of the transfer's other
  transaction (TRX-260, TRX-280); the window shows that account's name from `get_accounts`
  (`accounts-contract.md`), so a renamed account renames the transfer it shows (TRV-080,
  TRV-270).
- A transaction holds its payee and payment method, and its lines' categories, by their
  identities; the window
  shows their names from `get_payees` (`payees-contract.md`), `get_categories`
  (`categories-contract.md`) and `get_payment_methods`. A payee merged into another
  (`merge_payee`) gives its transactions the payee kept (TRX-070).
- `get_payment_methods` gives every payment method, in the order Budgeo created them, each with
  its transaction count (TRX-190, TRX-180). The view `transactions` names each transaction's
  payment method from it (TRX-080, TRV-010); the lists dialog of the view `accounts` lists
  them, in its own order (ACV-550, UXC-140). The first ones are created by
  `prepare_first_start` (`accounts-contract.md`, TRX-010).
- `create_payment_method` (TRX-150) and `rename_payment_method` (TRX-160, TRX-200) keep the
  name as TRX-090 says. `delete_payment_method` counts the payment method's transactions
  (TRX-180) and fails with `has_transactions` when there is one or more (TRX-170). The count
  and the deletion happen under one writing lock, so no transaction gets the payment method
  between them. `rename_payment_method` and `delete_payment_method` fail with
  `payment_method_not_found` before anything else is checked (TRX-210).
- No command creates or changes a transaction yet (TRX-140; the entry #21). The migration
  creates them (`migrate_former_software`, `accounts-contract.md`, IMP-210), with TRX-140's
  limits, and the payment methods they name that do not exist (IMP-250). No command creates a
  transfer yet (TRX-260): the migration links them (IMP-310, IMP-320, IMP-360, IMP-390), with TRX-260's and
  TRX-270's limits. The refusal of a plain transaction in an investment account (ACC-165)
  comes with the first command that can meet it (the entry #21): every transaction the
  migration brings into an investment account is a side of a transfer (IMP-360). No command removes a transaction yet (TRX-290): a confirmed migration
  removes them all, with their transfers (IMP-016).
- The transactions' sums give the accounts' balances and totals (`get_accounts`,
  `accounts-contract.md`); their counts give the payees' transaction counts (`get_payees`,
  `delete_payee`, `payees-contract.md`) and refuse a category's deletion (`delete_category`,
  `categories-contract.md`).

## Shared types

- **`TransactionId`, `PaymentMethodId`**: `struct TransactionId(String)`,
  `struct PaymentMethodId(String)`, each an identity the core makes (a UUID), never reused; a
  `string` in TypeScript.
- **`TransactionStatus`**: `entered`, `cleared`, `reconciled` (TRX-110).
- **`AccountTransaction`**: a transaction as the window reads it: `transaction_id:
  TransactionId`, `transaction_date: Date`, `value_date: Option<Date>` (none: no value date,
  TRX-130), `payee_id: Option<PayeeId>` (none: no payee), `lines:
  Vec<AccountTransactionLine>` (one or more, in their order, TRX-220, TRX-225),
  `payment_method_id: Option<PaymentMethodId>` (none: no payment method), `amount: Amount` (positive when the money came in, TRX-020),
  `transaction_status: TransactionStatus`, `cheque_number: Option<String>` (none: no cheque
  number, TRX-030), `note: Option<String>` (none: no note, TRX-100), `running_balance: Amount`
  (TRX-050), `transfer: Option<TransactionTransfer>` (none: a plain transaction, TRX-260). `AccountId`, `Amount` and `Date` are the accounts contract's, `PayeeId` the
  payees contract's, `CategoryId` the categories contract's.
- **`AccountTransactionLine`**: a transaction line as the window reads it: `category_id:
  Option<CategoryId>` (none: no category, TRX-120), `amount: Amount` (TRX-230). Its note is
  not read (TRV-255).
- **`TransactionTransfer`**: the transfer a transaction is in, as the window reads it:
  `side: TransferSide`, `other_account_id: AccountId`, the account of the transfer's other
  transaction (TRX-280).
- **`TransferSide`**: `outgoing`, `incoming`: whether the transaction is the transfer's outgoing
  or incoming transaction (TRX-260).
- **`AccountTransactions`**: `account_id: AccountId`, `real_balance: Amount` (ACC-330),
  `bank_balance: Amount` (ACC-340), `transactions: Vec<AccountTransaction>` in transaction
  order (TRX-040).
- **`PaymentMethodSummary`**: a payment method as the window reads it: `payment_method_id:
  PaymentMethodId`, `name: String` (TRX-090), `transaction_count: u32` (TRX-180).
- **`TransactionRefusal`** (`Refusal` in the core): `name_empty`, `name_too_long`,
  `name_taken` (TRX-090); `cheque_number_too_long` (TRX-030), `note_too_long` (TRX-100,
  TRX-245), `no_transaction_line` (TRX-220), `transaction_lines_amount` (TRX-230), which no
  command returns yet (TRX-140); `transfer_same_account`, `transfer_amounts`,
  `already_in_a_transfer`, `transfer_transaction_missing` (TRX-260), `transfer_lines`
  (TRX-270), which no command returns yet (the migration links only what they admit, IMP-310).
- **`TransactionsError`**, by its `code`:
  - `refused`, with `refusals: Vec<TransactionRefusal>`, exactly one (TRX-090);
  - `account_not_found`: the account asked for does not exist (TRX-080, ACC-310);
  - `payment_method_not_found`: the payment method acted on does not exist (TRX-210);
  - `has_transactions`, with `transaction_count: u32`: the payment method to delete has
    transactions (TRX-170, TRX-180);
  - `storage_failure`: the database could not be read or written, or holds a value the core
    cannot read.
- **`Change`**, its variant for this domain: `{ domain: "transactions", account_id:
  Option<AccountId>, facts: Vec<TransactionFact> }` (the README, § Across domains):
  `account_id` is the account whose transactions the write changed, none when it touched no
  one account's transactions (a payment method). The migration publishes one
  `Change` with `transactions_migrated` for each account that received a transaction, one with
  no `account_id` for the payment methods it created (IMP-210, IMP-250), and one with no
  `account_id` holding `transfers_linked` once when it links a transfer (IMP-310). Before them,
  it publishes one with no `account_id` holding `budgeo_emptied` when it empties Budgeo
  (IMP-016), with the facts of the payment methods created again (TRX-010). When `account_id` is set, the window reads
  that account's transactions again, the accounts' balances, the payees' counts and the payment
  methods' counts. When it is none, it reads the payment methods (`get_payment_methods`) again,
  and no account's transactions, which hold a payment method by its identity; with
  `transfers_linked` or `budgeo_emptied`, it also reads every account's transactions again.
- **`TransactionFact`** (`Fact` in the core): one of the event names below.

## The former software's account export

What the migration (`core/migration.md`, IMP; `use_cases/migration/`) reads of each transaction of an
account export, the file whose account, its name and its refusals the accounts contract gives
(§ The former software's exports).

A transaction starts at the line of its `OPERATIONS` (IMP-300). IMP-190's one transaction
line is a transaction with one part, less than a cent from its amount (IMP-295).
A transaction gives, each value blank when its element is missing or holds only blanks, and
read without its blanks around it except a note, kept as given (TRX-100, TRX-245):

- its value date, `OPERATIONS/DATES/VALEUR`, as `DD/MM/YYYY`; one in another form is none;
- its payee, `OPERATIONS/TIERS`; its payment method, `OPERATIONS/MODEPAIEMENT`; its cheque
  number, `OPERATIONS/NUMEROCHEQUE`; its note, `OPERATIONS/NATURE`;
- its amount, `OPERATIONS/MONTANTS/DEVISEDOSSIER`, the euro value, its decimals after a
  comma or a point: a leading `-` makes the value negative, then `OPERATIONS/SENS` `D`
  turns its sign (IMP-230);
- reconciled when `OPERATIONS/RAPPROCHEMENT/RAPPROCHEMENT` is `1`, else cleared when
  `OPERATIONS/RAPPROCHEMENT/POINTAGE` is `1`, else entered (IMP-260);
- its parts, the `OPERATIONS/VENTILATION/LIGNEVENTILATION`s in their order, each with its
  category `RUBRIQUE`, its amount `MONTANTS/DEVISEDOSSIER` read as the transaction's with its
  own `SENS`, and its note `NATURE` (IMP-290);
- marked as a move between two accounts when `OPERATIONS/TYPE` is `V` (IMP-310).

## Events

A fact is not stored: it names a change, in the tests and on the change bus (ADR-002).

| Event                    | Recorded when (rule)               |
| ------------------------ | ---------------------------------- |
| `payment_method_created` | TRX-010, TRX-150, IMP-250          |
| `payment_method_renamed` | TRX-160                            |
| `payment_method_deleted` | TRX-170                            |
| `transactions_migrated`  | IMP-210                            |
| `transfers_linked`       | IMP-310, IMP-320, IMP-360, IMP-390 |
| `budgeo_emptied`         | IMP-016                            |

## Changelog

- 2026-11-30 — created, from `core/transactions.md` (TRX-010 to TRX-140), `core/accounts.md`
  (ACC-310, ACC-330, ACC-340) and `surfaces/frontend/transactions.md` (TRV-010, TRV-060,
  TRV-080) (#86).
- 2026-12-04 — a `Change` with no `account_id` comes only from the payment methods: the merge
  that saved its transactions but not its payees is gone, from `core/transactions.md`
  (TRX-070) (#94).
- 2026-12-05 — the owner creates, renames and deletes a payment method, and
  `get_payment_methods` gives each one's transaction count; a payment method's change makes the
  window read the payment methods again, from `core/transactions.md` (TRX-150 to TRX-210) and
  `surfaces/frontend/accounts.md` (ACV-160, ACV-170, ACV-530, ACV-540, ACV-550) (#88).
  `get_payment_methods` returns `PaymentMethodSummary`, which replaces `PaymentMethod`. A
  `Change` with no `account_id` now makes only the payment methods stale, no longer every
  account's transactions and the payees' counts; a `Change` with an account also makes the
  payment methods' counts stale.
- 2026-12-05 — the boundary's argument error named on the three payment method commands;
  `refused` holds exactly one refusal, from `core/transactions.md` (TRX-090, TRX-160, TRX-170,
  TRX-210).
- 2026-12-06 — a transaction has its transaction lines and no category of its own;
  `AccountTransaction.category_id` is its one line's; new `TransactionRefusal` codes; the
  import creates transactions and payment methods, and the event `transactions_imported`, from
  `core/transactions.md` (TRX-120, TRX-140, TRX-220 to TRX-250) and `core/import.md`
  (IMP-210, IMP-250) (#138).
- 2026-12-06 — `AccountTransaction.category_id` is replaced by `lines`, each an
  `AccountTransactionLine`, from `core/transactions.md` (TRX-120, TRX-220, TRX-225, TRX-230)
  and `surfaces/frontend/transactions.md` (TRV-160, TRV-190, TRV-240 to TRV-260) (#139).
- 2026-12-11 — a transaction in a transfer: `AccountTransaction.transfer`,
  `TransactionTransfer`, `TransferSide`, new `TransactionRefusal` codes and the event
  `transfers_linked`, from `core/transactions.md` (TRX-260 to TRX-280), `core/import.md`
  (IMP-310) and `surfaces/frontend/transactions.md` (TRV-080, TRV-270) (#140).
- 2026-12-12 — the events `transactions_replaced` and `transfer_removed`, from
  `core/transactions.md` (TRX-290) and `core/import.md` (IMP-226) (#141).
- 2026-12-12 — § The former software's account export, its transactions, moved from the accounts contract, with how
  a leading `-` and `SENS` give an amount's sign; `payment_method_created` cites IMP-250, from
  `core/import.md` (IMP-230, IMP-250) (#151).
- 2026-12-19 — the import is the migration (`accounts-contract.md`): `transactions_migrated`
  replaces `transactions_imported`; `transactions_replaced` and `transfer_removed` go with the
  replacing; the event `budgeo_emptied`, from `core/migration.md` (IMP-016, IMP-210, IMP-320)
  (#166).
- 2026-12-19 — `get_account_transactions` gives an investment account its paid-in amount and
  its value as balances, from `core/accounts.md` (ACC-325 to ACC-340) (#155).
- 2026-12-19 — the migration meets no refusal of ACC-165, and links the transfers the owner's
  answers make, from `core/migration.md` (IMP-360, IMP-390)
  (#210).
