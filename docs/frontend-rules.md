# Frontend rules

The rules of the React frontend (`src/`). Where code lives: [`ARCHITECTURE.md`](../ARCHITECTURE.md).

## Features

- One folder per view of the spec, `features/<view-id>/`, named with the view's ID.
- A view's state keeps one ID in its mock (`<view-id>-<theme>-<state>.png`), its view spec,
  its visual-proof preview (`state-<state>`, see § Elements and styles) and the title of its
  tests.
- The backend is called only from a feature's `gateway.ts` (or `features/shared/gateway.ts`,
  for what every view shares), through `commands` (generated or, until ticket #15,
  `src/commands.ts`). A component never calls a command.
- A gateway may call another domain's read command, to offer that domain's data as choices (the
  payees' default category reads the category tree); it never calls another domain's write
  command, and never imports another feature's code.
- A hook (`use<Something>.ts`) holds a view's state and calls the gateway. An effect that calls
  the gateway without going through the cache ignores a result that arrives after the component is gone.
- A reading goes through the window's cache, under a key from `features/shared/queries.ts`; a
  write is a mutation, whose hook turns its failure into a result the view maps to its
  message. No view listens to the core's changes: `features/shared/useChanges.ts` is the one
  listener, and marks stale the readings the changes touch (ADR-002).
- A presenter holds pure functions that turn backend data into what the view shows (amounts,
  dates, labels): no state, no call.
- `features/shared/` is the one folder that is not a view: it holds what several views use.
  A feature imports another feature only through it.

## Errors

- A gateway call that fails rejects with the backend's typed error; the gateway turns any
  other rejection (the boundary refusing the arguments, a string) into a typed error too. The
  view shows a translated message chosen by the error's code; it never shows the raw error.

## Texts and languages

- Every text the owner sees goes through `t()`: labels, messages, `aria-label`, `title`,
  `placeholder`.
- Keys are grouped by feature (`<view-id>.<key>`). `fr.json` and `en.json` have the same
  keys. French is the default language.
- A message's English text is the one its frontend spec quotes.

## Elements and styles

- An element a test or the agent targets has a stable `id`: `<view-id>-<component>-<role>`.
  An element that is the only one of its kind on the page needs none.
- Except: a visual-proof preview wraps each state in `id="state-<state>"`, outside that form.
- Colours, spacing and type come from the design system's tokens (`ui/`); no raw colour in a
  component.

## Tests

[`test-rules.md`](test-rules.md).
