---
name: reorganize
description: Plan and move OKF concepts while rebasing portable body links and standard internal source resources, preserving opaque artifacts and validating indexes. Use for path/layout refactors, not content rewrites. Use publish for pushes and ingest for pulls between bundles.
---

# Reorganize an OKF bundle

The [operational-bundle example](../init/references/operational-bundle.md) shows ordered batch
edits and moves for temporary records while keeping authored record IDs separate from paths.

Before moving a transferred concept or its source, identify affected
[transfer](../../references/transfer/workflow.md) mappings. A path change can break identity. Report
any required reconciliation separately.

## Shared operating protocol

Read and follow the [shared OKF protocol](../../references/bundle-context.md) before CLI-dependent
work. It defines compatibility checks, bundle context, scope, output evidence, validation profiles,
and authoring conventions.

[Check incoming references](../../references/commands/backlinks.md) · [Preview a move set](../../references/commands/changeset-plan.md) · [Publish a reviewed move set](../../references/commands/changeset-apply.md).
See the [command index](references/cli.md) for other operations.

A concept id is its bundle-relative Markdown path. Use `okf mv`; it rewrites inbound body links and
internal standard source resources. Link rebasing legitimately edits referring documents, so a
concept diff may show add/remove or modified referrers rather than a pure native rename.

Prefer `OKF_BUNDLE`. Correct explicit forms include `okf mv <old-id> <new-id> <bundle>`, `okf
backlinks <concept-id> <bundle>`, and `okf links <concept-id> <bundle> --json`.

## Workflow

1. Establish a recoverable baseline and record existing validation/lint findings. Inventory the
   affected concepts with `okf list <bundle> --json` and direct links/backlinks. Select necessary
   cross-bundle scope before impact analysis. Check scan completeness before treating an inventory
   as exhaustive; raise `--scan-limit` or deliberately use `--full-scan` when needed. Inspect detailed
   semantic occurrences and cross-bundle consumers before applying the mapping; the CLI rewrites declared nested references within one bundle but does not
   orchestrate cross-bundle moves. Use a rooted graph
   only when relationships need explanation; avoid a full graph for a local move. Inventory
   supporting files with `okf artifact list <bundle>` only if affected.
   For a guarded baseline without an operation document, use `okf changeset digest <bundle>`;
   it can create coordination state and must not be described as a pure filesystem read.
2. Design and review an explicit old-id → new-id mapping. Include inbound bare relative, `./`/`../`,
   absolute bundle links, standard internal source resources, and other known path-valued fields.
   Unrelated external HTTPS URLs and scope descriptors remain unchanged. Same-bundle `okf://`
   references participate in the reviewed move mapping; snapshot-constrained provenance requires
   explicit reconciliation rather than automatic retargeting.
3. Preflight every destination for collisions and ensure each source exists. Order dependent moves
   so destinations are free. For swaps/cycles, use an unused temporary concept ID inside the bundle
   via `okf mv`, then complete the planned mapping. Record completed moves after each successful
   command; on an unexpected result, stop the batch and reconcile actual state before retrying. Do
   not blindly replay completed moves or overwrite a destination.
4. Treat `references/` as an optional convention: its Markdown files are concepts, while SQL,
   Python, schemas, instructions, and binaries are opaque artifacts. Do not pass opaque files to
   `okf mv`. If an artifact must move, separately review and update declaring paths/provenance.
5. For coordinated changes, preview an explicit version 1 change document with
   `okf changeset plan <bundle> --from @plan.yaml --json`, review every file diff, then apply the
   same document with `okf changeset apply <bundle> --from @plan.yaml --expect <base-digest>`.
   Use create, edit, move, retarget, remove, and put-artifact operations as needed; splits require
   explicit retarget mappings. Publication is journaled per file, not reader-isolated. Recover an
   interrupted write with `okf changeset recover <bundle>`. For one move use
   `okf mv <old-id> <new-id> <bundle>`. Do not use a raw file rename.
   Inspect affected referring documents and the implementation's meaningful-change behavior;
   path-only rebasing should not be described as a content rewrite or runtime execution.
6. After each batch, compare direct outbound links and backlinks. Use `okf graph <bundle> --root
   <concept-id> --direction both --depth <N> --format mermaid` only when a wider neighborhood is
   useful. Run `okf validate <bundle> --profile bundle` and advisory `okf lint <bundle> --fail-on never` against the
   baseline. Resolve artifact paths with `okf artifact resolve <resource> <bundle>` with `--from <concept-id>` only for document-relative references and distinguish missing, blocked, and scope results. Apply reviewed declaring-field
   corrections with `okf edit <concept-id> <bundle> --set "resource=<new-path>"`; consult the edit
   reference for source mappings and body edits.
7. Regenerate indexes with `okf docs <bundle> --format index` only when their bodies are generated
   or replacement is already authorized. It replaces index prose throughout the bundle. Preserve
   curated indexes and make only necessary link corrections otherwise; validate reserved files
   again.
8. Review `okf diff <git-ref> <bundle>` for expected moves and link rebasing. Route genuine prose
   changes through `update` and re-verification.

Artifact reads must be bounded, remain inside the canonical bundle after symlinks, and never
authorize code execution. Consult the artifact reference for external source reads. Report moves,
rewritten referrers/source paths, preserved artifacts/URLs/scopes, lifecycle or verification
effects, index handling, and before/after validation.

Artifact inventory defaults to `references/`. Use `okf artifact list <bundle> --directory
<directory>` for another bundle-relative directory. The positional argument selects the bundle, not
that directory.

## Structured and cross-bundle references

Declared nested references are rewritten within the selected bundle. Automatic cross-bundle move orchestration remains unsupported.
Inspect relationship occurrence paths and all requested-scope backlinks before moving. If a move
would leave another bundle's ordinary path stale, repair the
reviewed references explicitly and inspect the combined diff. Do not imply that a single-bundle
move repaired unexamined consumers. Index-coverage lint is read-only; preserve curated index prose.

If paths or headings change, include saved-query section consumers alongside concept links,
source resources, and declared reference occurrences in the move inventory. Inspect explicit
section selectors and selectors obtained from references in the moved material. Use `okf affected <bundle> --changed <concept-id> --heading-consumers --json`. Supply known
query anchors with `--consumer-start <concept>`. Inspect affected definitions directly when a
query needs bindings or a baseline. Review unchecked consumers where scope, dynamic selection,
or unavailable bundles prevent a complete inventory.
Reevaluate affected queries with their recorded inputs and scope after the move. Preserve
attribution and revision evidence. A successful move or reevaluation does not refresh source
fingerprints or establish verification.
