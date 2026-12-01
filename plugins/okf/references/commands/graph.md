# okf graph

Render the link graph (or a bounded rooted neighborhood) as mermaid/dot/graphml

```sh
okf graph knowledge
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `--kind <value>` | repeatable text | no | Match the relationship label authored on the source, e.g. uses. This label stays the same when following an edge backwards |
| `--inverse-kind <value>` | repeatable text | no | Match the inverse label declared in the ontology, e.g. used-by for an authored uses relationship |
| `--related-type <value>` | repeatable text | no | Match the exact concept type at the other end of the edge: the target when following outgoing links, the source for incoming links |
| `--rule <value>` | repeatable text | no | Match the name of the relationship rule in the source concept’s ontology |
| `--edge-filter <value>` | repeatable text | no | Require a condition on attributes of the same relationship occurrence, e.g. 'required=true'. Repeat to require all conditions |
| `--related-filter <value>` | repeatable text | no | Require a metadata condition on the concept at the other end, e.g. 'audience=user'. Repeat to require all conditions |
| `--preset <value>` | string | no | Load a named relationship-filter preset from the bundle manifest. Explicit filters replace the corresponding preset categories |
| `--clear-filter <value>` | repeatable text | no | Drop an inherited preset category: kind, inverse-kind, related-type, rule, edge, or related. Repeat for additional categories |
| `<bundle>` | positional | no | Bundle directory |
| `--root <value>` | string | no | Optional concept at the neighborhood root; without one, render the entire graph |
| `--format <value>` | string | no | Choose the graph encoding: mermaid, dot, or graphml (default: `mermaid`) |
| `--direction <value>` | string | no | Follow links to their targets (outgoing), back to their sources (incoming), or in both directions (both) (default: `outgoing`) |
| `--depth <value>` | int | no | Stop after this many hops from --root. Use 0 for the root alone or 1 for direct neighbors. Omit for unlimited depth |

## JSON output

`graph`, [scope](../records/scope.md), [bundle-node](../records/bundle-node.md), [bundle-edge](../records/bundle-edge.md), [query-filters](../records/query-filters.md), [relationship-query-summary](../records/relationship-query-summary.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-graph)


