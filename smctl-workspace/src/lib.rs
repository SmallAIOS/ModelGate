use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// A workspace manifest (.smctl/workspace.toml).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceManifest {
    pub workspace: WorkspaceConfig,
    #[serde(default)]
    pub repos: Vec<RepoConfig>,
    #[serde(default)]
    pub flow: FlowConfig,
    #[serde(default)]
    pub worktree: WorktreeConfig,
    #[serde(default)]
    pub spec: SpecConfig,
    /// Optional `[logging]` table. When absent, callers use the same
    /// defaults as the CLI: stderr only, INFO level, `local0` facility.
    /// Declared in `openspec/changes/archive/2026-04-24-smctl-logging-v1/specs/logging.md`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logging: Option<LoggingManifestSection>,

    /// Optional `[gate]` table. When absent, callers use the
    /// smctl-gate defaults (`http://localhost:8080`, 30s timeout).
    /// Declared in `openspec/specs/smctl-gate/spec.md`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate: Option<GateManifestSection>,

    /// Optional `[verify]` table. Declares per-verifier source roots
    /// and gating thresholds. Each subsection (`policy`, `model`,
    /// `proof`, `protocol`) is independently optional. When absent,
    /// `smctl verify <verb>` reports "no sources configured".
    /// Declared in `openspec/specs/smctl-verify/spec.md`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify: Option<VerifyManifestSection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceConfig {
    pub name: String,
    #[serde(default = "default_root")]
    pub root: String,
}

fn default_root() -> String {
    ".".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoConfig {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default = "default_branch")]
    pub default_branch: String,
    /// If true, this repo is where smctl lives.
    #[serde(default)]
    pub smctl_home: bool,
    /// Build command for this repo.
    #[serde(default)]
    pub build_cmd: Option<String>,
    /// Test command for this repo.
    #[serde(default)]
    pub test_cmd: Option<String>,
    /// Clean command for this repo.
    #[serde(default)]
    pub clean_cmd: Option<String>,
    /// Repos this repo depends on (for build ordering).
    #[serde(default)]
    pub depends_on: Vec<String>,
}

