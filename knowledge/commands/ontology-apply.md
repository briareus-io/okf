---
type: Command
group: mutate
mutates: true
title: okf ontology apply
description: Applies dependent ontology declarations and explicit removals in one validated write.
sources:
- resource: crates/okf-core/src/ontology/edit.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
last_modified: 2026-10-05T10:16:06Z
---
# okf ontology apply

Change related ontology declarations in one write. Use this command when one declaration depends on
another, such as adding a reusable field type and using it in a concept type.

Pass a YAML or JSON document with `--from`. The `field_types` map names reusable types and the `concepts` map names concept types. Within a concept, each supplied field, reference, or relationship replaces that entire entry. Omitted entries keep their definitions.

To delete entries, list their names under `remove`. At the top level, group names by `field_types` or `concepts`. Within a concept, group names by `fields`, `references`, or `relationships`. OKF rejects conflicting operations and validates the combined result before writing.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--from <value>` | string | yes | Coordinated change document: inline YAML, @file, a file path, or stdin (-) |
| `--dry-run` | flag | no | Validate and preview the change without changing ontology.yaml |
| `--check-dependent-bundles` | flag | no | Examine every registered consumer of a shared ontology sidecar |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

[Global options and command support](../reference/cli-contracts.md#options-for-ontology-apply)

## Example

Preview a nonnegative integer type named `money` and an `Invoice.total` field that uses it. Other fields on `Invoice` retain their definitions.

```sh
okf ontology apply knowledge --from '{field_types: {money: {base: int, min: 0}}, concepts: {Invoice: {fields: {total: {type: money}}}}}' --dry-run
```
