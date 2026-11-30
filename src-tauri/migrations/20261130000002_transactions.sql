-- The transactions domain (core/transactions.md, TRX): the transactions of the owner's
-- accounts and their payment methods. Identities are UUIDs made by the core; amounts are whole
-- cents (TRX-020, ACC-010); dates are ISO 8601 (YYYY-MM-DD). Unique payment method names
-- (TRX-090) are the core's rule, checked in the domain, not here.

-- `sequence`: the order Budgeo created them (TRX-010).
CREATE TABLE IF NOT EXISTS payment_method (
    payment_method_id TEXT PRIMARY KEY NOT NULL,
    name              TEXT NOT NULL,
    sequence          INTEGER NOT NULL UNIQUE
) STRICT;

-- `account_id`, `payee_id`, `category_id`: identities that the accounts, payees and categories
-- domains own. No foreign key, so that the domains stay apart; the use cases check that an
-- account exists (TRX-080) and move a merged payee's transactions (TRX-070).
-- `sequence`: the order Budgeo recorded them, which orders the transactions of one transaction
-- date (TRX-040); it only grows.
CREATE TABLE IF NOT EXISTS "transaction" (
    transaction_id     TEXT PRIMARY KEY NOT NULL,
    account_id         TEXT NOT NULL,
    transaction_date   TEXT NOT NULL CHECK (transaction_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    value_date         TEXT CHECK (value_date IS NULL OR value_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    payee_id           TEXT,
    category_id        TEXT,
    payment_method_id  TEXT REFERENCES payment_method (payment_method_id),
    amount             INTEGER NOT NULL,
    transaction_status TEXT NOT NULL CHECK (transaction_status IN ('entered', 'cleared', 'reconciled')),
    cheque_number      TEXT,
    note               TEXT,
    sequence           INTEGER NOT NULL UNIQUE
) STRICT;

-- An account's transactions in transaction order (TRX-040, TRX-080) and their sums by account
-- (ACC-330, ACC-340).
CREATE INDEX IF NOT EXISTS transaction_by_account_order
    ON "transaction" (account_id, transaction_date, sequence);
CREATE INDEX IF NOT EXISTS transaction_by_payee ON "transaction" (payee_id);
CREATE INDEX IF NOT EXISTS transaction_by_category ON "transaction" (category_id);
CREATE INDEX IF NOT EXISTS transaction_by_payment_method ON "transaction" (payment_method_id);
