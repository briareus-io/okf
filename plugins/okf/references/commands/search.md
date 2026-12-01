# okf search

Search concepts by type, tag, text, and/or frontmatter field

```sh
okf search --bundle-id acme.a --scope-bundle acme.b --type Policy --sort id --full-scan --limit 10 --json
```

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

## JSON output

[query-filters](../records/query-filters.md), [concept](../records/concept.md), [concept-identity](../records/concept-identity.md), [scope](../records/scope.md), [projection](../records/projection.md), [query-summary](../records/query-summary.md), [facet](../records/facet.md), [facet-excluded](../records/facet-excluded.md), [relationship](../records/relationship.md), [related-concept](../records/related-concept.md), [expansion-summary](../records/expansion-summary.md), [warning](../records/warning.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-search)

## Choose filters

The positional argument is the bundle, never query text. Text requires `--text`; structured filters work without it. No filters means inventory. Text-search JSON adds `search.score` and bounded `search.matches` to metadata records, not full bodies. Structured-only search has no text-match evidence. `--in title,description` narrows the default fields; adding `frontmatter` broadens them.

## Read and paginate results

Empty results exit successfully and establish only that this query found no matches. Check query-summary and warning records: after a complete scan, repeat with the returned `next_offset` while `has_more` is true. Keep scope, filters, sort, revisions and interpretation consistent across pages. Incomplete scans cannot establish absence, exact totals, or globally ordered pages. --limit does not reduce scan work; offset requests rescan without shared query caches.

## Interpret relationships and facets

Separate nested filters may match different list records; inspect concrete occurrences before attributing their combined conditions to one relationship. Expansion completeness and facet truncation are independent of primary scan completeness.
