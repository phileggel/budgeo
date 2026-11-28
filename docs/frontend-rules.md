# Frontend rules

The rules of the React frontend (`src/`). Where code lives: [`ARCHITECTURE.md`](../ARCHITECTURE.md).

## Features

- One folder per view of the spec, `features/<view-id>/`, named with the view's ID.
- A view's state keeps one ID in its mock (`<view-id>-<theme>-<state>.png`), its view spec,
  its visual-proof preview (`id="state-<state>"`, the preview's wrapper, outside the id form
  below) and the title of its tests.
- The backend is called only from a feature's `gateway.ts`, through `commands` (generated or,
  until ticket #15, `src/commands.ts`). A component never calls a command.
- A hook (`use<Something>.ts`) holds a view's state and calls the gateway. An effect that
  calls the gateway ignores a result that arrives after the component is gone.
- A presenter holds pure functions that turn backend data into what the view shows (amounts,
  dates, labels): no state, no call.
- `features/shared/` is the one folder that is not a view: it holds what several views use.
  A feature imports another feature only through it.

## Errors

- The gateway returns the backend's typed error. The view shows a translated message chosen by
  the error's code; it never shows the raw error.

## Texts and languages

- Every text the owner sees goes through `t()`: labels, messages, `aria-label`, `title`,
  `placeholder`.
- Keys are grouped by feature (`<view-id>.<key>`). `fr.json` and `en.json` have the same
  keys. French is the default language.
- A message's English text is the one its frontend spec quotes.

## Elements and styles

- An element a test or the agent targets has a stable `id`: `<view-id>-<component>-<role>`.
  An element that is the only one of its kind on the page needs none.
- Colours, spacing and type come from the design system's tokens (`ui/`, ticket #16); no raw colour
  in a component.

## Tests

[`test-rules.md`](test-rules.md).
