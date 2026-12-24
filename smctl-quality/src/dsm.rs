//! `smctl quality dsm` — module-dependency cycle detection via
//! `cargo modules`.
//!
//! Runs `cargo modules dependencies` once per library and binary target,
//! reads the module-to-module `uses` edges from its DOT output, and reports
//! each group of modules that depend on each other. Emits SMCTL-0410
//! DsmCycleDetected per group.
//!
//! Limits of the underlying tool: it sees `use` declarations and types named
//! in definitions and signatures. A dependency that appears only inside a
//! function body, or only through a constant, is not reported.
//!
//! SVG rendering, a crate-level graph, and coupling-depth limits are deferred
//! to follow-up changes.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use smctl_log::MsgId;
use thiserror::Error;

/// A single module-dependency cycle in the resulting report.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DsmCycle {
    /// Workspace crate that contains the cycle.
    pub crate_name: String,
    /// Target the cycle is in: `lib`, or `bin <name>`.
    pub target: String,
    /// Every module in the cycle, sorted.
    pub modules: Vec<String>,
    /// Module whose dependency closes the path in `via`.
    pub module_a: String,
    /// Module that `via` starts and ends at.
    pub module_b: String,
    /// One shortest path around the cycle, joined with ` -> `. When
    /// `modules` is large, the path may not visit all of them.
    pub via: String,
}

/// Structured result of a `smctl quality dsm` run.
///
/// Serialises to stable JSON. Consumers should treat the shape as a
/// public contract.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DsmReport {
    /// Root of the workspace that was analysed.
    pub root: String,
    /// Elapsed wall time of the dsm run in milliseconds.
    pub duration_ms: u128,
    /// Workspace crates that cargo-modules was invoked against.
    pub crates_scanned: Vec<String>,
    /// Number of cycles detected. Same as `cycles.len()`.
    pub cycle_count: usize,
    /// The cycles themselves, one entry per group of modules that depend on
    /// each other.
    pub cycles: Vec<DsmCycle>,
    /// True when the report crossed the configured fail threshold. The
    /// caller decides exit status from this.
    pub fail: bool,
}

/// Errors raised by [`run_dsm`].
///
/// Every variant carries a three-part message (what happened / what it means
/// / what to do next) so that CLI callers can surface it directly without
/// rewrapping.
#[derive(Debug, Error)]
pub enum DsmError {
    #[error(
        "cargo-modules is not installed on PATH. smctl quality dsm cannot run without it. Install it with: cargo install cargo-modules"
    )]
    ToolMissing,

    #[error(
        "cargo-modules failed on `{package}` ({status}). No dsm result is available. Run `{command}` in the workspace root to inspect the failure: {stderr}"
    )]
    ToolFailed {
        package: String,
        status: String,
        command: String,
        stderr: String,
    },

    #[error(
        "the Rust standard library source is not installed. Without it, cargo-modules misses some dependencies and a cycle could go unreported. Install it with: rustup component add rust-src"
    )]
    LibrarySourceMissing,

    #[error(
        "cargo-modules printed output for `{package}` that smctl could not read. No dsm result is available. Run `{command}` in the workspace root to check it, or install version 0.28.0 with: cargo install cargo-modules --version 0.28.0"
    )]
    UnreadableOutput { package: String, command: String },

    #[error(
        "cargo metadata could not enumerate workspace members. Run `cargo metadata --no-deps --format-version 1` directly in the workspace root to inspect the failure: {stderr}"
    )]
    MetadataFailed { stderr: String },

    #[error(
        "cargo metadata produced JSON that smctl could not parse. The Cargo version in use may emit a different shape. Upgrade Cargo or file an issue. Parser error: {source}"
    )]
    MalformedMetadata {
        #[source]
        source: serde_json::Error,
    },
}

