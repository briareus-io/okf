---
type: Command
group: mutate
mutates: true
title: okf ontology update
description: Modifies the fields or references of an existing concept type.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
- resource: crates/okf-core/src/ontology/edit.rs
  kind: git-path
- resource: crates/okf-cli/src/structured.rs
  kind: git-path
last_modified: 2026-10-05T10:16:06Z
---
# okf ontology update

Change an existing concept type's description, fields, reference rules, or relationships. Supply a single declaration with a flag, or pass a concept-type definition with `--from`. Each supplied field, reference, or relationship replaces its entire named entry. For example, when changing a field's type, include any constraints it should keep. Omitted entries keep their current definitions.

Use `--remove-field`, `--remove-ref`, or `--remove-relationship` to delete an entry by name. OKF rejects overlapping edits to the same entry.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<name>` | positional | yes | Concept type name |
| `<bundle>` | positional | no | Bundle directory |
| `--description <value>` | string | no | Description of the concept type |
| `--field <value>` | repeatable text | no | A typed field, `key:type[:required][:v1\|v2\|...]` (repeatable) |
| `--ref <value>` | repeatable text | no | A reference rule, `key:Target[\|Target2]:cardinality` (repeatable) |
| `--remove-field <value>` | repeatable text | no | Remove a typed field (update only; repeatable) |
| `--remove-ref <value>` | repeatable text | no | Remove a reference rule (update only; repeatable) |
| `--field-yaml <value>` | repeatable text | no | A complete field declaration, key=YAML\|@file\|- (repeatable) |
| `--ref-yaml <value>` | repeatable text | no | A complete reference declaration, key=YAML\|@file\|- (repeatable) |
| `--relationship-yaml <value>` | repeatable text | no | A complete relationship declaration, key=YAML\|@file\|- (repeatable) |
| `--remove-relationship <value>` | repeatable text | no | Remove a relationship (update only; repeatable) |
| `--from <value>` | string | no | Merge a concept-type definition from inline YAML, @file, a file path, or stdin (-) |
| `--dry-run` | flag | no | Validate and preview the change without changing ontology.yaml |
| `--attested` | flag | no | Mark the exact `Attested Computation` type as standard attested |
| `--check-dependent-bundles` | flag | no | Examine every registered consumer of a shared ontology sidecar |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

[Global options and command support](../reference/cli-contracts.md#options-for-ontology-update)

## Example

Preview a field change in a bundle that declares the type `Invoice`.

```sh
okf ontology update Invoice knowledge --field 'paid:bool' --dry-run
```
