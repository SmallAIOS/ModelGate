# Design: dependency-currency-v1

## Context

See proposal.md for motivation. Measured on `develop` at `e4dae09` on 2026-12-23:

| Check | Result |
|---|---|
| `cargo fmt --check` | passes |
| `cargo clippy -D warnings` (Rust 1.97.0) | 1 error, `smctl-verify/src/lean_out.rs:113`; crates that depend on it were not reached |
| `cargo test --workspace` | 345 passed, 1 failed, 1 ignored |
| `cargo audit` | 24 vulnerabilities, 9 warnings |
| UI typecheck, tests, build | pass (9 tests) |
| `npm audit` | 18 advisories: 4 critical, 7 high, 7 moderate |

The failing test is a separate defect, covered by `quality-dsm-cycles-v1`. It only fails where `cargo-modules` is installed, so it does not block CI.

Both risky upgrades were tried and then reverted:

- **npm:** with `vitest` 5.1.2, `happy-dom` 21.0.4 and `npm audit fix`, `npm audit` reported 0 vulnerabilities, and typecheck, coverage and build ran without errors. No config changes were needed.
- **Rust:** with `rmcp` 3.17.0 and `cargo update`, `cargo audit` reported 0 vulnerabilities and 4 warnings (`git2` ×3, `chrono`). `smctl-mcp` did not compile; the errors are listed below.

## Goals / Non-Goals

**Goals:**

- A green CI Gate on `develop`.
- Zero `cargo audit` vulnerabilities and zero `npm audit` advisories when this lands.

**Non-Goals:**

- Adopting new MCP features (tasks, subscriptions, cache hints beyond the defaults).
- Upgrading `vite` past 6.x, or React. No advisory requires either.
- Fixing `smctl quality dsm`.

## Decisions

**Go straight to `rmcp` 3.17.** The fix exists only from 3.9.0, so a 2.x stop would still fail the audit. The trial compile showed a contained set of errors in two files:

- `Content`, `Annotated`, `RawResource` and `RawResourceTemplate` are gone from `rmcp::model`, and `Resource` and `ResourceTemplate` lose their `raw` field.
- `call_tool` and `read_resource` return `CallToolResponse` and `ReadResourceResponse`.
- `ListToolsResult` gains required fields; use its constructor instead of a struct literal, as `list_resources` already does.
- `ServerInfo` is deprecated in favor of `ServerConfig`.

More errors may appear once these are fixed. Alternative considered: `--ignore RUSTSEC-2026-0462`. Rejected, because the escape hatch is for advisories with no upstream fix.

**Keep legacy session mode at its default.** `rmcp` 3.x serves the 2026-07-28 protocol statelessly and keeps sessions for older clients. That is what the new compatibility requirement needs. The existing `error_path`, `stdio_handshake` and `sse_handshake` tests cover it and must pass without weakening their assertions.

**Turn off `rmcp` default features.** Its `chrono` feature is on by default and only backs builder methods `smctl-mcp` does not call. List the needed features explicitly. If another dependency still pulls in `chrono`, leave the warning in place: it does not fail `cargo audit`.

**Lint with CI's Rust without changing the machine default.** CI uses the latest stable (1.100.1 on 2026-12-23) and this Mac has 1.97.0. Install 1.100.1 alongside and run `cargo +1.100.1 clippy`, so other sessions building on this machine are unaffected.

**Gate npm at high, not moderate.** `npm audit --audit-level=high` runs in the existing frontend job, which already installs dependencies and feeds the CI Gate. Moderate advisories in development tooling are frequent and rarely reachable, so blocking on them would stall unrelated work.

**Make the CI Gate report failure.** Found in review: the gate was skipped when a job failed, and GitHub treats a skipped required check as passing. It now always runs and fails unless every job succeeded.

## Risks / Trade-offs

- [`rmcp` 3.x changes behavior the tests do not cover] → Capture the tool and resource lists before the upgrade and compare them after, over both transports.
- [`git2` 0.22 changes signatures in flow and worktree code] → Do it as its own commit, so it can be reverted alone. Its warnings do not fail CI.
- [The npm gate blocks a pull request on a day an advisory appears] → Accepted; that is the behavior RustSec already has.
- [Coverage numbers shift under `vitest` 5] → No threshold is enforced today; record the new baseline in the pull request.
- [Builds slow down other work on an 8 GB machine] → Cap Rust builds at 3 jobs and run one at a time.

## Migration Plan

One pull request into `develop`, with separate commits for lockfile, `rmcp`, `git2`, npm and CI. Roll back by reverting the commit at fault. Dependabot alerts are a repository setting and can be changed back independently.
