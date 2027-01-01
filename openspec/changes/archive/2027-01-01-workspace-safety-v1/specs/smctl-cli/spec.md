# smctl-cli Delta: workspace-safety-v1

## ADDED Requirements

### Requirement: Worktree removal keeps unsaved work

Without `--force`, `smctl worktree remove` MUST NOT delete uncommitted changes, untracked files, or files in the worktree set that belong to no repo. It SHALL check the whole set first and, if anything is in the way, remove nothing, name each problem, and exit with an error. A worktree with initialized submodules counts as in the way, because git does not remove one without `--force`.

#### Scenario: One worktree has uncommitted changes

- **WHEN** a set covers two repos, one of them has an untracked file, and the operator runs `smctl worktree remove demo`
- **THEN** both worktrees and the file MUST still exist
- **AND** the error MUST name the repo with the changes and give a command to run next

#### Scenario: Operator forces removal

- **WHEN** the operator runs `smctl worktree remove demo --force` on the same set
- **THEN** the whole set MUST be removed

#### Scenario: Finishing a feature with unsaved work

- **WHEN** the worktree set for `demo` has uncommitted changes and the operator runs `smctl done demo`
- **THEN** the process MUST exit with an error
- **AND** the feature branch MUST NOT be merged

### Requirement: Worktree removal follows git

A worktree that git refuses to remove MUST keep its folder, with or without `--force`. Empty folders, and registered repos that have no worktree in the set, MUST NOT block removal.

#### Scenario: Git refuses a locked worktree

- **WHEN** one worktree in the set is locked and the operator runs `smctl worktree remove demo --force`
- **THEN** every worktree in the set MUST still exist, including one that contains the locked worktree
- **AND** the process MUST exit with an error that names the locked worktree's repo

#### Scenario: Set does not cover every repo

- **WHEN** repos are registered at `.` and `two`, the set has a worktree only for `two`, it is clean, and the operator runs `smctl worktree remove demo`
- **THEN** the whole set MUST be removed

### Requirement: Worktree commands stay inside the worktree folder

Every command that takes a worktree set name SHALL reject a name that is empty, absolute, or contains `.` or `..` as a path component that leads elsewhere. `smctl worktree remove` MUST NOT delete a folder that holds, or is part of, the workspace's own files or a main checkout, and MUST NOT delete a worktree that belongs to another set, with or without `--force`.

#### Scenario: Name points at the workspace

- **WHEN** the operator runs `smctl worktree remove .. --force`
- **THEN** the process MUST exit with an error
- **AND** the workspace and every main checkout MUST still exist

#### Scenario: Name is above or below a set

- **WHEN** a set `team/x` exists and the operator runs `smctl worktree remove team --force`
- **THEN** the process MUST exit with an error
- **AND** the worktrees in `team/x` MUST still exist

#### Scenario: Name is empty

- **WHEN** the operator runs `smctl worktree remove "" --force`
- **THEN** the process MUST exit with an error
- **AND** every worktree set MUST still exist

### Requirement: Unreadable repos are reported

`smctl workspace status` SHALL list every registered repo. When a repo's status cannot be read, the JSON output MUST contain an entry with its `name` and an `error`, and the process MUST exit with the workspace error code.

#### Scenario: One registered repo is not cloned

- **WHEN** two repos are registered, one of them is not cloned, and the operator runs `smctl workspace status --json`
- **THEN** stdout MUST be one JSON array with two entries
- **AND** the entry for the missing repo MUST have an `error` field
- **AND** the process MUST exit with code 4
