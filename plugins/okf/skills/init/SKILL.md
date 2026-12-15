---
name: init
description: Start OKF v0.2 bundles and local multi-bundle catalogs, configure per-bundle settings, and scaffold concepts or exact Attested Computations. Use for new bundles or catalog setup; use migrate or ingest for existing material and repair for an existing KB.
---

# Initialize an OKF bundle

For reusable bundle-to-bundle transfers, see the [push and pull workflows](../../references/transfer/guidance.md).

## Shared operating protocol

Read and follow the [shared OKF protocol](../../references/bundle-context.md) before CLI-dependent
work. It defines compatibility checks, bundle context, scope, output evidence, validation profiles,
and authoring conventions.

[Create a bundle](../../references/commands/init.md) · [Scaffold a concept](../../references/commands/add.md) · [Define a reusable type](../../references/commands/ontology-field-type-add.md).
See the [command index](references/cli.md) for other operations.

Use the CLI for concept/artifact writes and checks; author manifest/catalog configuration with
scoped file edits following the setup reference. Use the domain, scope, and modeling choices already supplied;
choose ordinary defaults for reversible scaffolding. Ask only about unresolved choices that
materially change the requested bundle.

## CLI and bundle access

In multi-step work, set `OKF_BUNDLE` once. One fully qualified example is `okf add notes/hello
<bundle> --type Note`. If the installed version differs or rejects documented syntax, use that
command's `--help` output as the runtime authority.

Inspect bundle content through `okf browse`, `okf search`, `okf list`, and targeted `okf show`. For
text search, use `okf search <bundle> --text "query terms" --limit 10`; the positional is always the
bundle path, never the query. Use `okf list <bundle>` for an unfiltered inventory. For a large
concept, use `okf show <concept-id> <bundle> --outline`, then select the full heading path
with `--section` or the needed lines with `--lines <START:END>`.

