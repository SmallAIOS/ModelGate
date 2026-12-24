# Design: quality-dsm-cycles-v1

## Context

`smctl-quality/src/dsm.rs` runs `cargo modules structure --package <p>` and searches the printed tree for cycles. With `cargo-modules` 0.26.0, three things go wrong:

1. **The input has no dependencies in it.** `structure` prints which module contains which. A containment tree has no cycles.
2. **The parser skips every line.** The tool prints color codes even when piped. The parser takes the first letter on a line as the start of the text, but that letter belongs to a color code, so no line matches.
3. **Packages with several targets are refused.** The tool exits 1 with "Multiple targets present in package", and the run stops.

The unit tests pass because they feed the parser plain, hand-written text.

`cargo modules dependencies` prints a DOT graph with the edges needed, one per line, each labelled `owns` or `uses`:

```text
"cyc::a" -> "cyc::b" [label="uses", ...
"cyc::b" -> "cyc::a" [label="uses", ...
```

## Goals / Non-Goals

**Goals:**

- Correct results on `cargo-modules` 0.26.0, with failures reported rather than hidden.

**Non-Goals:**

- Cycles between crates. Cargo already rejects them.
- Matrix rendering, or coupling-depth limits.
- An allowlist for accepted cycles. `--enforce-no-cycles false` covers that need for now.

## Decisions

**Parse `cargo modules dependencies` and find cycles ourselves.** Run it with `--no-externs --no-sysroot --no-fns --no-traits --no-types`, which leaves only modules, and read the `uses` edges. Alternative considered: the tool's own `--acyclic` flag. With these filters it exited 0 on the test crate that has a cycle, so it cannot be relied on.

**Find cycles as strongly connected components.** One component is one cycle in the report, so results do not depend on search order. The current depth-first search can report one cycle several times or miss one that shares modules with another. `via` holds one concrete path through the component. The algorithm is short enough to write directly, with no new dependency.

**Ignore edges between a module and its ancestors or descendants.** `pub use child::Thing` in a parent and `use super::Other` in the child are everywhere in Rust; counting them would flag most crates. The cost is that a cycle passing through a parent module is not reported.

**Take targets from `cargo metadata`.** It is already called for package names and lists each target's kind. Pass `--lib` or `--bin <name>` explicitly every time, including for single-target packages.

**Set `NO_COLOR=1` on the child process.** The tool honored it in testing. The parser also requires the root module's node line to be present, so a future format change becomes `dsm_failed`, not an empty graph.

**Test against the real tool in CI.** Add `cargo-modules` to the test job's install step. The binary must be prebuilt there; if `taiki-e/install-action` cannot supply it, use `cargo-binstall` through the same action.

Version 0.28.0 is pinned in CI. Versions 0.26.0 and 0.28.0 gave identical output on a sample crate. CI also sets `SMCTL_REQUIRE_CARGO_MODULES`, which turns a missing tool into a test failure instead of a skip.

**Accept and document what the tool cannot see.** Found during implementation: `cargo-modules` reports `use` declarations and types in definitions and signatures. It misses paths used only inside function bodies, and constants. Finding those would need a different analyzer, so the limit is written into the spec and `README.md`.

**Name every module in a cycle.** `via` is one shortest path, which may skip modules when several cycles overlap, so each cycle also lists all its `modules`.

**Load the standard library.** Found in review: with `--no-sysroot` or `--no-externs`, the tool cannot see the types inside `Option<Box<T>>`, so cycles between types that name each other without `use` were missed. Neither flag is passed. This is slower: one scan of this workspace took 196 seconds, against 44 before, on a busy laptop. Finding every cycle the tool can see is worth more than the time.

**Refuse to run without `rust-src`.** Found by CI: when the standard library source is not installed, the tool misses those same cycles and prints no warning. The command checks for the source first and returns `dsm_failed`.

## Risks / Trade-offs

- [Real cycles turn up in this workspace] → Expected and useful. Fix small ones here; for anything larger, record it and open a follow-up change. CI does not run `smctl quality dsm`, so findings do not block merging.
- [Runs get slower with one analysis per target] → `smctl` is the only package here with two targets.
- [The DOT format changes in a later version] → The root-module check turns that into a clear error.

## Migration Plan

One pull request into `develop`, after `dependency-currency-v1`. Note the stricter exit code in `CHANGELOG.md`. Roll back by reverting the merge.
