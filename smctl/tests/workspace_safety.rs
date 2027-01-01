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

    /// Replace the manifest with one that registers `(name, path)` repos.
    fn register(&self, repos: &[(&str, &str)]) {
        let mut manifest = String::from("[workspace]\nname = \"ws\"\n");
        for (name, path) in repos {
            manifest.push_str(&format!(
                "\n[[repos]]\nname = \"{name}\"\nurl = \"unused\"\npath = \"{path}\"\n\
                 default_branch = \"main\"\n"
            ));
        }
        std::fs::write(self.root.path().join(".smctl/workspace.toml"), manifest).unwrap();
    }

    /// Make the workspace root a repo that ignores everything but one file.
    fn init_root_repo(&self) {
        let root = self.root.path();
        git(root, &["-c", "init.defaultBranch=main", "init", "-q"]);
        git(root, &["config", "user.name", "Test"]);
        git(root, &["config", "user.email", "test@test.com"]);
        std::fs::write(root.join(".gitignore"), "*\n!.gitignore\n").unwrap();
        git(root, &["add", ".gitignore"]);
        git(root, &["commit", "-q", "-m", "init"]);
        git(root, &["branch", "develop"]);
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

#[test]
fn done_works_when_the_set_has_no_worktree_for_a_root_repo() {
    let ws = Fixture::new();
    ws.init_root_repo();
    ws.register(&[("root", ".")]);
    // `feat` checks the branch out in the main checkout, so git cannot add a
    // worktree for it and the set folder stays empty.
    let output = ws.smctl(&["feat", "solo"]);
    assert!(output.status.success(), "{}", text(&output));
    let set = ws.root.path().join(".worktrees/solo");
    assert!(set.exists());

    let stray = set.join("notes.txt");
    std::fs::write(&stray, "notes").unwrap();
    let output = ws.smctl(&["done", "solo"]);
    assert!(!output.status.success(), "{}", text(&output));
    assert!(stray.exists(), "the file was deleted");

    std::fs::remove_file(&stray).unwrap();
    let output = ws.smctl(&["done", "solo"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(!set.exists());
}

#[test]
fn a_set_without_a_worktree_for_every_repo_can_be_removed() {
    let ws = Fixture::new();
    ws.init_root_repo();
    ws.register(&[("root", "."), ("two", "two")]);
    let output = ws.smctl(&["worktree", "add", "part", "--repos", "two"]);
    assert!(output.status.success(), "{}", text(&output));

    let output = ws.smctl(&["worktree", "remove", "part"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(!ws.root.path().join(".worktrees/part").exists());
}

#[test]
fn a_locked_worktree_inside_another_keeps_its_folder() {
    let ws = Fixture::new();
    ws.init_root_repo();
    ws.register(&[("root", "."), ("two", "two")]);
    let output = ws.smctl(&["worktree", "add", "nest"]);
    assert!(output.status.success(), "{}", text(&output));
    let set = ws.root.path().join(".worktrees/nest");
    let inner = set.join("two");
    let two = ws.root.path().join("two");
    git(&two, &["worktree", "lock", inner.to_str().unwrap()]);
    std::fs::write(inner.join("unsaved.txt"), "work").unwrap();

    for args in [
        &["worktree", "remove", "nest"][..],
        &["worktree", "remove", "nest", "--force"][..],
    ] {
        let output = ws.smctl(args);
        assert!(!output.status.success(), "{}", text(&output));
        assert!(inner.join("unsaved.txt").exists(), "the folder was deleted");
        assert!(set.join(".gitignore").exists(), "the set was half removed");
    }

    git(&two, &["worktree", "unlock", inner.to_str().unwrap()]);
    let output = ws.smctl(&["worktree", "remove", "nest", "--force"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(!set.exists());
}

#[test]
fn a_relative_workspace_path_works() {
    let ws = Fixture::new();
    let smctl = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_smctl"))
            .current_dir(ws.root.path())
            .args(["--workspace", "."])
            .args(args)
            .output()
            .unwrap()
    };
    let output = smctl(&["worktree", "remove", "demo"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(!ws.set().exists());

    let output = smctl(&["worktree", "add", "near"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(ws.root.path().join(".worktrees/near/one/.git").exists());
}

#[test]
fn a_worktree_with_submodules_is_named_before_anything_is_removed() {
    let ws = Fixture::new();
    let worktree = ws.set().join("two");
    let source = ws.root.path().join("one");
    git(
        &worktree,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "--quiet",
            "add",
            source.to_str().unwrap(),
            "sub",
        ],
    );
    git(&worktree, &["commit", "-q", "-m", "add submodule"]);

    let output = ws.smctl(&["worktree", "remove", "demo"]);
    assert!(!output.status.success(), "{}", text(&output));
    assert!(ws.set().join("one").exists(), "the set was half removed");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("two contains submodules"), "{stderr}");

    let output = ws.smctl(&["worktree", "remove", "demo", "--force"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(!ws.set().exists());
}

#[test]
fn empty_folders_do_not_block_removal() {
    let ws = Fixture::new();
    std::fs::create_dir(ws.root.path().join("extra")).unwrap();
    ws.register(&[("one", "extra/../one")]);
    let output = ws.smctl(&["worktree", "add", "dots"]);
    assert!(output.status.success(), "{}", text(&output));
    let set = ws.root.path().join(".worktrees/dots");
    std::fs::create_dir_all(set.join("extra/deeper")).unwrap();

    let output = ws.smctl(&["worktree", "remove", "dots"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(!set.exists());
}

#[cfg(unix)]
#[test]
fn a_symlinked_worktree_is_recognized() {
    let ws = Fixture::new();
    let linked = ws.set().join("two");
    let moved = ws.root.path().join("moved");
    git(
        &ws.root.path().join("two"),
        &[
            "worktree",
            "move",
            linked.to_str().unwrap(),
            moved.to_str().unwrap(),
        ],
    );
    std::os::unix::fs::symlink(&moved, &linked).unwrap();

    std::fs::write(moved.join("unsaved.txt"), "work").unwrap();
    let output = ws.smctl(&["worktree", "remove", "demo"]);
    assert!(!output.status.success(), "{}", text(&output));
    assert!(moved.join("unsaved.txt").exists());

    std::fs::remove_file(moved.join("unsaved.txt")).unwrap();
    let output = ws.smctl(&["worktree", "remove", "demo"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(!ws.set().exists());
    assert!(!moved.exists());
}

#[test]
fn a_set_name_cannot_point_outside_the_worktree_folder() {
    let ws = Fixture::new();
    let root = ws.root.path();
    let unsaved = root.join("one/unsaved.txt");
    std::fs::write(&unsaved, "work").unwrap();
    let elsewhere = tempfile::tempdir().unwrap();

    for name in [
        "",
        ".",
        "..",
        "demo/..",
        "../one",
        elsewhere.path().to_str().unwrap(),
    ] {
        for args in [
            &["worktree", "remove", name, "--force"][..],
            &["worktree", "add", name][..],
            &["worktree", "cd", name][..],
            &["done", name][..],
        ] {
            let output = ws.smctl(args);
            assert!(!output.status.success(), "{args:?}: {}", text(&output));
            assert!(unsaved.exists(), "{args:?} deleted the main checkout");
            assert!(ws.set().join("two").exists(), "{args:?} deleted a set");
            assert!(elsewhere.path().exists(), "{args:?} deleted a folder");
        }
    }
}

#[test]
fn a_set_that_holds_a_main_checkout_is_never_removed() {
    let ws = Fixture::new();
    let root = ws.root.path();
    let manifest = root.join(".smctl/workspace.toml");
    let text_before = std::fs::read_to_string(&manifest).unwrap();
    // With this setting, the set name `one` is the main checkout of `one`.
    std::fs::write(
        &manifest,
        format!("{text_before}\n[worktree]\nbase_dir = \".\"\n"),
    )
    .unwrap();

    let output = ws.smctl(&["worktree", "remove", "one", "--force"]);
    assert!(!output.status.success(), "{}", text(&output));
    assert!(root.join("one/.git").exists(), "the checkout was deleted");
}

#[test]
fn a_clone_inside_a_set_is_not_deleted() {
    let ws = Fixture::new();
    ws.init_root_repo();
    ws.register(&[("root", "."), ("two", "two")]);
    let output = ws.smctl(&["worktree", "add", "mix", "--repos", "root"]);
    assert!(output.status.success(), "{}", text(&output));
    // The root repo ignores this folder, so its own status does not show it.
    let clone = ws.root.path().join(".worktrees/mix/two");
    git(
        ws.root.path(),
        &["clone", "-q", "two", clone.to_str().unwrap()],
    );

    let output = ws.smctl(&["worktree", "remove", "mix"]);
    assert!(!output.status.success(), "{}", text(&output));
    assert!(clone.exists(), "the clone was deleted");
}

#[test]
fn a_worktree_with_a_broken_link_gets_advice_that_works() {
    let ws = Fixture::new();
    let two = ws.root.path().join("two");
    let parked = ws.root.path().join("parked");
    std::fs::rename(&two, &parked).unwrap();

    for args in [
        &["worktree", "remove", "demo"][..],
        &["worktree", "remove", "demo", "--force"][..],
    ] {
        let output = ws.smctl(args);
        assert!(!output.status.success(), "{}", text(&output));
        assert!(ws.set().join("one").exists(), "the set was half removed");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("worktree repair"), "{stderr}");
        assert!(!stderr.contains("--force"), "{stderr}");
    }

    std::fs::rename(&parked, &two).unwrap();
    let output = ws.smctl(&["worktree", "remove", "demo"]);
    assert!(output.status.success(), "{}", text(&output));
}

#[test]
fn a_registered_checkout_that_is_itself_a_worktree_is_kept() {
    let ws = Fixture::new();
    let outside = tempfile::tempdir().unwrap();
    let checkout = outside.path().join("checkout");
    git(
        &ws.root.path().join("two"),
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            checkout.to_str().unwrap(),
        ],
    );
    ws.register(&[("one", "one"), ("two", checkout.to_str().unwrap())]);
    let output = ws.smctl(&["worktree", "add", "solo", "--repos", "one"]);
    assert!(output.status.success(), "{}", text(&output));

    let output = ws.smctl(&["worktree", "remove", "solo"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(checkout.exists(), "the registered checkout was removed");
}

#[test]
fn a_name_above_or_below_a_set_does_not_delete_its_worktrees() {
    let ws = Fixture::new();
    let output = ws.smctl(&["worktree", "add", "team/x"]);
    assert!(output.status.success(), "{}", text(&output));
    let team = ws.root.path().join(".worktrees/team");

    for (name, file) in [
        ("demo/two", ws.set().join("two/unsaved.txt")),
        ("team", team.join("x/two/unsaved.txt")),
    ] {
        std::fs::write(&file, "work").unwrap();
        let output = ws.smctl(&["worktree", "remove", name, "--force"]);
        assert!(!output.status.success(), "{}", text(&output));
        assert!(file.exists(), "`{name}` deleted unsaved work");
    }

    let output = ws.smctl(&["worktree", "remove", "team/x", "--force"]);
    assert!(output.status.success(), "{}", text(&output));
    let output = ws.smctl(&["worktree", "remove", "team"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(!team.exists());
}

#[test]
fn a_folder_inside_a_main_checkout_is_never_removed() {
    let ws = Fixture::new();
    let root = ws.root.path();
    let manifest = root.join(".smctl/workspace.toml");
    let text_before = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(
        &manifest,
        format!("{text_before}\n[worktree]\nbase_dir = \".\"\n"),
    )
    .unwrap();

    for name in ["one/.git", ".smctl"] {
        let output = ws.smctl(&["worktree", "remove", name, "--force"]);
        assert!(!output.status.success(), "{}", text(&output));
        assert!(root.join(name).exists(), "`{name}` was deleted");
    }
}

#[cfg(unix)]
#[test]
fn a_link_to_another_set_does_not_remove_that_set() {
    let ws = Fixture::new();
    let output = ws.smctl(&["worktree", "add", "real"]);
    assert!(output.status.success(), "{}", text(&output));
    let real = ws.root.path().join(".worktrees/real");

    // The whole set is a link.
    let alias = ws.root.path().join(".worktrees/alias");
    std::os::unix::fs::symlink(&real, &alias).unwrap();
    let output = ws.smctl(&["worktree", "remove", "alias", "--force"]);
    assert!(!output.status.success(), "{}", text(&output));
    assert!(real.join("two").exists(), "the other set was removed");

    // One worktree in the set is a link.
    let mixed = ws.root.path().join(".worktrees/mixed");
    std::fs::create_dir(&mixed).unwrap();
    std::os::unix::fs::symlink(real.join("two"), mixed.join("two")).unwrap();
    let output = ws.smctl(&["worktree", "remove", "mixed", "--force"]);
    assert!(output.status.success(), "{}", text(&output));
    assert!(!mixed.exists());
    assert!(real.join("two").exists(), "the other set was changed");
}
