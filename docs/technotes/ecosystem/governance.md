# Governance

This note records how the tools control what content reaches a repository or a
machine. It draws on the notes for [APM](apm.md), [sx](sx.md), [Tessl](tessl.md)
and the [skill installers and registries](skill-installers.md). See the
[evidence snapshot](README.md#evidence-snapshot) for the limits.

## The general principle

No tool can prevent a person from adding a file to a repository. The tools
refuse at install time, and then a required check in CI fails the pull request.
The check in CI is the control that a developer cannot bypass. APM states this
in its documentation: a developer can skip the policy on a local machine with
`--no-policy`.

The tools also state a boundary. They control what is installed. The client
controls what runs. A policy is not a sandbox.

## APM

### Policy file

`apm-policy.yml` is in a repository of the organization. APM finds it from the
git remote of the checkout. On GitHub it looks in `<org>/.github-private`, then
`<org>/.github`. That repository is the root of trust, and it is protected by
code owners and branch protection.

| Key                                       | What it controls                                                                                         |
| ----------------------------------------- | -------------------------------------------------------------------------------------------------------- |
| `dependencies.allow`, `dependencies.deny` | Sources, as glob patterns on host, owner and repository. Deny wins. Transitive dependencies are checked. |
| `dependencies.require`                    | Packages that every repository must install.                                                             |
| `dependencies.require_pinned_constraint`  | Refuses a ref that can move, such as a branch.                                                           |
| `manifest.content_types.allow`            | The kinds of content that are allowed.                                                                   |
| `mcp`                                     | MCP servers and transports.                                                                              |
| `executables`                             | Hooks, MCP commands and scripts: a switch that denies all, or approval per package.                      |
| `unmanaged_files.action`                  | Files in the client folders that the lockfile does not record. `deny` fails the install or the check.    |
| `compilation.target.allow`                | The clients that may be targeted.                                                                        |
| `security.audit.external`                 | External scanners that must run, for example SkillSpector.                                               |
| `security.integrity.require_hashes`       | Every lockfile entry must have a content hash.                                                           |

- `enforcement` is `warn` or `block`. A new policy starts in `warn`.
- A policy can extend a parent. A child can only make the policy stricter: allow
  lists intersect, deny lists are joined.
- A rule applies to a package source. It does not apply to one skill by name,
  unless the pattern names a subfolder.

### Other controls

- **Approval of executables:** `apm approve` records in `apm.yml` which packages
  may deploy hooks, MCP commands and scripts. The approval is reviewed like any
  other change. An MCP server with its own command that arrives through a
  transitive dependency is held until it is approved.
- **Hidden-Unicode scan:** every install and every compile scans for hidden
  characters that can carry instructions. A critical finding blocks. The
  documentation states that the scan looks for hidden characters and does not
  judge intent.
- **CI gate:** `apm audit --ci` evaluates every rule and compares the working
  tree with what the lockfile describes.
- **Inventory:** `apm lock export --format cyclonedx|spdx`.

### Limits that APM documents

- The discovery of the organization policy does not work for user-scope
  installs, because there is no git remote. Approval of executables still
  applies there. Since v1.0.0, a machine policy file and a configured policy
  source cover the user scope: see below.
- A fork under a personal account finds the policy of the fork owner.
- A finding about an unmanaged file shows a difference. It is not a security
  verdict, because a lockfile is editable text.

### Changes in v1.0.0

Read on 2026-12-21 in the release notes and in the documentation at the tag
`v1.0.0`.

- **A machine policy.** An administrator places a policy file on the machine,
  for example `/etc/apm/policy.yml`. It applies at user scope and at project
  scope. With `required: true` it refuses every bypass.
- **Layers.** The machine policy is the base. The organization policy, the
  repository policy and a policy named by `extends:` can only make it stricter.
  `apm policy status` lists each layer.
- **User scope.** `apm config set policy-source <file or URL>` selects the
  organization policy that the `-g` forms of `install`, `update` and `uninstall`
  enforce.
- **New keys.** `mcp.require_pinned_version` requires an exact version on every
  MCP server from a registry. `$schema` and `schema_required` pin the version of
  the policy format.
- **A changed rule.** An `unmanaged_files.exclude` entry of a child policy no
  longer removes a check of the parent policy.
- **CI.** `apm audit --ci` judges the same set of clients as `apm install`. It
  also fails when the part of `AGENTS.md` that APM owns is out of date. Its JSON
  report has a published schema.

A trial with v1.0.0 and no policy file gave 17 checks, all passed: the lockfile,
the refs, the presence of the deployed files, orphans, content integrity (hidden
Unicode and hashes), the approval of hooks, and drift.

## sx

- An append-only audit log of installs and team changes, in the vault.
- Permissions on scopes. On a git or folder vault the client enforces them. On
  the hosted service the server enforces them.
- Change requests with approval, in the hosted service.
- No policy engine and no security scan were found.

## Tessl

- Security scans by Snyk on every plan.
- An install policy: warn or block below a security score, an allowlist of git
  sources, rules on the age of a release, required plugins.
- A publish policy: a minimum review score, and a block on public publishing.
- Audit log, single sign-on and roles, on the Enterprise plan.

## Registries and standards

- JFrog, Google Cloud and Chainguard offer governed registries or curated
  content.
- The OWASP Agentic Skills Top 10 names malicious skills, supply chain
  compromise and overprivileged skills as the first three risks.
- Research of June 2026 reports that scanners are bypassed. OWASP recommends a
  curated internal marketplace, version pinning and control of publishers.

## State of upskill

- The lockfile records the source of each item and hashes of the generated
  files.
- The apply step finds files that were modified by hand and files that no item
  owns, and does not overwrite them without `--force` (`src/pipeline/apply.rs`).
- `doctor` reports orphans and stale entries.
- upskill has no approval of executables, no scan, no policy file and no check
  mode that exits nonzero for CI on these conditions.
- upskill never injects credentials. See the authentication section of
  `AGENTS.md`.

## Options for upskill

In order of value against effort:

1. **Approval of executables.** A hook or an MCP command from a source is not
   deployed until the consumer approves it. The approval is recorded in a
   committed file. This is the only control that also reaches the global scope.
2. **Hidden-Unicode scan** in `lint`, `add` and `pack`.
3. **A check for CI**, for example `doctor --ci`: a source outside an allow
   list, a kind that is not allowed, an executable that is not approved, a file
   that no lockfile entry owns.
4. **A call to an external scanner** from `lint` or CI.
5. **A policy file** with an allow list and a deny list of sources and an allow
   list of kinds. A first version would take the policy from a path or a URL.
   Discovery from the organization and inheritance would need an ADR.

For plugins, the clients have their own controls on which marketplaces are
allowed. Those controls were not verified for this note. They should be verified
before upskill relies on them.

These are options, not decisions. The [synthesis](synthesis.md) lists them with
the other ideas.
