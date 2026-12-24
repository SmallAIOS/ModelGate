# repo-security Specification

## Purpose

Security baseline for the ModelGate repository: dependency-advisory gates (RustSec via CI for the Rust workspace, Dependabot for npm), GitHub secret-scanning posture, and ignore hygiene that keeps local logs and worktrees out of the public repo. Established by `security-hygiene-v1`.

## Requirements

### Requirement: RustSec advisory gate in CI

CI SHALL run `cargo audit` against the committed `Cargo.lock` on every pull request and on every push to `main` or `develop`, and the CI Gate SHALL depend on the audit job so that an unaddressed RustSec advisory blocks merging.

#### Scenario: Pull request triggers the audit

- **WHEN** a pull request targeting `develop` or `main` is opened or updated
- **THEN** the ModelGate CI workflow MUST run a Security Audit job that executes `cargo audit`

#### Scenario: Advisory blocks the gate

- **WHEN** `cargo audit` exits non-zero because a dependency matches a RustSec advisory
- **THEN** the Security Audit job MUST fail
- **AND** the CI Gate job MUST fail, blocking the pull request

#### Scenario: Advisory suppression is traceable

- **WHEN** an advisory has no upstream fix and must be temporarily ignored
- **THEN** the workflow MUST carry an explicit `--ignore RUSTSEC-<id>` flag with a comment linking a tracking reference, rather than disabling the job

### Requirement: npm advisory posture

The repository SHALL keep Dependabot alerts and Dependabot security updates enabled for the npm ecosystem. CI SHALL run an npm advisory check against the committed `ui/modelgate-web/package-lock.json` on every pull request and on every push to `main` or `develop`, and the CI Gate SHALL depend on it so that an unaddressed high or critical advisory blocks merging.

#### Scenario: No open critical or high alerts after this change

- **WHEN** a dependency change lands on `develop`
- **THEN** `ui/modelgate-web/package-lock.json` MUST NOT resolve any package to a version with a known high or critical advisory
- **AND** the corresponding Dependabot alerts MUST close on the next scan

#### Scenario: High or critical npm advisory blocks the gate

- **WHEN** a pull request's locked npm dependencies match an advisory of high or critical severity
- **THEN** the job running the npm advisory check MUST fail
- **AND** the pull request MUST NOT pass the CI Gate

#### Scenario: Lower-severity npm advisory does not block

- **WHEN** the only matching npm advisories are of low or moderate severity
- **THEN** the npm advisory check MUST pass
- **AND** the advisories MUST appear in the job log

#### Scenario: Future npm advisory arrives as a fix PR

- **WHEN** a new advisory is published against a locked npm dependency
- **THEN** Dependabot MUST be able to open an automated security-update pull request (the feature is enabled at the repo level)

#### Scenario: Dependabot alerts are verifiable

- **WHEN** an operator runs `gh api repos/SmallAIOS/ModelGate/dependabot/alerts`
- **THEN** the API MUST return a list of alerts rather than reporting that alerts are disabled

### Requirement: Secret scanning enabled

The GitHub repository SHALL have secret scanning and secret-scanning push protection enabled.

#### Scenario: Settings are verifiable

- **WHEN** an operator runs `gh api repos/SmallAIOS/ModelGate --jq .security_and_analysis`
- **THEN** `secret_scanning.status` and `secret_scanning_push_protection.status` MUST both read `enabled`

### Requirement: Local artifact ignore hygiene

The repository SHALL gitignore local log files (`*.log`) and Claude-managed worktrees (`.claude/worktrees/`), and no `.log` file SHALL be tracked in git.

#### Scenario: Stray MCP log stays untracked

- **WHEN** a tool writes `proxmox_mcp.log` (or any `*.log`) into the repository root
- **THEN** `git check-ignore` MUST match it
- **AND** `git status` MUST NOT list it as untracked

#### Scenario: Claude worktrees stay untracked

- **WHEN** Claude Code creates a worktree under `.claude/worktrees/`
- **THEN** `git check-ignore` MUST match the path
