---
type: Command
group: mutate
mutates: true
title: okf ontology field-type remove
description: Removes a reusable structured field type from the ontology.
sources:
- resource: crates/okf-core/src/ontology/edit.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
last_modified: 2026-10-05T10:16:06Z
---
# okf ontology field-type remove

Remove a reusable field type from `ontology.yaml`. If another definition still uses the type, removal fails. Use [ontology apply](ontology-apply.md) to change the dependent definitions and remove the type in a single write.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<name>` | positional | yes | Reusable field-type name to remove |
| `<bundle>` | positional | no | Bundle directory |
| `--dry-run` | flag | no | Validate and preview the change without changing ontology.yaml |
| `--check-dependent-bundles` | flag | no | Examine every registered consumer of a shared ontology sidecar |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

[Global options and command support](../reference/cli-contracts.md#options-for-ontology-field-type-remove)
