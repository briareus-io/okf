# okf ontology update

Modify an existing concept type and its named declarations

```sh
okf ontology update Invoice knowledge --field 'paid:bool' --dry-run
```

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

## JSON output

`change`

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-ontology-update)

## Field declarations

Built-in field types: `string`, `text`, `int`, `bool`, `date`, `datetime`, `uri`, `enum`, `list`, `object`; custom type names must resolve in the existing sidecar's `field_types`.

## Reference declarations

Reference cardinalities are `0..1` (optional one), `1..1` (exactly one), `0..n` (optional many), and `1..n` (at least one). For example, `--field "stage:enum:draft|active"` declares choices and `--ref "depends_on:Service:0..n"` permits zero or more Service links. Observed presence alone does not justify a required rule.

## Update declarations

Structured `--field-yaml`, `--ref-yaml`, and `--relationship-yaml` inputs replace complete named declarations. `--from` merges supplied declarations, retaining omitted ones; overlaps with flags fail. `--remove-relationship` deletes a named rule. YAML inputs accept inline values, `@file`, or `-`; JSON syntax works. Preview with `--dry-run`. These are advisory local rules, not conformance requirements.
