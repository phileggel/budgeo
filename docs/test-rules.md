# Test rules

What Budgeo adds to daneel's common test rules: `rules/tests.md` in daneel's `app` plugin,
cited here by ID (`TE-11`). Where the two differ, this file wins.

## Every task

- Each clause of a feature or bug ticket's "Done when" (a field of its form; task and flow
  forms have none) is proved by a test, written first and seen failing,
  unless no test can prove it: the pull request then says why and how it was checked.
- `just harness` runs every test, as CI does.

## Frontend

- A component or a hook is tested through the texts the owner sees in French.

## Backend

- The test that writes the bindings keeps the name `export_bindings`: `just generate-types`
  runs it by that name.
