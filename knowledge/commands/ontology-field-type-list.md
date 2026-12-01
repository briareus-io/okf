---
type: Command
group: query
mutates: false
title: okf ontology field-type list
description: List authored reusable field types and their effective definitions.
sources:
- resource: crates/okf-cli/src/commands/ontology.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
---
# okf ontology field-type list

List each reusable field type with the type it extends or its base type. Use `--json` for each authored definition and its effective constraints, or [field-type show](ontology-field-type-show.md) to inspect one type.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |

[Global options and command support](../reference/cli-contracts.md#options-for-ontology-field-type-list)
