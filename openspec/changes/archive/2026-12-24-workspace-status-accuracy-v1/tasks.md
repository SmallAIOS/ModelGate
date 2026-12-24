# Tasks: workspace-status-accuracy-v1

## 1. Status

- [x] 1.1 Add tests for ahead, behind, no upstream, detached HEAD, and ignored files; verify they fail on the current code
- [x] 1.2 Compute `ahead`, `behind` and `upstream` from the branch's upstream, and leave ignored files out; verify the tests pass
- [x] 1.3 Show `ahead N` and `behind N` in terminal output; verify with a CLI test

## 2. Git commands

- [x] 2.1 Add a test that runs `smctl flow feature finish` with `GIT_DIR` pointing at another repo; verify it fails on the current code
- [x] 2.2 Add `git_command` and use it for every git call; verify the test passes and no other `Command::new("git")` remains in crate sources

## 3. Integration

- [x] 3.1 Update `README.md`, command help and `CHANGELOG.md`
- [x] 3.2 Verify `cargo test --workspace` passes and `openspec validate --all --strict` exits 0
