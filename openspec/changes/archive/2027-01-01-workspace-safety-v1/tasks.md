# Tasks: workspace-safety-v1

## 1. Worktree removal

- [x] 1.1 Add tests for uncommitted changes, stray files, a locked worktree, `--force`, and `smctl done`; verify they fail on the current code
- [x] 1.2 Check the set before removing, and keep any folder git refuses to remove; verify the tests pass
- [x] 1.3 Add tests for nested, partial, submodule, symlinked and relative-path sets, found in review; verify they pass
- [x] 1.4 Reject set names that lead outside the worktree folder; verify `remove .. --force` changes nothing
- [x] 1.5 Refuse names above or below a set, folders inside a checkout, and links to another set; verify nothing is removed
- [x] 1.6 Stop `smctl done` when removal fails; verify the feature branch is not merged

## 2. Workspace status

- [x] 2.1 Add a test with one unreadable repo; verify it fails on the current code
- [x] 2.2 Share one status function between the CLI and MCP, and exit non-zero when a repo fails; verify the test passes

## 3. Integration

- [x] 3.1 Update `README.md`, command help and `CHANGELOG.md`
- [x] 3.2 Verify `cargo test --workspace` passes and `openspec validate --all --strict` exits 0
