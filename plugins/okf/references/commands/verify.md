# okf verify

Append a `verified` entry (the write-side of trust)

```sh
okf verify policies/review knowledge --by human:reviewer
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<concept>` | positional | yes | Concept id to verify |
| `<bundle>` | positional | no | Bundle directory |
| `--by <value>` | string | yes | The reviewing actor (e.g. `human:andrey` or `process:ci`) |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

## JSON output

`change`

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-verify)


