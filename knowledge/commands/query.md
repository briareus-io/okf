---
type: Command
group: query
mutates: false
title: okf query
description: >-
  Run a saved read chain or acquire evidence and evaluate requirements from a versioned
  definition.
sources:
- resource: crates/okf-cli/src/commands/saved_query.rs
  kind: git-path
---
# okf query

Run a query by its name in the primary bundle’s `settings.saved_queries`. For a query that starts from one concept, supply its ID after the name. Omit the ID when the query starts from a list or search preset.

## Run an unversioned query

Run the unversioned `task-specifications` query from the repository root. It follows the task’s outgoing relationships to the specification concepts in the selected bundle.

```sh
okf query task-specifications /replace-meter --catalog knowledge/.okf-bundle/examples/context-compiler/okf-catalog.yaml --bundle-id garden.tasks --scope-bundle garden.specifications --json
```

For an unversioned query, filters and pagination apply to the final concepts in the chain. Select metadata with `--project` or read text with `--outline`, `--body`, or `--section`. A local working-tree query starting from a concept and following only outbound links can read just the reached documents. Its summary reports `strategy: outgoing` and the number examined. Incoming hops, preset starts, explicit scope, and historical reads use the scoped graph. See [Save and run a query](../guides/save-and-run-queries.md).

For [transfer between bundles](../reference/transfers.md#select-concepts-with-a-saved-query),
an unversioned query with a list or search preset start can select the concepts to map.
The transfer reads whole endpoint documents even when `select` displays only a few fields.

## Run a version 2 query

A version 2 definition selects evidence and evaluates requirements. To vary the selection, pass values for its declared inputs with `--inputs`. The following example assumes the [worked workspace](../guides/compile-context.md#run-the-saved-query) and runs from its catalog directory.

```sh
okf query task-context /replace-meter --bundle-id garden.tasks --scope-bundle garden.specifications --scope-bundle garden.procedures --scope-bundle garden.policies --at 2026-11-30T12:00:00Z --explain --json
```

Inspect the result for examination, acquisition, content, and delivery coverage as well as the outcome of each mandatory requirement. For the settings that control selection and requirements, see [versioned query definition fields](../reference/versioned-queries.md).

For a readable handoff, use `--format md` or `--format agent` on a version 2 query. If you saved its complete `--json` stream, [render the captured result](render.md) in either format later.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<name>` | positional | yes | Saved query name in the primary bundle manifest |
| `<concept>` | positional | no | Starting concept for a concept-start query |
| `--bundle <value>` | path | no | Path to the primary bundle |
| `--type <value>` | string | no | Filter by exact concept `type` |
| `--tag <value>` | string | no | Filter by membership in the concept's `tags` |
| `--text <value>` | repeatable text | no | Text query (repeatable). Repeated phrases use AND semantics by default |
| `--match <value>` | string | no | Text matching: phrase, all tokens, any token, or literal source text (default: `phrase`) |
| `--in <value>` | repeatable text | no | Text fields to search (comma-separated or repeatable). Choices: `id`, `title`, `description`, `body`, `frontmatter` (default: `id,title,description,body`) |
| `--sort <value>` | string | no | Result order: deterministic relevance or concept id (default: `relevance`) |
| `--limit <value>` | int | no | Return at most this many results after all filters and sorting |
| `--field <value>` | repeatable text | no | Filter by a frontmatter field, `key=value` (repeatable; AND) |
| `--facet-filter <value>` | repeatable text | no | Typed selector condition: =, !=, [not] in, exists, absent, is [not] null; join with OR (repeatable; AND) |
| `--offset <value>` | int | no | Start page at this nonnegative offset; requires a positive limit |
| `--scan-limit <value>` | int | no | Maximum examined documents across scope (positive) |
| `--full-scan` | flag | no | Examine the entire selected scope without a document scan budget |
| `--project <value>` | repeatable text | no | Explicit metadata projection selector (repeatable). Computed fields: $id, $bundle, $version, $trust_tier, $effective_status |
| `--body` | flag | no | Read the body of each matching concept |
| `--outline` | flag | no | Read the heading outline of each matching concept |
| `--section <value>` | string | no | Full heading path as a JSON array of titles |
| `--inputs <value>` | string | no | V2 only. Declared parameter values as YAML/JSON, inline, @file, or stdin (-) |
| `--at <value>` | string | no | V2 only. Timezone-aware RFC3339 evaluation instant, for selected sources |
| `--passage-bytes <value>` | int | no | V2 only. Positive retained passage byte limit |
| `--explain` | flag | no | V2 only. Include bounded evaluation explanation in the acquired result |
| `--expect <value>` | string | no | V2 only. Compare to an earlier acquired result stream (@file or stdin) |
| `--format <value>` | string | no | V2 only. Render the acquired result for an agent or as Markdown. Choices: `agent`, `md` |

[Global options and command support](../reference/cli-contracts.md#options-for-query)
