# Categories contract

> Last updated by: `core/categories.md` (CAT-040, CAT-070, CAT-080, CAT-090, CAT-130, CAT-140), `core/migration.md` (IMP-016, IMP-020, IMP-150, IMP-155, IMP-157, IMP-280, IMP-285), ADR-002, #86, #94, #84, #151, #185, #166, #210, #211

## Commands

| Command            | Args                                       | Return              | Errors                                                                                                                                                                                   |
| ------------------ | ------------------------------------------ | ------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `get_categories`   | —                                          | `Vec<CategoryNode>` | `StorageFailure`                                                                                                                                                                         |
| `create_category`  | `name: String`, `place: Place`             | `CategoryId`        | `Refused` (CAT-010), `TooDeep` (CAT-030, CAT-040), `NotFound` (CAT-120), the boundary's argument error (a `Place` it cannot read, CAT-040), `StorageFailure`                             |
| `rename_category`  | `category_id: CategoryId`, `name: String`  | `()`                | `Refused` (CAT-010), `NotFound` (CAT-120), `StorageFailure`                                                                                                                              |
| `reorder_category` | `category_id: CategoryId`, `position: u32` | `()`                | `PositionOutOfRange` (CAT-070), `NotFound` (CAT-120), the boundary's argument error (a `position` that is not a `u32`, CAT-070), `StorageFailure`                                        |
| `move_category`    | `category_id: CategoryId`, `place: Place`  | `()`                | `OtherKind` (CAT-020, CAT-080), `InsideItself` (CAT-080), `TooDeep` (CAT-080), `NotFound` (CAT-120), the boundary's argument error (a `Place` it cannot read, CAT-080), `StorageFailure` |
| `delete_category`  | `category_id: CategoryId`                  | `()`                | `HoldsCategories` (CAT-090), `HasTransactions` (CAT-090), `NotFound` (CAT-120), `StorageFailure`                                                                                         |

- `rename_category` to the name it has, `reorder_category` to its own position, and
  `move_category` where it already is are admitted, change nothing and record no fact
  (CAT-110).
- `delete_category` is the use case `payee_categories`'s (CAT-090): once the category is
  deleted, every payee whose default category it was has none, each recording
  `payee_default_category_changed` (`payees-contract.md`) in a payees change after the
  categories change. A refused deletion changes no payee.
- `delete_category` counts the transactions filed under the category
  (`transactions-contract.md`) and fails with `has_transactions` (CAT-090); the category and
  its payees then stay as they were.
- _`create_category`, `reorder_category` and `move_category`: a `Place` the boundary cannot
  read (an unknown `at`, a missing or unknown field), or a `position` that is not a `u32` (a
  negative number, a fraction, one past 2^32 − 1), is rejected before the command runs, as the
  boundary's argument error: the call rejects with the host's message (a string), not a
  `CategoriesError`, and the command records nothing._
- The category and its payees are saved together or not at all: when either cannot be
  written, nothing changes, nothing is published, and the command fails with
  `storage_failure`.
- `get_categories` reads CAT-030, CAT-060 and CAT-100: every category, in the order of the
  category tree (CAT-140), each with its path (CAT-130). The window nests the rows by each
  one's `category_group_id`; it never builds a path.
- _A command fails with `not_found` before anything else is checked. Then `create_category`
  checks the level (`too_deep`) before the name (`refused`); `move_category` checks the
  destination's kind (`other_kind`), then whether it is the category or one it holds
  (`inside_itself`), then whether it is already there (no fact), then the level
  (`too_deep`); `delete_category` checks the categories it holds (`holds_categories`) before
  its transactions (`has_transactions`)._

## Shared types

- **`CategoryId`**: a category's identity, a `String` (a UUID the core makes).
- **`CategoryKind`** (`Kind` in the core): `income`, `expense` (CAT-020).
- **`Place`**: where a category goes, tagged by `at`: `{ at: "top", kind: CategoryKind }`, or
  `{ at: "under", category_id: CategoryId }` (CAT-040, CAT-080). An unknown field is rejected
  before the command runs, as the boundary's argument error.
- **`CategoryNode`**: a category as the window reads it: `category_id: CategoryId`,
  `name: String`, `kind: CategoryKind`,
  `category_group_id: Option<CategoryId>` (none at the top), `position: u32` (CAT-060),
  `level: u32` (CAT-030), `category_count: u32` (CAT-100), `path: Vec<String>` (CAT-130), never empty.
- **`CategoryRefusal`** (`Refusal` in the core): `name_empty`, `name_too_long`, `name_taken`
  (CAT-010).
