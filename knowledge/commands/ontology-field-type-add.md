---
type: Command
group: mutate
mutates: true
title: okf ontology field-type add
description: Adds a reusable structured field type to the ontology.
sources:
- resource: crates/okf-core/src/ontology/edit.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
last_modified: 2026-10-05T10:16:06Z
---
# okf ontology field-type add

Define a reusable field type in `ontology.yaml`. Supply its complete definition with `--from`. If the name already exists, use [field-type update](ontology-field-type-update.md).

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<name>` | positional | yes | Reusable field-type name |
| `<bundle>` | positional | no | Bundle directory |
| `--from <value>` | string | yes | Complete field-type definition: inline YAML, @file, a file path, or stdin (-) |
| `--dry-run` | flag | no | Validate and preview the change without changing ontology.yaml |
| `--check-dependent-bundles` | flag | no | Examine every registered consumer of a shared ontology sidecar |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

[Global options and command support](../reference/cli-contracts.md#options-for-ontology-field-type-add)

## Example

```sh
okf ontology field-type add money knowledge --from '{base: int, min: 0}' --dry-run
```
