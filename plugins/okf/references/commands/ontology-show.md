# okf ontology show

Show one concept type and its rules

```sh
okf ontology show Invoice knowledge --json
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<name>` | positional | yes | Name of the definition to inspect |
| `<bundle>` | positional | no | Bundle directory |

## JSON output

`ontology_type`

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-ontology-show)


