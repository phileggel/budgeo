# ADR 002 — The Core Publishes Each Change; the Window Reads Again Only What Changed

**Date**: 2026-11-29
**Status**: Accepted

## Context

Several writers will change the same data: the window's commands today, and soon the agent,
an import and the command line. The window must show what any of them writes while it is open.

Today the window learns of a change only when one of its own commands made it: the command
emits an event after its call. A write that bypasses the window's commands sends nothing, so
the view goes stale.

And on each event the view reads everything again. That is fine for the few dozen accounts
the owner keeps, not for the tens of thousands of transactions the migration brings (#26),
nor for an import that writes them by the thousand.

Every core domain, every view and every surface will rely on the choice, so it is costly to
reverse.

## Decision

**The core publishes; the surfaces never emit on their own.** Each core domain publishes,
after its write is committed, the facts of that write on a change bus the core owns. A fact
says what changed and where: an account, an account group.

**The shell takes the facts to the window, a few at a time.** The facts of a short span travel
together as one event, so an import sends a few events, not one per line.

**The window reads through a query cache (TanStack Query).** Each reading has a key; the facts
an event carries name the keys they make stale, and only the readings on screen are read
again. When facts may have been lost, the window reads everything again.

Over these alternatives:

- _The commands emit after their call_ (as built now): misses every write that does not come from
  the window's commands.
- _SQLite's update and commit hooks_: see every write, but as rows, not as facts of the
  domain, and tie the notification to the storage.
- _The changed data pushed in the event_: makes every event a second contract for every view's
  data.
- _A store of the backend's data written by hand in the window_: its caching, staleness and
  retries written again for every view, where a query cache gives them once.

## Consequences

- **Pros**: every writer is seen the same way; a view reads again only what changed, and only
  while it is shown; the facts the spec names for each change are what the window is told,
  so a domain adds nothing of its own to be seen.
- **Cons**: a library every view reads through; the map from facts to keys must follow every
  new fact, or a view stays stale; a change shows a short span after its commit.
