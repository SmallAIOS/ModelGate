//! `smctl` must act on the workspace repos even when the environment points
//! git somewhere else, as it does inside a git hook.

use std::path::Path;
use std::process::Command;

/// Run git in `repo`, ignoring any git variables of the test process itself.
fn git(repo: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    for var in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        command.env_remove(var);
    }
    let output = command
        .args(["-c", "user.name=Test", "-c", "user.email=test@test.com"])
        .args(args)
        .current_dir(repo)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// A repo on `main` with a `develop` branch and a `feature/demo` branch that
/// holds one extra commit when `with_work` is set.
fn make_repo(path: &Path, with_work: bool) {
    std::fs::create_dir_all(path).unwrap();
    git(path, &["-c", "init.defaultBranch=main", "init", "-q"]);
    git(path, &["config", "user.name", "Test"]);
    git(path, &["config", "user.email", "test@test.com"]);
    std::fs::write(path.join("README.md"), "# Test\n").unwrap();
    git(path, &["add", "."]);
    git(path, &["commit", "-q", "-m", "init"]);
    git(path, &["branch", "develop"]);
    git(path, &["branch", "feature/demo", "develop"]);
    if with_work {
        git(path, &["checkout", "-q", "feature/demo"]);
        std::fs::write(path.join("work.txt"), "work\n").unwrap();
        git(path, &["add", "."]);
        git(path, &["commit", "-q", "-m", "work"]);
    }
}

fn smctl(workspace: &Path, other_git_dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_smctl"));
    command
        .arg("--workspace")
        .arg(workspace)
        .env("GIT_DIR", other_git_dir)
        .env("GIT_WORK_TREE", other_git_dir.parent().unwrap());
    command
}

