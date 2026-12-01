# okf stats

Bundle summary: counts by type, trust distribution, orphans

```sh
okf stats knowledge
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--fail-on <value>` | string | no | Fail on any result: never or any; info/warn/error are compatibility aliases (default: `never`) |

## JSON output

`stats`

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-stats)


