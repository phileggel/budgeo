-- The payees domain (core/payees.md, PAY): the payees, each with its default category and its
-- note. Identities are UUIDs made by the core. Unique names (PAY-010) and an existing default
-- category (PAY-020) are the core's rules, checked in the domain and the use case, not here.

CREATE TABLE IF NOT EXISTS payee (
    payee_id            TEXT PRIMARY KEY NOT NULL,
    name                TEXT NOT NULL,
    -- A category's identity, which the categories domain owns: no foreign key, so that the two
    -- domains stay apart; deleting a category clears it here (CAT-090).
    default_category_id TEXT,
    note                TEXT
) STRICT;

CREATE INDEX IF NOT EXISTS payee_by_default_category ON payee (default_category_id);
