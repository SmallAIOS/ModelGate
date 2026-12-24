//! Integration tests for smctl-workspace using real git repositories.

use std::path::Path;

use smctl_workspace::worktree;
use smctl_workspace::{WorkspaceManifest, add_repo, init_workspace, remove_repo, repo_status};

/// Initialize a git repo at `repo_path` with `main` as the default branch and
/// `user.email`/`user.name` configured locally. Makes library-internal git
/// operations (merge, commit) work on CI runners that have no global
/// gitconfig. `init.defaultBranch=main` keeps git from creating a stray
/// `master` before `checkout -b main`.
fn init_repo(repo_path: &Path) {
    let cmds: &[&[&str]] = &[
        &["git", "-c", "init.defaultBranch=main", "init"],
        &["git", "config", "user.email", "test@test.com"],
        &["git", "config", "user.name", "Test"],
    ];
    for cmd in cmds {
        let output = std::process::Command::new(cmd[0])
            .args(&cmd[1..])
            .current_dir(repo_path)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{} failed: {}",
            cmd.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// Create a bare git repo and a clone of it within the workspace root.
fn setup_git_repo(root: &Path, name: &str) -> String {
    let bare_dir = root.join(format!("{name}.git"));
    std::fs::create_dir_all(&bare_dir).unwrap();

    // Init bare repo with `main` as the default branch. Without this override
    // the bare's unborn HEAD resolves to whatever the host's `init.defaultBranch`
    // is — `master` on most CI runners — which means the later clone inherits
    // `master`, the initial commit lands on `master`, and `git push origin main`
    // then fails with "src refspec main does not match any".
    let output = std::process::Command::new("git")
        .args(["-c", "init.defaultBranch=main", "init", "--bare"])
        .current_dir(&bare_dir)
        .output()
        .unwrap();
    assert!(output.status.success(), "git init --bare failed");

    // Clone into workspace
    let output = std::process::Command::new("git")
        .args([
            "clone",
            bare_dir.to_str().unwrap(),
            root.join(name).to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git clone failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    // Configure user.email / user.name locally on the clone. The commit below
    // also passes them via `-c` for belt-and-suspenders, but local config
    // lets any library-internal git invocations inherit them too.
    let repo_path = root.join(name);
    for cmd in &[
        &["git", "config", "user.email", "test@test.com"][..],
        &["git", "config", "user.name", "Test"][..],
    ] {
        let output = std::process::Command::new(cmd[0])
            .args(&cmd[1..])
            .current_dir(&repo_path)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{} failed: {}",
            cmd.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    // Create initial commit so HEAD exists
    std::fs::write(repo_path.join("README.md"), "# Test\n").unwrap();

    let cmds: &[&[&str]] = &[
        &["git", "add", "."],
        &[
            "git",
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@test.com",
            "commit",
            "-m",
            "init",
        ],
        &["git", "push", "origin", "main"],
    ];
    for cmd in cmds {
        let output = std::process::Command::new(cmd[0])
            .args(&cmd[1..])
            .current_dir(&repo_path)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{} failed: {}",
            cmd.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    bare_dir.to_str().unwrap().to_string()
}

#[test]
fn test_workspace_init_creates_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = init_workspace(dir.path(), "test-ws").unwrap();

    assert_eq!(manifest.workspace.name, "test-ws");
    assert!(dir.path().join(".smctl/workspace.toml").exists());

    // Load it back
    let loaded = WorkspaceManifest::load_from_root(dir.path()).unwrap();
    assert_eq!(loaded.workspace.name, "test-ws");
    assert!(loaded.repos.is_empty());
}

#[test]
fn test_workspace_add_remove_repo() {
    let dir = tempfile::tempdir().unwrap();
    let mut manifest = init_workspace(dir.path(), "test-ws").unwrap();

    add_repo(
        &mut manifest,
        "repo-a",
        "https://example.com/a",
        Some("repo-a"),
    )
    .unwrap();
    assert_eq!(manifest.repos.len(), 1);
    assert!(manifest.find_repo("repo-a").is_some());

    add_repo(&mut manifest, "repo-b", "https://example.com/b", None).unwrap();
    assert_eq!(manifest.repos.len(), 2);

    // Duplicate should fail
    assert!(add_repo(&mut manifest, "repo-a", "https://example.com/a2", None).is_err());

    // Save and reload
    manifest.save_to_root(dir.path()).unwrap();
    let loaded = WorkspaceManifest::load_from_root(dir.path()).unwrap();
    assert_eq!(loaded.repos.len(), 2);

    // Remove
    remove_repo(&mut manifest, "repo-b").unwrap();
    assert_eq!(manifest.repos.len(), 1);

    // Remove non-existent should fail
    assert!(remove_repo(&mut manifest, "nope").is_err());
}

#[test]
fn test_workspace_repo_status_with_real_git() {
    let dir = tempfile::tempdir().unwrap();
    let bare_url = setup_git_repo(dir.path(), "my-repo");

    let mut manifest = init_workspace(dir.path(), "status-test").unwrap();
    add_repo(&mut manifest, "my-repo", &bare_url, Some("my-repo")).unwrap();

    let status = repo_status(dir.path(), manifest.find_repo("my-repo").unwrap()).unwrap();
    assert_eq!(status.name, "my-repo");
    assert_eq!(status.branch, "main");
    assert!(status.clean);
    assert_eq!(status.modified_files, 0);

    // Dirty the repo
    std::fs::write(dir.path().join("my-repo/dirty.txt"), "dirty").unwrap();
    let status = repo_status(dir.path(), manifest.find_repo("my-repo").unwrap()).unwrap();
    assert!(!status.clean);
    assert!(status.modified_files > 0);
}

#[test]
fn test_workspace_manifest_roundtrip_with_all_configs() {
    let dir = tempfile::tempdir().unwrap();
    let mut manifest = init_workspace(dir.path(), "full-ws").unwrap();

    add_repo(
        &mut manifest,
        "alpha",
        "https://example.com/alpha",
        Some("alpha"),
    )
    .unwrap();
    add_repo(
        &mut manifest,
        "beta",
        "https://example.com/beta",
        Some("beta"),
    )
    .unwrap();

    // Set custom flow config
    manifest.flow.feature_prefix = "feat/".to_string();
    manifest.flow.develop_branch = "dev".to_string();

    manifest.save_to_root(dir.path()).unwrap();
    let loaded = WorkspaceManifest::load_from_root(dir.path()).unwrap();

    assert_eq!(loaded.flow.feature_prefix, "feat/");
    assert_eq!(loaded.flow.develop_branch, "dev");
    assert_eq!(loaded.repos.len(), 2);
    assert_eq!(loaded.repo_names(), vec!["alpha", "beta"]);
}

/// Helper: set up a workspace with a real git repo for worktree tests.
fn setup_worktree_workspace(root: &Path) -> WorkspaceManifest {
    let repo_path = root.join("my-repo");
    std::fs::create_dir_all(&repo_path).unwrap();
    init_repo(&repo_path);

    std::fs::write(repo_path.join("README.md"), "# Test\n").unwrap();
    let cmds: &[&[&str]] = &[
        &["git", "add", "."],
        &[
            "git",
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@test.com",
            "commit",
            "-m",
            "init",
        ],
    ];
    for cmd in cmds {
        std::process::Command::new(cmd[0])
            .args(&cmd[1..])
            .current_dir(&repo_path)
            .output()
            .unwrap();
    }

    let toml = r#"
[workspace]
name = "wt-test"

[[repos]]
name = "my-repo"
url = "file:///tmp/fake"
path = "my-repo"
"#;
    WorkspaceManifest::parse(toml).unwrap()
}

#[test]
fn test_worktree_add_list_remove_lifecycle() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = setup_worktree_workspace(dir.path());

    // Add a worktree set
    let infos =
        worktree::add_worktree(dir.path(), &manifest, "feature-x", None, "feature/x").unwrap();
    assert_eq!(infos.len(), 1);
    assert!(infos[0].exists);
    assert_eq!(infos[0].branch, "feature/x");

    // List should find it
    let sets = worktree::list_worktrees(dir.path(), &manifest).unwrap();
    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0].name, "feature-x");
    assert!(sets[0].worktrees[0].exists);

    // The worktree path should exist and be a valid git repo
    let wt_path = dir
        .path()
        .join(&manifest.worktree.base_dir)
        .join("feature-x")
        .join("my-repo");
    assert!(wt_path.exists());
    let wt_repo = git2::Repository::open(&wt_path).unwrap();
    let head = wt_repo.head().unwrap();
    assert_eq!(head.shorthand().unwrap(), "feature/x");

    // Remove the worktree set
    worktree::remove_worktree(dir.path(), &manifest, "feature-x", false).unwrap();

    // List should be empty
    let sets = worktree::list_worktrees(dir.path(), &manifest).unwrap();
    assert!(sets.is_empty());
}

#[test]
fn test_worktree_remove_nonexistent_fails() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = setup_worktree_workspace(dir.path());

    assert!(worktree::remove_worktree(dir.path(), &manifest, "nope", false).is_err());
}

#[test]
fn test_worktree_path() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = setup_worktree_workspace(dir.path());

    worktree::add_worktree(dir.path(), &manifest, "wt-path-test", None, "feature/path").unwrap();

    let path = worktree::worktree_path(dir.path(), &manifest, "wt-path-test").unwrap();
    assert!(path.exists());

    // Non-existent should fail
    assert!(worktree::worktree_path(dir.path(), &manifest, "nope").is_err());
}

