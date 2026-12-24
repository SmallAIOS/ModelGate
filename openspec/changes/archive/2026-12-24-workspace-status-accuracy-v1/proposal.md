# Proposal: workspace-status-accuracy-v1

## Why

`smctl workspace status` gives wrong answers. It always reports 0 commits ahead and 0 behind, because the values are hard-coded, and it calls a repo dirty when the only extra files are ones git ignores, such as build output.

A more serious bug turned up while testing: when `smctl` runs inside a git hook, its git commands act on the repo that triggered the hook. In a test with throwaway repos, `smctl flow feature finish` switched branches in the wrong repo, merged nothing, and reported success.

## What Changes

- `ahead` and `behind` count real commits between the current branch and its upstream, as of the last fetch.
- Ignored files no longer make a repo dirty or count in `modified_files`.
- The JSON gains an `upstream` field, which is `null` when the branch has none, so that "0 ahead" and "nothing to compare with" can be told apart.
- Terminal output shows `ahead N` and `behind N` when they are not zero.
- Every git command `smctl` runs acts on the repo it was meant for, whatever git variables the environment holds.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `smctl-cli`: adds requirements for what workspace status reports, and for which repo git commands act on.

## Impact

- `smctl-workspace` (status, worktrees), `smctl-flow`, `smctl-mcp` and `smctl` (sync).
- The MCP tool `smctl_workspace_status` and resource `smctl://workspace/status` use the same code, so they change too.
- Scripts that read `clean`, `ahead` or `behind` will see different, correct values. The `upstream` field is additive.