/// Analyze every library and binary target in the workspace, detect module
/// cycles, and emit MSGIDs.
///
/// This is the primary public entry point of the dsm module.
pub fn run_dsm(root: &Path) -> Result<DsmReport, DsmError> {
    let root_str = root.display().to_string();
    let started = Instant::now();

    tracing::info!(
        msgid = %MsgId::QualityCheckStarted,
        verb = "dsm",
        repo = %root_str,
        scope = "workspace",
        "dsm started"
    );

    if !library_source_present(root) {
        return Err(DsmError::LibrarySourceMissing);
    }
    let packages = workspace_packages(root)?;
    let mut cycles = Vec::new();

    for package in &packages {
        for target in package.analyzed_targets() {
            let graph = module_graph(root, &package.name, &target)?;
            let found = detect_cycles(&package.name, &target, &graph);
            for cycle in &found {
                tracing::error!(
                    msgid = %MsgId::DsmCycleDetected,
                    crate_name = %cycle.crate_name,
                    build_target = %cycle.target,
                    module_a = %cycle.module_a,
                    module_b = %cycle.module_b,
                    via = %cycle.via,
                    "module dependency cycle detected"
                );
            }
            cycles.extend(found);
        }
    }

    let crates_scanned = packages.into_iter().map(|p| p.name).collect();
    let duration_ms = started.elapsed().as_millis();
    let cycle_count = cycles.len();

    Ok(DsmReport {
        root: root_str,
        duration_ms,
        crates_scanned,
        cycle_count,
        cycles,
        fail: false,
    })
}

/// Decide whether the report should fail the check. Any detected cycle
/// flips `fail` to true when `enforce_no_cycles` is enabled; otherwise
/// the report stays informational (report-only mode).
///
/// Emits the terminal completion MSGID (either `QualityCheckCompleted` or
/// `QualityCheckFailed`). The caller should invoke this exactly once per
/// run, after [`run_dsm`] returns.
pub fn finalise_report(mut report: DsmReport, enforce_no_cycles: bool) -> DsmReport {
    let fail = enforce_no_cycles && report.cycle_count > 0;
    report.fail = fail;

    if fail {
        let remediation = report
            .cycles
            .iter()
            .map(|c| {
                format!(
                    "break cycle {} <-> {} in `{}` ({})",
                    c.module_a, c.module_b, c.crate_name, c.target
                )
            })
            .collect::<Vec<_>>()
            .join("; ");
        tracing::error!(
            msgid = %MsgId::QualityCheckFailed,
            verb = "dsm",
            duration_ms = report.duration_ms as u64,
            violation_count = report.cycle_count,
            remediation = %remediation,
            "dsm failed"
        );
    } else {
        tracing::info!(
            msgid = %MsgId::QualityCheckCompleted,
            verb = "dsm",
            duration_ms = report.duration_ms as u64,
            violation_count = report.cycle_count as u64,
            "dsm completed"
        );
    }

    report
}

/// True when the standard library source is where cargo-modules looks for it:
/// `RUST_SRC_PATH`, or the `rust-src` component of the active toolchain.
fn library_source_present(root: &Path) -> bool {
    if std::env::var_os("RUST_SRC_PATH").is_some_and(|path| Path::new(&path).is_dir()) {
        return true;
    }
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    Command::new(rustc)
        .args(["--print", "sysroot"])
        .current_dir(root)
        .output()
        .is_ok_and(|output| {
            let sysroot = String::from_utf8_lossy(&output.stdout);
            output.status.success()
                && Path::new(sysroot.trim())
                    .join("lib/rustlib/src/rust/library")
                    .is_dir()
        })
}

/// List workspace packages via `cargo metadata --no-deps`, sorted by name so
/// runs are deterministic.
fn workspace_packages(root: &Path) -> Result<Vec<CargoPackage>, DsmError> {
    let output = Command::new("cargo")
        .arg("metadata")
        .arg("--no-deps")
        .arg("--format-version")
        .arg("1")
        .current_dir(root)
        .output()
        .map_err(|e| DsmError::MetadataFailed {
            stderr: e.to_string(),
        })?;

    if !output.status.success() {
        return Err(DsmError::MetadataFailed {
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        });
    }

    let parsed: CargoMetadata = serde_json::from_slice(&output.stdout)
        .map_err(|source| DsmError::MalformedMetadata { source })?;
    let mut packages = parsed.packages;
    packages.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(packages)
}

/// A compilation target that dsm analyzes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Target {
    Lib { name: String },
    Bin { name: String },
}

impl Target {
    /// Arguments that select this target in `cargo modules`.
    fn args(&self) -> Vec<&str> {
        match self {
            Target::Lib { .. } => vec!["--lib"],
            Target::Bin { name } => vec!["--bin", name],
        }
    }

    /// Label used in reports.
    fn label(&self) -> String {
        match self {
            Target::Lib { .. } => "lib".to_string(),
            Target::Bin { name } => format!("bin {name}"),
        }
    }

