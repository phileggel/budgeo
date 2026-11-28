# Commit rules

- **Format**: `<type>: <title>`, the title in English, at most 100 characters, without a final
  full stop.
- **Types**: `feat` (something the owner sees, new), `fix` (something the owner sees,
  corrected), `refactor`, `chore`, `docs`, `test`, `ci`.
- **Changelog**: a `feat` or `fix` title is the changelog line: it says what the owner
  notices, not how it was done.
- **One task, one commit**: a pull request lands as one commit. A fix after a push is a
  `fixup!` commit; daneel's `merge.py` folds the `fixup!` commits before it merges.
- Limits on attribution lines: `CLAUDE.md` § Limits.
