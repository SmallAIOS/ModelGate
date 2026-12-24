# Tasks: guidance-refresh-v1

## 1. Guidance files

- [x] 1.1 Add the global OpenSpec setup to `CLAUDE.md` and `README.md`; verify the documented command installs the skills in a clean temporary home folder
- [x] 1.2 Correct the current-state, related-repositories and formal-verification sections of `CLAUDE.md`; verify each claim against `README.md`, `Cargo.toml` and `smctl verify --help`
- [x] 1.3 Repoint stale `openspec/changes/` references in `CLAUDE.md`, `README.md`, `ui/README.md`, both `smallaios-design` skill copies, and source comments; verify a script that checks each referenced path finds none missing
- [x] 1.4 Regenerate `AGENTS.md`; verify it differs from `CLAUDE.md` only in the title, preamble and design-skill pointer

## 2. Specs

- [x] 2.1 Write the `smctl-spec` purpose; verify its placeholder warning is gone
- [x] 2.2 Shorten the overlong requirement in `smctl-spec` and the three in `smctl-verify`; verify every normative statement is still present and `openspec validate --all --strict` exits 0
- [x] 2.3 Add a CI job that runs that validation with a pinned OpenSpec version, and include it in the CI Gate; verify the job passes on the pull request

## 3. Integration

- [x] 3.1 Verify `cargo test --workspace` and the UI typecheck still pass after the comment edits

## Workflow follow-up

- Archive the change after the pull request merges.