#[test]
fn commands_ignore_git_variables_that_point_at_another_repo() {
    let tmp = tempfile::tempdir().unwrap();
    let workspace = tmp.path().join("ws");
    let repo = workspace.join("repo1");
    let other = tmp.path().join("other");
    make_repo(&repo, true);
    make_repo(&other, false);
    std::fs::create_dir_all(workspace.join(".smctl")).unwrap();
    std::fs::write(
        workspace.join(".smctl/workspace.toml"),
        "[workspace]\nname = \"ws\"\n\n[[repos]]\nname = \"repo1\"\nurl = \"unused\"\n\
         path = \"repo1\"\ndefault_branch = \"main\"\n",
    )
    .unwrap();
    let other_state = || {
        (
            git(&other, &["symbolic-ref", "--short", "HEAD"]),
            git(
                &other,
                &["for-each-ref", "--format=%(refname) %(objectname)"],
            ),
        )
    };
    let other_before = other_state();

    // Status reads the workspace repo, not the other one. It did so before
    // the helper existed; this guards against a regression.
    let output = smctl(&workspace, &other.join(".git"))
        .args(["workspace", "status", "--json"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"feature/demo\""), "{stdout}");

    // Finishing the feature merges it in the workspace repo.
    let output = smctl(&workspace, &other.join(".git"))
        .args(["flow", "feature", "finish", "demo"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(git(&repo, &["symbolic-ref", "--short", "HEAD"]), "develop");
    assert!(
        git(&repo, &["log", "--format=%s", "develop"]).contains("work"),
        "feature/demo was not merged into develop"
    );
    assert_eq!(other_state(), other_before, "the other repo changed");
}

/// New code must start git through `smctl_workspace::git_command`.
#[test]
fn git_is_only_started_through_the_helper() {
    fn rust_files(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                rust_files(&path, found);
            } else if path.extension().is_some_and(|e| e == "rs") {
                found.push(path);
            }
        }
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let needle = ["Command::new(", "\"git\")"].concat();
    let mut offenders = Vec::new();
    let mut helper_found = false;
    for entry in std::fs::read_dir(root).unwrap() {
        let src = entry.unwrap().path().join("src");
        if !src.is_dir() || !src.with_file_name("Cargo.toml").is_file() {
            continue;
        }
        let mut files = Vec::new();
        rust_files(&src, &mut files);
        for file in files {
            let uses = std::fs::read_to_string(&file)
                .unwrap()
                .matches(&needle)
                .count();
            let allowed = usize::from(file.ends_with("smctl-workspace/src/lib.rs"));
            helper_found |= allowed == 1 && uses == 1;
            if uses > allowed {
                offenders.push(file.strip_prefix(root).unwrap().display().to_string());
            }
        }
    }
    // Proves the scan reached the crate sources.
    assert!(helper_found, "helper not found under {}", root.display());
    assert!(
        offenders.is_empty(),
        "start git with smctl_workspace::git_command instead, in: {offenders:?}"
    );
}

#[test]
fn workspace_status_shows_commits_ahead_and_behind() {
    let tmp = tempfile::tempdir().unwrap();
    let workspace = tmp.path().join("ws");
    let repo = workspace.join("repo1");
    let upstream = tmp.path().join("upstream.git");
    std::fs::create_dir_all(&upstream).unwrap();
    git(
        &upstream,
        &["-c", "init.defaultBranch=main", "init", "-q", "--bare"],
    );
    make_repo(&repo, false);
    git(
        &repo,
        &["remote", "add", "origin", upstream.to_str().unwrap()],
    );
    git(&repo, &["push", "-q", "-u", "origin", "main"]);
    // One commit upstream that `main` lacks, two on `main` that upstream lacks.
    let commit = |file: &str| {
        std::fs::write(repo.join(file), file).unwrap();
        git(&repo, &["add", file]);
        git(&repo, &["commit", "-q", "-m", file]);
    };
    git(&repo, &["checkout", "-q", "-b", "other", "origin/main"]);
    commit("upstream.txt");
    git(&repo, &["push", "-q", "origin", "other:main"]);
    git(&repo, &["checkout", "-q", "main"]);
    commit("one.txt");
    commit("two.txt");
    std::fs::create_dir_all(workspace.join(".smctl")).unwrap();
    std::fs::write(
        workspace.join(".smctl/workspace.toml"),
        "[workspace]\nname = \"ws\"\n\n[[repos]]\nname = \"repo1\"\nurl = \"unused\"\n\
         path = \"repo1\"\ndefault_branch = \"main\"\n",
    )
    .unwrap();
    let run = |extra: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_smctl"))
            .arg("--workspace")
            .arg(&workspace)
            .args(["workspace", "status"])
            .args(extra)
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    };

    let text = run(&[]);
    let line = text.lines().find(|l| l.contains("repo1")).unwrap();
    assert!(line.contains("clean"), "{text}");
    assert!(line.contains("ahead 2"), "{text}");
    assert!(line.contains("behind 1"), "{text}");

    let json: serde_json::Value = serde_json::from_str(&run(&["--json"])).unwrap();
    let status = &json[0];
    assert_eq!(status["upstream"], "origin/main", "{json}");
    assert_eq!(status["ahead"], 2);
    assert_eq!(status["behind"], 1);
    assert_eq!(status["clean"], true);
}

/// A registered repo whose directory is not a git repo must not fall through
/// to a repo that contains it.
#[test]
fn sync_does_not_act_on_an_enclosing_repo() {
    let tmp = tempfile::tempdir().unwrap();
    let upstream = tmp.path().join("upstream.git");
    std::fs::create_dir_all(&upstream).unwrap();
    git(
        &upstream,
        &["-c", "init.defaultBranch=main", "init", "-q", "--bare"],
    );
    // The workspace root is itself a repo with an upstream.
    let workspace = tmp.path().join("ws");
    make_repo(&workspace, false);
    git(
        &workspace,
        &["remote", "add", "origin", upstream.to_str().unwrap()],
    );
    git(&workspace, &["push", "-q", "-u", "origin", "main"]);
    // The registered repo was never cloned: its directory is empty.
    std::fs::create_dir_all(workspace.join("repo1")).unwrap();
    std::fs::create_dir_all(workspace.join(".smctl")).unwrap();
    std::fs::write(
        workspace.join(".smctl/workspace.toml"),
        "[workspace]\nname = \"ws\"\n\n[[repos]]\nname = \"repo1\"\nurl = \"unused\"\n\
         path = \"repo1\"\ndefault_branch = \"main\"\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_smctl"))
        .arg("--workspace")
        .arg(&workspace)
        .args(["workspace", "sync"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stdout.contains("synced"), "stdout: {stdout}");
    assert!(stderr.contains("repo1 — failed"), "stderr: {stderr}");
}
