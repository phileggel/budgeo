# Architecture Decision Records

An ADR records why a **technical** choice was made, when the choice is costly to reverse: a
framework, a runtime, a storage or data representation, a boundary between parts of the code.
A functional or domain decision is never an ADR: it belongs in the spec or its glossary. How
the spec, the contracts and the ADRs differ: `CLAUDE.md`, "Where knowledge lives".

**The gate**: an ADR is written only when all three hold. (1) The choice has real trade-offs
and no obvious answer. (2) It cannot be read from the code or the spec. (3) Reversing it means
significant rework across the codebase. The owner confirms before an ADR is written.

**Writing one**: `docs/adr/{NNN}-{slug}.md`, with the next number. A number is never reused.
One decision per ADR: what was chosen and why, over which alternatives, never how it is
implemented. Then add its row to the index below. In text, an ADR is named `ADR-{NNN}`.

**Changing one**: an ADR is never deleted.

- A new ADR supersedes the old one. Give the new ADR the status
  `Accepted — supersedes ADR-{NNN}` and its own index row.
- In the old ADR, change only the `Status` line, to `Superseded by ADR-{NNN}`, and update its
  index row.
- If the ADR to change is already superseded, supersede the ADR that replaced it.

The `Status` is `Accepted`, `Accepted — supersedes ADR-{NNN}` or `Superseded by ADR-{NNN}`.
A decision not yet made is not an ADR.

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
