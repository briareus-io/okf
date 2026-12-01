# okf backlinks

Concepts that link to a given concept

```sh
okf backlinks policies/review knowledge
```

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
| `--no-align` | flag | no | Render concept tables with tab-separated cells and no padding |

## JSON output

[concept](../records/concept.md), [relationship](../records/relationship.md), [scope](../records/scope.md), [bundle-backlink](../records/bundle-backlink.md), [bundle-edge](../records/bundle-edge.md), [query-filters](../records/query-filters.md), [relationship-query-summary](../records/relationship-query-summary.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-backlinks)