When setting up a repeated read, use a query preset for reusable filters on one operation.
For a sequence of relationship hops, define a saved query in the primary bundle's manifest
and exercise it on a known start. The [catalog example](references/multi-bundle.md#save-a-recurring-policy-lookup)
includes a definition and a scoped invocation.

## Portable OKF versus local policy

- Required for bundle conformance: parseable frontmatter, non-empty `type`, and valid reserved
  `index.md`/`log.md` structures. Unknown custom type strings are valid.
- Recommended: `title`, `description`, applicable `resource`, `tags`, useful Markdown structure, and
  absolute bundle-relative concept links.
- Optional with defined semantics: `sources`, `generated`, `verified`, lifecycle fields, and the
  Attested Computation family.
- `ontology.yaml`, source `kind`/`fingerprint`, and sync metadata are tool extensions. Ontology lint
  is advisory and never changes OKF conformance.

## Workflow

For temporary tasks, defects, or milestones, use the [operational-bundle example](references/operational-bundle.md).
It combines stable authored IDs, dependency references, complete inventory reads, and guarded batch
writes without routine source fingerprints. Keep application readiness and ID-allocation policy in
the consuming harness.

1. Choose bundle boundaries from ownership, update/release cycles, and distribution needs; use
   directories within one bundle when these are shared. For multiple bundles, follow the
   [catalog setup example](references/multi-bundle.md) to create nonoverlapping roots, stable IDs,
   catalog defaults, portable bundle manifests, and optional machine-local overrides. Keep ordinary
   paths valid or choose explicit `okf://<bundle-id>/<path>` references. Qualified catalog IDs are
   CLI targets, not authored Markdown link syntax. Reuse registered IDs for existing repositories.
   Registration alone does not clone or fetch; dependency setup uses explicit catalog lifecycle work.
   Run `okf init <bundle>`; it creates an empty ontology sidecar by default. Use `okf init <bundle>
   --no-ontology` when no local ontology is wanted. Confirm that its root index is structurally
   valid with `okf validate <bundle> --profile bundle`; an empty bundle still needs a non-empty `#` heading when
   indexed.
2. If local type rules add value, define them with `okf ontology add <name> <bundle>` and inspect
   them with `okf ontology show <name> <bundle>`. Do not present this sidecar as an OKF registry or
   requirement. Keep exact type strings; unknown types remain portable. For reusable nested types
   or semantic relationships, use the ontology skill's
   [structured authoring example](../ontology/references/structured-authoring.md); structured CLI examples
   describe the YAML inputs and bulk apply workflow. Inspect configured ontology paths before editing.
3. Create ordinary concepts with `okf add <path> <bundle> --type <Type> --body
   @/tmp/concept-body.md`. Add grounded title and description with `--title "Title"
   --description "Summary"`. The file contains Markdown body only;
   unreadable input fails before creating a skeleton. Add a source with `okf edit <concept-id>
   <bundle> --add-source
   "resource=<path>,id=source-1"`. If generation provenance is desired, pass `--generated-by
   <actor>` to add; the CLI supplies the timestamp. Never label agent-authored material
   `human:<id>`.
4. Only for a requested computation, use exact `Attested Computation` with `okf add <path> <bundle>
   --attested --runtime <runtime>`. Read [concept authoring](../../references/commands/add.md) and [computation checks](../../references/commands/computation-check.md) for
   parameters, inline/file forms, and contract resources. Inspect with `okf computation check
   <concept-id> <bundle>`; this does not execute or attest a run.
5. Add portable Markdown links for relationships. Ontology references may supplement them.
   For cross-bundle sources, preserve the document-relative `resource` and make optional
   `bundle_ref.id`/root-relative `bundle_ref.path` identify the same material. Inspect `okf catalog`
   and check the edge with explicitly scoped `okf links` before relying on it; the setup example
   includes a complete source mapping and checks. Snapshot expectations are optional and must not
   silently replace the ordinary target.
6. Run `okf validate <bundle> --profile bundle`, then advisory `okf lint <bundle> --fail-on never`. Generate indexes
   with `okf docs <bundle> --format index` only when their bodies are generated content or
   replacement is already authorized; the command replaces index prose across the bundle. Preserve
   curated indexes otherwise. Confirm generated indexes with `okf browse <bundle>`.

For authored sources that opt into fingerprints, review the final evidence before recording a
baseline with `okf refresh <concept-id> <bundle> --fail-on skipped`. Interpret findings and failure
policies using the shared source-health rules.

## Author concise operating guidance

When the bundle needs local rules, follow the [guidance authoring example](references/guidance.md).
Keep mandatory invariants short, map them to every operation where they matter, and put longer
procedures into named workflows or optional `tier: reference` rules. An `edit` can change type,
ownership, or relationships; do not remove all modeling rules from it to optimize prose corrections.
Measure delivered instruction bytes with `bundle context --stats` before broadening rule mappings.

For a bundle that will use compiled queries, check `okf version --json` for manifest v2 and
named query v2 support across its readers. Describe the concept types, reusable types,
references, and relationship rules that the query relies on. Author presets with explicit
types, tags, and predicates. Use ontology-declared relationships for authored graph traversal.
Write separate requirements for an explicitly declared collection, a qualifying match, and the
acquisition of required text. Use optional selections for preferences and preserve their gaps.

Select query-specific instructions on `query` and other applicable read operations. Reference
saved queries by name in a workflow's `uses_queries`, then inspect the workflow with
`okf bundle context <bundle> --workflow <id> --format agent`. Inspection exposes declarations
without starting a workflow or running a query. Validate the manifest, then evaluate the query
explicitly against a known start and a controlled missing case before relying on its requirements.

## Supporting material

`references/` is optional: Markdown files there are concepts; other files are artifacts. Copy only
material within the authorized scope and preserve its provenance. Use `okf artifact list <bundle>`
to inventory its default `references/` directory, or add `--directory <directory>` for another
directory. Resolve paths with `okf artifact resolve <resource> <bundle>` with `--from <concept-id>` only for document-relative references;
consult [bounded artifact reads](../../references/commands/artifact-show.md) for bounded reads and external-source handling.
Inspection never authorizes execution.

For an authorized artifact copy or authored schema, use `okf artifact put
contracts/x/references/schema.json @/tmp/schema.json <bundle>`. The destination is bundle-relative;
the input file is relative to cwd. Creation is the default; use `--replace` only for an intended
replacement. Writes preserve recorded fingerprints, so review citing concepts before refreshing
them. This command does not execute artifacts or grant permission to copy external material.

Report what was created, validation, and relevant lint findings. Include computation or artifact
details only when those features were used.
