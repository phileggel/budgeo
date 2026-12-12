# Frontend rules

What Budgeo adds to daneel's common frontend rules, for the React frontend (`src/`). The
common rules are `rules/frontend.md` in daneel's `app` plugin, cited here by ID (`FE-8`). An
exception to one says `except`. Where the two differ, this file wins. Where code lives:
[`ARCHITECTURE.md`](../ARCHITECTURE.md).

## Features

- A feature (FE-1) is a view of the spec: one folder per view, `features/<view-id>/`, named
  with the view's ID.
- A view's state keeps one ID in its mock (`<view-id>-<theme>-<state>.png`), its view spec,
  its visual-proof preview, wrapped in `id="state-<state>"`, and the title of its tests.
- A gateway calls the backend through `commands` (generated or, until ticket #15,
  `src/commands.ts`).
- A gateway calls the commands of every domain its view needs. Each of its calls is one
  command: calls that together make one change are a use case of the core, called as one
  command.
- A reading (FE-12) goes through the window's cache, under a key of its one list of keys
  (`queries.ts`); a write is a mutation, whose hook turns its failure into a result the view
  maps to its message. No view listens to the core's changes: `useChanges.ts` is the one
  listener, and marks stale the readings the changes touch (ADR-002).

## Texts and languages

- French is the default language.
- A message's English text is the one its frontend spec quotes.

## Elements

- The feature in an element's `id` (FE-19) is the view's ID:
  `<view-id>-<component>-<role>`.

## Tests

[`test-rules.md`](test-rules.md).
