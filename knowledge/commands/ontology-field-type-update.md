---
type: Command
group: mutate
mutates: true
title: okf ontology field-type update
description: Replaces an existing reusable structured field type definition.
sources:
- resource: crates/okf-core/src/ontology/edit.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
last_modified: 2026-10-05T10:16:06Z
---
# okf ontology field-type update

Replace a reusable field type's complete definition with `--from`. Include any inheritance declarations, constraints, and extension keys you want to keep. After applying the change, run [okf lint](lint.md) on bundles that use the type to find concepts that violate the revised rules.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<name>` | positional | yes | Reusable field-type name |
| `<bundle>` | positional | no | Bundle directory |
| `--from <value>` | string | yes | Complete field-type definition: inline YAML, @file, a file path, or stdin (-) |
| `--dry-run` | flag | no | Validate and preview the change without changing ontology.yaml |
| `--check-dependent-bundles` | flag | no | Examine every registered consumer of a shared ontology sidecar |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

[Global options and command support](../reference/cli-contracts.md#options-for-ontology-field-type-update)

## Example

Use a bundle that declares `money`. Supply its revised full definition in `money-proposed.yaml`.

```sh
okf ontology field-type update money knowledge --from money-proposed.yaml --dry-run --check-dependent-bundles
```
