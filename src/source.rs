use std::fmt;
use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GithubRepo {
    pub owner: String,
    pub name: String,
    pub git_ref: Option<String>,
    pub subfolder: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitRepo {
    /// Bare https remote without a trailing `.git`, e.g.
    /// `https://gitlab.example.com/group/sub/repo`. The host and path are
    /// opaque — any git host works; auth is git's job (config/helpers).
    pub url: String,
    pub git_ref: Option<String>,
    pub subfolder: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallSource {
    Github(GithubRepo),
    Git(GitRepo),
    LocalPath(PathBuf),
}

/// Stable, round-trippable string label for use in lockfiles, log lines,
/// and CLI output. Format mirrors what `parse_install_source` accepts:
///
/// - `github:<owner>/<name>[@<ref>][:<subfolder>]`
/// - `<url>[@<ref>][:<subfolder>]` — generic git source; the bare https
///   URL is its own label
/// - `local:<path>` (absolute when known, otherwise as-given)
impl fmt::Display for InstallSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InstallSource::Github(r) => write!(f, "github:{}/{}", r.owner, r.name)
                .and_then(|_| match &r.git_ref {
                    Some(g) => write!(f, "@{}", g),
                    None => Ok(()),
                })
                .and_then(|_| match &r.subfolder {
                    Some(s) => write!(f, ":{}", s),
                    None => Ok(()),
                }),
            InstallSource::Git(r) => {
                write!(f, "{}", r.url)?;
                if let Some(g) = &r.git_ref {
                    write!(f, "@{}", g)?;
                }
                if let Some(s) = &r.subfolder {
                    write!(f, ":{}", s)?;
                }
                Ok(())
            }
            InstallSource::LocalPath(p) => write!(f, "local:{}", p.display()),
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SourceParseError {
    #[error("source must be in owner/repo format")]
    InvalidFormat,
    #[error("owner and repo must be non-empty")]
    EmptySegment,
    #[error("subfolder path must be non-empty")]
    EmptySubfolder,
    #[error("ref must be non-empty")]
    EmptyRef,
    #[error(
        "the `gitlab:` shorthand was removed; use the full https URL instead, \
         e.g. https://gitlab.com/owner/repo"
    )]
    GitlabShorthandRemoved,
    #[error(
        "cannot decode historical GitLab source label: {reason}; reconcile this lockfile \
         source with a verified https:// URL, ref and subfolder before updating"
    )]
    InvalidLegacyGitlabLabel { reason: &'static str },
}

/// Resolve the running user's home directory.
///
/// Checks `HOME` first (standard on Unix, Git Bash, and WSL), then falls
/// back to `USERPROFILE` (the canonical home-directory variable on native
/// Windows). Returns `None` when neither variable is set.
pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

pub fn parse_install_source(source: &str) -> Result<InstallSource, SourceParseError> {
    // Relative local path: make it absolute (lexically) so two spellings of the
    // same directory (`./reg` and `/abs/reg`) collapse to one canonical
    // `local:` label and resolve identically as a dependency source (issue
    // #212).
    let relative = source == "." || source.starts_with("./") || source.starts_with("../");
    #[cfg(windows)]
    let relative = relative || source.starts_with(r".\") || source.starts_with(r"..\");
    if relative {
        return Ok(InstallSource::LocalPath(absolutize_local(source)));
    }
    #[cfg(windows)]
    if source.starts_with(r"\\?\") && std::path::Path::new(source).is_absolute() {
        return Ok(InstallSource::LocalPath(PathBuf::from(source)));
    }
    if source.starts_with('/') || is_windows_absolute(source) {
        return Ok(InstallSource::LocalPath(PathBuf::from(source)));
    }

    // `~/path` home expansion (`~` alone or `~/foo`). We don't support `~user`
    // — that needs platform-specific lookup and our use case is the running
    // user's own home only.
    if source == "~" || source.starts_with("~/") {
        if let Some(mut path) = home_dir() {
            if let Some(rest) = source.strip_prefix("~/") {
                path.push(rest);
            }
            return Ok(InstallSource::LocalPath(path));
        }
        // Neither HOME nor USERPROFILE set: fall through and let the path be
        // parsed verbatim. Downstream `LocalPath` handling will fail with a
        // useful filesystem error rather than a confusing parse error.
        return Ok(InstallSource::LocalPath(PathBuf::from(source)));
    }

    // The `gitlab:` / `gitlab+<host>:` shorthands were removed in favor of
    // full https URLs. Catch them explicitly so the error names the
    // replacement instead of falling through to a confusing
    // owner/repo parse error.
    if source.starts_with("gitlab:") || source.starts_with("gitlab+") {
        return Err(SourceParseError::GitlabShorthandRemoved);
    }

    // HTTPS URLs
    if let Some(rest) = source.strip_prefix("https://") {
        return parse_url_source(rest);
    }

    parse_github_source(source).map(InstallSource::Github)
}

/// Make a relative local path absolute lexically — joining the current
/// directory without touching the filesystem or resolving symlinks — so that
/// the same directory always yields one canonical `local:` label regardless of
/// how it was spelled (issue #212). Falls back to the path verbatim if the
/// current directory cannot be determined.
fn absolutize_local(path: &str) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| PathBuf::from(path))
}

