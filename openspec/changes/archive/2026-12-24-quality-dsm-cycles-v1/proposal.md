# Proposal: quality-dsm-cycles-v1

## Why

`smctl quality dsm` is meant to fail when modules depend on each other in a cycle, and that check is on by default. It cannot find one. Run on a test crate whose modules `a` and `b` use each other, it reports `"cycle_count": 0` and exits 0. On this workspace it does not finish at all. A safety check that always passes is worse than none, because people rely on it.

## What Changes

- Read module dependencies ("uses" edges) instead of the module tree, so real cycles are found.
- Analyze every library and binary target in a package. Today, a package with both (such as `smctl`) makes the whole run fail.
- Report an error when the tool's output cannot be read, instead of reporting zero cycles.
- **BREAKING**: `smctl quality dsm` can now exit non-zero on code that used to pass. `--enforce-no-cycles false` keeps it report-only.
- Install `cargo-modules` in CI's test job, so these tests run against the real tool. Today they skip, which is how both defects went unnoticed.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `smctl-quality`: adds requirements for what counts as a module cycle, what cannot be detected, which targets are covered, and what happens when output is unreadable. The spec currently only names the `dsm` verb.

## Impact

- `smctl-quality/src/dsm.rs` and its tests, and `test_quality_dsm_json_output_is_structurally_valid` in `smctl/tests/cli.rs`.
- JSON consumers: existing fields keep their names and types. Each cycle gains `target` and `modules` fields.
- `.github/workflows/ci.yml`: the test job installs one more tool.
