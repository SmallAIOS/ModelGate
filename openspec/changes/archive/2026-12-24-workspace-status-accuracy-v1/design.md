# Design: workspace-status-accuracy-v1

## Context

`repo_status` in `smctl-workspace/src/lib.rs` calls libgit2's `statuses(None)`, whose defaults include ignored files, and sets `ahead` and `behind` to 0. The CLI and both MCP surfaces share it.

`smctl` starts git with `Command::new("git").current_dir(repo)` in 14 places. Git prefers `GIT_DIR` over the current directory, and sets it for every hook, so those commands leave the intended repo. Reads through libgit2 open the repo by path and are not affected, which is why the failure went unnoticed.

## Goals / Non-Goals

**Goals:**

- Status matches what `git status` says about the same repo.
- No `smctl` git command can act on a repo other than the one named in the workspace.

**Non-Goals:**

- Fetching from the remote. Status stays a fast, offline read.
- Changing the environment of build commands or external checkers.
- Reporting `success` more strictly in `flow` commands.

## Decisions

**One helper starts every git command.** `smctl_workspace::git_command(repo_path)` sets the directory and removes the variables that tie git to a repo. Alternative considered: clearing them once in `main`. Rejected, because changing the process environment is unsafe in Rust 2024 and would not protect other callers of the libraries.

**Keep configuration variables.** `GIT_CONFIG_PARAMETERS` and `GIT_CONFIG_COUNT` carry `git -c` settings such as credentials helpers. They do not pick a repo, so they stay.

**Count untracked files one by one, as today.** Only ignored files stop counting, so `modified_files` keeps its meaning otherwise.

**No new status term.** Terminal output uses the existing `ahead N` and `behind N`. A missing upstream shows only in JSON.

**An upstream that cannot be resolved is no upstream.** Found in review: `git push -u <url>` and `gh pr checkout` of a fork store a URL as the branch's remote, which libgit2 rejects. Git shows no tracking information then, so status reports `upstream` as `null` instead of failing for that repo.

**Do not search parent directories.** Found in review: with the directory as the only selector, git falls back to a repo that contains it. `git_command` sets `GIT_CEILING_DIRECTORIES` to the parent directory, so a path that is not a repo fails. libgit2 already opens repos by exact path.

## Risks / Trade-offs

- [Counts are stale without a fetch] → Documented in the command help and `README.md`.
- [A new call site bypasses the helper] → A test fails if `Command::new("git")` appears in crate sources outside the helper.
