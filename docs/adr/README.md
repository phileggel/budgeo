# Architecture Decision Records

An ADR keeps the _why_ of a **technical** choice that is costly to reverse: a framework, a
runtime, a storage or data representation, a boundary between parts of the code.

Budgeo keeps three kinds of knowledge apart:

- **The spec** says how the application must behave. It is technology-agnostic: it could be
  built in any technology. It lives in its own repository, never in this one.
- **A contract** says how the parts of the code exchange: commands, types, errors, agent
  tools. It lives in this repository.
- **An ADR** says why a technical choice was made. A functional or domain decision is never
  an ADR: it belongs in the spec or its glossary.

**The gate**: all three hold, or there is no ADR. (1) The choice has real trade-offs and no
obvious answer. (2) It cannot be read from the code or the spec. (3) Reversing it means
significant rework across the codebase. The owner confirms before an ADR is written.
ADRs are rare.

**Writing one**: `docs/adr/{NNN}-{slug}.md`, with the next number (a number is never
reused). One decision per ADR: what was chosen and why, over which alternatives, never how
it is implemented. Then add its row to the index below.

**Changing one**: an ADR is never deleted. A new ADR supersedes it, and only the old ADR's
`Status` line and index row change. An ADR already superseded is not superseded again: the
newer one is. The `Status` is `Accepted`, `Accepted — supersedes ADR-{NNN}` or
`Superseded by ADR-{NNN}`. A decision not yet made is not an ADR.

```markdown
# ADR {NNN} — {Decision Title}

**Date**: {YYYY-MM-DD}
**Status**: Accepted

## Context

{The problem, constraint or forcing function: why a decision is needed now.}

## Decision

{What was chosen and why, over the alternatives, which are named.}

## Consequences

- **Pros**: {what becomes easier or possible.}
- **Cons**: {what becomes harder or constrained.}
```

## Index

| ADR                                            | Title                                        | Status   |
| ---------------------------------------------- | -------------------------------------------- | -------- |
| [ADR-001](001-build-on-tauri-3-with-specta.md) | Build on Tauri 3 with Specta-Generated Types | Accepted |
