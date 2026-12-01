---
type: Command
group: query
mutates: false
title: okf ontology field-type show
description: Inspect one authored reusable field type and its effective definition.
sources:
- resource: crates/okf-cli/src/commands/ontology.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
---
# okf ontology field-type show

Inspect a reusable field type before using or updating it. The output shows both its authored
definition and the effective definition after OKF resolves inherited constraints.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<name>` | positional | yes | Name of the definition to inspect |
| `<bundle>` | positional | no | Bundle directory |

[Global options and command support](../reference/cli-contracts.md#options-for-ontology-field-type-show)
