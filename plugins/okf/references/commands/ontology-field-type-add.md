# okf ontology field-type add

Define a new reusable field type

```sh
okf ontology field-type add money knowledge --from '{base: int, min: 0}' --dry-run
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<name>` | positional | yes | Reusable field-type name |
| `<bundle>` | positional | no | Bundle directory |
| `--from <value>` | string | yes | Complete field-type definition: inline YAML, @file, a file path, or stdin (-) |
| `--dry-run` | flag | no | Validate and preview the change without changing ontology.yaml |
| `--check-dependent-bundles` | flag | no | Examine every registered consumer of a shared ontology sidecar |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

## JSON output

`change`

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-ontology-field-type-add)

Reusable field types are ontology-wide definitions. Add/update `--from` accepts a whole definition; update replaces it completely. Inspect consumers before removal or tightening. `--dry-run` validates the proposed ontology without publishing the sidecar; coordination state may be created.