- **`CategoriesError`**, by its `code`:
  - `refused`, with `refusals: Vec<CategoryRefusal>`, exactly one (CAT-010);
  - `not_found`: the category, or the destination, does not exist (CAT-120);
  - `position_out_of_range` (CAT-070), `too_deep` (CAT-030), `other_kind` (CAT-020),
    `inside_itself` (CAT-080);
  - `holds_categories`, with `category_count: u32` (CAT-090, CAT-100);
  - `has_transactions`, with `transaction_count: u32`: transactions are filed under the
    category (CAT-090);
  - `storage_failure`: the database could not be read or written, or holds a value the core
    cannot read.
- **`Change`**, its variant for this domain: `{ domain: "categories", facts: Vec<CategoryFact> }`
  (the README, § Across domains). Its facts touch no account: the window reads the categories
  again, and no account's transactions, which hold a category by its identity.
- **`CategoryFact`** (`Fact` in the core): one of the event names below.

## The former software's category report

What the migration (`core/migration.md`, IMP; `use_cases/migration/`, its command in the accounts
contract) reads for the category tree. In Windows-1252.

- **Which file**: a file whose name ends in `.txt` (any case) holding a line that reads
  `Liste des rubriques`; a `.txt` file that cannot be opened is not one (IMP-020).
- **Its lines**: its pages are separated by a form feed. On a page, the lines below the column
  headings (the line that starts with `Libellé`) are the tree, except blank lines and the
  page's number (`Page` and digits). A line starts with the category's name, up to its first
  run of two blanks, and holds its kind's word: `Dépense` (expense) or `Recette` (income).
  A line that starts with its kind's word and holds no other is a category with no name, whose
  indentation says nothing: IMP-155 names it and IMP-157 places it.
- **Its tree**: the distinct indentations of the lines that have a name, from the least, are
  the levels: the least indented lines are the two kinds (`DÉPENSES`, `REVENUS`), not
  categories; the next are level 1, and so on. A category of level 1 goes at the top of the
  kind its own line's word gives, or, with no name, of the kind of the line above that names it
  (IMP-157); a deeper one under the nearest category above it one level up (IMP-150).
- **Unreadable** (IMP-020, `category_report_unreadable`): no page has column headings, a line
  holds no kind's word, the first line is not a kind or has no name, or a line is more than one
  level below the one above it.

## Events

A fact is not stored: it names a change, in the tests and on the change bus (ADR-002).

| Event                  | Recorded when (rule)      |
| ---------------------- | ------------------------- |
| `category_created`     | CAT-040, IMP-280, IMP-285 |
| `category_renamed`     | CAT-050                   |
| `categories_reordered` | CAT-070                   |
| `category_moved`       | CAT-080                   |
| `category_deleted`     | CAT-090                   |
| `budgeo_emptied`       | IMP-016                   |

## Changelog

- 2026-11-29 — created, from `core/categories.md` (CAT-010 to CAT-120) (#18).
- 2026-11-30 — `delete_category` becomes the use case `payee_categories`'s, same name and
  arguments, clears the deleted category from the payees' default category, and names
  `has_transactions`, from `core/categories.md` (CAT-090) (#19).
- 2026-11-30 — `delete_category` refuses a category that transactions are filed under with
  `has_transactions`, from `core/categories.md` (CAT-090) (#86).
- 2026-11-30 — the boundary's argument error named for a `Place` or a `position` the boundary
  refuses, and `Place` rejects an unknown field, from `core/categories.md` (CAT-040, CAT-070,
  CAT-080) (#86).
- 2026-11-30 — what the categories' facts make the window read again, from ADR-002 (#86).
- 2026-12-04 — `delete_category` saves the category and its payees together or not at all,
  from `core/categories.md` (CAT-090) (#94).
- 2026-12-05 — the former software's category report, read by the import, from
  `core/import.md` (IMP-020, IMP-150) (#84).
- 2026-12-05 — the category report's tree: a deeper category goes under the nearest category
  above it one level up, from `core/import.md` (IMP-150).
- 2026-12-12 — `category_created` cites IMP-280, the import's creation of a transaction line's
  category, from `core/import.md` (IMP-280) (#151).
- 2026-12-19 — `get_categories` gives the categories in the order of the category tree, and
  `CategoryNode` its `path`, which the window no longer builds, from `core/categories.md`
  (CAT-130, CAT-140) (#185).
- 2026-12-19 — the import is the migration (`accounts-contract.md`), and empties Budgeo first:
  the event `budgeo_emptied`, from `core/migration.md` (IMP-016) (#166).
- 2026-12-19 — `category_created` cites IMP-285, the categories of what has none, from
  `core/migration.md` (IMP-285) (#210).
- 2026-12-19 — the category report's lines with no name, from `core/migration.md` (IMP-155, IMP-157)
  (#211).
