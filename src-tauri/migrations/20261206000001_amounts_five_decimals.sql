-- Amounts go from whole cents to euros with five decimals (core/accounts.md, ACC-010; #143):
-- each is now a whole number of hundred-thousandths of a euro. Every stored amount keeps its
-- value: one cent is a thousand of them.
-- IRREVERSIBLE: the stored amounts gain three decimals; a reverse would drop the decimals
-- stored since.
UPDATE account
SET opening_balance = opening_balance * 1000,
    overdraft_limit = overdraft_limit * 1000;

UPDATE "transaction"
SET amount = amount * 1000;
