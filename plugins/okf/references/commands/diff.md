# okf diff

Concept-level diff of the working tree vs a git ref

```sh
okf diff HEAD knowledge
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<git_ref>` | positional | yes | Git ref to diff against (e.g. `HEAD`, a branch, or a commit) |
| `<bundle>` | positional | no | Bundle directory |
| `--fail-on <value>` | string | no | Fail (exit 1) on any change: never \| info \| warn \| error \| any (default: `never`) |

## JSON output

`diff`

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-diff)


