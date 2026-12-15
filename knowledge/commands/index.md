# CLI commands

Choose a task below. Each command page lists its arguments. See [shared contracts](../reference/command-contracts.md), [generated globals and records](../reference/cli-contracts.md), and [configuration](../reference/configuration.md).

## Explore a bundle

From this repository, run these commands to browse the documentation, find feedback topics, and read the guide:

```sh
okf browse knowledge
okf search knowledge --text "feedback" --limit 5
okf show guides/capture-local-feedback knowledge
```

Use [show](show.md) for one concept and [read](read.md) to collect several concepts or sections in one invocation.

## Find, inspect and preview

- [okf bundle select](bundle-select.md) — Retain current bundle selection, including before transaction recovery.
- [okf bundle context](bundle-context.md) — Read effective settings and applicable guidance before work.
- [okf bundle resource list](bundle-resource-list.md) — Inventory support resources explicitly.
- [okf bundle resource show](bundle-resource-show.md) — Inspect bounded support content without execution.

- [okf artifact list](artifact-list.md) — Inventories concepts, reserved files, and opaque artifacts under a bundle directory such as references/.
- [okf artifact resolve](artifact-resolve.md) — Resolves an OKF path-valued resource with declaring-concept context and containment checks.
- [okf artifact show](artifact-show.md) — Retrieves a bounded local or explicitly authorized remote artifact without executing it.
- [okf backlinks](backlinks.md) — Lists the concepts that link to a given concept, using the reverse adjacency from the graph.
- [okf browse](browse.md) — Reads a directory's index.md for progressive disclosure, synthesizing it when absent.
- [okf changeset digest](changeset-digest.md) — Reads a guarded baseline token for a selected bundle without an operation document.
- [okf changeset plan](changeset-plan.md) — Validate and preview coordinated single-bundle changes without publishing authored files.
- [okf graph](graph.md) — Renders the entire link graph or a direction- and depth-bounded neighborhood as mermaid, dot, or graphml.
- [okf links](links.md) — Lists the normalized direct concept links defined by one concept and reports whether each target exists.
- [okf list](list.md) — Lists concepts within the selected scope and scan budget.
- [okf ontology field-type list](ontology-field-type-list.md) — List authored reusable field types and their effective definitions.
- [okf ontology field-type show](ontology-field-type-show.md) — Inspect one authored reusable field type and its effective definition.
- [okf ontology list](ontology-list.md) — Lists the concept types defined in the tool-local ontology.yaml with their descriptions.
- [okf ontology show](ontology-show.md) — Shows one concept type's fields and typed reference rules with cardinality.
- [okf resolve](resolve.md) — Resolves a link or concept id to a concrete bundle-relative file path.
- [okf search](search.md) — Searches concepts by type, tag, free text, and/or frontmatter field, returning matching concept records.
- [okf query](query.md) — Run a saved read chain or acquire evidence and evaluate requirements from a versioned definition.
- [okf read](read.md) — Acquire a batch of exact concept bodies, sections, or metadata.
- [okf show](show.md) — Shows a concept in full, as a heading outline with line numbers, or as a selected line range.

## Check quality, freshness and impact

- [okf bundle validate](bundle-validate.md) — Validate manifest schema, rules, and workflows.

- [okf affected](affected.md) — Impact query: given a set of changed links, computes the blast radius of concepts that may need review via a reverse walk, direct by default or --transitive.
- [okf computation check](computation-check.md) — Inspects an Attested Computation contract and its artifacts without executing the computation.
- [okf diff](diff.md) — Concept-level diff of the working tree against a git ref: which concepts were added, removed, or changed.
- [okf doctor](doctor.md) — Diagnoses conformance and compatibility changes before upgrading an existing bundle, with conservative safe repairs.
- [okf lint](lint.md) — Advisory checks where the opinions live: broken links, missing descriptions, orphans, and ontology violations, at error/warn/info severities with a --fail-on threshold.
- [okf scan](scan.md) — Walks the physical bundle tree and reports every Markdown file without parsing concepts.
- [okf source-scan](source-scan.md) — Inventories every regular file in a source directory without parsing it as an OKF bundle.
- [okf stale](stale.md) — Detects extension fingerprint drift and lifecycle expiry using offset-aware, inclusive stale_after comparison.
- [okf stats](stats.md) — Bundle summary: counts by type, trust-tier distribution, count of concepts with stale findings, and orphan count.
- [okf validate](validate.md) — Conformance validation: the spec's three hard rules only (parseable frontmatter, non-empty type, reserved-filename structure).

## Create, edit and maintain

