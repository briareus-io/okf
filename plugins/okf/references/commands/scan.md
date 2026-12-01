# okf scan

Walk a bundle and report the candidate files that would be analyzed

```sh
okf scan knowledge
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--fail-on <value>` | string | no | Fail on any result: never or any; info/warn/error are compatibility aliases (default: `never`) |

## JSON output

`scan`

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-scan)