    /// Name of the target's root module, as it appears in module paths.
    fn root_module(&self) -> String {
        let (Target::Lib { name } | Target::Bin { name }) = self;
        name.replace('-', "_")
    }
}

/// Module name to the modules it uses.
type ModuleGraph = BTreeMap<String, BTreeSet<String>>;

/// Run `cargo modules dependencies` for one target and parse its graph.
fn module_graph(root: &Path, package: &str, target: &Target) -> Result<ModuleGraph, DsmError> {
    let mut args = vec!["modules", "dependencies", "--package", package];
    args.extend(target.args());
    // Leave only modules; edges to items collapse onto their module. Do not
    // add `--no-sysroot` or `--no-externs`: without the standard library the
    // tool cannot see the types inside `Option<Box<T>>`.
    args.extend(["--no-fns", "--no-traits", "--no-types"]);
    let command = format!("cargo {}", args.join(" "));
    let failed = |status: String, stderr: String| DsmError::ToolFailed {
        package: package.to_string(),
        status,
        command: command.clone(),
        stderr,
    };

    let output = Command::new("cargo")
        .args(&args)
        // Some versions print color codes even when piped.
        .env("NO_COLOR", "1")
        .current_dir(root)
        .output()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => DsmError::ToolMissing,
            kind => failed(kind.to_string(), e.to_string()),
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        // Cargo itself reports that the subcommand is absent.
        if stderr.contains("no such command") || stderr.contains("no such subcommand") {
            return Err(DsmError::ToolMissing);
        }
        let status = output
            .status
            .code()
            .map_or_else(|| "signal".to_string(), |c| c.to_string());
        return Err(failed(status, stderr));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_dependencies(&stdout, &target.root_module()).ok_or(DsmError::UnreadableOutput {
        package: package.to_string(),
        command,
    })
}

/// Parse the DOT output of `cargo modules dependencies`.
///
/// Nodes and edges are printed one per line:
///
/// ```text
/// "demo::a" [label="pub mod|a", fillcolor="#81c169"]; // "mod" node
/// "demo::a" -> "demo::b" [label="uses", color="#7f7f7f"]; // "uses" edge
/// ```
///
/// Modules of other crates are dropped. Returns `None` when an edge is neither
/// `uses` nor `owns`, or when the target's root module is not among the nodes.
/// Either means the output is not in a format this parser understands.
fn parse_dependencies(raw: &str, root_module: &str) -> Option<ModuleGraph> {
    let is_local = |module: &str| module == root_module || is_nested(root_module, module);
    let mut graph = ModuleGraph::new();
    for line in raw.lines() {
        if line.contains(" -> ") {
            let (from, rest) = quoted(line)?;
            let (to, attributes) = quoted(rest.trim_start().strip_prefix("->")?)?;
            if attributes.contains(r#"[label="owns""#) {
                continue;
            }
            if !attributes.contains(r#"[label="uses""#) {
                return None;
            }
            if is_local(from) && is_local(to) {
                graph
                    .entry(from.to_string())
                    .or_default()
                    .insert(to.to_string());
            }
            continue;
        }
        let Some((from, rest)) = quoted(line) else {
            continue;
        };
        if is_local(from) && rest.trim_start().starts_with("[label=") {
            graph.entry(from.to_string()).or_default();
        }
    }
    graph.contains_key(root_module).then_some(graph)
}

/// Split a leading `"quoted"` token from the rest of the text.
fn quoted(text: &str) -> Option<(&str, &str)> {
    text.trim_start().strip_prefix('"')?.split_once('"')
}

/// True when one module contains the other, at any depth.
fn is_nested(a: &str, b: &str) -> bool {
    let contains = |outer: &str, inner: &str| {
        inner
            .strip_prefix(outer)
            .is_some_and(|rest| rest.starts_with("::"))
    };
    contains(a, b) || contains(b, a)
}

