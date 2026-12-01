# okf ontology apply

Apply coordinated concept and reusable field-type changes atomically

```sh
okf ontology apply knowledge --from '{field_types: {money: {base: int, min: 0}}, concepts: {Invoice: {fields: {total: {type: money}}}}}' --dry-run
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--from <value>` | string | yes | Coordinated change document: inline YAML, @file, a file path, or stdin (-) |
| `--dry-run` | flag | no | Validate and preview the change without changing ontology.yaml |
| `--check-dependent-bundles` | flag | no | Examine every registered consumer of a shared ontology sidecar |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

## JSON output

`change`

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-ontology-apply)

`--from` accepts a change document (inline or `@ontology-changes.yaml`). Omit the sidecar version header. Supply `field_types` and `concepts` maps, merging named declarations and preserving omitted ones. Top-level `remove` has `field_types` and `concepts` lists; per-concept `remove` has `fields`, `references`, and `relationships` lists. Conflicting operations fail. The complete result validates before a single write. Use `--dry-run` for a preview; null and omission do not request deletion.
