# okf render

Render a saved context compiler result without accessing its source bundles

```sh
okf render --from @result.ndjson --format md
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `--from <value>` | string | yes | Complete stream from a v2 query or exact read, from @file or stdin (-) |
| `--format <value>` | string | no | Render for an agent or as Markdown. Choices: `agent`, `md` (default: `agent`) |

## JSON output

[query-render](../records/query-render.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-render)

Provide a complete stream v2 acquisition from read or query. The artifact preserves the original evaluation outcome. Successful rendering can include unresolved or failed requirements. Original bundles and ambient configuration are unused.
