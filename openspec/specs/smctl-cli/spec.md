# smctl-cli Specification

## Purpose

`smctl` is the unified CLI for managing the SmallAIOS multi-repo workspace. It binds workspace configuration, git flow branching, OpenSpec workflow, and dependency-ordered builds into a single tool. This capability defines the top-level command surface and the global flags every subcommand inherits.

## Requirements

### Requirement: Workspace flag resolution

The `smctl` binary SHALL accept a global `--workspace <path>` flag (env: `SMCTL_WORKSPACE`) that points at a directory containing `.smctl/workspace.toml`.

#### Scenario: Explicit workspace flag

- **WHEN** the operator runs `smctl --workspace /path/to/ws workspace status`
- **THEN** the command MUST resolve `/path/to/ws/.smctl/workspace.toml` as the manifest
- **AND** MUST NOT walk parent directories looking for an alternative manifest

#### Scenario: Workspace flag absent

- **WHEN** the operator runs `smctl workspace status` without `--workspace`
- **THEN** the command MUST walk upward from the current directory looking for `.smctl/workspace.toml`
- **AND** MUST fail with a remediation clause if no manifest is found

### Requirement: Output format selection

The `smctl` binary SHALL accept a global `--json` flag that switches every subcommand's stdout to a machine-readable JSON document.

#### Scenario: JSON output for status

- **WHEN** the operator runs `smctl workspace status --json`
- **THEN** stdout MUST contain a single JSON document parseable by `serde_json`
- **AND** stderr MUST contain only RFC 5424 log lines

#### Scenario: TTY-aware JSON fallback

- **WHEN** the operator runs a subcommand whose stdout is not a TTY
- **AND** that subcommand declares JSON-on-non-TTY behaviour (per safety-quality-v1 Decision 9)
- **THEN** the subcommand SHALL emit JSON regardless of the `--json` flag

### Requirement: Dry-run preview

The `smctl` binary SHALL accept a global `--dry-run` flag. When set, mutating subcommands MUST describe what they would do and exit with code 10 (`exit_code::DRY_RUN`) without performing any side effects.

#### Scenario: Build dry-run

- **WHEN** the operator runs `smctl --dry-run build SmallAIOS`
- **THEN** stdout MUST print "would build in order: SmallAIOS"
- **AND** the process MUST exit with code 10

### Requirement: Subcommand surface

The `smctl` binary SHALL expose subcommands `workspace`, `worktree`, `flow`, `spec`, `build`, `quality`, `gate`, `verify`, `serve`, `config`, and `completions`, plus convenience aliases `feat`, `done`, `ss`, `sb`. Within `spec`, every single-spec verb (`validate`, `apply`, `archive`, `status`, `ff`) MUST accept either a bare spec name or a `repo:name` qualified form, and SHOULD accept a `--repo <name>` flag for explicit repo selection. `spec list` MUST aggregate across every registered repo.

#### Scenario: Help enumerates the subcommand set

- **WHEN** the operator runs `smctl --help`
- **THEN** stdout MUST list every subcommand declared above
- **AND** the listing MUST match the `Subcommand` derive declaration in `smctl/src/main.rs`

#### Scenario: Verify is reachable from the top level

- **WHEN** the operator runs `smctl verify --help`
- **THEN** the binary MUST resolve `verify` as a top-level subcommand
- **AND** MUST list its own subcommands (`policy`, `model`, `proof`, `protocol`, `discover`)

#### Scenario: spec list aggregates across repos

- **WHEN** the operator runs `smctl spec list` against a workspace registering two repos with active specs in each
- **THEN** stdout MUST list every active spec from every repo
- **AND** the output MUST identify the owning repo for each row

#### Scenario: spec validate resolves bare names unambiguously

- **WHEN** exactly one registered repo declares spec `foo-v1`
- **AND** the operator runs `smctl spec validate foo-v1`
- **THEN** the validator MUST run against that repo's spec without requiring `repo:foo-v1`

#### Scenario: spec validate refuses ambiguous bare names

- **WHEN** two registered repos each declare spec `foo-v1`
- **AND** the operator runs `smctl spec validate foo-v1`
- **THEN** the command MUST fail with a remediation clause that lists every match in the qualified `repo:name` form

### Requirement: Three-part error remediation

Every error message produced by an `smctl` subcommand SHALL contain three parts: what happened, what it means, what to do next (an executable command). When `spec list` and friends touch the openspec tree, the `next` part MUST reference `smctl spec list` so the operator can enumerate before retrying.

#### Scenario: Workspace not initialised

- **WHEN** the operator runs `smctl workspace status` outside a workspace
- **THEN** the error message MUST identify the missing `.smctl/workspace.toml`
- **AND** MUST suggest `smctl workspace init` as the next action

#### Scenario: Spec name not found anywhere

- **WHEN** the operator runs `smctl spec validate nonexistent` and no registered repo declares that spec
- **THEN** the error MUST cite the missing name
- **AND** MUST suggest `smctl spec list` as the next action

### Requirement: Workspace status reflects each repo

`smctl workspace status` SHALL report, for every repo, the current branch, whether the working tree is clean, and how many commits the branch is ahead of and behind the local copy of its upstream. Files that git ignores MUST NOT make a repo dirty or count as modified. The command MUST NOT contact the remote.

#### Scenario: Branch has diverged from its upstream

- **WHEN** the current branch has 2 commits its upstream lacks, and lacks 1 commit its upstream has
- **THEN** the JSON output MUST report `ahead` as 2 and `behind` as 1
- **AND** the terminal output MUST contain `ahead 2` and `behind 1`

#### Scenario: Branch has no upstream

- **WHEN** the current branch has no upstream that git can resolve, or HEAD is detached
- **THEN** the JSON output MUST report `upstream` as `null`, and `ahead` and `behind` as 0

#### Scenario: Only ignored files are present

- **WHEN** a repo contains no changes other than files matched by `.gitignore`
- **THEN** the repo MUST be reported as `clean` with `modified_files` equal to 0

### Requirement: Git commands act on the intended repo

Every git command that `smctl` runs SHALL act on the workspace repo it was started for. Environment variables that point git at another repo, such as `GIT_DIR` and `GIT_WORK_TREE`, MUST NOT change that.

#### Scenario: smctl runs inside a git hook

- **WHEN** `GIT_DIR` points at a repo outside the workspace and the operator runs `smctl flow feature finish demo`
- **THEN** `feature/demo` MUST be merged in the workspace repo
- **AND** the other repo MUST NOT change

#### Scenario: Registered repo directory is not a git repo

- **WHEN** a registered repo's directory exists inside another git repo but is not itself a git repo, and the operator runs `smctl workspace sync`
- **THEN** the registered repo MUST be reported as failed
- **AND** the enclosing repo MUST NOT be pulled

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
