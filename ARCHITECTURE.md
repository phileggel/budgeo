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
lib.rs             wires the window: the runtime, the database, the commands, the state
app_info.rs        the application's name and version
logging.rs         the log: failures by operation and identifiers, one file a day in
                   the application's log folder
newer_version/     a newer version of Budgeo, checked, received and installed through
                   Tauri's updater, which checks its signature (the view `shell`)
context/<domain>/  one bounded context per core domain of the spec (today: accounts):
  domain/            its entities and their rules
  service.rs         what its commands do, using the domain and the repository
  repository.rs      how it reads and writes the database
  api.rs             its commands
  error.rs           its errors
  mod.rs             its public surface
use_cases/<name>/  not yet: what spans several contexts (an import, a report), calling
                   their public surfaces
agent_connection/  not yet: the agent surface (MCP), served by the running application
command_line/      not yet: the CLI surface, calling the same contexts and use cases
```

Beside `src/`, in `src-tauri/`: `migrations/`, the database's schema in order; `.sqlx/`, the
queries' compile-time data (`just prepare-sqlx`); `tests/`, the flow tests. The database is
one SQLite file in the application's data folder.

## Frontend (`src/`)

```
main.tsx           mounts the application
App.tsx            mounts the view `shell`: the window's frame and navigation
bindings.ts        generated from the backend; never edited by hand
commands.ts        the backend's commands, written by hand until tauri-specta lists them (ticket #15)
features/<view>/   one folder per view of the spec, holding as needed: gateway.ts, hooks,
                   components, presenter
features/shared/   not yet: what several views use
ui/                the design system: tokens, shared components, and the helpers for
                   shortcuts, clicks and drag
i18n/              the translations: fr.json, en.json
```

## Data flow

A component calls a hook; the hook calls its feature's gateway; the gateway is the only
code that calls a command; the command calls its context's service or a use case (or, for
a newer version, `newer_version/`'s service); the service reads and writes the database
through its repository. A command that changed something sends its domain's notification
(a Tauri event its domain's contract names); each view that shows that domain listens
through its gateway and reads it again.

The application is the database's only writer: the agent surface reaches the data through
the running application, with the owner's consent.

Update this map when a top-level folder appears or moves, not for a new command.
