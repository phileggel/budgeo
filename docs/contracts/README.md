# Contracts

A contract records the technical exchanges between the core and a surface: the commands a
surface calls, their arguments, what they return, how they fail, and the facts they record.
The spec says how Budgeo behaves; a contract says how the code exchanges it. A contract
never states a business rule: it cites the spec's rule IDs.

## Which contracts

- **One contract per core domain**: `<domain>-contract.md`, for the commands of that
  context. It traces to the `core` rules of the domain's spec (the scope the review tooling
  calls `backend`).
- **One agent contract**: `agent-contract.md`, for the tools the agent surface (MCP) offers:
  each tool's name, the description the agent reads, its input, the backend commands it calls,
  and whether it needs the owner's consent. It traces to the `agent` rules of the spec.
- No contract for the frontend, which calls the domain contracts' commands, nor for the
  CLI, whose verbs and options are in its spec.
- A command belongs to one contract only. A command of a use case belongs to the contract of
  the domain it mainly changes or reads.
- A file format a use case reads from outside (the former software's exports, for the
  migration) is a section of the contract of the domain whose data it brings.

## Rules

- **Coverage**: every `core` rule a surface triggers has its command; every command is
  justified by a rule.
- **Errors**: every failure a rule describes has its named error; a catch-all (a storage
  failure) only beside them.
- **Types**: business names from the glossary, `snake_case` fields, `PascalCase` types. A
  field is optional only where its absence has a meaning, said in its description.
- **Facts**: each fact a rule records (in italics in the spec) is an event row.
- **Changes**: a command is never removed silently. Each change updates `Last updated by`
  and adds a line to the contract's changelog.

## Across domains

- **The change bus** ([ADR-002](../adr/002-the-core-publishes-changes-the-window-reads-what-changed.md)):
  a domain's service publishes the facts of each saved write as a **`Change`**, tagged by
  `domain`, one variant per core domain, each with `facts`, a list of its domain's fact type,
  whose values that domain's contract's Events table lists. A `Change` whose facts can touch
  one account carries its identity, `account_id: Option<AccountId>` (none when they touch no
  account): the accounts' and the transactions' changes. Each contract's `Change` says which
  readings its facts touch. A `Change` always carries a fact: an operation that writes in
  several domains saves all or nothing, so no saved write goes unpublished. The window gets them as the window event **`changes`**, whose
  payload **`Changes`** holds `changes: Vec<Change>` gathered over a short span and
  `everything: bool`, true when some were lost, so the window reads everything again.

## Format

```markdown
# <Domain> contract

> Last updated by: <spec file> (<rule IDs>)

## Commands

| Command         | Args                    | Return    | Errors                                                         |
| --------------- | ----------------------- | --------- | -------------------------------------------------------------- |
| `close_account` | `account_id: AccountId` | `Account` | `NotFound` (ACC-050), `HasBalance` (ACC-060), `StorageFailure` |

## Shared types

<each type: its fields, their meaning>

## The <source>'s <file>

<only for a file format a use case reads from outside, the heading naming where it comes
from: which file it is, what is read in it and how, and what makes it refused. Give each
refusal its error and rule ID>

## Events

| Event            | Recorded when (rule) |
| ---------------- | -------------------- |
| `account_closed` | ACC-060              |

## Changelog

- <date> — <what changed>, from <spec> (<rule IDs>).
```

**Args**: `name: Type` in order, or `—` for none. **Return**: the Rust form of the generated
type. **Errors**: each code in backticks, its rule in parentheses; a command that cannot fail
says why, in italics.
