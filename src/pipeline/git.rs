//! Git-backed source resolution: clone URL construction,
//! shallow-clone-to-tempdir, and the dispatch from [`InstallSource`]
//! variants to the local install pipeline.
//!
//! Authentication: upskill never injects credentials into clone URLs.
//! Clones use the bare `https://<host>/...` URL and rely entirely on
//! git's own configuration — credential helpers (keychain, manager),
//! `url.<base>.insteadOf` rewrites, and SSH. CI must supply credentials
//! through those same git mechanisms rather than an env-var token.

use anyhow::{Context, Result, anyhow};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use super::{InstallReport, install_from_local_path};
use crate::fetch;
use crate::source::{GitRepo, GithubRepo, InstallSource};

/// Install items from any supported source into `target`.
///
/// Dispatches on the source variant. All git-backed variants funnel
/// through [`install_from_git_url`]; the only difference is URL
/// construction.
///
/// - `LocalPath` — installs directly from the path on disk.
/// - `Github` — `https://github.com/<owner>/<repo>.git`.
/// - `Git` — `<url>.git`; the URL is stored verbatim on [`GitRepo`], so
///   any https git host (GitLab incl. self-hosted/subgroups, Bitbucket,
///   Gitea, …) works identically.
///
/// Authentication: clones use the bare URL and rely on git's own
/// configuration (credential helpers, `insteadOf` rewrites, SSH).
/// upskill does not resolve or inject tokens.
///
/// Every variant ends in [`install_from_local_path`], which applies the
/// plan against an empty lockfile and replaces existing files at the
/// planned paths: a reinstall through this function deletes no file.
pub fn install_from_source(
    source: &InstallSource,
    target: &Path,
    filter: Option<&crate::bundle::ResolvedItems>,
) -> Result<InstallReport> {
    match source {
        InstallSource::LocalPath(path) => install_from_local_path(path, target, filter),
        InstallSource::Github(repo) => install_from_github(repo, target, filter),
        InstallSource::Git(repo) => install_from_git(repo, target, filter),
    }
}

fn install_from_github(
    repo: &GithubRepo,
    target: &Path,
    filter: Option<&crate::bundle::ResolvedItems>,
) -> Result<InstallReport> {
    install_from_git_url(
        &github_clone_url(repo),
        repo.git_ref.as_deref(),
        repo.subfolder.as_deref(),
        &repo.owner,
        &repo.name,
        target,
        filter,
    )
}

fn install_from_git(
    repo: &GitRepo,
    target: &Path,
    filter: Option<&crate::bundle::ResolvedItems>,
) -> Result<InstallReport> {
    let (owner, name) = repo_display_parts(&repo.url);
    install_from_git_url(
        &git_clone_url(repo),
        repo.git_ref.as_deref(),
        repo.subfolder.as_deref(),
        owner,
        name,
        target,
        filter,
    )
}

/// The URL that a clone of `source` uses; `None` for a local path source.
pub(super) fn clone_url(source: &InstallSource) -> Option<String> {
    match source {
        InstallSource::LocalPath(_) => None,
        InstallSource::Github(repo) => Some(github_clone_url(repo)),
        InstallSource::Git(repo) => Some(git_clone_url(repo)),
    }
}

fn github_clone_url(repo: &GithubRepo) -> String {
    format!("https://github.com/{}/{}.git", repo.owner, repo.name)
}

fn git_clone_url(repo: &GitRepo) -> String {
    format!("{}.git", repo.url)
}

/// Split a bare remote URL into (prefix, last segment) for the
/// human-facing error messages in `fetch::resolve_subfolder`, which
/// formats them back as `{owner}/{name}` — reproducing the full URL.
fn repo_display_parts(url: &str) -> (&str, &str) {
    url.rsplit_once('/').unwrap_or(("", url))
}

static TEMPORARY_CLONES: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// Owns the temporary directory of a fetched git source and removes it on drop.
#[derive(Debug)]
pub struct TemporaryClone(PathBuf);