/// Returns `true` if `s` looks like a Windows absolute path (e.g. `C:\foo`
/// or `D:/bar`). Checked on all platforms so that source labels round-trip
/// correctly even when a lockfile is shared across OSes.
fn is_windows_absolute(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
}

/// Parse a lockfile source label produced by the [`Display`](std::fmt::Display) impl back
/// into an [`InstallSource`]. The inverse of `Display::fmt` and the
/// counterpart to [`parse_install_source`], which accepts user-facing
/// shorthand instead of the canonical labels.
///
/// Recognised labels:
/// - `github:<owner>/<name>[@<ref>][:<subfolder>]`
/// - `https://<host>/<path>[@<ref>][:<subfolder>]` — generic git source
/// - `local:<path>` — absolute on round-trip; passed through verbatim
/// - Historical `gitlab:` / `gitlab+host:` labels — decode unambiguous state
///   into generic HTTPS sources; never accepted by [`parse_install_source`]
pub fn parse_install_source_label(label: &str) -> Result<InstallSource, SourceParseError> {
    if let Some(rest) = label.strip_prefix("local:") {
        return Ok(InstallSource::LocalPath(PathBuf::from(rest)));
    }
    if let Some(rest) = label.strip_prefix("github:") {
        return parse_github_source(rest).map(InstallSource::Github);
    }
    if let Some(rest) = label.strip_prefix("https://") {
        return parse_url_source(rest);
    }
    if label.starts_with("gitlab:") || label.starts_with("gitlab+") {
        return parse_legacy_gitlab_label(label);
    }
    Err(SourceParseError::InvalidFormat)
}

