# Transactions contract

> Last updated by: `core/transactions.md` (TRX-010 to TRX-140), `core/accounts.md` (ACC-310, ACC-330, ACC-340), `surfaces/frontend/transactions.md` (TRV-010, TRV-060, TRV-080), #86, #94

## Commands

| Command                    | Args                    | Return                | Errors                                                                                                |
| -------------------------- | ----------------------- | --------------------- | ----------------------------------------------------------------------------------------------------- |
| `get_account_transactions` | `account_id: AccountId` | `AccountTransactions` | `AccountNotFound` (TRX-080, ACC-310), the boundary's argument error (a host string), `StorageFailure` |
| `get_payment_methods`      | —                       | `Vec<PaymentMethod>`  | `StorageFailure`                                                                                      |

- `get_account_transactions` reads TRX-080, with TRX-040 and TRX-050, and the account's
  balances (ACC-330, ACC-340), from one read of its transactions. It is the use case
  `account_transactions`'s: the accounts domain checks that the account exists (ACC-310) and
  gives its opening balance; the transactions domain gives the transactions. An account with
  no transaction has an empty list. An argument that is not a string is rejected before the
  command runs, as the boundary's argument error: the call rejects with the host's message (a
  string), not a `TransactionsError`.
- A transaction holds its payee, category and payment method by their identities; the window
  shows their names from `get_payees` (`payees-contract.md`), `get_categories`
  (`categories-contract.md`) and `get_payment_methods`. A payee merged into another
  (`merge_payee`) gives its transactions the payee kept (TRX-070).
- `get_payment_methods` gives the payment methods, in the order Budgeo created them, for the
  view to name each transaction's payment method (TRX-080, TRV-010). The first ones are created by
  `prepare_first_start` (`accounts-contract.md`, TRX-010).
- No command creates, changes or deletes a transaction or a payment method yet (TRX-140; the
  entry #21, the payment methods #88): `refused` is never returned until one does.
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
  TRX-130), `payee_id: Option<PayeeId>` (none: no payee), `category_id: Option<CategoryId>`
  (none: no category, TRX-120), `payment_method_id: Option<PaymentMethodId>` (none: no
  payment method), `amount: Amount` (positive when the money came in, TRX-020),
  `transaction_status: TransactionStatus`, `cheque_number: Option<String>` (none: no cheque
  number, TRX-030), `note: Option<String>` (none: no note, TRX-100), `running_balance: Amount`
  (TRX-050). `AccountId`, `Amount` and `Date` are the accounts contract's, `PayeeId` the
  payees contract's, `CategoryId` the categories contract's.
- **`AccountTransactions`**: `account_id: AccountId`, `real_balance: Amount` (ACC-330),
  `bank_balance: Amount` (ACC-340), `transactions: Vec<AccountTransaction>` in transaction
  order (TRX-040).
- **`PaymentMethod`**: `payment_method_id: PaymentMethodId`, `name: String` (TRX-090).
- **`TransactionRefusal`** (`Refusal` in the core): `name_empty`, `name_too_long`,
  `name_taken` (TRX-090).
- **`TransactionsError`**, by its `code`:
  - `refused`, with `refusals: Vec<TransactionRefusal>` (TRX-090), returned by no command yet;
  - `account_not_found`: the account asked for does not exist (TRX-080, ACC-310);
  - `storage_failure`: the database could not be read or written, or holds a value the core
    cannot read.
- **`Change`**, its variant for this domain: `{ domain: "transactions", account_id:
  Option<AccountId>, facts: Vec<TransactionFact> }` (the README, § Across domains):
  `account_id` is the account whose transactions the write changed, none when it touched no
  one account's transactions (a payment method). When `account_id` is set, the window reads
  that account's transactions again, the accounts' balances and the payees' counts. When it is
  none, it reads every account's transactions and the payees' counts.
- **`TransactionFact`** (`Fact` in the core): one of the event names below.

## Events

A fact is not stored: it names a change, in the tests and on the change bus (ADR-002).

| Event                    | Recorded when (rule) |
| ------------------------ | -------------------- |
| `payment_method_created` | TRX-010              |

## Changelog

- 2026-11-30 — created, from `core/transactions.md` (TRX-010 to TRX-140), `core/accounts.md`
  (ACC-310, ACC-330, ACC-340) and `surfaces/frontend/transactions.md` (TRV-010, TRV-060,
  TRV-080) (#86).
- 2026-12-04 — a `Change` with no `account_id` comes only from the payment methods: the merge
  that saved its transactions but not its payees is gone, from `core/transactions.md`
  (TRX-070) (#94).