fn default_branch() -> String {
    "main".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowConfig {
    #[serde(default = "default_main_branch")]
    pub main_branch: String,
    #[serde(default = "default_develop_branch")]
    pub develop_branch: String,
    #[serde(default = "default_feature_prefix")]
    pub feature_prefix: String,
    #[serde(default = "default_release_prefix")]
    pub release_prefix: String,
    #[serde(default = "default_hotfix_prefix")]
    pub hotfix_prefix: String,
}

fn default_main_branch() -> String {
    "main".to_string()
}
fn default_develop_branch() -> String {
    "develop".to_string()
}
fn default_feature_prefix() -> String {
    "feature/".to_string()
}
fn default_release_prefix() -> String {
    "release/".to_string()
}
fn default_hotfix_prefix() -> String {
    "hotfix/".to_string()
}

impl Default for FlowConfig {
    fn default() -> Self {
        Self {
            main_branch: default_main_branch(),
            develop_branch: default_develop_branch(),
            feature_prefix: default_feature_prefix(),
            release_prefix: default_release_prefix(),
            hotfix_prefix: default_hotfix_prefix(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorktreeConfig {
    #[serde(default = "default_worktree_base")]
    pub base_dir: String,
}

fn default_worktree_base() -> String {
    ".worktrees".to_string()
}

impl Default for WorktreeConfig {
    fn default() -> Self {
        Self {
            base_dir: default_worktree_base(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecConfig {
    #[serde(default = "default_openspec_dir")]
    pub openspec_dir: String,
}

fn default_openspec_dir() -> String {
    "openspec".to_string()
}

impl Default for SpecConfig {
    fn default() -> Self {
        Self {
            openspec_dir: default_openspec_dir(),
        }
    }
}

/// The `[logging]` section of `workspace.toml`.
///
/// All fields are optional. When absent, each maps to its default:
///
/// - `transports` — `["stderr"]`
/// - `level` — `"info"`
/// - `facility` — `"local0"` (numeric `16`)
/// - `file` — unset
///
/// Facility names are validated at parse time. Only names from the
/// spec's facility table are accepted (`daemon`, `local0` through
/// `local7`). Unknown names produce a parse error rather than a
/// silent fallback.
///
/// Precedence is resolved by the CLI: CLI flags > env vars > this
/// section > built-in defaults.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoggingManifestSection {
    /// Active transports. Each entry is one of `"stderr"`, `"file"`,
    /// `"syslog"`. Empty vector is equivalent to the default.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transports: Vec<String>,

    /// Path for the file transport. Only read when `transports`
    /// contains `"file"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,

    /// Syslog facility name (`"local0"`..`"local7"` or `"daemon"`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_facility"
    )]
    pub facility: Option<String>,

    /// Minimum severity: `"error"`, `"warn"`, `"info"`, `"debug"`,
    /// `"trace"`. Case-insensitive at parse time in the CLI resolver.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
}

/// The `[gate]` section of `workspace.toml`.
///
/// Both fields are optional. When unset, the defaults in
/// `smctl_gate::GateConfig::default()` apply. Precedence is resolved by
/// the CLI: CLI flags / env vars (`MODELGATE_URL`) > this section >
/// built-in defaults.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateManifestSection {
    /// ModelGate endpoint URL (e.g. `"http://localhost:8080"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,

    /// Request timeout in seconds for all gate operations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u64>,
}

/// The `[verify]` section of `workspace.toml`.
///
/// Each subsection (`policy`, `model`, `proof`, `protocol`) is
/// independently optional. The CLI consults the subsection that
/// matches the chosen `smctl verify <verb>` and ignores the rest.
///
/// Field names per subsection match the natural domain vocabulary:
/// `sources` for Cedar policies, `specs` for TLA+ and SPIN, `roots`
/// for Lean 4 (which builds whole projects, not single files). Each
/// subsection rejects unknown fields so typos surface at parse time.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifyManifestSection {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<PolicyVerifierSection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelVerifierSection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof: Option<ProofVerifierSection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocol: Option<ProtocolVerifierSection>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyVerifierSection {
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default = "default_verify_fail_on")]
    pub fail_on: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelVerifierSection {
    #[serde(default)]
    pub specs: Vec<String>,
    #[serde(default = "default_verify_fail_on")]
    pub fail_on: String,
    /// Path to `tla2tools.jar` for the `java -jar` fallback when no
    /// `tlc` binary is on PATH. Relative paths resolve against the
    /// workspace root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jar: Option<String>,
    /// TLC worker thread count. Omitted means `-workers auto`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workers: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProofVerifierSection {
    #[serde(default)]
    pub roots: Vec<String>,
    #[serde(default = "default_verify_fail_on")]
    pub fail_on: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProtocolVerifierSection {
    #[serde(default)]
    pub specs: Vec<String>,
    #[serde(default = "default_verify_fail_on")]
    pub fail_on: String,
}

fn default_verify_fail_on() -> String {
    "any".to_string()
}

/// Map a facility name from the spec's table to its RFC 5424 numeric
/// code. Returns `None` for unknown names. Exposed so the CLI
/// precedence resolver can translate the manifest value without
/// re-implementing the table.
pub fn facility_code(name: &str) -> Option<u8> {
    match name {
        "daemon" => Some(3),
        "local0" => Some(16),
        "local1" => Some(17),
        "local2" => Some(18),
        "local3" => Some(19),
        "local4" => Some(20),
        "local5" => Some(21),
        "local6" => Some(22),
        "local7" => Some(23),
        _ => None,
    }
}

fn deserialize_facility<'de, D>(de: D) -> std::result::Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error as _;
    let opt: Option<String> = Option::deserialize(de)?;
    if let Some(ref name) = opt
        && facility_code(name).is_none()
    {
        return Err(D::Error::custom(format!(
            "unknown facility '{name}'; expected one of daemon, local0..local7"
        )));
    }
    Ok(opt)
}

impl RepoConfig {
    /// Effective local path for this repo within the workspace.
    pub fn local_path(&self) -> &str {
        self.path.as_deref().unwrap_or(&self.name)
    }
}

impl WorkspaceManifest {
    /// Parse a workspace manifest from a TOML string.
    pub fn parse(s: &str) -> Result<Self> {
        toml::from_str(s).context("failed to parse workspace.toml")
    }

    /// Load a workspace manifest from a file path.
    pub fn load(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path).context("failed to read workspace.toml")?;
        Self::parse(&content)
    }

    /// Load from the workspace root (looks for .smctl/workspace.toml).
    pub fn load_from_root(root: &Path) -> Result<Self> {
        let path = root.join(".smctl").join("workspace.toml");
        Self::load(&path)
    }

    /// Save workspace manifest to disk.
    pub fn save(&self, path: &Path) -> Result<()> {
        let content = toml::to_string_pretty(self).context("failed to serialize workspace.toml")?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, content)?;
        Ok(())
    }

    /// Save to the workspace root (.smctl/workspace.toml).
    pub fn save_to_root(&self, root: &Path) -> Result<()> {
        let path = root.join(".smctl").join("workspace.toml");
        self.save(&path)
    }

    /// Find a repo by name.
    pub fn find_repo(&self, name: &str) -> Option<&RepoConfig> {
        self.repos.iter().find(|r| r.name == name)
    }

    /// Get all repo names.
    pub fn repo_names(&self) -> Vec<&str> {
        self.repos.iter().map(|r| r.name.as_str()).collect()
    }
}

/// Repo status information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoStatus {
    pub name: String,
    pub branch: String,
    pub clean: bool,
    /// Upstream of the current branch, such as `origin/main`. `None` when the
    /// branch has no upstream or HEAD is detached.
    #[serde(default)]
    pub upstream: Option<String>,
    /// Commits the branch has that the local copy of its upstream lacks.
    pub ahead: usize,
    /// Commits the local copy of its upstream has that the branch lacks.
    pub behind: usize,
    pub modified_files: usize,
}

/// Initialize a new workspace at the given path.
pub fn init_workspace(root: &Path, name: &str) -> Result<WorkspaceManifest> {
    let smctl_dir = root.join(".smctl");
    std::fs::create_dir_all(&smctl_dir).context("failed to create .smctl directory")?;

    let manifest = WorkspaceManifest {
        workspace: WorkspaceConfig {
            name: name.to_string(),
            root: ".".to_string(),
        },
        repos: Vec::new(),
        flow: FlowConfig::default(),
        worktree: WorktreeConfig::default(),
        spec: SpecConfig::default(),
        logging: None,
        gate: None,
        verify: None,
    };

    manifest.save_to_root(root)?;
    tracing::info!("initialized workspace '{}' at {}", name, root.display());
    Ok(manifest)
}

