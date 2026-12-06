-- Transaction lines (core/transactions.md, TRX-220 to TRX-250; #138): a transaction has one
-- transaction line or more, each with its category, its amount and its note; a transaction no
-- longer has a category of its own.
-- `position`: the order the lines were given in (TRX-225), from 1.
-- The key is the transaction and the line's position: a line is found by its transaction and
-- its place in their order (TRX-225).
-- `category_id`: an identity the categories domain owns; no foreign key, as for a transaction's
-- account and payee.
CREATE TABLE IF NOT EXISTS transaction_line (
    transaction_id TEXT NOT NULL REFERENCES "transaction" (transaction_id),
    position       INTEGER NOT NULL CHECK (position >= 1),
    category_id    TEXT,
    amount         INTEGER NOT NULL,
    note           TEXT,
    PRIMARY KEY (transaction_id, position)
) STRICT;

-- The transactions filed under a category (TRX-250, CAT-090).
CREATE INDEX IF NOT EXISTS transaction_line_by_category ON transaction_line (category_id);

-- Every transaction already stored gets its one transaction line, with its category and its
-- amount, before its category column goes.
INSERT INTO transaction_line (transaction_id, position, category_id, amount, note)
SELECT transaction_id, 1, category_id, amount, NULL FROM "transaction";

-- IRREVERSIBLE: a transaction's category now lives on its transaction lines; the column's
-- values were copied to them just above.
DROP INDEX IF EXISTS transaction_by_category;
ALTER TABLE "transaction" DROP COLUMN category_id;
