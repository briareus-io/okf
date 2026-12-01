# okf resolve

Resolve a link/concept-id to a concrete bundle-relative file path

```sh
okf resolve review.md knowledge --from policies/index
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<link>` | positional | yes | Link or concept id to resolve |
| `<bundle>` | positional | no | Bundle directory |
| `--from <value>` | string | no | Resolve a relative link against this containing concept id |

## JSON output

`resolved`, [scope](../records/scope.md), [bundle-edge](../records/bundle-edge.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-resolve)


