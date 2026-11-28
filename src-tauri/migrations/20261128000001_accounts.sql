-- The accounts domain (core/accounts.md, ACC): account groups, banks, holders, accounts.
-- Identities are UUIDs made by the core; amounts are whole cents (ACC-010); dates are
-- ISO 8601 (YYYY-MM-DD). Uniqueness of names and account numbers is the core's rule
-- (ACC-020, ACC-170), checked in the domain, not here.

-- Natural key: a setting's name, not a UUID identity ("first_start_done": ACC-030 has run).
CREATE TABLE IF NOT EXISTS setting (
    key   TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS account_group (
    account_group_id TEXT PRIMARY KEY NOT NULL,
    name             TEXT NOT NULL,
    position         INTEGER NOT NULL CHECK (position >= 1)
) STRICT;

CREATE TABLE IF NOT EXISTS bank (
    bank_id TEXT PRIMARY KEY NOT NULL,
    name    TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS holder (
    holder_id TEXT PRIMARY KEY NOT NULL,
    name      TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS account (
    account_id         TEXT PRIMARY KEY NOT NULL,
    name               TEXT NOT NULL,
    account_group_id   TEXT NOT NULL REFERENCES account_group (account_group_id),
    position           INTEGER NOT NULL CHECK (position >= 1),
    account_type       TEXT NOT NULL CHECK (account_type IN
                           ('current', 'savings', 'deferred_debit_card', 'loan', 'investment', 'cash')),
    bank_id            TEXT REFERENCES bank (bank_id),
    account_number     TEXT,
    note               TEXT,
    opening_date       TEXT NOT NULL CHECK (opening_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    opening_balance    INTEGER NOT NULL,
    overdraft_limit    INTEGER CHECK (overdraft_limit IS NULL OR overdraft_limit >= 0),
    left_out_of_totals INTEGER NOT NULL CHECK (left_out_of_totals IN (0, 1)),
    account_state      TEXT NOT NULL CHECK (account_state IN ('open', 'closed'))
) STRICT;

CREATE INDEX IF NOT EXISTS account_account_group_id ON account (account_group_id);
CREATE INDEX IF NOT EXISTS account_bank_id ON account (bank_id);

CREATE TABLE IF NOT EXISTS account_holder (
    account_id TEXT NOT NULL REFERENCES account (account_id) ON DELETE CASCADE,
    holder_id  TEXT NOT NULL REFERENCES holder (holder_id),
    ordinal    INTEGER NOT NULL,
    PRIMARY KEY (account_id, holder_id),
    UNIQUE (account_id, ordinal)
) STRICT;

CREATE INDEX IF NOT EXISTS account_holder_holder_id ON account_holder (holder_id);
