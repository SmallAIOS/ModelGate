# Tasks: quality-dsm-cycles-v1

## 1. Reproduce

- [x] 1.1 Add fixture crates for a two-module cycle, a three-module cycle, a parent re-export, and a package with a library and a binary; add tests that run `smctl quality dsm --json` on each, and verify the cycle and two-target tests fail on the current code

## 2. Detection

- [x] 2.1 Read library and binary targets from `cargo metadata`; verify a unit test finds both targets in the two-target fixture
- [x] 2.2 Run `cargo modules dependencies` per target with `NO_COLOR=1` and parse the `uses` edges; verify with a unit test on output captured from `cargo-modules` 0.26.0
- [x] 2.3 Replace the search with strongly connected components and drop ancestor and descendant edges; verify every fixture test from 1.1 passes
- [x] 2.4 Return `dsm_failed` when the root module is missing from the output; verify with a unit test on empty and on unrecognized output
- [x] 2.5 Add `target` to each reported cycle and to the human-readable output; verify the JSON structure test passes

## 3. CI and docs

- [x] 3.1 Install `cargo-modules` in CI's test job; verify the job log shows the fixture tests ran rather than skipped
- [x] 3.2 Document what counts as a cycle, and report-only mode, in `README.md`, and add the stricter exit code to `CHANGELOG.md`; verify the documented command runs as written

## 4. Integration

- [x] 4.1 Run `smctl quality dsm` on this workspace; verify it completes, and fix each cycle found or list it in the pull request with a follow-up
- [x] 4.2 Verify `cargo test --workspace` has 0 failures with `cargo-modules` installed, and `openspec validate quality-dsm-cycles-v1 --strict` passes

## Workflow follow-up

- Archive the change after the pull request merges.