/// Add a repo to the workspace manifest.
pub fn add_repo(
    manifest: &mut WorkspaceManifest,
    name: &str,
    url: &str,
    path: Option<&str>,
) -> Result<()> {
    if manifest.find_repo(name).is_some() {
        anyhow::bail!(
            "repo '{name}' already exists in workspace. The add was rejected to avoid overwriting config. Run `smctl workspace remove {name}` first, or choose a different name."
        );
    }

    manifest.repos.push(RepoConfig {
        name: name.to_string(),
        url: url.to_string(),
        path: path.map(|s| s.to_string()),
        default_branch: "main".to_string(),
        smctl_home: false,
        build_cmd: None,
        test_cmd: None,
        clean_cmd: None,
        depends_on: Vec::new(),
    });

    tracing::info!("added repo '{name}' to workspace");
    Ok(())
}

/// Remove a repo from the workspace manifest.
pub fn remove_repo(manifest: &mut WorkspaceManifest, name: &str) -> Result<()> {
    let len = manifest.repos.len();
    manifest.repos.retain(|r| r.name != name);
    if manifest.repos.len() == len {
        anyhow::bail!(
            "repo '{name}' not found in workspace. The remove had no target to act on. Run `smctl workspace status` to list configured repos."
        );
    }
    tracing::info!("removed repo '{name}' from workspace");
    Ok(())
}

/// Get status for a single repo.
pub fn repo_status(root: &Path, repo: &RepoConfig) -> Result<RepoStatus> {
    let repo_path = root.join(repo.local_path());
    let git_repo = git2::Repository::open(&repo_path)
        .with_context(|| format!("failed to open git repo at {}", repo_path.display()))?;

    let head = git_repo.head().context("failed to get HEAD")?;
    let branch = head.shorthand().unwrap_or("detached").to_string();

    // Count what `git status` lists: untracked files one by one, and no
    // ignored files.
    let mut options = git2::StatusOptions::new();
    options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false);
    let statuses = git_repo
        .statuses(Some(&mut options))
        .context("failed to get git status")?;

    let modified_files = statuses.len();
    let clean = modified_files == 0;

    let (upstream, ahead, behind) = match upstream_divergence(&git_repo, &head)
        .with_context(|| format!("failed to compare {branch} with its upstream"))?
    {
        Some((name, ahead, behind)) => (Some(name), ahead, behind),
        None => (None, 0, 0),
    };

    Ok(RepoStatus {
        name: repo.name.clone(),
        branch,
        clean,
        upstream,
        ahead,
        behind,
        modified_files,
    })
}

/// One repo's entry in a workspace status report.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StatusEntry {
    Read(RepoStatus),
    /// The status could not be read.
    Failed {
        name: String,
        error: String,
    },
}

/// Status of every registered repo, in manifest order.
pub fn workspace_status(root: &Path, manifest: &WorkspaceManifest) -> Vec<StatusEntry> {
    manifest
        .repos
        .iter()
        .map(|repo| match repo_status(root, repo) {
            Ok(status) => StatusEntry::Read(status),
            Err(e) => StatusEntry::Failed {
                name: repo.name.clone(),
                error: format!("{e:#}"),
            },
        })
        .collect()
}

/// Name of the current branch's upstream, and how many commits the branch is
/// ahead of and behind it. `None` when HEAD is detached or the branch has no
/// upstream that can be resolved, which is also what `git status` shows then.
/// Reads local refs only: `git fetch` brings the upstream copy up to date.
fn upstream_divergence(
    git_repo: &git2::Repository,
    head: &git2::Reference<'_>,
) -> Result<Option<(String, usize, usize)>> {
    if !head.is_branch() {
        return Ok(None);
    }
    // A name that is not UTF-8 cannot be looked up or reported.
    let Ok(name) = head.shorthand() else {
        return Ok(None);
    };
    // Fails when no upstream is configured, when its remote-tracking ref is
    // missing, and when the configured remote is a URL rather than a name.
    let upstream = match git_repo
        .find_branch(name, git2::BranchType::Local)
        .and_then(|branch| branch.upstream())
    {
        Ok(upstream) => upstream,
        Err(e) => {
            tracing::debug!("no usable upstream for {name}: {e}");
            return Ok(None);
        }
    };
    // Peel instead of reading the target: an upstream such as `origin/HEAD` is
    // a symbolic ref and has no target of its own.
    let (Ok(local), Ok(remote), Ok(upstream_name)) = (
        head.peel_to_commit(),
        upstream.get().peel_to_commit(),
        upstream.name(),
    ) else {
        return Ok(None);
    };
    let (ahead, behind) = git_repo.graph_ahead_behind(local.id(), remote.id())?;
    Ok(Some((upstream_name.to_string(), ahead, behind)))
}

/// Variables through which git can be pointed at a repo other than the one in
/// the current directory. Git sets several of them when it runs a hook. This
/// is `git rev-parse --local-env-vars` without the two that carry `git -c`
/// settings, which do not select a repo.
const GIT_REPO_ENV: &[&str] = &[
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_CONFIG",
    "GIT_DIR",
    "GIT_GRAFT_FILE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
    "GIT_REPLACE_REF_BASE",
    "GIT_SHALLOW_FILE",
    "GIT_WORK_TREE",
];

/// Start a git command that acts on the repo at `repo_path`, and on no other.
///
/// Every git command smctl runs must start here. Git follows `GIT_DIR` in
/// preference to the current directory, so a command that only sets the
/// directory would act on the hook's repo when smctl runs inside a git hook.
pub fn git_command(repo_path: &Path) -> std::process::Command {
    let mut command = std::process::Command::new("git");
    command.current_dir(repo_path);
    for var in GIT_REPO_ENV {
        command.env_remove(var);
    }
    // Stop git from searching parent directories. If `repo_path` is not a
    // repo, the command must fail instead of acting on a repo that contains it.
    if let Ok(path) = repo_path.canonicalize()
        && let Some(parent) = path.parent()
    {
        command.env("GIT_CEILING_DIRECTORIES", parent);
    }
    command
}

