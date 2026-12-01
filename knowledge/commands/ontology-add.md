---
type: Command
group: mutate
mutates: true
title: okf ontology add
description: >-
  Defines a new concept type with its typed fields and reference rules, written to
  ontology.yaml through the lossless ontology editor.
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
# okf ontology add

Define a new concept type in `ontology.yaml`. Use `--field` or `--ref` for a simple declaration. For a nested field, reference selector, or relationship, pass a complete declaration with the corresponding `--*-yaml` flag. Use `--from` to supply the whole concept-type definition.

OKF rejects a field, reference, or relationship supplied both in the definition and through a flag. Use [ontology update](ontology-update.md) to change an existing type or remove a declaration.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<name>` | positional | yes | Concept type name |
| `<bundle>` | positional | no | Bundle directory |
| `--description <value>` | string | no | Description of the concept type |
| `--field <value>` | repeatable text | no | A typed field, `key:type[:required][:v1\|v2\|...]` (repeatable) |
| `--ref <value>` | repeatable text | no | A reference rule, `key:Target[\|Target2]:cardinality` (repeatable) |
| `--field-yaml <value>` | repeatable text | no | A complete field declaration, key=YAML\|@file\|- (repeatable) |
| `--ref-yaml <value>` | repeatable text | no | A complete reference declaration, key=YAML\|@file\|- (repeatable) |
| `--relationship-yaml <value>` | repeatable text | no | A complete relationship declaration, key=YAML\|@file\|- (repeatable) |
| `--from <value>` | string | no | Merge a concept-type definition from inline YAML, @file, a file path, or stdin (-) |
| `--dry-run` | flag | no | Validate and preview the change without changing ontology.yaml |
| `--attested` | flag | no | Mark the exact `Attested Computation` type as standard attested |
| `--check-dependent-bundles` | flag | no | Examine every registered consumer of a shared ontology sidecar |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

[Global options and command support](../reference/cli-contracts.md#options-for-ontology-add)

## Example

```sh
okf ontology add Invoice knowledge --field 'stage:enum:draft|paid' --dry-run
```
