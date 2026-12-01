---
type: Command
group: query
mutates: false
title: okf search
description: >-
  Searches concepts by type, tag, free text, and/or frontmatter field, returning matching
  concept records.
sources:
- resource: crates/okf-cli/src/commands/query.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf search

Find concepts by words in their IDs, titles, descriptions, or bodies. Combine `--text` with a type, tag, or metadata filter to narrow the results.

## Example

Find guides whose titles or bodies contain both words, even when the words occur apart.

```sh
okf search knowledge --type Guide --text "saved query" --match all --in title,body
```

The default `phrase` mode is case-insensitive and matches both reader-visible Markdown and literal source. Inline formatting, link destinations, and soft line wraps within a paragraph do not break a visible phrase. Repeated `--text` phrases must all match. Use `--match any` for any token or `--match literal` to match Markdown source characters.

Add `frontmatter` to `--in` to search arbitrary metadata values. Results rank exact ID and title matches above matches in descriptions, frontmatter, and bodies. Use `--sort id` for ID order. OKF sorts all matches before it applies `--limit`.

With `--json`, each concept record includes `search.score` and `search.matches`. A match includes the phrase or token, field, and snippet. For a body match, pass its one-based document line to [show](show.md) with `--lines`. Metadata matches have a null line.

For an exact metadata key use `--field`. For typed conditions use `--facet-filter`. Facets count matches before pagination. Relationship expansion filters only the outbound items attached to each hit. See [Query structured records](../guides/query-structured-records.md) for worked examples.

Repeated facet conditions must all match. Use `in` for alternatives within one condition. Missing and null values do not satisfy negative membership tests, while a present empty list can. OKF reports incompatible types instead of converting them. Use `--project` for separate projection records. Display views and columns preserve the authored frontmatter.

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

[Global options and command support](../reference/cli-contracts.md#options-for-search)
