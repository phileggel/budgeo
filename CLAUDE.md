# CLAUDE.md

This project runs daneel's flow (`flow@daneel`) and app (`app@daneel`); their `method.md` and `loop.md` are the method.

## Where knowledge lives

- **Spec**: the expected behaviour, independent of any technology. It lives in the repository `phileggel/budgeo-spec`, cloned in `docs/spec/` and ignored by git. Run `git -C docs/spec pull` before reading it. It is never edited here: it changes only through `/app:spec-proposal`.
  - `core/` holds the business rules. `surfaces/` holds what each surface adds: the frontend, the agent and the CLI. A surface cites a core rule by its ID and never restates it.
  - A frontend spec names views, navigation, keyboard use, states and messages. It never describes a mock in text.
- **Glossary**: `docs/ubiquitous-language.md`, the domain's terms only, for the spec and the code. Identifiers follow it; the words a person or an agent reads or types are chosen independently of it (its opening paragraph says which).
- **Mocks**: the repository `phileggel/budgeo-design`, one folder per view. A view has the same ID in the mocks, the spec and the code.
- **Contracts**: the technical exchanges (commands, types, errors, the agent's MCP tools): `docs/contracts/`, one per core domain and one for the agent. Its README holds the format.
- **ADRs**: the technical choices that are costly to reverse, in `docs/adr/`. Its README holds the gate and who authorizes one.
- **Code**: `ARCHITECTURE.md` maps it. The rules of the backend, the frontend and the tests are the common rules of daneel's `app` plugin (its `rules/` folder), then `docs/backend-rules.md`, `docs/frontend-rules.md` and `docs/test-rules.md`, which hold what Budgeo adds and win where they differ. `docs/commit-rules.md` holds the rules of the commits.
- A spec never names a technology.
- A contract or an ADR never states a business rule.

## Limits

- Never commit or push to `main`. Never publish a release. Never bypass a hook.
- Never add a `Co-Authored-By` line to a commit, nor a generated-by line to a pull request.
- Real banking data never enters the repository, an issue, a pull request or a mock. The owner's real data and its exports, in the folders the owner names, are read-only reference data: read them, never copy them.
- Merge with squash or rebase only, when all checks pass.
- A release is cut with `/app:release`, only when the owner asks for one.
