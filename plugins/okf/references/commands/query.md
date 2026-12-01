# okf query

Run a saved read chain or a versioned context query

```sh
okf query triage-notes features/export --bundle-id acme.product --project owner --json
```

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

## JSON output

| Query definition | Possible records |
| --- | --- |
| Version 2 | [query-result](../records/query-result.md) |
| Unversioned | [saved-query-summary](../records/saved-query-summary.md) |

Depending on the query and scope, the stream can also carry [scope](../records/scope.md), [concept-identity](../records/concept-identity.md), [concept](../records/concept.md), [projection](../records/projection.md), [body](../records/body.md), [outline](../records/outline.md), [section](../records/section.md), [warning](../records/warning.md), [snapshot-context](../records/snapshot-context.md), [guidance-scope](../records/guidance-scope.md), [guidance](../records/guidance.md).

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-query)


