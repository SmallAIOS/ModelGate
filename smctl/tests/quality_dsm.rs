//! End-to-end tests for `smctl quality dsm` against the real `cargo-modules`.
//!
//! Each test writes a small crate to a temp directory and runs the command
//! there. Tests skip when `cargo-modules` is not installed, unless
//! `SMCTL_REQUIRE_CARGO_MODULES` is set. CI sets it so they cannot skip
//! unnoticed.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

/// True when the tool is available. Panics if it is required but missing.
fn tool_ready() -> bool {
    let present = Command::new("cargo")
        .args(["modules", "--version"])
        .output()
        .is_ok_and(|o| o.status.success());
    if !present {
        assert!(
            std::env::var_os("SMCTL_REQUIRE_CARGO_MODULES").is_none(),
            "cargo-modules is required here but not installed"
        );
        eprintln!("skipping: cargo-modules is not installed");
    }
    present
}

/// Write a dependency-free crate named `name` with the given source files.
fn write_crate(name: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let manifest =
        format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    let lock = format!("version = 3\n\n[[package]]\nname = \"{name}\"\nversion = \"0.1.0\"\n");
    std::fs::write(tmp.path().join("Cargo.toml"), manifest).unwrap();
    std::fs::write(tmp.path().join("Cargo.lock"), lock).unwrap();
    std::fs::create_dir(tmp.path().join("src")).unwrap();
    for (path, body) in files {
        std::fs::write(tmp.path().join("src").join(path), body).unwrap();
    }
    tmp
}

/// Run `smctl quality dsm --json` in `dir`; return exit success and report.
fn dsm(dir: &Path, extra: &[&str]) -> (bool, Value) {
    let output = Command::new(env!("CARGO_BIN_EXE_smctl"))
        .args(["quality", "dsm", "--json"])
        .args(extra)
        .current_dir(dir)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let report = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("stdout is not JSON: {e}\nstdout was:\n{stdout}"));
    (output.status.success(), report)
}

const A_USES_B: &str = "use crate::b::B;\npub struct A(pub Option<Box<B>>);\n";
const B_USES_A: &str = "use crate::a::A;\npub struct B(pub Option<Box<A>>);\n";

#[test]
fn two_sibling_modules_form_one_cycle() {
    if !tool_ready() {
        return;
    }
    let krate = write_crate(
        "two-cycle",
        &[
            ("lib.rs", "pub mod a;\npub mod b;\n"),
            ("a.rs", A_USES_B),
            ("b.rs", B_USES_A),
        ],
    );

    let (ok, report) = dsm(krate.path(), &[]);
    assert!(!ok, "a cycle must fail the command: {report}");
    assert_eq!(report["cycle_count"], 1, "{report}");
    assert_eq!(report["fail"], true);
    let cycle = &report["cycles"][0];
    assert_eq!(cycle["crate_name"], "two-cycle");
    assert_eq!(cycle["target"], "lib");
    assert_eq!(
        cycle["modules"],
        serde_json::json!(["two_cycle::a", "two_cycle::b"])
    );

    // Report-only mode still lists the cycle but exits successfully.
    let (ok, report) = dsm(krate.path(), &["--enforce-no-cycles", "false"]);
    assert!(ok, "report-only mode must succeed: {report}");
    assert_eq!(report["cycle_count"], 1, "{report}");
    assert_eq!(report["fail"], false);
}

#[test]
fn three_modules_form_one_cycle() {
    if !tool_ready() {
        return;
    }
    let krate = write_crate(
        "three",
        &[
            ("lib.rs", "pub mod a;\npub mod b;\npub mod c;\n"),
            ("a.rs", A_USES_B),
            (
                "b.rs",
                "use crate::c::C;\npub struct B(pub Option<Box<C>>);\n",
            ),
            (
                "c.rs",
                "use crate::a::A;\npub struct C(pub Option<Box<A>>);\n",
            ),
        ],
    );

    let (ok, report) = dsm(krate.path(), &[]);
    assert!(!ok);
    assert_eq!(report["cycle_count"], 1, "{report}");
    assert_eq!(
        report["cycles"][0]["via"],
        "three::a -> three::b -> three::c -> three::a"
    );
}

/// Types wrapped in standard library generics resolve only when the tool loads
/// the standard library.
#[test]
fn cycle_through_types_without_use_is_found() {
    if !tool_ready() {
        return;
    }
    let krate = write_crate(
        "no-use",
        &[
            ("lib.rs", "pub mod a;\npub mod b;\n"),
            ("a.rs", "pub struct A(pub Option<Box<crate::b::B>>);\n"),
            ("b.rs", "pub struct B(pub Option<Box<crate::a::A>>);\n"),
        ],
    );

    let (ok, report) = dsm(krate.path(), &[]);
    assert!(!ok);
    assert_eq!(report["cycle_count"], 1, "{report}");
}

/// Without the library source the tool misses cycles silently, so the command
/// must refuse to give a result.
#[cfg(unix)]
#[test]
fn missing_library_source_is_an_error() {
    use std::os::unix::fs::PermissionsExt;

    if !tool_ready() {
        return;
    }
    let krate = write_crate("fine", &[("lib.rs", "pub struct Fine;\n")]);
    // A stand-in rustc whose sysroot is an empty directory.
    let sysroot = tempfile::tempdir().unwrap();
    let rustc = sysroot.path().join("rustc");
    let script = format!(
        "#!/bin/sh\ncase \"$*\" in *sysroot*) echo '{}';; *) exec rustc \"$@\";; esac\n",
        sysroot.path().display()
    );
    std::fs::write(&rustc, script).unwrap();
    std::fs::set_permissions(&rustc, std::fs::Permissions::from_mode(0o755)).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_smctl"))
        .args(["quality", "dsm", "--json"])
        .current_dir(krate.path())
        .env("RUSTC", &rustc)
        .env_remove("RUST_SRC_PATH")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["error"], "dsm_failed", "{report}");
    let message = report["message"].as_str().unwrap();
    assert!(
        message.contains("rustup component add rust-src"),
        "{message}"
    );
}

#[test]
fn parent_reexport_is_not_a_cycle() {
    if !tool_ready() {
        return;
    }
    let krate = write_crate(
        "reexport",
        &[
            (
                "lib.rs",
                "mod child;\npub use child::Child;\npub struct Shared;\n",
            ),
            (
                "child.rs",
                "use super::Shared;\npub struct Child(pub Shared);\n",
            ),
        ],
    );

    let (ok, report) = dsm(krate.path(), &[]);
    assert!(ok, "{report}");
    assert_eq!(report["cycle_count"], 0, "{report}");

    // The full report shape is a public contract.
    assert_eq!(report["fail"], false);
    assert_eq!(report["cycles"], serde_json::json!([]));
    assert_eq!(report["crates_scanned"], serde_json::json!(["reexport"]));
    assert!(report["root"].is_string());
    assert!(report["duration_ms"].is_u64());
}

#[test]
fn library_and_binary_are_both_analyzed() {
    if !tool_ready() {
        return;
    }
    let krate = write_crate(
        "both",
        &[
            ("lib.rs", "pub struct Fine;\n"),
            ("main.rs", "mod a;\nmod b;\nfn main() {}\n"),
            ("a.rs", A_USES_B),
            ("b.rs", B_USES_A),
        ],
    );

    let (ok, report) = dsm(krate.path(), &[]);
    assert!(!ok);
    assert_eq!(report["cycle_count"], 1, "{report}");
    assert_eq!(report["cycles"][0]["target"], "bin both");
    assert_eq!(report["crates_scanned"], serde_json::json!(["both"]));
}
