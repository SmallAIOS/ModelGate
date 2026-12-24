# Tasks: dependency-currency-v1

## 1. Rust lint and lockfile

- [x] 1.1 Fix the `question_mark` lint at `smctl-verify/src/lean_out.rs:113`; verify `cargo test -p smctl-verify` passes
- [x] 1.2 Install Rust 1.100.1 alongside the current toolchain and fix every remaining lint; verify `cargo +1.100.1 clippy --workspace -- -D warnings` exits 0
- [x] 1.3 Run `cargo update`; verify `cargo audit` lists `rmcp` as the only vulnerability and `cargo test --workspace` shows no new failures

## 2. MCP library upgrade

- [x] 2.1 Add a test that asserts the exact tool names and resource URIs; verify it passes on `rmcp` 1.x before upgrading
- [x] 2.2 Upgrade `rmcp` to 3.17 with default features off and port `server.rs` and `resources.rs`; verify `cargo check -p smctl-mcp --all-targets` has no errors or deprecation warnings
- [x] 2.3 Port the `smctl-mcp` tests without weakening assertions; verify `cargo test -p smctl-mcp` passes, including the test from 2.1
- [x] 2.4 Update comments that describe `rmcp` 1.5 behavior; verify `grep -rn "rmcp 1" smctl-mcp` returns nothing
- [x] 2.5 Verify `cargo audit` reports 0 vulnerabilities, and record whether `cargo tree -i chrono` still finds `chrono` — 0 vulnerabilities; no built crate depends on `chrono`, but its lockfile entry remains, so the warning does too

## 3. git2 upgrade

- [x] 3.1 Upgrade `git2` to 0.22 and port `smctl-flow` and `smctl-workspace`; verify both crates' tests pass and `cargo audit` shows no `git2` warnings

## 4. Web UI tooling

- [x] 4.1 Upgrade `vitest` and `@vitest/coverage-v8` to `^5.1.2` and `happy-dom` to `^21.0.4`, then run `npm audit fix`; verify `npm audit` reports 0 vulnerabilities
- [x] 4.2 Verify `npm run typecheck`, `npm run coverage` and `npm run build` exit 0 on Node 22, the version CI uses

## 5. Gates and settings

- [x] 5.1 Add `npm audit --audit-level=high` to the frontend job in `ci.yml`; verify the command exits 0 on the new lockfile and non-zero on the old one
- [x] 5.2 Re-enable Dependabot alerts, with the owner's approval; verify `gh api repos/SmallAIOS/ModelGate/dependabot/alerts` returns a list
- [x] 5.3 Add the upgrades and the new gate to `CHANGELOG.md` under Unreleased; verify `openspec validate dependency-currency-v1 --strict` passes
- [x] 5.4 Make the CI Gate fail, rather than skip, when a job it needs does not succeed; verify its script exits non-zero for `failure`, `skipped` and `cancelled` results
- [ ] 5.5 Move the `error_path` test to the `smctl` crate, since Rust 1.100 no longer lets `smctl-mcp` find that crate's binary; verify it passes in CI

## 6. Integration

- [ ] 6.1 Open the pull request into `develop`; verify every CI job and the CI Gate pass
- [ ] 6.2 After merge, verify dependabot PRs #39–#44 are closed, closing any that remain with a comment naming this change

## Workflow follow-up

- Archive the change after the pull request merges.
