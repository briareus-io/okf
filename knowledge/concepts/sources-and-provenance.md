---
type: Topic
audience: user
title: Sources and provenance
description: Separate source attribution, source resolution and recorded change baselines.
sources:
- resource: crates/okf-core/src/fingerprint/mod.rs
  kind: git-path
---
# Sources and provenance

A standard source entry needs `resource`. Optional IDs connect claim footnotes to specific
sources. Attribution records where information came from; it does not prove that the claim
is correct or that the source is still available.
For claim attribution, define the Markdown footnote and use its label as `sources[].id`.
The check ignores footnote-like text in code and references without a definition.

## Path bases and repository sources

Suppose the repository is `/work/app`, the bundle is `/work/app/knowledge`, and the declaring
concept is `notes/service.md`. The operation and the source kind determine where a path starts.

| Where the path appears | Example | Resolved location |
| --- | --- | --- |
| Relative body link or source without a kind, declared in the concept | `spec.txt` | `/work/app/knowledge/notes/spec.txt` |
| Argument to `artifact resolve` or `artifact show`, without `--from` | `references/spec.txt` | `/work/app/knowledge/references/spec.txt` |
| Argument to either artifact command, with `--from notes/service` | `spec.txt` | `/work/app/knowledge/notes/spec.txt` |
| Leading slash in an artifact argument or local Markdown link | `/references/spec.txt` | `/work/app/knowledge/references/spec.txt` |
| Relative `file`, `line-range`, or `markdown-heading` source | `references/spec.txt` | `/work/app/knowledge/references/spec.txt` |
| `git-path` or `git-commit` source | `src/service.rs` | `/work/app/src/service.rs` |

A typed file source can also name an absolute filesystem path. Passing the same leading slash to
an artifact command selects a path inside the bundle. For a bundle-relative file source, omit
`--from` on both resolution and reading. For a Git source outside the bundle, inspect the file
in the repository at the relevant revision. Artifact commands take a resource string and cannot
infer the Git source kind from it. Cross-bundle reads require a registered target in the
examination scope.

## Resolution and recorded observations

The CLI adds optional `kind` and `fingerprint` extensions for change detection. Resource
namespaces are explicit:

| Source kind | Resource interpretation |
| --- | --- |
| `git-path`, `git-commit` | Repository-relative path. `git-path` identifies its file content by blob ID. `git-commit` identifies the last commit that touched the path. |
| `file`, `line-range`, `markdown-heading` | Bundle-root-relative files or selected content. |
| `bundle-resource` | An `okf://<bundle-id>/<path>` resolved through the selected catalog and scope. |
| `url` | A remote URL. URL fingerprinting requires a caller that supplies the network port. The CLI supports explicit URL retrieval through `artifact show --fetch` in builds with the `url-sources` feature. |

Do not interchange these namespaces or copy sources merely to make artifact resolution
succeed. A `bundle-resource` fingerprint records content identity and available immutable
origin information. A changed lock can select a different revision with identical file bytes;
revision identity and content drift are separate observations. Resolving or refreshing a source
never silently changes the authored URI into a machine-specific cache path.

A source may declare `bundle_ref.snapshot` when the claim requires a particular commit or
content digest. Resolving its location, satisfying that snapshot expectation, and verifying
the claim are separate checks. If the selected lock differs from the required snapshot,
available content remains a labeled candidate or mismatch. Refreshing a fingerprint does not
accept a conflicting snapshot expectation or move the dependency lock.

## Live pointers and evidence

A URL-valued field can identify a live destination, such as a current project status page, without
copying its contents into the concept. Use field names or a modeled object to make that purpose
explicit; not every URL is a live pointer. A pointer is ordinary metadata, not a special CLI concept
type or a promise of freshness.

Storing or reading the pointer does not fetch its target. When the user's task and bundle guidance
call for consulting it, distinguish the live destination from the resulting observation. Record the
observation time and available version evidence when using that information to support a claim.
Without consultation, do not assert the destination's current contents. Ordinary sources can change
too; a URL alone does not preserve historical evidence.

## Reconcile source changes

If a source has no recorded baseline, the CLI has no earlier observation to compare with
its current content. For a known change, use `affected` to locate the concepts that rely
on the source and review their claims directly.

[stale](../commands/stale.md) reports source drift and lifecycle expiry;
[affected](../commands/affected.md) finds dependents of supplied changes.
[refresh](../commands/refresh.md) records supported current fingerprints after reconciliation.
It neither verifies the prose nor clears expired review dates.
Follow [maintain source-backed knowledge](../guides/maintain-source-backed-knowledge.md).

For [transfer between bundles](../guides/transfer-between-bundles.md), the transfer ledger
records which source concept and content produced a destination concept. Readers see only the
evidence you include in the destination. A copy rule can carry source paths and private URLs
across that boundary. Review their visibility and resolution from the receiving bundle.
The CLI omits document verification and generation records from copies.
