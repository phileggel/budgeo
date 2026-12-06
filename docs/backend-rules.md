# Backend rules

The rules of the Rust backend (`src-tauri/`): the core and the agent and CLI surfaces it serves. Where code lives: [`ARCHITECTURE.md`](../ARCHITECTURE.md).

## Contexts and use cases

- One bounded context per core domain of the spec, in `context/<domain>/`. Its `mod.rs` is
  its public surface: another context or a use case uses only what it exports.
- A context never imports another context. What spans several contexts is a use case in
  `use_cases/<name>/`, which calls their public surfaces.
- A use case never imports another; the command passes in what two use cases share.
- A use case that writes in several contexts saves all their writes or none, on one unit of
  work (`unit_of_work.rs`):
  1. each context's service applies its rules and returns its change unsaved; the change holds
     the service's writing lock (its `writing` mutex) until it is published or dropped;
  2. the use case writes every change on the unit of work, then commits it;
  3. each change then publishes its facts.

  A failure before the commit writes nothing and publishes nothing.
- A use case takes the contexts' changes in one order: accounts, categories, payees,
  transactions. Two use cases then never each hold a lock the other waits for.
- A command (`api.rs`) only reads its input, calls its context's service or a use case, and
  returns. Business rules live in the domain and the service, never in a command or a
  repository.

## Names

- Domain names come from the spec's glossary (`docs/spec/glossary.md`): an entity, a field,
  a state or a fact uses the glossary's term, in Rust's casing (`TransactionStatus::Cleared`,
  `account_group_id`).
- A name the glossary lacks: if the owner would use it, it is a missing term, proposed to
  the spec first; if not, it is a technical name.

## Errors

- Each context has its error type, an enum (`thiserror`) whose variants are the errors
  [`contracts/README.md`](contracts/README.md) § Rules asks for.
- A command returns `Result<T, E>` with `E` a typed error the frontend can read by its code;
  never `Result<T, String>`.
- No `unwrap()` or `expect()` outside tests: a failure is returned. The application's start
  reports its failure in `main.rs`.

## Repositories

- A repository is a trait; its implementation uses SQLite through compile-time checked
  queries. Every query takes its values as parameters; no query is built by joining strings.
- The schema changes only through a new migration in `migrations/`; a migration is never
  edited once merged.
- Queries are checked at compile time against `src-tauri/.sqlx` (`just prepare-sqlx` rewrites
  it after a query or a migration changes); CI never reaches a live database.
- An amount is stored as an `i64` of hundred-thousandths of a euro (`Amount`, ACC-010); a
  date as `YYYY-MM-DD`. How each crosses to the frontend is its contract's.

## Security and privacy

- A command validates its input before using it.
- A path that comes from outside (a file to import, a backup) is canonicalised, and read
  only where the owner chose it.
- Logs never hold the owner's data: no amount, payee, account name or label. A log names
  the operation and the identifiers.
- The capabilities grant the window only what a command needs.

## Tests

[`test-rules.md`](test-rules.md).
