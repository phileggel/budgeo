-- The categories domain (core/categories.md, CAT): the category tree under its two kinds.
-- Identities are UUIDs made by the core. Unique names, levels and positions are the core's
-- rules (CAT-010, CAT-030, CAT-060), checked in the domain, not here.

CREATE TABLE IF NOT EXISTS category (
    category_id       TEXT PRIMARY KEY NOT NULL,
    name              TEXT NOT NULL,
    kind              TEXT NOT NULL CHECK (kind IN ('income', 'expense')),
    -- Deferred: a save writes a moved subtree in any order within its transaction.
    category_group_id TEXT REFERENCES category (category_id) DEFERRABLE INITIALLY DEFERRED,
    position          INTEGER NOT NULL CHECK (position >= 1)
) STRICT;

CREATE INDEX IF NOT EXISTS category_by_group ON category (category_group_id);
