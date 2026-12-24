# smctl-quality Specification

## Purpose

`smctl-quality` provides the engineering-quality verb surface under `smctl quality <verb>`. Each verb wraps a Cargo-ecosystem tool, runs it across the active workspace, and returns a structured report. The crate is a log producer only — it never installs its own subscriber.

## Requirements

### Requirement: Five engineering-quality verbs

`smctl quality` SHALL expose five verbs: `audit` (advisory database), `deps` (unused dependencies), `unsafe` (unsafe-code geiger count), `dsm` (module dependency structure matrix), and `complexity` (per-function cyclomatic and cognitive complexity).

#### Scenario: Help lists every verb

- **WHEN** the operator runs `smctl quality --help`
- **THEN** stdout MUST list `audit`, `deps`, `unsafe`, `dsm`, and `complexity`

### Requirement: Tool-missing remediation

Each verb SHALL detect the absence of its underlying cargo plugin and emit a structured `tool_missing` error containing both the missing tool name and the install command.

#### Scenario: cargo-audit not installed

- **WHEN** the operator runs `smctl quality audit --json` on a host without `cargo-audit`
- **THEN** stdout MUST contain a JSON object whose `error` field is `"tool_missing"`
- **AND** the `remediation` field MUST contain `"cargo install cargo-audit"`
- **AND** the process MUST exit with the general-error code

### Requirement: TTY-aware JSON fallback

Each verb SHALL emit JSON when its stdout is not a TTY, regardless of the `--json` flag. Human-formatted output is reserved for interactive sessions.

#### Scenario: Piped audit produces JSON

- **WHEN** the operator runs `smctl quality audit | tee report.txt`
- **THEN** the captured output MUST be valid JSON

### Requirement: Configurable failure threshold

Each verb that produces a count or severity SHALL accept a `--fail-on-*` flag that controls when a non-zero exit code is returned. Setting the flag to `0` disables the gate (report-only mode).

#### Scenario: Audit gates on warning severity by default

- **WHEN** the operator runs `smctl quality audit` without `--fail-on`
- **AND** the report contains an advisory at `Warning` severity or higher
- **THEN** the process MUST exit with the general-error code

#### Scenario: Disabling the unsafe-code gate

- **WHEN** the operator runs `smctl quality unsafe --fail-on-count 0`
- **THEN** the process MUST exit with the success code regardless of the unsafe-site count

### Requirement: Module cycle detection

`smctl quality dsm` SHALL report a cycle whenever two or more modules in the same target depend on each other, directly or through other modules. A dependency is a `use` declaration, or a type named in a definition or signature. Dependencies between a module and its own ancestor or descendant modules MUST NOT count, because re-exporting from a child and using items from a parent are ordinary Rust. Each cycle MUST be reported once, naming the crate, the target and the modules involved.

#### Scenario: Two sibling modules use each other

- **WHEN** module `a` uses an item from module `b` and `b` uses an item from `a`
- **THEN** the report's `cycle_count` MUST be 1
- **AND** the cycle MUST name both modules
- **AND** the process MUST exit with the general-error code

#### Scenario: Types name each other without `use`

- **WHEN** a type in module `a` holds `Option<Box<crate::b::B>>`, a type in `b` holds `Option<Box<crate::a::A>>`, and neither module has a `use` declaration
- **THEN** the report's `cycle_count` MUST be 1

#### Scenario: Longer cycle

- **WHEN** module `a` uses `b`, `b` uses `c`, and `c` uses `a`
- **THEN** the report MUST contain one cycle whose path names all three modules

#### Scenario: Parent re-exports a child

- **WHEN** a parent module re-exports an item from its child and the child uses an item from the parent
- **THEN** the report's `cycle_count` MUST be 0

#### Scenario: Report-only mode

- **WHEN** the operator runs `smctl quality dsm --enforce-no-cycles false` on a crate with a cycle
- **THEN** the report MUST still list the cycle
- **AND** the process MUST exit with the success code

### Requirement: Detection limits are documented

The user documentation for `smctl quality dsm` SHALL state which dependencies it cannot see, so that a clean result is not read as proof that no cycle exists.

#### Scenario: Operator looks up what a clean result means

- **WHEN** an operator reads the module cycle section of `README.md`
- **THEN** it MUST state that dependencies appearing only inside a function body, or only through a constant, are not detected

### Requirement: Module analysis covers every target

`smctl quality dsm` SHALL analyze every library and binary target of every workspace package.

#### Scenario: Package with a library and a binary

- **WHEN** a workspace package has both a library target and a binary target
- **THEN** the run MUST complete
- **AND** a cycle in either target MUST be reported with the name of that target

### Requirement: Unreadable module analysis is an error

`smctl quality dsm` MUST NOT report success for a target it could not analyze. If the underlying tool fails, its output does not include the target's root module, or it prints a dependency in an unknown format, the command SHALL emit a structured `dsm_failed` error and exit with the general-error code.

#### Scenario: Tool output is not recognized

- **WHEN** the underlying tool exits successfully but its output does not include the target's root module
- **THEN** stdout MUST contain a JSON object whose `error` field is `"dsm_failed"`
- **AND** the message MUST name the package and give a command to run next

#### Scenario: Standard library source is not installed

- **WHEN** the operator runs `smctl quality dsm --json` and the Rust standard library source is not installed
- **THEN** stdout MUST contain a JSON object whose `error` field is `"dsm_failed"`
- **AND** the message MUST contain `rustup component add rust-src`
