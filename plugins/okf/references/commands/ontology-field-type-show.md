# okf ontology field-type show

Show a reusable field-type definition and its effective fields

```sh
okf ontology field-type show money knowledge --json
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<name>` | positional | yes | Name of the definition to inspect |
| `<bundle>` | positional | no | Bundle directory |

## JSON output

[ontology_field_type](../records/ontology_field_type.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-ontology-field-type-show)

Inspect authored reusable definitions and resolved inherited constraints. JSON includes both definition and effective fields.