/// Report each group of modules that depend on each other.
///
/// Edges between a module and its ancestors or descendants are ignored:
/// re-exporting from a child and using items from a parent are ordinary Rust.
fn detect_cycles(package: &str, target: &Target, graph: &ModuleGraph) -> Vec<DsmCycle> {
    let edges: BTreeMap<&str, Vec<&str>> = graph
        .iter()
        .map(|(from, tos)| {
            let kept = tos
                .iter()
                .map(String::as_str)
                .filter(|to| to != from && !is_nested(from, to))
                .collect();
            (from.as_str(), kept)
        })
        .collect();

    let mut cycles = Vec::new();
    let mut reported: BTreeSet<&str> = BTreeSet::new();
    for &start in edges.keys() {
        if reported.contains(start) {
            continue;
        }
        let Some(path) = shortest_cycle(start, &edges) else {
            continue;
        };
        // Two modules share a cycle when each can reach the other.
        let group: Vec<&str> = reachable(start, &edges)
            .into_iter()
            .filter(|&m| m == start || reachable(m, &edges).contains(start))
            .collect();
        reported.extend(&group);
        cycles.push(DsmCycle {
            crate_name: package.to_string(),
            target: target.label(),
            modules: group.iter().map(|m| m.to_string()).collect(),
            module_a: path[path.len() - 1].to_string(),
            module_b: start.to_string(),
            via: format!("{} -> {start}", path.join(" -> ")),
        });
    }
    cycles
}

/// Every module reachable from `start` by at least one edge.
fn reachable<'a>(start: &str, edges: &BTreeMap<&'a str, Vec<&'a str>>) -> BTreeSet<&'a str> {
    let mut seen = BTreeSet::new();
    let mut queue: Vec<&str> = edges.get(start).cloned().unwrap_or_default();
    while let Some(module) = queue.pop() {
        if seen.insert(module) {
            queue.extend(edges.get(module).into_iter().flatten());
        }
    }
    seen
}

/// Shortest path from `start` back to itself, without repeating `start`.
fn shortest_cycle<'a>(
    start: &'a str,
    edges: &BTreeMap<&'a str, Vec<&'a str>>,
) -> Option<Vec<&'a str>> {
    let mut previous: BTreeMap<&str, &str> = BTreeMap::new();
    let mut queue = VecDeque::from([start]);
    while let Some(module) = queue.pop_front() {
        for &next in edges.get(module).into_iter().flatten() {
            if next == start {
                let mut path = vec![module];
                while let Some(&before) = previous.get(path[path.len() - 1]) {
                    path.push(before);
                }
                path.reverse();
                return Some(path);
            }
            if !previous.contains_key(next) {
                previous.insert(next, module);
                queue.push_back(next);
            }
        }
    }
    None
}

/// Detect whether cargo-modules is available on PATH.
///
/// Used by the CLI surface to skip gracefully in environments without the
/// tool installed, surfacing the three-part remediation message instead of
/// attempting a run that will fail.
pub fn cargo_modules_available() -> bool {
    match Command::new("cargo")
        .arg("modules")
        .arg("--version")
        .output()
    {
        Ok(out) => out.status.success(),
        Err(_) => false,
    }
}

// ── cargo metadata JSON shape ────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct CargoMetadata {
    #[serde(default)]
    packages: Vec<CargoPackage>,
}

#[derive(Debug, Deserialize)]
struct CargoPackage {
    name: String,
    #[serde(default)]
    targets: Vec<CargoTarget>,
}

#[derive(Debug, Deserialize)]
struct CargoTarget {
    name: String,
    /// `bin`, `test`, `example`, `bench`, `custom-build`, or one or more
    /// library kinds (`lib`, `rlib`, `cdylib`, `proc-macro`, ...).
    kind: Vec<String>,
}