// ── Status accuracy ──────────────────────────────────────────────────

/// Run git in `repo` with a commit identity, and require success.
fn git(repo: &Path, args: &[&str]) {
    let output = std::process::Command::new("git")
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
}

fn commit_file(repo: &Path, file: &str) {
    std::fs::write(repo.join(file), file).unwrap();
    git(repo, &["add", file]);
    git(repo, &["commit", "-m", file]);
}

/// A workspace with one cloned repo whose `main` tracks `origin/main`.
fn status_fixture() -> (tempfile::TempDir, WorkspaceManifest) {
    let dir = tempfile::tempdir().unwrap();
    let bare_url = setup_git_repo(dir.path(), "my-repo");
    git(
        &dir.path().join("my-repo"),
        &["branch", "--set-upstream-to=origin/main", "main"],
    );
    let mut manifest = init_workspace(dir.path(), "status-test").unwrap();
    add_repo(&mut manifest, "my-repo", &bare_url, Some("my-repo")).unwrap();
    (dir, manifest)
}

#[test]
fn status_counts_commits_ahead_of_and_behind_upstream() {
    let (dir, manifest) = status_fixture();
    let repo = dir.path().join("my-repo");
    let status = || repo_status(dir.path(), manifest.find_repo("my-repo").unwrap()).unwrap();

    let in_sync = status();
    assert_eq!(in_sync.upstream.as_deref(), Some("origin/main"));
    assert_eq!((in_sync.ahead, in_sync.behind), (0, 0));

    // One commit lands upstream that local `main` does not have.
    git(&repo, &["checkout", "-q", "-b", "other", "origin/main"]);
    commit_file(&repo, "upstream.txt");
    git(&repo, &["push", "-q", "origin", "other:main"]);
    git(&repo, &["checkout", "-q", "main"]);
    // Two local commits that upstream does not have.
    commit_file(&repo, "one.txt");
    commit_file(&repo, "two.txt");

    let diverged = status();
    assert_eq!((diverged.ahead, diverged.behind), (2, 1));
    assert!(diverged.clean, "commits do not make the tree dirty");
}

