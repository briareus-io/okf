---
type: Command
group: query
mutates: false
title: okf links
description: >-
  Lists the normalized direct concept links defined by one concept and reports whether
  each target exists.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/query.rs
  kind: git-path
- resource: crates/okf-core/src/model/link.rs
  kind: git-path
last_modified: 2026-10-19T03:58:59Z
---
# okf links

List the concepts one concept links to. The compact output groups links to the same target, omits
external and self links, and shows missing concept targets. OKF reads declared frontmatter
references, internal Markdown sources, and body links.

## Example

Find the commands the context guide declares it uses.

```sh
okf links guides/compile-context knowledge --kind uses --related-type Command --details
```

Use `--details` to inspect each authored relationship, including multiple occurrences to the same target, semantic self-edges, and external or unknown-kind occurrences. Each carries its label, configured inverse label, field path, attributes, and status. Ordinary links have no semantic label.

Local detailed JSON uses `relationship` records for semantic occurrences and `link` records for remaining ordinary targets. Catalog output carries bundle and version identity in `scope` and `bundle-edge` records, with semantic details under `relationship`.

Use `--edge-filter` for attributes of one relationship occurrence and `--related-filter` for metadata of the concept at the other end. Filters apply before duplicate removal and pagination. Explicit filter categories replace the same categories from a named preset. Use `--clear-filter` to remove an inherited category.

For the opposite direction see [backlinks](backlinks.md). To follow more than one hop see [graph](graph.md).

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<concept>` | positional | yes | Concept ID whose outgoing links or incoming backlinks to inspect |
| `<bundle>` | positional | no | Path to the bundle directory. Omit to use the selected bundle |
| `--details` | flag | no | Include individual relationship occurrences with their labels, field paths, and attributes |
| `--kind <value>` | repeatable text | no | Match the relationship label authored on the source, e.g. uses. This label stays the same when following an edge backwards |
| `--inverse-kind <value>` | repeatable text | no | Match the inverse label declared in the ontology, e.g. used-by for an authored uses relationship |
| `--related-type <value>` | repeatable text | no | Match the exact concept type at the other end of the edge: the target when following outgoing links, the source for incoming links |
| `--rule <value>` | repeatable text | no | Match the name of the relationship rule in the source concept’s ontology |
| `--edge-filter <value>` | repeatable text | no | Require a condition on attributes of the same relationship occurrence, e.g. 'required=true'. Repeat to require all conditions |
| `--related-filter <value>` | repeatable text | no | Require a metadata condition on the concept at the other end, e.g. 'audience=user'. Repeat to require all conditions |
| `--preset <value>` | string | no | Load a named relationship-filter preset from the bundle manifest. Explicit filters replace the corresponding preset categories |
| `--clear-filter <value>` | repeatable text | no | Drop an inherited preset category: kind, inverse-kind, related-type, rule, edge, or related. Repeat for additional categories |
| `--limit <value>` | int | no | Return at most this many results after filtering. Use a positive count |
| `--offset <value>` | int | no | Skip this many filtered results before returning the page. Requires --limit (default: `0`) |
| `--scan-limit <value>` | int | no | Examine at most this many concept documents. A partial scan can leave additional matches unknown |
| `--full-scan` | flag | no | Examine every eligible document in the selected scope. A result limit still controls the returned page |

[Global options and command support](../reference/cli-contracts.md#options-for-links)
