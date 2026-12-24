# Spec Delta

## ADDED Requirements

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
