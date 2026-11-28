# Architecture

Budgeo is a desktop application for one person: a Rust core and a React frontend in one
Tauri 3 executable, on the system webview ([ADR-001](docs/adr/001-build-on-tauri-3-with-specta.md)).
The data stays on the owner's computer.

This file is a map: where code lives and what each place holds. A folder marked
"not yet" appears with the first ticket that needs it.

## Stack

| Layer    | Technology                                                                         |
| -------- | ---------------------------------------------------------------------------------- |
| Shell    | Tauri 3 (alpha), system webview                                                    |
| Core     | Rust, SQLite                                                                       |
| Frontend | React, TypeScript, Vite, Tailwind, react-i18next (French, English fallback)        |
| Boundary | Types generated from the core by Specta (`src/bindings.ts`, `just generate-types`) |

## Core (`src-tauri/src/`)

```
main.rs            starts the application and reports a failed start
lib.rs             wires the window: the runtime, the commands, the state
app_info.rs        the application's name and version
context/<domain>/  not yet: one bounded context per core domain of the spec (accounts,
                   transactions, categories, payees…):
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
migrations/        not yet: the database's schema, in order
```

## Frontend (`src/`)

```
main.tsx           mounts the application
App.tsx            the window's frame
bindings.ts        generated from the core; never edited by hand
commands.ts        the core's commands, written by hand until tauri-specta lists them (ticket #15)
features/<view>/   not yet: one folder per view of the spec: gateway.ts, hooks,
                   components, presenter
features/shared/   not yet: what several views use
ui/                the design system: tokens and shared components
i18n/              the translations: fr.json, en.json
```

## Data flow

A component calls a hook; the hook calls its feature's gateway; the gateway is the only
code that calls a command; the command calls its context's service or a use case; the
service reads and writes the database through its repository. A change made from the window is published as an event, and
the views that show it read it again.

The application is the database's only writer: the agent surface reaches the data through
the running application, with the owner's consent.

Update this map when a top-level folder appears or moves, not for a new command.
