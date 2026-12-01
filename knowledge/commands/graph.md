---
type: Command
group: query
mutates: false
title: okf graph
description: >-
  Renders the entire link graph or a direction- and depth-bounded neighborhood as
  mermaid, dot, or graphml.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/query.rs
  kind: git-path
- resource: crates/okf-core/src/graph/render.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf graph

Renders the entire link graph or a rooted neighborhood as mermaid, dot, or graphml. Rooted views
can follow incoming, outgoing, or both edge directions and stop at a maximum neighbor distance.
Use [links](links.md) when only one concept's direct outbound targets are needed.
With `--json`, the selected graph artifact is returned as one `graph` record containing its
format, root, direction, depth, and content.

Cross-bundle nodes retain bundle identity, concept ID and version evidence. Registration alone does
not widen examination scope. Edges preserve original references, unresolved statuses and optional
provenance snapshot evidence; current candidates are separate from matched requests. Working-tree
versions remain mutable rather than being labeled immutable commits.

## Filtered traversal

Relationship predicates and explicit manifest presets filter traversed edges before depth expansion.
They change reachability, not merely the drawing. The requested root remains visible even when no
edge matches. Report the effective predicate and partial examination rather than describing a
filtered graph as the complete relationship graph. Safety and mutation dependency checks do not
inherit these exploratory filters.

## Arguments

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

[Global options and command support](../reference/cli-contracts.md#options-for-graph)

## Example

Find guides that declare they use `okf read`. Start at the command and follow incoming
`uses` relationships one hop to their source guides.

```sh
okf graph knowledge --root commands/read --direction incoming --depth 1 --kind uses --related-type Guide
```