- [okf add](add.md) — Adds a new concept document, scaffolded from the ontology so required fields and reference keys start present.
- [okf artifact put](artifact-put.md) — Writes opaque artifacts and conforming reserved Markdown within a selected bundle.
- [okf changeset apply](changeset-apply.md) — Publish validated coordinated record changes with guarded inputs and recoverable per-file writes.
- [okf changeset recover](changeset-recover.md) — Recover interrupted publication without overwriting intervening edits.
- [okf edit](edit.md) — Edits a concept’s frontmatter or body and invalidates prior verification on a meaningful change.
- [okf format](format.md) — Format YAML and opt-in Markdown prose without changing values or verification.
- [okf init](init.md) — Creates a new empty OKF bundle: base structure plus a starter ontology.yaml.
- [okf mv](mv.md) — Moves a concept and rewrites its affected links and references within the selected bundle.
- [okf ontology add](ontology-add.md) — Defines a new concept type with its typed fields and reference rules, written to ontology.yaml through the lossless ontology editor.
- [okf ontology apply](ontology-apply.md) — Applies dependent ontology declarations and explicit removals in one validated write.
- [okf ontology field-type add](ontology-field-type-add.md) — Adds a reusable structured field type to the ontology.
- [okf ontology field-type remove](ontology-field-type-remove.md) — Removes a reusable structured field type from the ontology.
- [okf ontology field-type update](ontology-field-type-update.md) — Replaces an existing reusable structured field type definition.
- [okf ontology remove](ontology-remove.md) — Removes a concept type from the ontology.
- [okf ontology update](ontology-update.md) — Modifies the fields or references of an existing concept type.
- [okf refresh](refresh.md) — Re-records source fingerprints after a change has been acknowledged, clearing the drift that stale would report.
- [okf rm](rm.md) — Removes a concept, refusing if backlinks would dangle unless --force is given.
- [okf verify](verify.md) — Record a document-level verification event with the reviewer and time.

## Transfer knowledge between bundles

Follow the [project reporting guide](../guides/transfer-between-bundles.md) to push or pull
updates. The CLI accepts [push, publish and pull](../reference/transfers.md#direction-and-aliases)
as aliases for `transfer`. The [publish](../skills/publish.md) and [ingest](../skills/ingest.md)
skills can also work without a specification.

- [okf transfer validate](transfer-validate.md) — Check a transfer specification against its source and destination bundles.
- [okf transfer status](transfer-status.md) — Compare selected concepts and destination content with the transfer ledger.
- [okf transfer plan](transfer-plan.md) — Save a reviewable transfer plan without writing destination concepts.
- [okf transfer apply](transfer-apply.md) — Write reviewed destination concepts and record the accepted transfer baseline.
- [okf transfer recover](transfer-recover.md) — Reconcile interrupted destination writes with the pending transfer ledger.

## Render documentation

- [okf docs](docs.md) — Export a bundle as Markdown, HTML, GraphML, or Obsidian Markdown, or regenerate its directory indexes.
- [okf render](render.md) — Render captured knowledge and evidence from a complete query result.

## Inspect the tool and catalog

- [okf catalog](catalog.md) — Inspects configured and effective catalog locations, availability and bundle settings.
- [okf schema](schema.md) — Prints machine-readable CLI metadata as NDJSON: commands, mutation conditions, typed arguments, resolution, and output shapes.
- [okf version](version.md) — Prints the CLI version and the OKF spec version(s) it supports.

## Manage dependency snapshots

- [okf catalog sync](catalog-sync.md) — Materialize an accepted lock or check local correspondence offline.
- [okf catalog update](catalog-update.md) — Plan and explicitly apply a reviewed dependency update.

## Local feedback

[Write and export feedback](../guides/capture-local-feedback.md#create-a-draft) with counting enabled or disabled.

- [okf learn draft](learn-draft.md) — Create a private Markdown draft.
- [okf learn export](learn-export.md) — Preview a draft and copy it to a chosen local file.

[Count recurring CLI outcomes](../guides/capture-local-feedback.md#optionally-count-recurring-cli-outcomes) to see how often recognized patterns occur.

- [okf learn status](learn-status.md) — Check whether counting is enabled and where drafts are stored.
- [okf learn enable](learn-enable.md) — Start counting after confirming in a terminal.
- [okf learn report](learn-report.md) — See which patterns occurred and how many invocations each affected.
- [okf learn disable](learn-disable.md) — Stop counting and keep existing counts and drafts.
- [okf learn purge](learn-purge.md) — Delete managed counts and drafts and disable counting.