impl TemporaryClone {
    pub(super) fn new() -> std::io::Result<Self> {
        let dir = tempfile::tempdir()?.keep();
        TEMPORARY_CLONES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(dir.clone());
        Ok(Self(dir))
    }

    /// The temporary directory containing the clone.
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TemporaryClone {
    fn drop(&mut self) {
        let mut clones = TEMPORARY_CLONES
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let _ = std::fs::remove_dir_all(self.path());
        clones.remove(self.path());
    }
}

/// Removes all registered temporary clone directories and ignores errors.
///
/// Call before exiting the process while clone guards are still live.
pub fn remove_temporary_clones() {
    let clones = TEMPORARY_CLONES
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    for path in clones.iter() {
        let _ = std::fs::remove_dir_all(path);
    }
}

/// The result of [`fetch_ssot`].
pub struct FetchedSource {
    /// The on-disk SSOT root that callers walk for `skills/`, `rules/`,
    /// `agents/` subdirectories.
    pub root: PathBuf,
    /// The clone guard for git sources and `None`
    /// for local-path sources.
    pub guard: Option<TemporaryClone>,
    /// The commit that the clone resolved to (`git rev-parse HEAD`); `None`
    /// for a local path source.
    pub commit: Option<String>,
}

/// Resolve the SSOT root for a source, fetching when remote. See
/// [`FetchedSource`] for the returned fields.
///
/// Used by `prepare_install`, which fetches the source of every `add`
/// and of every source of `update`, and by the dependency resolvers of
/// `install.rs`, which fetch the source of a cross-source dependency
/// again when the install of the source that requires it resolves the
/// dependency. The library entry point
/// `install_from_git_url` fetches through its own path, so that it stays
/// one tempdir-scoped pass.
///
/// A local path that does not exist fails with a [`super::FetchFailed`]
/// (`source path <path> does not exist`), as a clone that fails does. So
/// `add` of a missing path writes nothing and exits 1, `update` skips the
/// source, and a dependency on a missing local-path source fails with
/// ``fetch requires source `<label>`: source path <path> does not exist``.
pub fn fetch_ssot(source: &InstallSource) -> Result<FetchedSource> {
    match source {
        InstallSource::LocalPath(p) if !p.exists() => Err(anyhow::Error::new(super::FetchFailed {
            message: format!("source path {} does not exist", p.display()),
        })),
        InstallSource::LocalPath(p) => Ok(FetchedSource {
            root: p.clone(),
            guard: None,
            commit: None,
        }),
        InstallSource::Github(repo) => clone_to_tempdir(
            &github_clone_url(repo),
            repo.git_ref.as_deref(),
            repo.subfolder.as_deref(),
            &repo.owner,
            &repo.name,
        ),
        InstallSource::Git(repo) => {
            let (owner, name) = repo_display_parts(&repo.url);
            clone_to_tempdir(
                &git_clone_url(repo),
                repo.git_ref.as_deref(),
                repo.subfolder.as_deref(),
                owner,
                name,
            )
        }
    }
}

fn clone_to_tempdir(
    url: &str,
    git_ref: Option<&str>,
    subfolder: Option<&str>,
    owner: &str,
    name: &str,
) -> Result<FetchedSource> {
    let tmp = TemporaryClone::new().context("create temp dir for clone")?;
    // A failed clone is a [`FetchFailed`], so that `update` can skip the
    // source. The text is unchanged.
    let fetch_failed = |e: String| {
        anyhow::Error::new(super::FetchFailed {
            message: format!("git clone {url}: {e}"),
        })
    };
    fetch::shallow_clone(url, git_ref, "clone", tmp.path(), subfolder).map_err(fetch_failed)?;
    let clone = tmp.path().join("clone");
    let commit = fetch::head_commit(&clone).map_err(fetch_failed)?;
    let root =
        fetch::resolve_subfolder(&clone, subfolder, owner, name).map_err(|e| anyhow!("{}", e))?;
    Ok(FetchedSource {
        root,
        guard: Some(tmp),
        commit: Some(commit),
    })
}

/// Shallow-clone `url` into a tempdir, resolve `subfolder` inside the clone,
/// and run the local install pipeline against the result. The tempdir is
/// removed on return regardless of outcome (RAII via `tempfile::TempDir`).
///
/// Public so callers can install from arbitrary git URLs (mirrors, local
/// `file://` clones) without going through
/// [`InstallSource`]. The high-level [`install_from_source`] is preferred
/// when an `InstallSource` already exists.
///
/// Like [`install_from_local_path`], it applies the plan against an empty
/// lockfile and replaces existing files at the planned paths: a reinstall
/// through this function deletes no file.
pub fn install_from_git_url(
    url: &str,
    git_ref: Option<&str>,
    subfolder: Option<&str>,
    owner: &str,
    name: &str,
    target: &Path,
    filter: Option<&crate::bundle::ResolvedItems>,
) -> Result<InstallReport> {
    let tmp = tempfile::tempdir().context("create temp dir for clone")?;
    fetch::shallow_clone(url, git_ref, "clone", tmp.path(), subfolder)
        .map_err(|e| anyhow!("git clone {}: {}", url, e))?;
    let source = fetch::resolve_subfolder(&tmp.path().join("clone"), subfolder, owner, name)
        .map_err(|e| anyhow!("{}", e))?;
    install_from_local_path(&source, target, filter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_clone_url_is_https_dot_git() {
        let repo = GithubRepo {
            owner: "driftsys".into(),
            name: "skills".into(),
            git_ref: None,
            subfolder: None,
        };
        assert_eq!(
            github_clone_url(&repo),
            "https://github.com/driftsys/skills.git"
        );
    }

    #[test]
    fn git_clone_url_appends_dot_git() {
        let repo = GitRepo {
            url: "https://gitlab.example.com/team/rules".into(),
            git_ref: None,
            subfolder: None,
        };
        assert_eq!(
            git_clone_url(&repo),
            "https://gitlab.example.com/team/rules.git"
        );
    }

    #[test]
    fn git_clone_url_preserves_deep_paths_and_ports() {
        let repo = GitRepo {
            url: "https://git.company.com:8443/partners/devex/process/seed".into(),
            git_ref: None,
            subfolder: None,
        };
        assert_eq!(
            git_clone_url(&repo),
            "https://git.company.com:8443/partners/devex/process/seed.git"
        );
    }

    #[test]
    fn repo_display_parts_splits_last_segment() {
        assert_eq!(
            repo_display_parts("https://gitlab.com/team/skills"),
            ("https://gitlab.com/team", "skills")
        );
    }

    #[test]
    fn a_missing_local_path_is_a_fetch_failure() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = InstallSource::LocalPath(tmp.path().join("missing"));
        let err = fetch_ssot(&missing)
            .context("fetch requires source `x`")
            .err()
            .expect("a missing local path must not be fetched");
        assert!(err.downcast_ref::<super::super::FetchFailed>().is_some());
        assert!(format!("{err:#}").contains("does not exist"), "{err:#}");
        let present = InstallSource::LocalPath(tmp.path().to_path_buf());
        assert!(fetch_ssot(&present).is_ok());
    }

    #[test]
    fn a_failed_clone_is_a_fetch_failure_with_the_same_text() {
        let tmp = tempfile::tempdir().unwrap();
        let url = format!("file://{}/missing", tmp.path().display());
        let err = clone_to_tempdir(&url, None, None, "o", "n")
            .err()
            .expect("the clone of a missing repository fails");
        assert!(err.downcast_ref::<super::super::FetchFailed>().is_some());
        assert!(
            err.to_string().starts_with(&format!("git clone {url}: ")),
            "{err}"
        );
    }
}
