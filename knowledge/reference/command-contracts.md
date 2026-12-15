---
type: Reference
audience: user
title: Consistent command behavior
description: Shared CLI input, output, scope, source-health and publication behavior.
---
# Consistent command behavior

The CLI provides structured input and output, guarded writes, and
source-health checks for people, agents, and programs. These capabilities operate on OKF v0.2
knowledge with optional manifest, catalog, and support-resource extensions. Core conformance and the
bundle tooling profile have distinct file boundaries.

Use this guide to choose commands and understand their shared behavior. The
[CLI reference](../commands/index.md) and `okf schema` describe the exact arguments
available in your binary. See [checking results and recovering writes](troubleshooting.md)
for automation and troubleshooting, and [performance and bounded reads](../guides/bounded-reads.md)
for larger bundles. For upgrades, choose the [migration for your target version](migrations/index.md).

## Find and inspect knowledge

Start with a directory overview, search for relevant concepts, then read only the metadata or
content you need:

```sh
okf browse knowledge
okf search knowledge --text "exact batch" --limit 10 --json
okf show commands/read knowledge --outline
okf show commands/read knowledge --body --json
```

`list` and `search` support the same metadata filters, projections, and display views.
The following examples select several types, exclude a metadata value, and request
specific fields without loading each result through separate `show` calls:

```sh
okf list knowledge --facet-filter 'type in ["Guide","Reference"]' --json
okf list knowledge --facet-filter 'status not in ["deprecated"]' --json
okf list knowledge --columns '$id,title,status'
okf show commands/read knowledge --project '$id' --project 'group' --json
```

Filters combine with AND. Membership within one filter expresses alternatives.
Missing or null metadata does not satisfy negative membership: the second example
selects explicitly authored, non-deprecated status values, not every concept whose
effective status is current. An absent concept status still means `stable` for OKF
lifecycle interpretation. Use a suitable local view or explicit metadata policy when
selecting current guidance; do not assume a filter fills in missing authored values.

Computed `$id` and authored metadata `id` are separate projection selectors. Existing
unknown metadata remains preserved. Columns affect human display; they do not silently
remove fields from JSON output.

Use `$trust_tier` and `$effective_status` in columns, views, or projections to read
the same derived values as the default table. For example, `--columns '$id,status,$effective_status'`
shows both the authored status and the lifecycle value, which defaults to `stable` for blank or absent status.

`list`, `search`, and `backlinks` accept `--no-align` for human concept tables. Cells are
separated by tabs. Missing values display as `—`, empty strings occupy empty cells, and
embedded tabs, newlines, and carriage returns display as `\t`, `\n`, and `\r`.
Default compact columns retain long values in full. Selected display columns retain their
160-character display limit. Use JSON projections when literal markers and missing values
must be distinguished. Scoped query tables retain their bundle and version columns.

### Selection and scope

A trailing bundle argument selects a directory. `--bundle-id` selects a registered
catalog identity; do not supply both. Without an explicit selector, configuration and
working-directory rules select the primary bundle.

