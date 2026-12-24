# smctl-cli Delta: workspace-status-accuracy-v1

## ADDED Requirements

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
