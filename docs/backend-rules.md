# Backend rules

What Budgeo adds to daneel's common backend rules, for the Rust backend (`src-tauri/`): the
core and the agent and CLI surfaces it serves. The common rules are `rules/backend.md` in
daneel's `app` plugin, cited here by ID (`BE-18`). An exception to one says `except`. Where
the two differ, this file wins. Where code lives: [`ARCHITECTURE.md`](../ARCHITECTURE.md).

## Contexts and use cases

- One bounded context per core domain of the spec, in `context/<domain>/`.
- What two use cases share, the command passes to each: neither imports the other (BE-3).
- A use case that writes in several contexts (BE-18) does so on one unit of work
  (`unit_of_work.rs`):
  1. each context's service applies its rules and returns its change unsaved; the change holds
     the service's writing lock (its `writing` mutex) until it is published or dropped;
  2. the use case writes every change on the unit of work, then commits it;
  3. each change then publishes its facts.

  A failure before the commit writes nothing and publishes nothing.
- A use case takes the contexts' changes in one order: accounts, categories, payees,
  transactions. Two use cases then never each hold a lock the other waits for.

## Names

- The glossary (BE-15) is [`ubiquitous-language.md`](ubiquitous-language.md): an entity, a
  field, a state or a fact uses its term, in Rust's casing (`TransactionStatus::Cleared`,
  `account_group_id`).
- A name the owner would not use is a technical name, not a missing term.

## Errors

- A context's error enum uses `thiserror`. Its variants are the errors
  [`contracts/README.md`](contracts/README.md) § Rules asks for.
- The application's start reports its failure in `main.rs`.

## Commands

- A command receives each service it uses as its own managed state. It may then carry
  `#[expect(clippy::too_many_arguments)]`, which BE-40 keeps for a factory or a constructor.

## Repositories

- Queries are checked at compile time against `src-tauri/.sqlx` (`just prepare-sqlx` rewrites
  it after a query or a migration changes); CI never reaches a live database.
- An amount is stored as an `i64` of hundred-thousandths of a euro (`Amount`, ACC-010); a
  date as `YYYY-MM-DD`. How each crosses to the frontend is its contract's.

## Security and privacy

- A command validates its input before using it.
- A path that comes from outside (a file to import, a backup) is read only where the owner
  chose it.
- The personal data a log never holds (BE-30): an amount, a payee, an account name, a label.

## Tests

[`test-rules.md`](test-rules.md).
