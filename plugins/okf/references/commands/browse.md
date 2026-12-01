# okf browse

Show a directory's index.md, synthesizing it when absent

```sh
okf browse knowledge
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--directory <value>` | string | no | Directory within the bundle to browse. Use / for its root (default: `/`) |

## JSON output

`index`

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-browse)


