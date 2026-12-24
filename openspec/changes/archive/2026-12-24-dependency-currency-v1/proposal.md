# Proposal: dependency-currency-v1

## Why

The last merge into `develop` was on 2026-07-03, and all six pull requests opened since fail CI. As of 2026-12-23 `develop` itself would fail too: the Security Audit job finds 24 RustSec vulnerabilities, Clippy fails on a lint added in a newer stable Rust. `npm audit`, which CI does not run, also reports 18 advisories (4 critical, 7 high) in `ui/modelgate-web`. Nothing else can merge until this lands, so it goes first.

## What Changes

- Update `Cargo.lock` to current compatible versions. This alone clears 23 of the 24 RustSec vulnerabilities.
- Upgrade `rmcp` 1.5 → 3.17 in `smctl-mcp`, which clears the last one (RUSTSEC-2026-0462, fixed in 3.9.0). Tool names, resource URIs and log events stay the same.
- Upgrade `git2` 0.20 → 0.22, which clears three unsoundness warnings that had no fix when `security-hygiene-v1` shipped.
- Stop pulling in `chrono`, now unmaintained (RUSTSEC-2026-0543), by turning off `rmcp`'s default features.
- Upgrade `vitest` and `@vitest/coverage-v8` 3 → 5 and `happy-dom` 20 → 21, and refresh `package-lock.json`.
- Fix the Clippy `question_mark` error in `smctl-verify/src/lean_out.rs`, plus anything the current stable Rust adds.
- Add an `npm audit` step to CI that fails on high or critical advisories. The npm side has had no merge gate, only Dependabot.
- Re-enable Dependabot alerts on GitHub. The API reports them disabled, which breaks the existing `repo-security` requirement.
- Close dependabot PRs #39–#44, which this change supersedes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `repo-security`: npm advisories gate merging, as RustSec advisories already do. The scenario tied to versions from `security-hygiene-v1` becomes a lasting rule.
- `smctl-mcp`: adds a requirement that clients using the `initialize` handshake keep working across protocol upgrades.

## Impact

- `Cargo.toml`, `Cargo.lock`, `smctl-mcp/` (server, resources, tests), `smctl-flow/` and `smctl-workspace/` (`git2` callers), `smctl-verify/src/lean_out.rs`.
- `ui/modelgate-web/package.json` and `package-lock.json`. These are development dependencies; the shipped bundle's React and TanStack Query ranges do not change.
- `.github/workflows/ci.yml`: one new step in the frontend job.
- GitHub repository settings: Dependabot alerts.
