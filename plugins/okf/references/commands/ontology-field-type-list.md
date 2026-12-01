# okf ontology field-type list

List reusable field-type definitions

```sh
okf ontology field-type list knowledge
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |

## JSON output

[ontology_field_type](../records/ontology_field_type.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-ontology-field-type-list)

Inspect authored reusable definitions and resolved inherited constraints. JSON includes both definition and effective fields.
