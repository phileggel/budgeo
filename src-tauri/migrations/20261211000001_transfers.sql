-- Transfers (core/transactions.md, TRX-260 to TRX-290; #140): a transfer links one outgoing
-- transaction and one incoming transaction, of two accounts.
-- The outgoing transaction is the key: a transaction is the outgoing transaction of one transfer
-- at most, and the incoming transaction of one at most (UNIQUE). That it is not both, and the
-- accounts', amounts' and lines' constraints (TRX-260, TRX-270), are the core's rules, checked
-- in the domain, not here. No cascade: removing a transaction removes its transfer first, in the
-- same unit of work, so that *transfer removed* is recorded for it (TRX-290, IMP-226).
CREATE TABLE IF NOT EXISTS transfer (
    outgoing_transaction_id TEXT PRIMARY KEY NOT NULL REFERENCES "transaction" (transaction_id),
    incoming_transaction_id TEXT NOT NULL UNIQUE REFERENCES "transaction" (transaction_id),
    CHECK (outgoing_transaction_id <> incoming_transaction_id)
) STRICT;
