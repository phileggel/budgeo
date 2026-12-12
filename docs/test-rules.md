# Test rules

## Every task

- Each clause of a feature or bug ticket's "Done when" (a field of its form; task and flow
  forms have none) is proved by a test, written first and seen failing,
  unless no test can prove it: the pull request then says why and how it was checked.
- Test data is invented. No real account, amount, payee or name, ever.
- `just harness` runs every test, as CI does.

## Frontend (Vitest, Testing Library)

- A component or a hook is tested through what the owner sees: roles, labels, texts, in
  French.
- The gateway is mocked; a command is never called from a test.
- A test checks the gateway calls a view makes, with their arguments.

## Backend (Rust)

- **Unit tests**: beside the code they test, in its file's `tests` module or in a sibling
  `<file>_tests.rs`; a repository is replaced by a test double.
- **Storage tests**: a repository against a real SQLite database in memory, with the
  migrations applied.
- **Flow tests**: a command or a use case from input to stored result, in `src-tauri/tests/`.
- A test is named `test_<subject>_<condition>_<outcome>`; one that plays a scenario of the
  spec has the scenario's ID as its subject (`test_imp_s1_<condition>_<outcome>`).
- The test that writes the bindings keeps the name `export_bindings`: `just generate-types`
  runs it by that name.