#[test]
fn status_without_upstream_reports_none() {
    let (dir, manifest) = status_fixture();
    let repo = dir.path().join("my-repo");
    let status = || repo_status(dir.path(), manifest.find_repo("my-repo").unwrap()).unwrap();

    // `--no-track` keeps this independent of `branch.autoSetupMerge`.
    git(&repo, &["checkout", "-q", "--no-track", "-b", "local-only"]);
    commit_file(&repo, "local.txt");
    let local_only = status();
    assert_eq!(local_only.branch, "local-only");
    assert_eq!(local_only.upstream, None);
    assert_eq!((local_only.ahead, local_only.behind), (0, 0));

    git(&repo, &["checkout", "-q", "--detach"]);
    let detached = status();
    assert_eq!(detached.upstream, None);
    assert_eq!((detached.ahead, detached.behind), (0, 0));
}

/// `git push -u <url>` and `gh pr checkout` of a fork record a URL where a
/// remote name is expected. Git treats that as no upstream.
#[test]
fn status_survives_an_upstream_it_cannot_resolve() {
    let (dir, manifest) = status_fixture();
    let repo = dir.path().join("my-repo");
    git(
        &repo,
        &[
            "config",
            "branch.main.remote",
            "https://example.invalid/x.git",
        ],
    );

    let status = repo_status(dir.path(), manifest.find_repo("my-repo").unwrap()).unwrap();
    assert_eq!(status.branch, "main");
    assert!(status.clean);
    assert_eq!(status.upstream, None);
    assert_eq!((status.ahead, status.behind), (0, 0));
}

/// `origin/HEAD` is a symbolic ref that points at `origin/main`.
#[test]
fn status_follows_a_symbolic_upstream() {
    let (dir, manifest) = status_fixture();
    let repo = dir.path().join("my-repo");
    git(&repo, &["remote", "set-head", "origin", "main"]);
    git(&repo, &["config", "branch.main.merge", "refs/heads/HEAD"]);
    commit_file(&repo, "one.txt");

    let status = repo_status(dir.path(), manifest.find_repo("my-repo").unwrap()).unwrap();
    assert_eq!(status.upstream.as_deref(), Some("origin/HEAD"));
    assert_eq!((status.ahead, status.behind), (1, 0));
}

#[test]
fn status_leaves_out_ignored_files() {
    let (dir, manifest) = status_fixture();
    let repo = dir.path().join("my-repo");
    let status = || repo_status(dir.path(), manifest.find_repo("my-repo").unwrap()).unwrap();

    std::fs::write(repo.join(".gitignore"), "target/\n").unwrap();
    git(&repo, &["add", ".gitignore"]);
    git(&repo, &["commit", "-m", "ignore build output"]);
    std::fs::create_dir(repo.join("target")).unwrap();
    std::fs::write(repo.join("target/out.bin"), "built").unwrap();

    let ignored_only = status();
    assert!(
        ignored_only.clean,
        "ignored files must not make a repo dirty"
    );
    assert_eq!(ignored_only.modified_files, 0);

    // Untracked files still count, one by one.
    std::fs::create_dir(repo.join("notes")).unwrap();
    std::fs::write(repo.join("notes/a.txt"), "a").unwrap();
    std::fs::write(repo.join("notes/b.txt"), "b").unwrap();
    let untracked = status();
    assert!(!untracked.clean);
    assert_eq!(untracked.modified_files, 2);
}
