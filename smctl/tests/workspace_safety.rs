//! `smctl` must not delete unsaved work or hide a repo it cannot read.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Run git in `repo` with a commit identity, and require success.
fn git(repo: &Path, args: &[&str]) -> String {
    let output = smctl_workspace::git_command(repo)
        .args(["-c", "user.name=Test", "-c", "user.email=test@test.com"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

/// A workspace with repos `one` and `two`, and a worktree set `demo` on
/// `feature/demo` covering both.
struct Fixture {
    root: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let fixture = Self {
            root: tempfile::tempdir().unwrap(),
        };
        let root = fixture.root.path();
        let mut manifest = String::from("[workspace]\nname = \"ws\"\n");
        for name in ["one", "two"] {
            let repo = root.join(name);
            std::fs::create_dir(&repo).unwrap();
            git(&repo, &["-c", "init.defaultBranch=main", "init", "-q"]);
            git(&repo, &["config", "user.name", "Test"]);
            git(&repo, &["config", "user.email", "test@test.com"]);
            git(&repo, &["commit", "-q", "--allow-empty", "-m", "init"]);
            git(&repo, &["branch", "develop"]);
            manifest.push_str(&format!(
                "\n[[repos]]\nname = \"{name}\"\nurl = \"unused\"\npath = \"{name}\"\n\
                 default_branch = \"main\"\n"
            ));
        }
        std::fs::create_dir(root.join(".smctl")).unwrap();
        std::fs::write(root.join(".smctl/workspace.toml"), manifest).unwrap();
        let output = fixture.smctl(&["worktree", "add", "demo"]);
        assert!(output.status.success(), "{}", text(&output));
        fixture
    }

    fn smctl(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_smctl"))
            .arg("--workspace")
            .arg(self.root.path())
            .args(args)
            .output()
            .unwrap()
    }

    fn set(&self) -> PathBuf {
        self.root.path().join(".worktrees/demo")
    }
}

fn text(output: &Output) -> String {
    format!(
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn removing_a_clean_set_succeeds() {
    let ws = Fixture::new();
    // Finder adds this file to any folder it opens.
    std::fs::write(ws.set().join(".DS_Store"), "").unwrap();

    let output = ws.smctl(&["worktree", "remove", "demo"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(!ws.set().exists());
}

#[test]
fn removing_a_set_with_uncommitted_changes_removes_nothing() {
    let ws = Fixture::new();
    let unsaved = ws.set().join("two/unsaved.txt");
    std::fs::write(&unsaved, "work").unwrap();
    // Git itself would delete untracked files with this setting.
    git(
        &ws.root.path().join("two"),
        &["config", "status.showUntrackedFiles", "no"],
    );

    let output = ws.smctl(&["worktree", "remove", "demo"]);
    assert!(!output.status.success(), "{}", text(&output));
    assert!(unsaved.exists(), "unsaved work was deleted");
    assert!(ws.set().join("one").exists(), "the set was half removed");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("two has uncommitted changes"), "{stderr}");
    assert!(stderr.contains("Nothing was removed"), "{stderr}");
    assert!(
        stderr.contains("smctl worktree remove demo --force"),
        "{stderr}"
    );

    let output = ws.smctl(&["worktree", "remove", "demo", "--force"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(!ws.set().exists());
}

#[test]
fn removing_a_set_with_files_outside_the_repos_removes_nothing() {
    let ws = Fixture::new();
    let notes = ws.set().join("notes/todo.txt");
    std::fs::create_dir(ws.set().join("notes")).unwrap();
    std::fs::write(&notes, "notes").unwrap();

    let output = ws.smctl(&["worktree", "remove", "demo"]);
    assert!(!output.status.success(), "{}", text(&output));
    assert!(notes.exists(), "the file was deleted");
    assert!(ws.set().join("one").exists());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("notes"),
        "{}",
        text(&output)
    );

    let output = ws.smctl(&["worktree", "remove", "demo", "--force"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(!ws.set().exists());
}

#[test]
fn a_worktree_git_refuses_to_remove_keeps_its_folder() {
    let ws = Fixture::new();
    let locked = ws.set().join("two");
    git(
        &ws.root.path().join("two"),
        &["worktree", "lock", locked.to_str().unwrap()],
    );
    std::fs::write(locked.join("unsaved.txt"), "work").unwrap();

    let output = ws.smctl(&["worktree", "remove", "demo", "--force"]);
    assert!(!output.status.success(), "{}", text(&output));
    assert!(
        locked.join("unsaved.txt").exists(),
        "the folder was deleted"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("two"), "{stderr}");
    assert!(stderr.contains("locked"), "{stderr}");
}

#[test]
fn a_repo_registered_at_the_root_is_protected_too() {
    let ws = Fixture::new();
    let root = ws.root.path();
    git(root, &["-c", "init.defaultBranch=main", "init", "-q"]);
    std::fs::write(root.join("tracked.txt"), "tracked").unwrap();
    git(root, &["add", "tracked.txt"]);
    git(root, &["commit", "-q", "-m", "init"]);
    std::fs::write(
        root.join(".smctl/workspace.toml"),
        "[workspace]\nname = \"ws\"\n\n[[repos]]\nname = \"root\"\nurl = \"unused\"\n\
         path = \".\"\ndefault_branch = \"main\"\n",
    )
    .unwrap();
    let output = ws.smctl(&["worktree", "add", "solo"]);
    assert!(output.status.success(), "{}", text(&output));
    let set = root.join(".worktrees/solo");
    let unsaved = set.join("unsaved.txt");
    std::fs::write(&unsaved, "work").unwrap();

    let output = ws.smctl(&["worktree", "remove", "solo"]);
    assert!(!output.status.success(), "{}", text(&output));
    assert!(unsaved.exists(), "unsaved work was deleted");

    std::fs::remove_file(&unsaved).unwrap();
    let output = ws.smctl(&["worktree", "remove", "solo"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(!set.exists());
}

#[test]
fn a_repo_path_with_parent_components_is_recognized() {
    let ws = Fixture::new();
    let root = ws.root.path();
    std::fs::create_dir(root.join("nested")).unwrap();
    std::fs::rename(root.join("one"), root.join("nested/one")).unwrap();
    std::fs::write(
        root.join(".smctl/workspace.toml"),
        "[workspace]\nname = \"ws\"\n\n[[repos]]\nname = \"one\"\nurl = \"unused\"\n\
         path = \"nested/../nested/one\"\ndefault_branch = \"main\"\n",
    )
    .unwrap();
    let output = ws.smctl(&["worktree", "add", "dots"]);
    assert!(output.status.success(), "{}", text(&output));
    let set = root.join(".worktrees/dots");
    assert!(set.join("nested/one").exists());

    let stray = set.join("nested/notes.txt");
    std::fs::write(&stray, "notes").unwrap();
    let output = ws.smctl(&["worktree", "remove", "dots"]);
    assert!(!output.status.success(), "{}", text(&output));
    assert!(stray.exists(), "the file was deleted");

    std::fs::remove_file(&stray).unwrap();
    let output = ws.smctl(&["worktree", "remove", "dots"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(!set.exists());
}

#[test]
fn done_stops_when_the_worktree_has_uncommitted_changes() {
    let ws = Fixture::new();
    let worktree = ws.set().join("two");
    git(
        &worktree,
        &["commit", "-q", "--allow-empty", "-m", "feature work"],
    );
    std::fs::write(worktree.join("unsaved.txt"), "work").unwrap();

    let output = ws.smctl(&["done", "demo"]);
    assert!(!output.status.success(), "{}", text(&output));
    assert!(
        worktree.join("unsaved.txt").exists(),
        "unsaved work was deleted"
    );
    let develop = || {
        git(
            &ws.root.path().join("two"),
            &["log", "--format=%s", "develop"],
        )
    };
    assert!(
        !develop().contains("feature work"),
        "the feature was merged"
    );

    // Once the work is committed, the same command goes through.
    git(&worktree, &["add", "."]);
    git(&worktree, &["commit", "-q", "-m", "saved"]);
    let output = ws.smctl(&["done", "demo"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(!ws.set().exists());
    assert!(develop().contains("saved"));
}

#[test]
fn done_works_without_a_worktree_set() {
    let ws = Fixture::new();
    assert!(ws.smctl(&["worktree", "remove", "demo"]).status.success());

    let output = ws.smctl(&["done", "demo"]);
    assert!(output.status.success(), "{}", text(&output));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("finished feature 'demo'"), "{stdout}");
    assert!(!stdout.contains("worktree"), "{stdout}");
}

#[test]
fn status_lists_a_repo_it_cannot_read_and_fails() {
    let ws = Fixture::new();
    std::fs::remove_dir_all(ws.root.path().join("two")).unwrap();

    let output = ws.smctl(&["workspace", "status", "--json"]);
    assert_eq!(output.status.code(), Some(4), "{}", text(&output));
    let repos: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(repos.as_array().unwrap().len(), 2, "{repos}");
    assert_eq!(repos[0]["name"], "one");
    assert_eq!(repos[0]["clean"], true);
    assert_eq!(repos[1]["name"], "two");
    assert!(
        repos[1]["error"]
            .as_str()
            .unwrap()
            .contains("failed to open git repo"),
        "{repos}"
    );

    let output = ws.smctl(&["workspace", "status"]);
    assert_eq!(output.status.code(), Some(4), "{}", text(&output));
    assert!(String::from_utf8_lossy(&output.stdout).contains("one"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("two"));
}
