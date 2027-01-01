# Design: workspace-safety-v1

## Context

`remove_worktree` in `smctl-workspace/src/lib.rs` runs `git worktree remove` per repo, then calls `remove_dir_all` on the whole set whatever git said. `smctl done` discards its result. In the CLI, `workspace status` prints a failed repo to stderr and drops it from the list, while both MCP surfaces keep it as `{ name, error }`.

## Goals / Non-Goals

**Goals:**

- No `smctl` command deletes uncommitted work without `--force`.
- CLI and MCP report the same repos.

**Non-Goals:**

- Protecting files that git ignores. `git worktree remove` deletes them too.
- Changing how `flow` commands and `done` report a merge that fails.

## Decisions

**Check everything before removing anything.** Git refuses one worktree at a time, so a set could end up half removed. Checking first keeps the set whole and lets one message name every problem.

**Ask git about untracked files explicitly.** `git worktree remove` follows `status.showUntrackedFiles`. With that set to `no`, git itself would delete untracked files. The check passes `--untracked-files=normal`.

**Never delete a folder git refused to remove, even with `--force`.** `--force` covers uncommitted changes and stray files. Git still refuses a locked worktree, and someone locked it on purpose. Locks are checked up front, so the rest of the set stays too.

**Remove nested worktrees first.** With repos registered at `.` and `two`, removing the outer worktree deletes the inner one's folder. Going from the deepest path up, and stopping at a parent whose child was kept, prevents that.

**Count a folder as a worktree only if it has a `.git` file.** A registered path can exist in the set without being a worktree, such as the set folder itself for a repo at `.`.

**Validate the set name in one place.** The name is joined to a path that is later deleted, and it can come from an MCP client. `remove` also resolves the folder and refuses one that holds the workspace or a main checkout, which covers an unusual `base_dir`. It refuses a set that is a link, and one that holds worktrees of another set.

**Point to `git worktree repair` when a worktree's link is broken.** Git cannot remove such a worktree even with `--force`, so suggesting `--force` would not help.

**Ignore `.DS_Store` beside the repos.** Finder creates it. Counting it would push macOS users towards `--force`, which also switches off the check that matters.

**One function builds the status list.** The CLI and both MCP surfaces call it, so they cannot disagree about a failed repo.

## Risks / Trade-offs

- [Scripts rely on exit 0 from `workspace status`] → Marked breaking in the changelog. A missing repo with exit 0 is the bug being fixed.
- [Work appears between the check and the removal] → Git checks again itself, and its refusal is respected.
