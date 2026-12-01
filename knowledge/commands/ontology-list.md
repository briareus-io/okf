---
type: Command
group: query
mutates: false
title: okf ontology list
description: >-
  Lists the concept types defined in the tool-local ontology.yaml with their
  descriptions.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf ontology list

List the concept type names and descriptions from the selected bundle’s `ontology.yaml`. Use a name from the list with [ontology show](ontology-show.md) to inspect its fields and reference rules.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |

[Global options and command support](../reference/cli-contracts.md#options-for-ontology-list)
