# Architecture

Budgeo is a desktop application for one person: a Rust backend and a React frontend in one
Tauri 3 executable, on the system webview ([ADR-001](docs/adr/001-build-on-tauri-3-with-specta.md)).
The data stays on the owner's computer.

The **core** is the backend's business code: the bounded contexts and use cases that
implement the spec's `core/` rules (one context per core domain). The frontend, the agent
(MCP) and the CLI are **surfaces**: they call the core and hold no business rule. The agent
and CLI code live in the backend, outside the core.

This file is a map: where code lives and what each place holds.

## Stack

| Layer    | Technology                                                                            |
| -------- | ------------------------------------------------------------------------------------- |
| Shell    | Tauri 3 (alpha), system webview                                                       |
| Backend  | Rust, SQLite                                                                          |
| Frontend | React, TypeScript, Vite, Tailwind, react-i18next (French, English fallback)           |
| Boundary | Types generated from the backend by Specta (`src/bindings.ts`, `just generate-types`) |

## Backend (`src-tauri/src/`)

```
main.rs            starts the application and reports a failed start
lib.rs             wires the window: the runtime, the database, the commands, the state,
                   the change forwarder
app_info.rs        the application's name and version
changes.rs         the change bus: the services publish each saved write's facts on it
logging.rs         the log: failures by operation and identifiers, one file a day in
                   the application's log folder
unit_of_work.rs    the unit of work: one database transaction that a use case writes several
                   contexts' changes on, saved together or not at all
newer_version/     a newer version of Budgeo, checked, received and installed through
                   Tauri's updater, which checks its signature (the view `shell`)
context/<domain>/  one bounded context per core domain of the spec (today: accounts,
                   categories, payees, transactions):
  domain/            its entities and their rules
  service.rs         what its commands do, using the domain and the repository
  repository.rs      how it reads and writes the database (a folder, repository/, once it is
                     split by what it keeps)
  api.rs             its commands
  error.rs           its errors
  mod.rs             its public surface
use_cases/<name>/  what spans several contexts, calling their public surfaces, with
                   its commands in its own api.rs (today: account_balances, the
                   accounts' balances and totals from their transactions, the check
                   and the change of an account, and its valuation;
                   account_transactions, an account's transactions with their running
                   balances; first_start, the first account groups, holder and payment
                   methods; migration, which brings the former software's exports into
                   an empty Budgeo; payee_categories, a payee's default category and a
                   category deleted; payee_transactions, a payee's transactions when
                   it is merged or deleted)
agent_connection/  not yet: the agent surface (MCP), served by the running application
command_line/      not yet: the CLI surface, calling the same contexts and use cases
```

Beside `src/`, in `src-tauri/`: `migrations/`, the database's schema in order; `.sqlx/`, the
queries' compile-time data (`just prepare-sqlx`); `tests/`, the flow tests. The database is
one SQLite file in the application's data folder.

## Frontend (`src/`)

```
main.tsx           mounts the application
App.tsx            listens to the core's changes and mounts the router
router.tsx         the view shown and the passage from one view to another, in the shell
bindings.ts        generated from the backend; never edited by hand
commands.ts        the backend's commands, written by hand until tauri-specta lists them (ticket #15)
features/<view>/   one folder per view of the spec, holding as needed: gateway.ts, hooks,
                   components, presenter
shell/             the view `shell`: the window's frame and its navigation; it mounts the
                   migration's entry
ui/                the design system: tokens, components and the generic helpers
infra/             the app-wide pieces: the cache of readings, its keys, the core's change
                   listener and its gateway (ADR-002); i18n/, the translations
```

## Data flow

A component calls a hook; the hook calls its feature's gateway; the gateway is the only
code that calls a command; the command calls its context's service or a use case (or, for
a newer version, `newer_version/`'s service); the service reads and writes the database
through its repository. A service that saved a write publishes its facts on the change bus
([ADR-002](docs/adr/002-the-core-publishes-changes-the-window-reads-what-changed.md)), whoever
asked for the write. A use case that writes in several contexts saves their changes on one
unit of work (`unit_of_work.rs`); each change publishes its facts once it is committed. The forwarder started in `lib.rs` sends them to the window as the event
`changes`. The window's one listener (`infra/useChanges.ts`) marks stale the readings
the facts touch, and the views read them again through the cache; everything, when some were
lost.

A contract records a core domain's commands (`docs/contracts/`). `newer_version/`'s commands
belong to no domain and change no stored data: their module's documentation and the view
`shell`'s spec are their record.

The application is the database's only writer: the agent surface reaches the data through
the running application, with the owner's consent.

Update this map when a top-level folder appears or moves, not for a new command.
