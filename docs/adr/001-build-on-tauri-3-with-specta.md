# ADR 001 — Build on Tauri 3 with Specta-Generated Types

**Date**: 2026-11-28
**Status**: Accepted

## Context

Budgeo is a new local-first desktop application for one person, used on Windows. Its
business core is written in Rust and serves three surfaces: the window, an agent connection
(MCP) and a command line. The window's interface is written in TypeScript, so the types that
cross the boundary between the core and the interface must stay in step with the core.

A study of the desktop frameworks available at the end of 2026 confirmed Tauri. Two versions
compete:

- **Tauri 2.12** is stable and proven, including with the owner's other application.
- **Tauri 3.0** is in alpha (`3.0.0-alpha.6`). It changes how an application chooses its web
  engine: the system webview, or an embedded Chromium. Its migration guide says to keep
  production applications on 2.x, and no date is given for the stable release.

Budgeo has no code yet. Starting on Tauri 2 means a migration later, across a codebase that
will have grown by then.

The tool that keeps the boundary typed, `tauri-specta`, supports Tauri 3 only experimentally
and only on its main branch. On the published 3.0 alpha it cannot yet list the commands,
because Tauri does not yet expose the information it needs. Generating the types alone, with
Specta, works on any Tauri version.

## Decision

Budgeo targets **Tauri 3** from its first line of code, with the **system webview** as its
engine, and **Specta** generating the types shared by the core and the interface.

- **Tauri 3 over Tauri 2.12**: the alpha's changes are mostly mechanical and leave the
  application's own code largely untouched, while a migration from 2 to 3 would grow with
  the code. Starting on the target avoids it. The owner accepts the risk of alpha changes
  for an application whose data stays exported and recoverable.
- **The system webview over the embedded Chromium**: on Windows the system webview is
  always present and up to date; embedding Chromium would make the installer much larger
  for no gain.
- **Specta over ts-rs and typeshare**: all three generate types without depending on Tauri,
  but only Specta leads back to `tauri-specta`, which also generates the command calls. ts-rs
  and typeshare would leave that path for good.

## Consequences

- **Pros**: no migration from Tauri 2 to 3 later. The boundary's types are generated from
  the core from the start. The path to generated command calls stays open.
- **Cons**: Tauri 3 may change before its stable release, and each alpha update may require
  work; versions have to be pinned exactly. Until `tauri-specta` lists commands on a
  published Tauri 3, the interface's command calls are written by hand and checked by review
  and tests, not by generation. Fewer answers and examples exist for Tauri 3 than for
  Tauri 2. The project depends on two pre-release projects, Tauri 3 and Specta 2.
