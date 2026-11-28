# CLAUDE.md

This project runs daneel's flow (`flow@daneel`) and app (`app@daneel`); their `method.md` and `loop.md` are the method, and this file holds only what is this project's own.

## Language

- The owner writes in French: answer in French.
- Everything in the repository is in English: code, comments, docs, issues, pull requests, commit messages.
- Replies are terse: results, decisions needed, commands to run. No narration, no transitions.

## Where knowledge lives

- **Spec** — expected behaviour, technology-agnostic. Repository `phileggel/budgeo-spec`, cloned (gitignored) in `docs/spec/`: `git -C docs/spec pull` before reading it. Never edited here; it changes only through `/app:spec-proposal`.
  - `core/` holds the business rules; `surfaces/` (frontend, MCP, CLI) holds what each surface adds. A surface cites a core rule by its ID, never restates it.
  - A frontend surface spec names views, navigation, keyboard, states and messages; it never describes a mock in text.
- **Mocks** — repository `phileggel/budgeo-design`, by view: the view id is the same in the design, the spec and the code.
- **Contracts** — technical exchanges (commands, types, errors, agent tools): `docs/contracts/`, one per core domain, plus one for MCP.
- **ADRs** — technical choices costly to reverse: `docs/adr/` (its README holds the gate).
- A spec never names a technology; a contract or an ADR never states a business rule.

## Limits

- Never commit or push to `main`; never publish a release; never bypass a hook.
- Never add a `Co-Authored-By` line to a commit, nor a generated-by line to a pull request.
- Real banking data never enters the repository, an issue, a pull request or a mock. The MS Comptes Bancaires exports (`C:\Users\phili\Documents\MS Comptes Bancaires\`) are read-only reference data: read them, never copy them.
- Merge only through the ruleset's methods (squash or rebase), on green.