// ── Worktree management (merged from smctl-worktree) ────────────────

pub mod worktree {
    use std::path::{Path, PathBuf};

    use anyhow::{Context, Result};
    use serde::{Deserialize, Serialize};

    use crate::{RepoConfig, WorkspaceManifest};

    /// A set of linked worktrees across repos.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct WorktreeSet {
        pub name: String,
        pub worktrees: Vec<WorktreeInfo>,
    }

    /// Info about a single worktree.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct WorktreeInfo {
        pub repo_name: String,
        pub branch: String,
        pub path: PathBuf,
        pub exists: bool,
    }

    /// List all worktree sets in the workspace.
    pub fn list_worktrees(root: &Path, manifest: &WorkspaceManifest) -> Result<Vec<WorktreeSet>> {
        let base = root.join(&manifest.worktree.base_dir);
        let mut sets = Vec::new();

        if !base.exists() {
            return Ok(sets);
        }

        let entries = std::fs::read_dir(&base).context("failed to read worktree base dir")?;
        for entry in entries {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let mut worktrees = Vec::new();

            for repo in &manifest.repos {
                let wt_path = base.join(&name).join(repo.local_path());
                let exists = wt_path.exists();
                let branch = if exists {
                    read_worktree_branch(&wt_path).unwrap_or_default()
                } else {
                    String::new()
                };
                worktrees.push(WorktreeInfo {
                    repo_name: repo.name.clone(),
                    branch,
                    path: wt_path,
                    exists,
                });
            }

            if worktrees.iter().any(|w| w.exists) {
                sets.push(WorktreeSet { name, worktrees });
            }
        }

        Ok(sets)
    }

    /// Folder of the worktree set `name`, whether or not it exists.
    ///
    /// Rejects a name that would lead outside the worktree folder, such as
    /// `..`, an absolute path, or an empty name.
    pub fn set_dir(root: &Path, manifest: &WorkspaceManifest, name: &str) -> Result<PathBuf> {
        let base_dir = root.join(&manifest.worktree.base_dir);
        let inside = Path::new(name)
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)));
        if name.is_empty() || !inside {
            anyhow::bail!(
                "'{name}' is not a valid worktree set name. A set is a folder inside {}, and this name leads somewhere else, so nothing was changed. Run `smctl worktree list` to see the names in use.",
                base_dir.display()
            );
        }
        Ok(base_dir.join(name))
    }

    /// Add linked worktrees for a feature across specified repos.
    pub fn add_worktree(
        root: &Path,
        manifest: &WorkspaceManifest,
        name: &str,
        repos: Option<&[String]>,
        branch: &str,
    ) -> Result<Vec<WorktreeInfo>> {
        let base = set_dir(root, manifest, name)?;
        std::fs::create_dir_all(&base).context("failed to create worktree directory")?;

        let target_repos: Vec<_> = match repos {
            Some(names) => manifest
                .repos
                .iter()
                .filter(|r| names.iter().any(|n| n == &r.name))
                .collect(),
            None => manifest.repos.iter().collect(),
        };

        let mut infos = Vec::new();
        for repo in &target_repos {
            let repo_path = root.join(repo.local_path());
            let wt_path = base.join(repo.local_path());

            let result = crate::git_command(&repo_path)
                .args(["worktree", "add", wt_path.to_str().unwrap(), "-b", branch])
                .output()
                .context("failed to run git worktree add")?;

            if !result.status.success() {
                // Try without -b if branch already exists
                let result = crate::git_command(&repo_path)
                    .args(["worktree", "add", wt_path.to_str().unwrap(), branch])
                    .output()
                    .context("failed to run git worktree add")?;

                if !result.status.success() {
                    let stderr = String::from_utf8_lossy(&result.stderr);
                    anyhow::bail!(
                        "failed to add worktree for {} at {}: {}. Git refused the worktree creation, so no worktree set was produced. Inspect existing worktrees with `smctl worktree list`, then retry or remove the stale entry with `smctl worktree remove <name>`.",
                        repo.name,
                        wt_path.display(),
                        stderr.trim()
                    );
                }
            }

            infos.push(WorktreeInfo {
                repo_name: repo.name.clone(),
                branch: branch.to_string(),
                path: wt_path,
                exists: true,
            });
        }

        tracing::info!("added worktree set '{name}' for {} repos", infos.len());
        Ok(infos)
    }

    /// Remove a worktree set.
    ///
    /// Without `force`, removes nothing when a worktree has uncommitted
    /// changes or submodules, or the set holds files that belong to no repo.
    /// Keeps the folder of any worktree git refuses to remove, and returns an
    /// error.
    pub fn remove_worktree(
        root: &Path,
        manifest: &WorkspaceManifest,
        name: &str,
        force: bool,
    ) -> Result<()> {
        let base = set_dir(root, manifest, name)?;
        if !base.exists() {
            anyhow::bail!(
                "worktree set '{name}' does not exist. The remove had no target to act on. Run `smctl worktree list` to see active worktree sets, or create one with `smctl worktree add {name}`."
            );
        }

        let worktree_dir = root.join(&manifest.worktree.base_dir);
        let is_link = base
            .ancestors()
            .take_while(|dir| *dir != worktree_dir)
            .any(Path::is_symlink);
        // Resolve paths: the workspace path may be relative, and a repo may be
        // registered as `a/../a/repo`.
        let base = base
            .canonicalize()
            .with_context(|| format!("failed to resolve {}", base.display()))?;
        let worktree_dir = worktree_dir.canonicalize()?;
        let root_dir = root.canonicalize()?;
        let checkouts: Vec<PathBuf> = manifest
            .repos
            .iter()
            .filter_map(|repo| root.join(repo.local_path()).canonicalize().ok())
            .collect();
        // Deleting this folder must never reach the workspace's own files: not
        // a checkout or a folder inside one, unless all sets are kept there.
        let config_dir = root_dir.join(".smctl");
        let is_protected = checkouts.iter().chain([&root_dir, &config_dir]).any(|dir| {
            dir.starts_with(&base) || (base.starts_with(dir) && !worktree_dir.starts_with(dir))
        });
        if is_link || is_protected || base == worktree_dir || !base.starts_with(&worktree_dir) {
            anyhow::bail!(
                "'{name}' is not a worktree set that smctl can remove. It is a link, or {} is part of the workspace itself, so nothing was removed. Check `base_dir` in `.smctl/workspace.toml`, then run `smctl worktree list` to see the sets in use.",
                base.display()
            );
        }
        let mut worktrees: Vec<(&RepoConfig, PathBuf)> = manifest
            .repos
            .iter()
            .map(|repo| (repo, base.join(repo.local_path())))
            // A linked worktree has a `.git` file. Without one, the folder is a
            // parent of other worktrees, or not a worktree at all.
            .filter(|(_, path)| path.join(".git").is_file())
            .filter_map(|(repo, path)| Some((repo, path.canonicalize().ok()?)))
            // A repo registered by absolute path resolves to its own checkout.
            .filter(|(_, path)| !checkouts.contains(path))
            // A link may lead to a worktree that belongs to another set.
            .filter(|(repo, path)| {
                path.starts_with(&base)
                    || !path.starts_with(&worktree_dir)
                    || !base.join(repo.local_path()).is_symlink()
            })
            .collect();
        // Remove nested worktrees before the ones that contain them, because
        // removing the outer one deletes the inner one's folder.
        worktrees.sort_by_key(|(_, path)| std::cmp::Reverse(path.components().count()));

        // Check the whole set first, so a refusal never leaves it half removed.
        let known: Vec<&Path> = worktrees.iter().map(|(_, path)| path.as_path()).collect();
        if let Some(path) = find_other_worktree(&base, &known)? {
            anyhow::bail!(
                "'{name}' holds a worktree that is not part of this set: {}. Deleting its folder would bypass git, so nothing was removed. If it belongs to another set, run `smctl worktree remove` with that set's name. Otherwise run `git worktree remove {}` in its repo.",
                path.display(),
                path.display()
            );
        }
        let mut locked = Vec::new();
        for (repo, path) in &worktrees {
            match git_dir(path) {
                Ok(dir) if dir.join("locked").exists() => locked.push((repo, path)),
                Ok(_) => {}
                Err(e) => anyhow::bail!(
                    "git cannot read the worktree of {} in set '{name}': {e:#}. Its link to the repo may be broken, for example because the repo moved, so nothing was removed. Run `git -C {} worktree repair {}`, then run `smctl worktree remove {name}`. If the repo was cloned again, save any work and delete {} by hand.",
                    repo.name,
                    root.join(repo.local_path()).display(),
                    path.display(),
                    path.display()
                ),
            }
        }
        if let Some((repo, path)) = locked.first() {
            anyhow::bail!(
                "worktree set '{name}' has locked worktrees: {}. Git does not remove a locked worktree, so nothing was removed. Run `git -C {} worktree unlock {}`, then run `smctl worktree remove {name}`.",
                locked
                    .iter()
                    .map(|(repo, _)| repo.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                root.join(repo.local_path()).display(),
                path.display()
            );
        }
        if !force {
            let mut problems = Vec::new();
            for (repo, path) in &worktrees {
                match has_uncommitted_changes(path) {
                    Ok(true) => problems.push(format!("{} has uncommitted changes", repo.name)),
                    Ok(false) if has_submodules(path) => problems.push(format!(
                        "{} contains submodules, which git removes only with --force",
                        repo.name
                    )),
                    Ok(false) => {}
                    Err(e) => problems.push(format!("{} cannot be checked ({e:#})", repo.name)),
                }
            }
            let mut paths: Vec<PathBuf> = worktrees.iter().map(|(_, path)| path.clone()).collect();
            // A clone at a repo's path is not a worktree, and a repo that
            // contains it may ignore it.
            for repo in &manifest.repos {
                let path = base.join(repo.local_path());
                if path.starts_with(&base) && path.join(".git").is_dir() {
                    problems.push(format!("{} is a separate clone", repo.name));
                    paths.extend(path.canonicalize());
                }
            }
            for path in files_outside_worktrees(&base, &paths)? {
                let path = path.strip_prefix(&base).unwrap_or(&path);
                problems.push(format!("{} belongs to no repo", path.display()));
            }
            if !problems.is_empty() {
                anyhow::bail!(
                    "worktree set '{name}' may hold work that removing it would delete: {}. Nothing was removed. Commit or move the work in {}, then run `smctl worktree remove {name}`. To delete it instead, run `smctl worktree remove {name} --force`.",
                    problems.join("; "),
                    base.display()
                );
            }
        }

        let mut refused = Vec::new();
        let mut kept: Vec<&Path> = Vec::new();
        for (repo, path) in &worktrees {
            if kept.iter().any(|inner| inner.starts_with(path)) {
                refused.push(format!(
                    "{} (it contains a worktree that was kept)",
                    repo.name
                ));
                kept.push(path);
                continue;
            }
            let mut command = crate::git_command(&root.join(repo.local_path()));
            command.args(["worktree", "remove"]);
            if force {
                command.arg("--force");
            }
            let reason = match command.arg(path).output() {
                Ok(output) if output.status.success() => continue,
                Ok(output) => String::from_utf8_lossy(&output.stderr).trim().to_string(),
                Err(e) => e.to_string(),
            };
            refused.push(format!("{} ({reason})", repo.name));
            kept.push(path);
        }
        if !refused.is_empty() {
            anyhow::bail!(
                "git did not remove every worktree in set '{name}': {}. The folders of those worktrees were kept. Fix the cause in {}, then run `smctl worktree remove {name}`.",
                refused.join("; "),
                base.display()
            );
        }

        // Every worktree is gone. What is left is empty folders, and files that
        // `--force` covers.
        if base.exists() {
            std::fs::remove_dir_all(&base)
                .with_context(|| format!("failed to delete {}", base.display()))?;
        }

        tracing::info!("removed worktree set '{name}'");
        Ok(())
    }

    /// First linked worktree at or under `dir` that is not in `known`. Does not
    /// look inside other worktrees or clones, whose submodules look the same.
    fn find_other_worktree(dir: &Path, known: &[&Path]) -> Result<Option<PathBuf>> {
        if known.contains(&dir) || dir.join(".git").is_dir() {
            return Ok(None);
        }
        if dir.join(".git").is_file() {
            return Ok(Some(dir.to_path_buf()));
        }
        for entry in
            std::fs::read_dir(dir).with_context(|| format!("failed to read {}", dir.display()))?
        {
            let entry = entry?;
            if entry.file_type()?.is_dir()
                && let Some(found) = find_other_worktree(&entry.path(), known)?
            {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// Run a git query in a worktree and return its stdout.
    fn git_stdout(path: &Path, args: &[&str]) -> Result<String> {
        let output = crate::git_command(path)
            .args(args)
            .output()
            .with_context(|| format!("failed to run git {}", args.join(" ")))?;
        if !output.status.success() {
            anyhow::bail!("{}", String::from_utf8_lossy(&output.stderr).trim());
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// Where git keeps its own data about a worktree.
    fn git_dir(path: &Path) -> Result<PathBuf> {
        let dir = git_stdout(path, &["rev-parse", "--absolute-git-dir"])?;
        Ok(PathBuf::from(dir.trim_end_matches(['\r', '\n'])))
    }

    /// True when a worktree has changes that are not committed, including
    /// untracked files. Ignored files do not count.
    fn has_uncommitted_changes(path: &Path) -> Result<bool> {
        // `--untracked-files` is spelled out because `status.showUntrackedFiles
        // = no` would otherwise hide untracked files here, and in git's own
        // check when it removes a worktree.
        let status = git_stdout(
            path,
            &[
                "status",
                "--porcelain",
                "--untracked-files=normal",
                "--ignore-submodules=none",
            ],
        )?;
        Ok(!status.is_empty())
    }

    /// True when a worktree has initialized submodules, the same way git tests
    /// for them before it refuses to remove one.
    fn has_submodules(path: &Path) -> bool {
        git_dir(path)
            .and_then(|dir| Ok(std::fs::read_dir(dir.join("modules"))?))
            .is_ok_and(|mut entries| entries.next().is_some())
    }

    /// Entries under `dir` that hold files but belong to no worktree. Skips
    /// empty folders, and `.DS_Store`, which Finder adds to folders it opens.
    fn files_outside_worktrees(dir: &Path, worktrees: &[PathBuf]) -> Result<Vec<PathBuf>> {
        let mut found = Vec::new();
        // The worktree of a repo registered at `.` is the set folder itself.
        if worktrees.iter().any(|worktree| worktree == dir) {
            return Ok(found);
        }
        for entry in
            std::fs::read_dir(dir).with_context(|| format!("failed to read {}", dir.display()))?
        {
            let entry = entry?;
            let path = entry.path();
            // A worktree may have been moved and a link left in its place.
            let is_worktree = path
                .canonicalize()
                .is_ok_and(|target| worktrees.contains(&target));
            if is_worktree || entry.file_name() == ".DS_Store" {
                continue;
            }
            if !entry.file_type()?.is_dir() {
                found.push(path);
                continue;
            }
            let inside = files_outside_worktrees(&path, worktrees)?;
            if worktrees.iter().any(|worktree| worktree.starts_with(&path)) {
                found.extend(inside);
            } else if !inside.is_empty() {
                found.push(path);
            }
        }
        found.sort();
        Ok(found)
    }

    /// Get the path to a worktree set (for shell integration / `cd`).
    pub fn worktree_path(root: &Path, manifest: &WorkspaceManifest, name: &str) -> Result<PathBuf> {
        let base = set_dir(root, manifest, name)?;
        if !base.exists() {
            anyhow::bail!(
                "worktree set '{name}' does not exist. The path lookup has no worktree to return. Run `smctl worktree list` to see active worktree sets, or create one with `smctl worktree add {name}`."
            );
        }
        Ok(base)
    }

    /// Read the current branch of a worktree by examining its .git file.
    fn read_worktree_branch(path: &Path) -> Result<String> {
        let repo = git2::Repository::open(path)?;
        let head = repo.head()?;
        Ok(head.shorthand().unwrap_or("detached").to_string())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn test_list_empty_worktrees() {
            let dir = tempfile::tempdir().unwrap();
            let manifest = crate::WorkspaceManifest::parse(
                r#"
                [workspace]
                name = "test"
                "#,
            )
            .unwrap();

            let result = list_worktrees(dir.path(), &manifest).unwrap();
            assert!(result.is_empty());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_TOML: &str = r#"
[workspace]
name = "test-workspace"

[[repos]]
name = "SmallAIOS"
url = "https://github.com/SmallAIOS/SmallAIOS"
path = "smallaios"
default_branch = "main"

[[repos]]
name = "ModelGate"
url = "https://github.com/SmallAIOS/ModelGate"
default_branch = "main"
smctl_home = true
depends_on = ["SmallAIOS"]
"#;

    #[test]
    fn test_parse_workspace_manifest() {
        let manifest = WorkspaceManifest::parse(SAMPLE_TOML).unwrap();
        assert_eq!(manifest.workspace.name, "test-workspace");
        assert_eq!(manifest.repos.len(), 2);
        assert_eq!(manifest.repos[0].name, "SmallAIOS");
        assert_eq!(manifest.repos[0].local_path(), "smallaios");
        assert_eq!(manifest.repos[1].name, "ModelGate");
        assert!(manifest.repos[1].smctl_home);
        assert_eq!(manifest.repos[1].depends_on, vec!["SmallAIOS"]);
    }

    #[test]
    fn test_default_flow_config() {
        let flow = FlowConfig::default();
        assert_eq!(flow.main_branch, "main");
        assert_eq!(flow.develop_branch, "develop");
        assert_eq!(flow.feature_prefix, "feature/");
    }

    #[test]
    fn test_find_repo() {
        let manifest = WorkspaceManifest::parse(SAMPLE_TOML).unwrap();
        assert!(manifest.find_repo("SmallAIOS").is_some());
        assert!(manifest.find_repo("NonExistent").is_none());
    }

    #[test]
    fn test_add_remove_repo() {
        let mut manifest = WorkspaceManifest::parse(SAMPLE_TOML).unwrap();
        add_repo(&mut manifest, "NewRepo", "https://example.com/new", None).unwrap();
        assert_eq!(manifest.repos.len(), 3);

        // Duplicate should fail
        assert!(add_repo(&mut manifest, "NewRepo", "https://example.com/new", None).is_err());

        remove_repo(&mut manifest, "NewRepo").unwrap();
        assert_eq!(manifest.repos.len(), 2);

        // Remove non-existent should fail
        assert!(remove_repo(&mut manifest, "NonExistent").is_err());
    }

    #[test]
    fn test_init_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = init_workspace(dir.path(), "test").unwrap();
        assert_eq!(manifest.workspace.name, "test");
        assert!(dir.path().join(".smctl/workspace.toml").exists());
    }

    #[test]
    fn test_roundtrip_save_load() {
        let dir = tempfile::tempdir().unwrap();
        let manifest = init_workspace(dir.path(), "roundtrip").unwrap();
        let loaded = WorkspaceManifest::load_from_root(dir.path()).unwrap();
        assert_eq!(loaded.workspace.name, manifest.workspace.name);
    }

    #[test]
    fn test_logging_section_parses() {
        let toml_text = r#"
[workspace]
name = "log-ws"

[logging]
transports = ["stderr", "file"]
file = "/var/log/smctl.log"
facility = "local2"
level = "debug"
"#;
        let manifest = WorkspaceManifest::parse(toml_text).unwrap();
        let logging = manifest.logging.expect("logging section present");
        assert_eq!(logging.transports, vec!["stderr", "file"]);
        assert_eq!(
            logging.file.as_deref(),
            Some(Path::new("/var/log/smctl.log"))
        );
        assert_eq!(logging.facility.as_deref(), Some("local2"));
        assert_eq!(logging.level.as_deref(), Some("debug"));
    }

    #[test]
    fn test_logging_section_absent_is_none() {
        let toml_text = r#"
[workspace]
name = "no-log"
"#;
        let manifest = WorkspaceManifest::parse(toml_text).unwrap();
        assert!(manifest.logging.is_none());
    }

    #[test]
    fn test_logging_section_rejects_unknown_facility() {
        let toml_text = r#"
[workspace]
name = "bad-facility"

[logging]
facility = "kern"
"#;
        let err = WorkspaceManifest::parse(toml_text).unwrap_err();
        let msg = format!("{err:#}");
        assert!(
            msg.contains("kern"),
            "error should cite the bad name: {msg}"
        );
    }

    #[test]
    fn test_gate_section_parses() {
        let toml_text = r#"
[workspace]
name = "gate-ws"

[gate]
url = "http://gate.internal:9000"
timeout_secs = 120
"#;
        let manifest = WorkspaceManifest::parse(toml_text).unwrap();
        let gate = manifest.gate.expect("gate section present");
        assert_eq!(gate.url.as_deref(), Some("http://gate.internal:9000"));
        assert_eq!(gate.timeout_secs, Some(120));
    }

    #[test]
    fn test_gate_section_absent_is_none() {
        let toml_text = r#"
[workspace]
name = "no-gate"
"#;
        let manifest = WorkspaceManifest::parse(toml_text).unwrap();
        assert!(manifest.gate.is_none());
    }

    #[test]
    fn test_gate_section_rejects_unknown_fields() {
        let toml_text = r#"
[workspace]
name = "strict-gate"

[gate]
url = "http://x:8080"
bogus = "nope"
"#;
        let err = WorkspaceManifest::parse(toml_text).unwrap_err();
        let msg = format!("{err:#}");
        assert!(
            msg.contains("bogus"),
            "error should cite the unknown key: {msg}"
        );
    }

    #[test]
    fn test_verify_section_parses_all_subsections() {
        let toml_text = r#"
[workspace]
name = "verify-ws"

[verify.policy]
sources = ["security/policies/*.cedar"]
fail_on = "any"

[verify.model]
specs = ["formal/tla/*.tla"]
fail_on = "error"

[verify.proof]
roots = ["formal/lean"]
fail_on = "any"

[verify.protocol]
specs = ["formal/spin/*.pml"]
fail_on = "any"
"#;
        let manifest = WorkspaceManifest::parse(toml_text).unwrap();
        let v = manifest.verify.expect("verify section present");

        let policy = v.policy.expect("policy");
        assert_eq!(
            policy.sources,
            vec!["security/policies/*.cedar".to_string()]
        );
        assert_eq!(policy.fail_on, "any");

        let model = v.model.expect("model");
        assert_eq!(model.specs, vec!["formal/tla/*.tla".to_string()]);
        assert_eq!(model.fail_on, "error");

        let proof = v.proof.expect("proof");
        assert_eq!(proof.roots, vec!["formal/lean".to_string()]);

        let protocol = v.protocol.expect("protocol");
        assert_eq!(protocol.specs, vec!["formal/spin/*.pml".to_string()]);
    }

    #[test]
    fn test_verify_model_jar_and_workers_parse() {
        let toml_text = r#"
[workspace]
name = "verify-ws"

[verify.model]
specs = ["formal/tla/*.tla"]
jar = "tools/tla2tools.jar"
workers = 4
"#;
        let manifest = WorkspaceManifest::parse(toml_text).unwrap();
        let model = manifest.verify.unwrap().model.unwrap();
        assert_eq!(model.jar.as_deref(), Some("tools/tla2tools.jar"));
        assert_eq!(model.workers, Some(4));
    }

    #[test]
    fn test_verify_model_jar_and_workers_default_to_none() {
        let toml_text = r#"
[workspace]
name = "verify-ws"

[verify.model]
specs = ["formal/tla/*.tla"]
"#;
        let manifest = WorkspaceManifest::parse(toml_text).unwrap();
        let model = manifest.verify.unwrap().model.unwrap();
        assert_eq!(model.jar, None);
        assert_eq!(model.workers, None);
    }

    #[test]
    fn test_verify_model_jar_typo_fails_at_parse_time() {
        let toml_text = r#"
[workspace]
name = "verify-ws"

[verify.model]
specs = ["formal/tla/*.tla"]
jars = ["oops.jar"]
"#;
        let err = WorkspaceManifest::parse(toml_text).unwrap_err();
        let msg = format!("{err:#}");
        assert!(
            msg.contains("jars"),
            "error should cite the unknown field: {msg}"
        );
    }

    #[test]
    fn test_verify_section_absent_is_none() {
        let toml_text = r#"
[workspace]
name = "no-verify"
"#;
        let manifest = WorkspaceManifest::parse(toml_text).unwrap();
        assert!(manifest.verify.is_none());
    }

    #[test]
    fn test_verify_section_only_one_subsection_others_default_to_none() {
        let toml_text = r#"
[workspace]
name = "policy-only"

[verify.policy]
sources = ["a/*.cedar"]
"#;
        let manifest = WorkspaceManifest::parse(toml_text).unwrap();
        let v = manifest.verify.unwrap();
        assert!(v.policy.is_some());
        assert!(v.model.is_none());
        assert!(v.proof.is_none());
        assert!(v.protocol.is_none());
    }

    #[test]
    fn test_verify_section_rejects_unknown_subsection() {
        let toml_text = r#"
[workspace]
name = "strict-verify"

[verify.bogus]
sources = ["x"]
"#;
        let err = WorkspaceManifest::parse(toml_text).unwrap_err();
        let msg = format!("{err:#}");
        assert!(
            msg.contains("bogus"),
            "error should cite the unknown subsection: {msg}"
        );
    }

    #[test]
    fn test_verify_section_rejects_unknown_field_within_subsection() {
        let toml_text = r#"
[workspace]
name = "strict-verify"

[verify.policy]
sources = ["a"]
nonsense = true
"#;
        let err = WorkspaceManifest::parse(toml_text).unwrap_err();
        let msg = format!("{err:#}");
        assert!(
            msg.contains("nonsense"),
            "error should cite the unknown field: {msg}"
        );
    }

    #[test]
    fn test_verify_section_default_fail_on_is_any() {
        let toml_text = r#"
[workspace]
name = "minimal"

[verify.policy]
sources = ["a"]
"#;
        let manifest = WorkspaceManifest::parse(toml_text).unwrap();
        let policy = manifest.verify.unwrap().policy.unwrap();
        assert_eq!(policy.fail_on, "any");
    }

    #[test]
    fn test_facility_code_mapping() {
        assert_eq!(facility_code("daemon"), Some(3));
        assert_eq!(facility_code("local0"), Some(16));
        assert_eq!(facility_code("local7"), Some(23));
        assert_eq!(facility_code("kern"), None);
        assert_eq!(facility_code("local8"), None);
    }

    #[test]
    fn test_logging_section_roundtrip_save_load() {
        let dir = tempfile::tempdir().unwrap();
        let mut manifest = init_workspace(dir.path(), "roundtrip-logging").unwrap();
        manifest.logging = Some(LoggingManifestSection {
            transports: vec!["stderr".to_string(), "syslog".to_string()],
            file: Some(PathBuf::from("/tmp/smctl.log")),
            facility: Some("local3".to_string()),
            level: Some("warn".to_string()),
        });
        manifest.save_to_root(dir.path()).unwrap();

        let loaded = WorkspaceManifest::load_from_root(dir.path()).unwrap();
        let logging = loaded.logging.expect("logging section persisted");
        assert_eq!(logging.transports, vec!["stderr", "syslog"]);
        assert_eq!(logging.file.as_deref(), Some(Path::new("/tmp/smctl.log")));
        assert_eq!(logging.facility.as_deref(), Some("local3"));
        assert_eq!(logging.level.as_deref(), Some("warn"));
    }
}
