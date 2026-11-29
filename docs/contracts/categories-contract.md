# Categories contract

> Last updated by: `core/categories.md` (CAT-010 to CAT-120)

## Commands

| Command            | Args                                       | Return              | Errors                                                                                                                |
| ------------------ | ------------------------------------------ | ------------------- | --------------------------------------------------------------------------------------------------------------------- |
| `get_categories`   | —                                          | `Vec<CategoryNode>` | `StorageFailure`                                                                                                      |
| `create_category`  | `name: String`, `place: Place`             | `CategoryId`        | `Refused` (CAT-010), `TooDeep` (CAT-030, CAT-040), `NotFound` (CAT-120), `StorageFailure`                             |
| `rename_category`  | `category_id: CategoryId`, `name: String`  | `()`                | `Refused` (CAT-010), `NotFound` (CAT-120), `StorageFailure`                                                           |
| `reorder_category` | `category_id: CategoryId`, `position: u32` | `()`                | `PositionOutOfRange` (CAT-070), `NotFound` (CAT-120), `StorageFailure`                                                |
| `move_category`    | `category_id: CategoryId`, `place: Place`  | `()`                | `OtherKind` (CAT-020, CAT-080), `InsideItself` (CAT-080), `TooDeep` (CAT-080), `NotFound` (CAT-120), `StorageFailure` |
| `delete_category`  | `category_id: CategoryId`                  | `()`                | `HoldsCategories` (CAT-090), `NotFound` (CAT-120), `StorageFailure`                                                   |

- `rename_category` to the name it has, `reorder_category` to its own position, and
  `move_category` where it already is are admitted, change nothing and record no fact
  (CAT-110).
- `get_categories` reads CAT-030, CAT-060 and CAT-100: every category, from which the window
  builds the tree by each one's `category_group_id` and `position`.
- _A command fails with `not_found` before anything else is checked. Then `create_category`
  checks the level (`too_deep`) before the name (`refused`); `move_category` checks the
  destination's kind (`other_kind`), then whether it is the category or one it holds
  (`inside_itself`), then whether it is already there (no fact), then the level
  (`too_deep`)._

## Shared types

- **`CategoryId`**: a category's identity, a `String` (a UUID the core makes).
- **`CategoryKind`** (`Kind` in the core): `income`, `expense` (CAT-020).
- **`Place`**: where a category goes, tagged by `at`: `{ at: "top", kind: CategoryKind }`, or
  `{ at: "under", category_id: CategoryId }` (CAT-040, CAT-080).
- **`CategoryNode`**: a category as the window reads it: `category_id: CategoryId`,
  `name: String`, `kind: CategoryKind`,
  `category_group_id: Option<CategoryId>` (none at the top), `position: u32` (CAT-060),
  `level: u32` (CAT-030), `category_count: u32` (CAT-100).
- **`CategoryRefusal`** (`Refusal` in the core): `name_empty`, `name_too_long`, `name_taken`
  (CAT-010).
- **`CategoriesError`**, by its `code`:
  - `refused`, with `refusals: Vec<CategoryRefusal>`, exactly one (CAT-010);
  - `not_found`: the category, or the destination, does not exist (CAT-120);
  - `position_out_of_range` (CAT-070), `too_deep` (CAT-030), `other_kind` (CAT-020),
    `inside_itself` (CAT-080);
  - `holds_categories`, with `category_count: u32` (CAT-090, CAT-100);
  - `storage_failure`: the database could not be read or written, or holds a value the core
    cannot read.
- **`Change`**, its variant for this domain: `{ domain: "categories", facts: Vec<CategoryFact> }`
  (the README, § Across domains).
- **`CategoryFact`** (`Fact` in the core): one of the event names below.

## Events

A fact is not stored: it names a change, in the tests and on the change bus (ADR-002).

| Event                  | Recorded when (rule) |
| ---------------------- | -------------------- |
| `category_created`     | CAT-040              |
| `category_renamed`     | CAT-050              |
| `categories_reordered` | CAT-070              |
| `category_moved`       | CAT-080              |
| `category_deleted`     | CAT-090              |

## Changelog

- 2026-11-29 — created, from `core/categories.md` (CAT-010 to CAT-120) (#18).
