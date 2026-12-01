---
type: Command
group: query
mutates: false
title: okf list
description: Lists concepts within the selected scope and scan budget.
sources:
- resource: crates/okf-cli/src/commands/query.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf list

List the concepts in a bundle when you want to see what it contains. The default table shows each
concept's ID, type, trust tier, status, and title.

## Example

List the first ten command concepts in the repository's documentation bundle.

```sh
okf list knowledge --type Command --limit 10
```

Use `--tag` or `--field key=value` to narrow the list. Use `--view` or `--columns` to choose table columns. For machine-readable results, `--json` returns concept records with their authored metadata, and `--project` selects particular fields.

A page limit controls how many matches you receive. A scan limit controls how many documents OKF
examines. The JSON query summary reports both scan coverage and whether more matches remain. Only
selected bundles enter the scan.

Use `--expand` to include outbound relationships for each match. Expansion filters apply before the expansion limits and affect only the related items. For text matching see [search](search.md). For facets, projections, and related records see [Query structured records](../guides/query-structured-records.md).

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--type <value>` | string | no | Filter by exact concept `type` |
| `--tag <value>` | string | no | Filter by membership in the concept's `tags` |
| `--text <value>` | repeatable text | no | Text query (repeatable). Repeated phrases use AND semantics by default |
| `--match <value>` | string | no | Text matching: phrase, all tokens, any token, or literal source text (default: `phrase`) |
| `--in <value>` | repeatable text | no | Text fields to search (comma-separated or repeatable). Choices: `id`, `title`, `description`, `body`, `frontmatter` (default: `id,title,description,body`) |
| `--sort <value>` | string | no | Result order: deterministic relevance or concept id (default: `relevance`) |
| `--limit <value>` | int | no | Return at most this many results after all filters and sorting |
| `--field <value>` | repeatable text | no | Filter by a frontmatter field, `key=value` (repeatable; AND) |
| `--facet-filter <value>` | repeatable text | no | Typed selector condition: =, !=, [not] in, exists, absent, is [not] null; join with OR (repeatable; AND) |
| `--facets` | flag | no | Emit JSON facets over all matches, before pagination |
| `--facet <value>` | repeatable text | no | Facet selector (repeatable); does not bypass high cardinality guard |
| `--offset <value>` | int | no | Start page at this nonnegative offset; requires a positive limit |
| `--scan-limit <value>` | int | no | Maximum examined documents across scope (positive) |
| `--full-scan` | flag | no | Examine the entire selected scope without a document scan budget |
| `--project <value>` | repeatable text | no | Explicit metadata projection selector (repeatable). Computed fields: $id, $bundle, $version, $trust_tier, $effective_status |
| `--no-align` | flag | no | Render concept tables with tab-separated cells and no padding |
| `--columns <value>` | repeatable text | no | Human output column selector (repeatable) |
| `--view <value>` | string | no | Named bundle display view |
| `--no-expand` | flag | no | Disable configured human view expansion |
| `--expansion-edges <value>` | int | no | Maximum edge occurrences per primary hit (1..100) (default: `10`) |
| `--expansion-targets <value>` | int | no | Maximum distinct target payloads per query (1..1000) (default: `100`) |
| `--expansion-bytes <value>` | int | no | Maximum serialized expansion bytes (1..1048576) (default: `262144`) |
| `--preset <value>` | string | no | Apply a named list or search preset from the bundle manifest before command-line filters |
| `--clear-filter <value>` | repeatable text | no | Drop an inherited query filter: type, tag, text, field, or facet-filter. Repeat for additional categories |
| `--expand-kind <value>` | repeatable text | no | During relationship expansion, keep edges with this authored relationship label |
| `--expand-inverse-kind <value>` | repeatable text | no | During expansion, keep edges with this inverse label in the ontology |
| `--expand-related-type <value>` | repeatable text | no | During expansion, keep related concepts with this exact type |
| `--expand-edge-filter <value>` | repeatable text | no | During expansion, require a condition on the relationship’s attributes, e.g. 'required=true' |
| `--expand-related-filter <value>` | repeatable text | no | During expansion, require a condition on the related concept’s metadata, e.g. 'audience=user' |
| `--expand <value>` | repeatable text | no | Expand selected outbound relationship rule (repeatable) |
| `--target-field <value>` | repeatable text | no | Metadata selector for related targets (repeatable) |

[Global options and command support](../reference/cli-contracts.md#options-for-list)