`bundle select --json` captures current selection metadata without reading bundle contents.
Reuse its token through `--selection TOKEN` or `--selection @file`; explicit selectors must
agree and historical selectors are rejected. Selection receipts retain access policy and
are distinct from guidance tokens passed through `--context`. See
[selection and scope](../concepts/selection-and-scope.md#retain-a-selection-across-commands).

Catalog registration does not automatically broaden a query. Commands supporting
additional scope accept `--scope-bundle` or deliberate `--catalog-scope`:

```sh
okf search --bundle-id acme.product --scope-bundle acme.policy --text "retention" --json
```

Inspect requested, examined, and unavailable scope in results before drawing conclusions.
A scoped query is not a global inventory of every possible consumer. See the
[selection and scope](../concepts/selection-and-scope.md) and
[multi-bundle guide](../guides/work-with-multiple-bundles.md) for registration and reference rules.

### Which commands support which reads?

| Task | Commands | Scope and read controls |
| --- | --- | --- |
| Search or inventory concepts | `list`, `search` | Catalog scope, existing `--revision`, filters, projections, scan budgets, pagination |
| Read one concept or navigation page | `show`, `browse` | Selected bundle and supported historical selectors; `show` offers projections, outline, body, and line slices |
| Acquire known concept text or metadata | `read` | Ordered keyed requests with caller-supplied selectors and explicit scope; supported historical selectors |
| Run a reusable query | `query` | Catalog scope and supported historical selectors; unversioned chains accept final result-shaping flags and v2 definitions own their selection and requirements |
| Render acquired context | `render` | Complete saved result from file or stdin; captured passages and projections, with no bundle discovery |
| Inspect references and impact | `links`, `backlinks`, `graph`, `resolve`, `affected` | Catalog scope and existing `--revision`; command-specific traversal controls |
| Check conformance or source health | `validate`, `bundle validate`, `stale`, `stats`, `doctor` | Explicit validation profile, manifest checks, source diagnostics; source checks can examine declared scope |
| Lint concepts | `lint` | Catalog scope for reads; fixes apply to one selected bundle |
| Inspect resources | `artifact list/resolve/show`, `bundle resource list/show` | Bounded reads; resolution/show support declared scope and snapshot selectors; support resources require explicit inspection |
| Inspect computations | `computation check` | Contract inspection only; no execution or runtime attestation |
| Inspect configuration or source files | `catalog`, ontology inspection, `scan`, `source-scan` | Each command's declared configuration or directory scope; `source-scan` does not require a bundle |
| Compare content with Git | `diff` | Selected bundle and its explicit comparison revision |
| Preview a transfer between bundles | `transfer validate`, `transfer status`, `transfer plan` | Specification selects source bundles and one destination. Each saved query runs in its own source. |

Unsupported options are rejected rather than silently expanding capabilities. For example,
`show` accepts supported snapshot selectors but does not become a multi-bundle inventory.
Use `--workspace-revision` for a historical consumer catalog/lock and `--bundle-revision` for
explicit bundle inspection. A reported snapshot can be reopened without fetching or substituting
current files. See [selection and scope](../concepts/selection-and-scope.md).

## Load bundle context and choose a validation profile

Use `okf bundle context knowledge --json` for global guidance and a rule/workflow inventory, then
select applicable command paths before acting. Context inspection does not execute workflows;
`--all` returns instruction bodies for inspection. Context identity includes loaded instruction files.
See [bundle customization](../guides/customize-a-bundle.md) for a complete example.

`bundle validate` checks the manifest and declared support resources. `validate --profile bundle`
checks knowledge documents while excluding root support Markdown; `validate --profile core` checks
the physical core-format boundary. Report the profile and do not confuse either check with source
health or verification. Ordinary knowledge discovery excludes root manifest/support files.

Explicit relationship presets narrow query results; they never narrow integrity checks. Filters
on edge attributes stay correlated to one occurrence, and graph predicates filter traversal.
Catalog updates are separate operations: plan a candidate, review its impact, then explicitly apply
it. [Remote dependencies](../guides/remote-dependencies.md) explains locks, acquisition, and recovery.

## Supply changed resources explicitly

`affected` finds concepts that depend on changed concepts or source resources. Choose the
namespace of the input paths:

```sh
okf affected knowledge --changed policies/review.md
okf affected knowledge --changed src/service.rs --changed-base repo
okf affected knowledge --changed /work/project/src/service.rs --changed-base filesystem
```

| Base | Interpretation |
| --- | --- |
| `bundle` (default) | Existing bundle-relative concept/resource interpretation |
| `repo` | Paths relative to the selected bundle's Git worktree root |
| `filesystem` | Absolute filesystem paths or paths relative to the invocation directory |

The base applies to every changed input in the invocation. Deleted paths can still identify
source dependencies. Repository mode requires an available repository context.
These CLI input modes do not reinterpret stored Markdown links: a leading `/` in an
ordinary authored concept link remains bundle-relative.

Explicit changed arguments do not consume an unrelated stdin pipe. Request stdin with `-`:

```sh
git diff --name-only HEAD~1 | okf affected knowledge --changed - --changed-base repo
printf '%s\n' policies/other.md | okf affected knowledge --changed policies/review.md --changed -
```

The stdin-only fallback also works when no changed arguments are supplied. Only one input
may consume stdin. `--depth` requires `--transitive`; use both for bounded cascading impact.

## Consume structured results

Use `--json` for newline-delimited JSON. Operation commands normally emit an
`operation-start`, their command-specific payloads, and an `operation-complete` record.
Schema and version discovery retain their own output formats.

The completion record distinguishes:

- `outcome`: whether execution succeeded, returned a partial read, or failed.
- `exit_code`: the declared process result, which must agree with the actual exit.
- `publication`: whether authored changes were published or require recovery.
- `completeness`: applicable examination, matching, delivery, expansion, and content bounds,
  together with read consistency.
- `reasons`: machine-readable reasons for limits or failure.

An exit code of zero does not establish exhaustive results. Check query summaries and
completion evidence before treating a result as proof of absence or an exact count.
A process can stop without producing its terminal record. Follow the
[result-handling guide](troubleshooting.md#interpret-a-json-operation)
when embedding the CLI.

Exact reads and v2 saved queries emit operation stream v2 with one authoritative
`query-result`. Unversioned saved queries continue to emit stream v1. In stream v2, inspect
requirement satisfaction inside the result alongside the trailer's examination, matching,
delivery, expansion, and content coverage. Exit 1 can carry a completed result with failed
or unknown mandatory requirements. Exit 0 can carry optional gaps. A missing trailer leaves
the stream incomplete.

`render` validates the saved result and its framing, then emits the requested representation.
In JSON mode its stream v2 payload is `query-render`. Rendering completion records artifact
production and preserves original evaluation outcomes and observation time. Load applicable
bundle guidance separately. See [Give an agent the context it needs for a task](../guides/compile-context.md).

Operation `outcome` is not concept `status`. Concept lifecycle retains the standard meanings
`draft`, `stable`, and `deprecated`, with absent status interpreted as `stable`. Keep local
workflow states in separate metadata such as `workflow_state`. Unfamiliar authored status
values remain readable and are preserved; they are not silently normalized.

## Check source health and accept reviewed baselines

`stale` examines fingerprint extensions and expiry. Filtering presentation and selecting a
failure policy are separate actions:

```sh
okf stale knowledge --only drifted,missing --summary --json
okf stale knowledge --fail-on-state drifted,missing,unavailable,unsupported,expired --json
```

| Observation | Meaning and next step |
| --- | --- |
| `revision-changed` | A bundle-resource revision changed with identical content bytes. Review snapshot expectations separately from content drift. |
| `drifted` | A supported fingerprint changed. Review the source and the concept's claims. |
| `unrecorded` | A source requests fingerprinting but has no recorded baseline. Review before establishing one. |
| `missing` | The check established that a local artifact is absent. Correct the source location or restore the artifact. |
| `unavailable` | Computation could not be completed, including malformed source requests or backend failures. Inspect the diagnostic. |
| `unsupported` | The declared fingerprint kind has no implementation. Choose a supported kind only if it represents the intended evidence. |
| `expired` | The concept's `stale_after` instant has passed. Review its currency separately from fingerprints. |
| Provenance only | A valid source has no fingerprint kind. Its presence makes no fingerprint-health claim. |

Backends without enough evidence to establish absence report unavailable conservatively.
Provenance-only sources are not a failure state; summaries can count them separately.
`--only` does not suppress findings from the exit policy. Summary counts describe findings,
not necessarily the number of source files or concepts examined.

After reviewing a concept against its sources:

```sh
okf refresh notes/service knowledge
```

Single-concept refresh computes every required fingerprint before publishing any of them.
Missing, unavailable, unsupported, or malformed required sources prevent the update.
Valid kindless provenance is left unchanged. The existing `--fail-on skipped` policy can
also reject provenance skips before publication; `--fail-on never` cannot allow required
fingerprint failures through.

Refresh does not verify claims, change standard source modification timestamps, or clear
expiry. Document verification is a separate `verify` operation following an actual review.

## Review a transfer between bundles

For [specification-driven transfer](transfers.md), [transfer plan](../commands/transfer-plan.md) saves
one JSON document. With `--json`, stdout also includes the plan in an operation stream.
Give [transfer apply](../commands/transfer-apply.md) the saved file and the unblocked plan’s
`digest` as `--expect`. This digest covers the reviewed plan, including the source selections,
candidate content digests, ledger state and destination baseline.

The plan’s `base_digest` identifies the destination changeset baseline. A direct
[changeset apply](../commands/changeset-apply.md) uses a changeset’s `base_digest` for
`--expect`. These two tokens serve different commands.

The `publication` field on `operation-complete` reports the outcome of an authored write
across CLI commands. To decide whether a transfer plan is ready, inspect `blocked` and
the [item actions](transfers.md#interpret-the-actions) even if the command succeeded.

## Preview and apply coordinated changes

A changeset uses `version: 1` and an ordered `operations` list. Pass the YAML or JSON document inline, as `@file`, or as `-` for standard input.

| Operation | What to supply |
| --- | --- |
| `create` | Destination `path` and either complete Markdown `content` or `frontmatter` plus optional `body`. |
| `replace` | Existing `path` and complete Markdown `content`. |
| `edit` | Existing `concept` and a frontmatter `patch`, replacement `body`, or both. |
| `move` | Concept IDs in `from` and `to`. |
| `retarget` | Old and new target IDs in `from` and `to`. Use `within` to limit referrers. |
| `remove` | Bundle-relative file `path`. |
| `put-artifact` | Bundle-relative `path` and text `content`. Supply `replace: true` to overwrite. |

For example, this document would create a Topic in the manual:

```yaml
version: 1
operations:
  - op: create
    path: notes/review.md
    frontmatter:
      type: Topic
      title: Review procedure
    body: |
      Describe the reviewed procedure here.
```

Save that document as `plan.yaml`, then preview it:

```sh
okf changeset plan knowledge --from @plan.yaml --json
```

Inspect the file changes and returned `base_digest`. Apply the same reviewed operation
document with that digest:

```sh
okf changeset apply knowledge --from @plan.yaml --expect REVIEWED_BASE_DIGEST
```

Replace `REVIEWED_BASE_DIGEST` with the returned token before running the command. On a baseline conflict, preview again and review the updated diffs.
Complete Markdown and structured creation inputs cannot be supplied together for one create.
The final state is checked before publication; temporary intermediate states do not need to
satisfy an enabled ontology gate independently.

For read-then-write integrations, obtain a token without preparing a dummy mutation:

```sh
okf changeset digest knowledge --json
```

A token guards the covered bundle and interpretation inputs. Digests use shared read barriers in
the primary bundle and each requested target. Changeset plans and mutation previews acquire the
primary writer lock. Both operations may create coordination state. If a writer holds a required
digest lock, the command exits 3 with `lock-busy` and `retryable: true` in its JSON trailer.

### Deliberate deletion

`rm --force` permits deletion despite the ordinary backlink safeguard. A changeset removal
can express the same narrow intention with `allow_dangling: true`. This permits missing
references caused by that removal, not unrelated errors or a bypass of an enabled ontology
gate. Review the affected referrers before using either override.

## Apply a local ontology write policy

An optional write gate prevents new or worsened ontology violations. It is disabled by default and
does not change format conformance. Configure it inside the bundle's manifest:

```yaml
manifest_version: 1
settings:
  write_policy:
    ontology_gate: true
    ontology_severity: error
    blocking_threshold: error
```

Severity and threshold accept `info`, `warn`, or `error`. The defaults are error-level violations
and an error-level blocking threshold. Lint display settings, including `off`, do not weaken the
gate. Legacy TOML settings remain compatibility input; [configuration](configuration.md) describes
precedence and conflict diagnostics.

Supported authoring commands offer `--require-ontology-gate` to require the check even if
configuration leaves it disabled. There is no command-line override that weakens an enabled
gate. The gate needs an available ontology and sufficiently complete checking. Existing
unrelated violations can remain; new violations cannot be offset by fixing different ones.

For typed references into another registered bundle, changeset plan and apply accept
explicit read scope. For example, with `planning.main` and `product.main` registered:

```sh
okf changeset plan --bundle-id planning.main --from @plan.yaml \
  --require-ontology-gate --scope-bundle product.main --json
okf changeset apply --bundle-id planning.main --from @plan.yaml \
  --require-ontology-gate --scope-bundle product.main --expect REVIEWED_BASE_DIGEST
```

Repeat `--scope-bundle` for additional targets, or deliberately use `--catalog-scope`.
Use the same scope for the reviewed plan or `changeset digest` and its later apply.
Scope broadens examination only: all operations still write to the selected bundle.
Catalog registration alone does not broaden the gate's scope.
Typed `okf://` references require explicit examination scope too; without it the gate
returns `write-gate-incomplete` rather than treating them as external web links.

In this scoped gate, a reference target rule such as `target: product.main:Specification`
requires both the registered target bundle identity `product.main` and an actual concept
type of `Specification`, or a subtype declared in that target bundle's ontology. The
reference value still identifies the concept, for example `../product/spec.md` or
`okf://product.main/spec.md`; the bundle root itself is not a typed concept. Unqualified
target types also use the target bundle's ontology for inheritance. Exact type matches
do not need a target ontology; checking a possible subtype does. The `bundle-id:Type`
form is reserved for qualification in scoped gate matching; unscoped matching retains
literal type-string behavior.

An unexamined or unavailable target bundle produces `write-gate-incomplete`. A missing
concept in an examined bundle is a broken reference; changeset reference validation may
reject it before the ontology check. The gate treats a missing concept, wrong bundle
identity, or incompatible target type as an ontology finding and rejects a new or worsened
violation. Neither an existence check nor ungated plan success establishes typed correctness.

The scoped baseline includes the selected bundle's existing baseline, whole examined
target-bundle file snapshots, effective settings and ontology identity/content digests,
catalog bytes and resolved registrations, workspace configuration, and requested scope.
Consequently, even an unrelated authored file change in an examined target bundle can
invalidate a reviewed digest. Apply rechecks these inputs and rejects a changed baseline;
changed or unavailable scoped inputs when applying a retained plan are a
`baseline-conflict`. A fresh command that cannot examine its requested scope can instead
fail with `write-gate-incomplete` before it obtains a comparable baseline.

Shared guards on examined working-tree target bundles remain held through publication of the
selected bundle, excluding cooperating target writers. Catalog mappings are recaptured and checked
before publication, but catalog edits and arbitrary filesystem editors are outside those bundle
guards. This is not an atomic snapshot of all catalog and filesystem activity, nor a transaction
that writes multiple bundles.

Shared ontology changes can affect several bundles. A refusal identifies dependent bundles;
use `--check-dependent-bundles` on the ontology command to examine them explicitly:

```sh
okf ontology update Note knowledge --description "A maintained note" --check-dependent-bundles
```

The operation publishes the sidecar, not consumer concept files. Unavailable required
consumers block the update. Typed targets outside a consumer's examined bundle produce
`write-gate-incomplete`; dependent-sidecar examination does not broaden ordinary reference
traversal. The explicit changeset read scope described above applies to concept changes,
not to ontology sidecar updates. An incomplete check is not an invalid-OKF verdict.

## Understand write guarantees

CLI authored writes use guarded, journaled publication. Multi-file fixes and generated indexes
prepare their write set before publication. Cooperating CLI writers share exclusion; other
filesystem editors are outside that protocol. Publication is atomic per file, not an atomic
multi-document view for readers.

`lint --fix` operates on one selected bundle. Run separate invocations for separate bundles;
there is no rollback across those invocations. Index generation replaces generated navigation
content, so use it only where that replacement is intended. Initialization preserves existing
authored files; a failed attempt can leave empty directories or coordination files.

After interruption, use the publication evidence and
[recovery guidance](troubleshooting.md#recover-an-interrupted-write).
Do not infer that a write was rolled back merely because output was interrupted.

These guarantees describe the CLI. The low-level library `save_ontology(path, ...)` primitive
has no selected-bundle policy context and is not a substitute for the guarded CLI path.

## Format presentation explicitly

[format](../commands/format.md) selects a bundle with `--bundle <path>` (or `--bundle-id`), and
its optional positional selects one concept. Omit that ID for bundle-wide formatting. `--dry-run`
previews without publishing; `--check` reports drift with exit 1, or 0 when clean. Ordinary
invocations publish through the guarded transaction path. YAML policy also applies to normal
concept writes; configured Markdown wrapping runs only through explicit formatting.

Formatting preserves parsed frontmatter values, verification, and generation metadata. It may
normalize YAML comments and scalar presentation, and raw file fingerprints may change. This is
separate from meaningful editing, conformance repair, source refresh, and review. There is no
formatting lint rule; use `format --check` when a presentation gate is wanted.