/// Decode persisted labels only. Validate the historical authority separately:
/// the permissive modern URL parser must not turn ambiguous state into a remote.
fn parse_legacy_gitlab_label(label: &str) -> Result<InstallSource, SourceParseError> {
    let invalid = |reason| SourceParseError::InvalidLegacyGitlabLabel { reason };
    let (hostname, authority, path) = if let Some(path) = label.strip_prefix("gitlab:") {
        ("gitlab.com", "gitlab.com", path)
    } else {
        let rest = label.strip_prefix("gitlab+").unwrap();
        let (hostname, after_host) = if rest.starts_with('[') {
            let (address, after) = rest
                .split_once(']')
                .ok_or_else(|| invalid("IPv6 authority requires closing brackets"))?;
            address[1..]
                .parse::<std::net::Ipv6Addr>()
                .map_err(|_| invalid("invalid bracketed IPv6 address"))?;
            let after = after
                .strip_prefix(':')
                .ok_or_else(|| invalid("expected a path or port delimiter after IPv6 brackets"))?;
            (&rest[..address.len() + 1], after)
        } else {
            rest.split_once(':')
                .ok_or_else(|| invalid("expected host:namespace/repository"))?
        };
        let (prefix, _) = after_host
            .split_once('/')
            .ok_or_else(|| invalid("expected namespace/repository after the authority"))?;
        // A second colon BEFORE the first path slash identifies a port.
        // Without it, even a numeric first namespace component is a path.
        let (authority, path) = if let Some((port, _)) = prefix.split_once(':') {
            if port.is_empty()
                || !port.chars().all(|c| c.is_ascii_digit())
                || !matches!(port.parse::<u16>(), Ok(1..=65535))
            {
                return Err(invalid(
                    "HTTPS port must contain decimal digits with a value in 1..=65535",
                ));
            }
            (
                &rest[..hostname.len() + 1 + port.len()],
                &after_host[port.len() + 1..],
            )
        } else {
            (hostname, after_host)
        };
        (hostname, authority, path)
    };
    if !hostname.starts_with('[')
        && !hostname.split('.').all(|part| {
            !part.is_empty()
                && part.starts_with(|c: char| c.is_ascii_alphanumeric())
                && part.ends_with(|c: char| c.is_ascii_alphanumeric())
                && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
    {
        return Err(invalid(
            "host must contain non-empty ASCII alphanumeric or hyphen labels, without credentials, schemes or whitespace",
        ));
    }

    let before_subfolder = path.split(':').next().unwrap();
    let repo_path = before_subfolder.split('@').next().unwrap();
    if !repo_path.contains('/') || repo_path.split('/').any(|s| s.trim().is_empty()) {
        return Err(invalid(
            "namespace and repository components must be non-empty",
        ));
    }
    let repo = parse_git_url(authority, path)
        .map_err(|_| invalid("invalid or empty ref, subfolder or repository"))?;
    if repo.url != format!("https://{authority}/{repo_path}") {
        return Err(invalid(
            "repository spelling changes under modern URL normalization",
        ));
    }
    let source = InstallSource::Git(repo);
    let canonical = source.to_string();
    if parse_install_source_label(&canonical).ok().as_ref() != Some(&source) {
        return Err(invalid(
            "host or path cannot round-trip faithfully through the modern source parser",
        ));
    }
    Ok(source)
}

fn parse_url_source(url_without_scheme: &str) -> Result<InstallSource, SourceParseError> {
    // Split host from path: "gitlab.com/owner/repo@ref:sub" or "github.com/owner/repo"
    let (host_part, path_part) = url_without_scheme
        .split_once('/')
        .ok_or(SourceParseError::InvalidFormat)?;

    // Strip port from host for comparison
    let host_name = host_part.split(':').next().unwrap_or(host_part);

    if host_name == "github.com" {
        return parse_github_source(path_part).map(InstallSource::Github);
    }

    // Any other https host is an opaque git remote.
    parse_git_url(host_part, path_part).map(InstallSource::Git)
}

/// Parse the path portion of a generic git URL:
/// `<path>[@<ref>][:<subfolder>]`. The host is opaque (and may carry a
/// port); the path may nest arbitrarily deep (GitLab subgroups). A
/// trailing `/` or `.git` on the repo path is stripped so browser-pasted
/// and clone URLs normalise to one canonical label.
fn parse_git_url(host: &str, path: &str) -> Result<GitRepo, SourceParseError> {
    // Split off :subfolder first. The port is on the host part, already
    // split away, so a ':' here is always a subfolder separator.
    let (before_subfolder, subfolder) = if let Some((before, sub)) = path.split_once(':') {
        if sub.trim().is_empty() {
            return Err(SourceParseError::EmptySubfolder);
        }
        (before, Some(sub.to_string()))
    } else {
        (path, None)
    };

    // Split off @ref
    let (repo_path, git_ref) = if let Some((before, r)) = before_subfolder.split_once('@') {
        if r.trim().is_empty() {
            return Err(SourceParseError::EmptyRef);
        }
        (before, Some(r.to_string()))
    } else {
        (before_subfolder, None)
    };

    let repo_path = repo_path.trim_end_matches('/');
    let repo_path = repo_path.strip_suffix(".git").unwrap_or(repo_path);
    if repo_path.trim().is_empty() {
        return Err(SourceParseError::EmptySegment);
    }

    Ok(GitRepo {
        url: format!("https://{host}/{repo_path}"),
        git_ref,
        subfolder,
    })
}

pub fn parse_github_source(source: &str) -> Result<GithubRepo, SourceParseError> {
    // Split off :subfolder first
    let (before_subfolder, subfolder) = if let Some((before, sub)) = source.split_once(':') {
        if sub.trim().is_empty() {
            return Err(SourceParseError::EmptySubfolder);
        }
        (before, Some(sub.to_string()))
    } else {
        (source, None)
    };

    // Split off @ref
    let (repo_source, git_ref) = if let Some((before, r)) = before_subfolder.split_once('@') {
        if r.trim().is_empty() {
            return Err(SourceParseError::EmptyRef);
        }
        (before, Some(r.to_string()))
    } else {
        (before_subfolder, None)
    };

    let mut repo = parse_github_repo(repo_source)?;
    repo.git_ref = git_ref;
    repo.subfolder = subfolder;
    Ok(repo)
}

pub(crate) fn parse_github_repo(source: &str) -> Result<GithubRepo, SourceParseError> {
    let Some((owner, name)) = source.split_once('/') else {
        return Err(SourceParseError::InvalidFormat);
    };

    if owner.trim().is_empty() || name.trim().is_empty() {
        return Err(SourceParseError::EmptySegment);
    }

    if source.matches('/').count() != 1 {
        return Err(SourceParseError::InvalidFormat);
    }

    Ok(GithubRepo {
        owner: owner.to_string(),
        name: name.to_string(),
        git_ref: None,
        subfolder: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Serialise tests that mutate HOME / USERPROFILE env vars.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn parse_valid_owner_repo() {
        let repo = parse_github_repo("microsoft/skills").expect("must parse");
        assert_eq!(repo.owner, "microsoft");
        assert_eq!(repo.name, "skills");
        assert_eq!(repo.subfolder, None);
    }

    #[test]
    fn reject_missing_separator() {
        let err = parse_github_repo("microsoft-skills").expect_err("must fail");
        assert_eq!(err, SourceParseError::InvalidFormat);
    }

    #[test]
    fn reject_empty_owner() {
        let err = parse_github_repo("/skills").expect_err("must fail");
        assert_eq!(err, SourceParseError::EmptySegment);
    }

    #[test]
    fn reject_empty_repo() {
        let err = parse_github_repo("microsoft/").expect_err("must fail");
        assert_eq!(err, SourceParseError::EmptySegment);
    }

    #[test]
    fn reject_extra_slashes() {
        let err = parse_github_repo("a/b/c").expect_err("must fail");
        assert_eq!(err, SourceParseError::InvalidFormat);
    }

    #[test]
    fn parse_local_path_dot_slash() {
        let source = parse_install_source("./my-skills").expect("must parse");
        let expected = std::path::absolute("./my-skills").unwrap();
        assert_eq!(source, InstallSource::LocalPath(expected));
    }

    #[test]
    fn parse_local_path_dot_alone() {
        let source = parse_install_source(".").expect("must parse");
        let expected = std::path::absolute(".").unwrap();
        assert_eq!(source, InstallSource::LocalPath(expected));
    }

    #[test]
    fn parse_local_path_dot_dot_slash() {
        let source = parse_install_source("../shared/skills").expect("must parse");
        let expected = std::path::absolute("../shared/skills").unwrap();
        assert_eq!(source, InstallSource::LocalPath(expected));
    }

    #[test]
    fn relative_local_path_canonicalizes_to_absolute_label() {
        // Two spellings of the same directory must collapse to one canonical
        // `local:` label so cross-source resolution and conflict detection
        // treat them as the same source (issue #212).
        let cwd = std::env::current_dir().unwrap();
        let rel = parse_install_source("./some-reg").expect("relative");
        let abs = parse_install_source(cwd.join("some-reg").to_str().unwrap()).expect("absolute");
        assert_eq!(rel.to_string(), abs.to_string(), "spellings must unify");
        assert_eq!(rel, InstallSource::LocalPath(cwd.join("some-reg")));
    }

    #[test]
    fn parse_local_path_absolute() {
        let source = parse_install_source("/tmp/skills").expect("must parse");
        assert_eq!(
            source,
            InstallSource::LocalPath(PathBuf::from("/tmp/skills"))
        );
    }

    #[test]
    fn parse_local_path_windows_drive_letter() {
        let source = parse_install_source(r"C:\Users\runner\skills").expect("must parse");
        assert_eq!(
            source,
            InstallSource::LocalPath(PathBuf::from(r"C:\Users\runner\skills"))
        );
        // Forward-slash variant
        let source2 = parse_install_source("D:/projects/skills").expect("must parse");
        assert_eq!(
            source2,
            InstallSource::LocalPath(PathBuf::from("D:/projects/skills"))
        );
    }

    #[cfg(windows)]
    #[test]
    fn parse_local_path_windows_relative_prefixes() {
        for path in [r".\skills", r"..\shared\skills"] {
            assert_eq!(
                parse_install_source(path).unwrap(),
                InstallSource::LocalPath(std::path::absolute(path).unwrap())
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn parse_local_path_windows_verbatim_prefixes() {
        for path in [r"\\?\C:\skills", r"\\?\UNC\server\share\skills"] {
            assert_eq!(
                parse_install_source(path).unwrap(),
                InstallSource::LocalPath(PathBuf::from(path))
            );
        }
    }

    #[test]
    fn parse_local_path_tilde_expands_home() {
        let _lock = ENV_LOCK.lock().unwrap();
        let prev = std::env::var_os("HOME");
        unsafe { std::env::set_var("HOME", "/users/alice") };
        let result = parse_install_source("~/skills/code-review");
        match prev {
            Some(v) => unsafe { std::env::set_var("HOME", v) },
            None => unsafe { std::env::remove_var("HOME") },
        }
        let source = result.expect("must parse");
        assert_eq!(
            source,
            InstallSource::LocalPath(PathBuf::from("/users/alice/skills/code-review"))
        );
    }

    #[test]
    fn parse_local_path_tilde_alone_expands_to_home() {
        let _lock = ENV_LOCK.lock().unwrap();
        let prev = std::env::var_os("HOME");
        unsafe { std::env::set_var("HOME", "/users/alice") };
        let result = parse_install_source("~");
        match prev {
            Some(v) => unsafe { std::env::set_var("HOME", v) },
            None => unsafe { std::env::remove_var("HOME") },
        }
        let source = result.expect("must parse");
        assert_eq!(
            source,
            InstallSource::LocalPath(PathBuf::from("/users/alice"))
        );
    }

    #[test]
    fn parse_github_source_with_subfolder() {
        let source = parse_install_source("microsoft/skills:subfolder/path").expect("must parse");
        let InstallSource::Github(repo) = source else {
            panic!("expected Github");
        };
        assert_eq!(repo.owner, "microsoft");
        assert_eq!(repo.name, "skills");
        assert_eq!(repo.subfolder.as_deref(), Some("subfolder/path"));
    }

    #[test]
    fn parse_github_source_without_subfolder() {
        let source = parse_install_source("microsoft/skills").expect("must parse");
        let InstallSource::Github(repo) = source else {
            panic!("expected Github");
        };
        assert_eq!(repo.owner, "microsoft");
        assert_eq!(repo.name, "skills");
        assert_eq!(repo.subfolder, None);
    }

    #[test]
    fn reject_empty_subfolder() {
        let err = parse_install_source("microsoft/skills:").expect_err("must fail");
        assert_eq!(err, SourceParseError::EmptySubfolder);
    }

    #[test]
    fn reject_whitespace_subfolder() {
        let err = parse_install_source("microsoft/skills: ").expect_err("must fail");
        assert_eq!(err, SourceParseError::EmptySubfolder);
    }

    #[test]
    fn parse_ref_branch() {
        let source = parse_install_source("microsoft/skills@main").expect("must parse");
        let InstallSource::Github(repo) = source else {
            panic!("expected Github");
        };
        assert_eq!(repo.owner, "microsoft");
        assert_eq!(repo.name, "skills");
        assert_eq!(repo.git_ref.as_deref(), Some("main"));
        assert_eq!(repo.subfolder, None);
    }

    #[test]
    fn parse_ref_tag() {
        let source = parse_install_source("microsoft/skills@v1.0").expect("must parse");
        let InstallSource::Github(repo) = source else {
            panic!("expected Github");
        };
        assert_eq!(repo.git_ref.as_deref(), Some("v1.0"));
    }

    #[test]
    fn parse_ref_commit_sha() {
        let source = parse_install_source("microsoft/skills@abc1234def5678").expect("must parse");
        let InstallSource::Github(repo) = source else {
            panic!("expected Github");
        };
        assert_eq!(repo.git_ref.as_deref(), Some("abc1234def5678"));
    }

    #[test]
    fn parse_ref_with_subfolder() {
        let source = parse_install_source("microsoft/skills@v1.0:tools/lint").expect("must parse");
        let InstallSource::Github(repo) = source else {
            panic!("expected Github");
        };
        assert_eq!(repo.git_ref.as_deref(), Some("v1.0"));
        assert_eq!(repo.subfolder.as_deref(), Some("tools/lint"));
    }

    #[test]
    fn reject_empty_ref() {
        let err = parse_install_source("microsoft/skills@").expect_err("must fail");
        assert_eq!(err, SourceParseError::EmptyRef);
    }

    #[test]
    fn reject_empty_ref_with_subfolder() {
        let err = parse_install_source("microsoft/skills@:tools").expect_err("must fail");
        assert_eq!(err, SourceParseError::EmptyRef);
    }

    #[test]
    fn parse_github_url() {
        let source =
            parse_install_source("https://github.com/microsoft/skills").expect("must parse");
        let InstallSource::Github(repo) = source else {
            panic!("expected Github");
        };
        assert_eq!(repo.owner, "microsoft");
        assert_eq!(repo.name, "skills");
    }

    // Generic git-URL source tests — any https host that is not github.com
    // is an opaque git remote (GitLab, Bitbucket, Gitea, corporate git).

    #[test]
    fn parse_git_url_gitlab_com() {
        let source = parse_install_source("https://gitlab.com/team/skills").expect("must parse");
        let InstallSource::Git(repo) = source else {
            panic!("expected Git");
        };
        assert_eq!(repo.url, "https://gitlab.com/team/skills");
        assert_eq!(repo.git_ref, None);
        assert_eq!(repo.subfolder, None);
    }

    #[test]
    fn parse_git_url_bitbucket() {
        let source = parse_install_source("https://bitbucket.org/team/repo").expect("must parse");
        let InstallSource::Git(repo) = source else {
            panic!("expected Git");
        };
        assert_eq!(repo.url, "https://bitbucket.org/team/repo");
    }

    #[test]
    fn parse_git_url_self_hosted_with_port() {
        let source =
            parse_install_source("https://git.company.com:8443/team/skills").expect("must parse");
        let InstallSource::Git(repo) = source else {
            panic!("expected Git");
        };
        assert_eq!(repo.url, "https://git.company.com:8443/team/skills");
    }

    #[test]
    fn parse_git_url_subgroups_any_depth() {
        let source = parse_install_source(
            "https://gitlabee.dt.renault.com/partners/alliance-car/devex/process/seed",
        )
        .expect("must parse");
        let InstallSource::Git(repo) = source else {
            panic!("expected Git");
        };
        assert_eq!(
            repo.url,
            "https://gitlabee.dt.renault.com/partners/alliance-car/devex/process/seed"
        );
    }

    #[test]
    fn parse_git_url_with_ref_and_subfolder() {
        let source = parse_install_source(
            "https://gitlabee.dt.renault.com/partners/seed@v0.2.0:skills/seed.bundle.yaml",
        )
        .expect("must parse");
        let InstallSource::Git(repo) = source else {
            panic!("expected Git");
        };
        assert_eq!(repo.url, "https://gitlabee.dt.renault.com/partners/seed");
        assert_eq!(repo.git_ref.as_deref(), Some("v0.2.0"));
        assert_eq!(repo.subfolder.as_deref(), Some("skills/seed.bundle.yaml"));
    }

    #[test]
    fn parse_git_url_single_path_segment() {
        // Plain git servers can host a repo directly under the root —
        // unlike GitLab there is no namespace requirement.
        let source = parse_install_source("https://git.example.com/repo").expect("must parse");
        let InstallSource::Git(repo) = source else {
            panic!("expected Git");
        };
        assert_eq!(repo.url, "https://git.example.com/repo");
    }

    #[test]
    fn parse_git_url_strips_trailing_dot_git() {
        let source =
            parse_install_source("https://gitlab.com/team/skills.git").expect("must parse");
        let InstallSource::Git(repo) = source else {
            panic!("expected Git");
        };
        assert_eq!(repo.url, "https://gitlab.com/team/skills");
    }

    #[test]
    fn parse_git_url_strips_trailing_slash() {
        let source = parse_install_source("https://gitlab.com/team/skills/").expect("must parse");
        let InstallSource::Git(repo) = source else {
            panic!("expected Git");
        };
        assert_eq!(repo.url, "https://gitlab.com/team/skills");
    }

    #[test]
    fn parse_git_url_strips_dot_git_before_ref_and_subfolder() {
        let source = parse_install_source("https://gitlab.com/team/skills.git@v1.0:tools/lint")
            .expect("must parse");
        let InstallSource::Git(repo) = source else {
            panic!("expected Git");
        };
        assert_eq!(repo.url, "https://gitlab.com/team/skills");
        assert_eq!(repo.git_ref.as_deref(), Some("v1.0"));
        assert_eq!(repo.subfolder.as_deref(), Some("tools/lint"));
    }

    #[test]
    fn reject_git_url_empty_ref() {
        let err = parse_install_source("https://gitlab.com/team/skills@").expect_err("must fail");
        assert_eq!(err, SourceParseError::EmptyRef);
    }

    #[test]
    fn reject_git_url_empty_subfolder() {
        let err = parse_install_source("https://gitlab.com/team/skills:").expect_err("must fail");
        assert_eq!(err, SourceParseError::EmptySubfolder);
    }

    #[test]
    fn reject_git_url_without_path() {
        let err = parse_install_source("https://gitlab.com").expect_err("must fail");
        assert_eq!(err, SourceParseError::InvalidFormat);
    }

    #[test]
    fn reject_git_url_with_empty_path() {
        let err = parse_install_source("https://gitlab.com/").expect_err("must fail");
        assert_eq!(err, SourceParseError::EmptySegment);
    }

    #[test]
    fn reject_removed_gitlab_shorthand() {
        let err = parse_install_source("gitlab:team/skills").expect_err("must fail");
        assert_eq!(err, SourceParseError::GitlabShorthandRemoved);
    }

    #[test]
    fn reject_removed_gitlab_plus_shorthand() {
        let err =
            parse_install_source("gitlab+git.company.com:team/skills").expect_err("must fail");
        assert_eq!(err, SourceParseError::GitlabShorthandRemoved);
    }

    // Lockfile source label round-trip — every shape Display can produce
    // must round-trip through parse_install_source_label so `update` can
    // reconstruct the source from a lockfile entry.

    fn assert_label_roundtrip(s: &InstallSource) {
        let label = s.to_string();
        let parsed = parse_install_source_label(&label)
            .unwrap_or_else(|e| panic!("round-trip failed for `{label}`: {e:?}"));
        assert_eq!(&parsed, s, "round-trip mismatch for `{label}`");
    }

    #[test]
    fn label_roundtrip_local_path() {
        assert_label_roundtrip(&InstallSource::LocalPath(PathBuf::from("/abs/path")));
        assert_label_roundtrip(&InstallSource::LocalPath(PathBuf::from(
            "/path with spaces/x",
        )));
    }

    #[test]
    fn label_roundtrip_github_minimal() {
        assert_label_roundtrip(&InstallSource::Github(GithubRepo {
            owner: "driftsys".into(),
            name: "skills".into(),
            git_ref: None,
            subfolder: None,
        }));
    }

    #[test]
    fn label_roundtrip_github_full() {
        assert_label_roundtrip(&InstallSource::Github(GithubRepo {
            owner: "driftsys".into(),
            name: "skills".into(),
            git_ref: Some("v1.2.3".into()),
            subfolder: Some("rules/lint".into()),
        }));
    }

    #[test]
    fn label_roundtrip_git_minimal() {
        assert_label_roundtrip(&InstallSource::Git(GitRepo {
            url: "https://gitlab.com/team/skills".into(),
            git_ref: None,
            subfolder: None,
        }));
    }

    #[test]
    fn label_roundtrip_git_full() {
        assert_label_roundtrip(&InstallSource::Git(GitRepo {
            url: "https://gitlabee.dt.renault.com/partners/alliance-car/devex/process/seed".into(),
            git_ref: Some("v0.2.0".into()),
            subfolder: Some("skills/seed.bundle.yaml".into()),
        }));
    }

    #[test]
    fn label_roundtrip_git_with_port() {
        assert_label_roundtrip(&InstallSource::Git(GitRepo {
            url: "https://git.company.com:8443/team/skills".into(),
            git_ref: Some("main".into()),
            subfolder: None,
        }));
    }

    #[test]
    fn git_label_exact_form() {
        let source = InstallSource::Git(GitRepo {
            url: "https://git.company.com:8443/team/skills".into(),
            git_ref: Some("v1.0".into()),
            subfolder: Some("tools/lint".into()),
        });
        assert_eq!(
            source.to_string(),
            "https://git.company.com:8443/team/skills@v1.0:tools/lint"
        );
    }

    #[test]
    fn legacy_labels_decode_and_roundtrip_as_modern_git() {
        for (legacy, url, git_ref, subfolder) in [
            (
                "gitlab:team/repo",
                "https://gitlab.com/team/repo",
                None,
                None,
            ),
            (
                "gitlab:org/team/repo@feature/one:skills/tool",
                "https://gitlab.com/org/team/repo",
                Some("feature/one"),
                Some("skills/tool"),
            ),
            (
                "gitlab+gitlab.example.com:org/team/repo:skills/team.bundle.yaml",
                "https://gitlab.example.com/org/team/repo",
                None,
                Some("skills/team.bundle.yaml"),
            ),
            (
                "gitlab+gitlab-internal.example.com:org/repo",
                "https://gitlab-internal.example.com/org/repo",
                None,
                None,
            ),
            (
                "gitlab+gitlab:org/repo",
                "https://gitlab/org/repo",
                None,
                None,
            ),
            ("gitlab+host:123/repo", "https://host/123/repo", None, None),
            (
                "gitlab+host:8443/org/repo:sub",
                "https://host/8443/org/repo",
                None,
                Some("sub"),
            ),
            (
                "gitlab+[2001:db8::1]:org/repo",
                "https://[2001:db8::1]/org/repo",
                None,
                None,
            ),
            (
                "gitlab+[::1]:8443:org/team/repo@v1:content",
                "https://[::1]:8443/org/team/repo",
                Some("v1"),
                Some("content"),
            ),
            (
                "gitlab+gitlab.example.com:8443:org/team/repo@v1:content",
                "https://gitlab.example.com:8443/org/team/repo",
                Some("v1"),
                Some("content"),
            ),
        ] {
            let parsed = parse_install_source_label(legacy).expect(legacy);
            assert_eq!(
                parsed,
                InstallSource::Git(GitRepo {
                    url: url.into(),
                    git_ref: git_ref.map(str::to_string),
                    subfolder: subfolder.map(str::to_string),
                })
            );
            assert_label_roundtrip(&parsed);
        }
    }

    #[test]
    fn legacy_labels_reject_malformed_or_unrepresentable_state() {
        for legacy in [
            "gitlab:repo",
            "gitlab:/repo",
            "gitlab:org/",
            "gitlab:org//repo",
            "gitlab:org/repo@",
            "gitlab:org/repo:",
            "gitlab+:org/repo",
            "gitlab+host",
            "gitlab+host:/org/repo",
            "gitlab+host:port:org/repo",
            "gitlab+host:+8443:org/repo",
            "gitlab+[::1]:+8443:org/repo",
            "gitlab+host::org/repo",
            "gitlab+host:65536:org/repo",
            "gitlab+host:0:org/repo",
            "gitlab+host:8443:extra:org/repo",
            "gitlab+user@host:org/repo",
            "gitlab+user:password@host:org/repo",
            "gitlab+https://host:org/repo",
            "gitlab+host/path:org/repo",
            "gitlab+bad host:org/repo",
            "gitlab+host\n:org/repo",
            "gitlab+host\t:org/repo",
            "gitlab+host?:org/repo",
            "gitlab+host#fragment:org/repo",
            "gitlab+-host:org/repo",
            "gitlab+host-:org/repo",
            "gitlab+host-.example.com:org/repo",
            "gitlab+host..example:org/repo",
            "gitlab+[not::ip]:org/repo",
            "gitlab+::1:org/repo",
            "gitlab+[::1]extra:org/repo",
            "gitlab+[::1:org/repo",
            "gitlab+[::1]:port:org/repo",
            "gitlab+github.com:org/repo",
            "gitlab+github.com:8443:org/repo",
            "gitlab+github.com:org/team/repo",
            "gitlab:org/repo.git",
            "gitlab:org/repo/",
        ] {
            let error = parse_install_source_label(legacy)
                .expect_err(legacy)
                .to_string();
            assert!(
                error.contains("reconcile") && error.contains("https://"),
                "{legacy}: {error}"
            );
        }
    }

    #[test]
    fn label_rejects_bare_string() {
        let err = parse_install_source_label("driftsys/skills").expect_err("must reject");
        assert_eq!(err, SourceParseError::InvalidFormat);
    }

    #[test]
    fn home_dir_reads_home_var() {
        let _lock = ENV_LOCK.lock().unwrap();
        let prev_home = std::env::var_os("HOME");
        let prev_up = std::env::var_os("USERPROFILE");
        unsafe {
            std::env::set_var("HOME", "/home/alice");
            std::env::remove_var("USERPROFILE");
        }
        let result = home_dir();
        unsafe {
            match prev_home {
                Some(v) => std::env::set_var("HOME", v),
                None => std::env::remove_var("HOME"),
            }
            match prev_up {
                Some(v) => std::env::set_var("USERPROFILE", v),
                None => std::env::remove_var("USERPROFILE"),
            }
        }
        assert_eq!(result, Some(PathBuf::from("/home/alice")));
    }

    #[test]
    fn home_dir_falls_back_to_userprofile() {
        let _lock = ENV_LOCK.lock().unwrap();
        let prev_home = std::env::var_os("HOME");
        let prev_up = std::env::var_os("USERPROFILE");
        unsafe {
            std::env::remove_var("HOME");
            std::env::set_var("USERPROFILE", r"C:\Users\alice");
        }
        let result = home_dir();
        unsafe {
            match prev_home {
                Some(v) => std::env::set_var("HOME", v),
                None => std::env::remove_var("HOME"),
            }
            match prev_up {
                Some(v) => std::env::set_var("USERPROFILE", v),
                None => std::env::remove_var("USERPROFILE"),
            }
        }
        assert_eq!(result, Some(PathBuf::from(r"C:\Users\alice")));
    }

    #[test]
    fn home_dir_prefers_home_over_userprofile() {
        let _lock = ENV_LOCK.lock().unwrap();
        let prev_home = std::env::var_os("HOME");
        let prev_up = std::env::var_os("USERPROFILE");
        unsafe {
            std::env::set_var("HOME", "/home/alice");
            std::env::set_var("USERPROFILE", r"C:\Users\alice");
        }
        let result = home_dir();
        unsafe {
            match prev_home {
                Some(v) => std::env::set_var("HOME", v),
                None => std::env::remove_var("HOME"),
            }
            match prev_up {
                Some(v) => std::env::set_var("USERPROFILE", v),
                None => std::env::remove_var("USERPROFILE"),
            }
        }
        assert_eq!(result, Some(PathBuf::from("/home/alice")));
    }

    #[test]
    fn home_dir_returns_none_when_neither_set() {
        let _lock = ENV_LOCK.lock().unwrap();
        let prev_home = std::env::var_os("HOME");
        let prev_up = std::env::var_os("USERPROFILE");
        unsafe {
            std::env::remove_var("HOME");
            std::env::remove_var("USERPROFILE");
        }
        let result = home_dir();
        unsafe {
            match prev_home {
                Some(v) => std::env::set_var("HOME", v),
                None => std::env::remove_var("HOME"),
            }
            match prev_up {
                Some(v) => std::env::set_var("USERPROFILE", v),
                None => std::env::remove_var("USERPROFILE"),
            }
        }
        assert_eq!(result, None);
    }
}
