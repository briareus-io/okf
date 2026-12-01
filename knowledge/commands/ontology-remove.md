---
type: Command
group: mutate
mutates: true
title: okf ontology remove
description: Removes a concept type from the ontology.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf ontology remove

Remove a concept type definition from `ontology.yaml`. Existing concept documents keep their type and contents. Use `--dry-run` to preview the change.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<name>` | positional | yes | Name of the definition to remove |
| `<bundle>` | positional | no | Bundle directory |
| `--dry-run` | flag | no | Validate and preview the change without changing ontology.yaml |
| `--check-dependent-bundles` | flag | no | Examine every registered consumer of a shared ontology sidecar |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

[Global options and command support](../reference/cli-contracts.md#options-for-ontology-remove)