impl CargoPackage {
    /// The library and binary targets. Tests, examples, benches and build
    /// scripts are not analyzed.
    fn analyzed_targets(&self) -> Vec<Target> {
        const LIB_KINDS: &[&str] = &["lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"];
        self.targets
            .iter()
            .filter_map(|t| {
                let name = t.name.clone();
                if t.kind.iter().any(|k| LIB_KINDS.contains(&k.as_str())) {
                    Some(Target::Lib { name })
                } else if t.kind.iter().any(|k| k == "bin") {
                    Some(Target::Bin { name })
                } else {
                    None
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Captured from `cargo modules dependencies` on a crate whose modules
    /// `a` and `b` use each other. 0.26.0 and 0.28.0 print the same text.
    const TWO_MODULE_CYCLE: &str = r##"digraph {

    graph [
        label="cyc",
        layout=neato,
    ];

    node [
        fontname="monospace",
    ];

    "cyc" [label="crate|cyc", fillcolor="#5397c8"]; // "crate" node
    "cyc::a" [label="pub mod|a", fillcolor="#81c169"]; // "mod" node
    "cyc::b" [label="pub mod|b", fillcolor="#81c169"]; // "mod" node

    "cyc" -> "cyc::a" [label="owns", color="#000000", style="solid"] [constraint=true]; // "owns" edge
    "cyc" -> "cyc::b" [label="owns", color="#000000", style="solid"] [constraint=true]; // "owns" edge
    "cyc::a" -> "cyc::b" [label="uses", color="#7f7f7f", style="dashed"] [constraint=false]; // "uses" edge
    "cyc::b" -> "cyc::a" [label="uses", color="#7f7f7f", style="dashed"] [constraint=false]; // "uses" edge

}
"##;

    fn lib(name: &str) -> Target {
        Target::Lib {
            name: name.to_string(),
        }
    }

    fn graph(edges: &[(&str, &str)]) -> ModuleGraph {
        let mut graph = ModuleGraph::new();
        for (from, to) in edges {
            graph.entry(to.to_string()).or_default();
            graph
                .entry(from.to_string())
                .or_default()
                .insert(to.to_string());
        }
        graph
    }

    #[test]
    fn captured_output_yields_only_uses_edges() {
        let graph = parse_dependencies(TWO_MODULE_CYCLE, "cyc").unwrap();
        assert_eq!(graph.len(), 3);
        assert!(graph["cyc"].is_empty(), "owns edges must be ignored");
        assert!(graph["cyc::a"].contains("cyc::b"));
        assert!(graph["cyc::b"].contains("cyc::a"));
    }

    #[test]
    fn output_without_the_root_module_is_unreadable() {
        assert!(parse_dependencies("", "cyc").is_none());
        assert!(parse_dependencies("crate cyc\n    mod a: pub\n", "cyc").is_none());
        assert!(parse_dependencies(TWO_MODULE_CYCLE, "other").is_none());
    }

    #[test]
    fn unknown_edge_format_is_unreadable() {
        for (known, unknown) in [
            (r#"[label="uses""#, r#"[label="imports""#),
            (r#"[label="uses""#, r#"[kind="uses""#),
            (r#""cyc::a" -> "cyc::b""#, "cyc_a -> cyc_b"),
        ] {
            let raw = TWO_MODULE_CYCLE.replace(known, unknown);
            assert_ne!(raw, TWO_MODULE_CYCLE);
            assert!(parse_dependencies(&raw, "cyc").is_none(), "{unknown}");
        }
    }

    #[test]
    fn modules_of_other_crates_are_dropped() {
        let raw = format!(
            "{TWO_MODULE_CYCLE}\n\"core::option\" [label=\"mod|option\"];\n\
             \"cyc::a\" -> \"core::option\" [label=\"uses\"];\n"
        );
        let graph = parse_dependencies(&raw, "cyc").unwrap();
        assert_eq!(graph.len(), 3);
        assert_eq!(graph["cyc::a"].len(), 1);
    }

    #[test]
    fn unreadable_output_error_names_the_package_and_next_command() {
        let message = DsmError::UnreadableOutput {
            package: "demo".to_string(),
            command: "cargo modules dependencies --package demo --lib".to_string(),
        }
        .to_string();
        assert!(message.contains("`demo`"));
        assert!(message.contains("Run `cargo modules dependencies --package demo --lib`"));
    }

    #[test]
    fn cycle_is_reported_once_with_a_closed_path() {
        let graph = graph(&[("d::a", "d::b"), ("d::b", "d::c"), ("d::c", "d::a")]);
        let cycles = detect_cycles("demo", &lib("d"), &graph);
        assert_eq!(cycles.len(), 1);
        assert_eq!(cycles[0].target, "lib");
        assert_eq!(cycles[0].modules, ["d::a", "d::b", "d::c"]);
        assert_eq!(cycles[0].module_a, "d::c");
        assert_eq!(cycles[0].module_b, "d::a");
        assert_eq!(cycles[0].via, "d::a -> d::b -> d::c -> d::a");
    }

    #[test]
    fn overlapping_cycles_are_one_group_and_separate_ones_are_not() {
        let graph = graph(&[
            // Two loops that share `a`.
            ("d::a", "d::b"),
            ("d::b", "d::a"),
            ("d::a", "d::c"),
            ("d::c", "d::a"),
            // Leads into the group and out of it, but is not part of it.
            ("d::entry", "d::a"),
            ("d::c", "d::exit"),
            // A second, unrelated loop.
            ("d::x", "d::y"),
            ("d::y", "d::x"),
        ]);
        let cycles = detect_cycles("demo", &lib("d"), &graph);
        let modules: Vec<_> = cycles.iter().map(|c| c.modules.join(" ")).collect();
        assert_eq!(modules, ["d::a d::b d::c", "d::x d::y"]);
    }

    #[test]
    fn parent_and_child_edges_do_not_count() {
        let graph = graph(&[
            ("d", "d::a"),
            ("d::a", "d"),
            ("d::a", "d::a::inner"),
            ("d::a::inner", "d::a"),
            ("d::a", "d::a"),
        ]);
        assert!(detect_cycles("demo", &lib("d"), &graph).is_empty());
    }

    #[test]
    fn shared_name_prefix_is_not_nesting() {
        let graph = graph(&[("d::log", "d::log_file"), ("d::log_file", "d::log")]);
        assert_eq!(detect_cycles("demo", &lib("d"), &graph).len(), 1);
    }

    #[test]
    fn library_and_binary_targets_are_selected_from_metadata() {
        let metadata: CargoMetadata = serde_json::from_str(
            r#"{"packages": [{"name": "my-tool", "targets": [
                {"name": "my_tool", "kind": ["lib"]},
                {"name": "my-tool", "kind": ["bin"]},
                {"name": "cli", "kind": ["test"]},
                {"name": "demo", "kind": ["example"]},
                {"name": "build-script-build", "kind": ["custom-build"]}
            ]}]}"#,
        )
        .unwrap();
        let targets = metadata.packages[0].analyzed_targets();
        assert_eq!(targets.len(), 2);
        assert_eq!(targets[0].args(), ["--lib"]);
        assert_eq!(targets[1].args(), ["--bin", "my-tool"]);
        assert_eq!(targets[1].label(), "bin my-tool");
        assert_eq!(targets[1].root_module(), "my_tool");
    }

    /// `DsmCycle` round-trips through JSON without field drift.
    #[test]
    fn cycle_roundtrips_through_json() {
        let c = DsmCycle {
            crate_name: "demo".to_string(),
            target: "lib".to_string(),
            modules: vec!["a".to_string(), "b".to_string()],
            module_a: "a".to_string(),
            module_b: "b".to_string(),
            via: "a -> b".to_string(),
        };
        let rendered = serde_json::to_string(&c).unwrap();
        let back: DsmCycle = serde_json::from_str(&rendered).unwrap();
        assert_eq!(c, back);
    }

    /// `finalise_report` flips `fail` when cycles are present and
    /// `enforce_no_cycles` is true.
    #[test]
    fn finalise_report_fails_when_cycle_present_and_enforced() {
        let report = DsmReport {
            root: "/tmp".to_string(),
            duration_ms: 1,
            crates_scanned: vec!["demo".to_string()],
            cycle_count: 1,
            cycles: vec![DsmCycle {
                crate_name: "demo".to_string(),
                target: "lib".to_string(),
                modules: vec!["a".to_string(), "b".to_string()],
                module_a: "a".to_string(),
                module_b: "b".to_string(),
                via: "a -> b -> a".to_string(),
            }],
            fail: false,
        };
        let finalised = finalise_report(report, true);
        assert!(finalised.fail);
    }

    /// `finalise_report` leaves `fail` false in report-only mode even
    /// with cycles present, and below threshold when no cycles exist.
    #[test]
    fn finalise_report_passes_without_enforcement_or_without_cycles() {
        let with_cycles = DsmReport {
            root: "/tmp".to_string(),
            duration_ms: 1,
            crates_scanned: vec!["demo".to_string()],
            cycle_count: 1,
            cycles: vec![DsmCycle {
                crate_name: "demo".to_string(),
                target: "lib".to_string(),
                modules: vec!["a".to_string(), "b".to_string()],
                module_a: "a".to_string(),
                module_b: "b".to_string(),
                via: "a -> b".to_string(),
            }],
            fail: false,
        };
        let finalised = finalise_report(with_cycles, false);
        assert!(!finalised.fail);

        let clean = DsmReport {
            root: "/tmp".to_string(),
            duration_ms: 1,
            crates_scanned: vec!["demo".to_string()],
            cycle_count: 0,
            cycles: vec![],
            fail: false,
        };
        let finalised = finalise_report(clean, true);
        assert!(!finalised.fail);
    }
}
