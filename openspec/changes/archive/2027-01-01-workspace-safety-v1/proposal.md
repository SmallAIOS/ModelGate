# Proposal: workspace-safety-v1

## Why

Two `smctl` commands hide failures, and one of them loses work.

`smctl worktree remove` asks git to remove each worktree. When git refuses because a worktree has uncommitted changes, the command logs a warning, deletes the folder anyway, and reports success. `smctl done` does the same and then finishes the feature. Files that sit beside the repos in the worktree set are deleted without a word.

`smctl workspace status --json` leaves out a repo whose status cannot be read, and exits 0. A script cannot tell that anything is missing.

## What Changes

- Without `--force`, `worktree remove` checks the whole set first. If any worktree has uncommitted changes, or the set holds files that belong to no repo, it removes nothing, names what is in the way, and fails.
- A worktree that git refuses to remove for another reason, such as a lock, keeps its folder, and the command fails.
- `smctl done` stops before finishing the feature when the worktree set cannot be removed.
- **Breaking:** `workspace status` exits with the workspace error code when any repo's status cannot be read. The JSON lists that repo with its `name` and an `error`, as the MCP tool and resource already do.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `smctl-cli`: adds requirements for removing worktree sets and for reporting repos whose status cannot be read.

## Impact

- `smctl-workspace` (worktree removal, a shared status function), `smctl` (`worktree remove`, `done`, `workspace status`) and `smctl-mcp` (the same operations).
- A workspace that registers a repo it has not cloned now gets a non-zero exit from `workspace status`.
