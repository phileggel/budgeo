-- The valuation of an investment account (core/accounts.md, ACC-400 to ACC-420; #155): one at
-- most for each account, no earlier one kept. That its account is an investment is the core's
-- rule, checked in the domain, not here.
-- `last_sequence`: the sequence of the last transaction Budgeo had recorded when the valuation
-- was given, 0 with none; it tells the transactions of the valuation's own date recorded after
-- it (ACC-330). A later write must not give a removed transaction's sequence again.
CREATE TABLE IF NOT EXISTS valuation (
    account_id     TEXT PRIMARY KEY NOT NULL REFERENCES account (account_id) ON DELETE CASCADE,
    amount         INTEGER NOT NULL CHECK (amount >= 0),
    valuation_date TEXT NOT NULL CHECK (valuation_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    last_sequence  INTEGER NOT NULL CHECK (last_sequence >= 0)
) STRICT;
