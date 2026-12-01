# okf validate

Conformance validation — the spec's three hard rules only

```sh
okf validate knowledge --profile bundle
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Path to the bundle directory. Omit to use the selected bundle |
| `--profile <value>` | string | no | Core preserves OKF v0.2 file boundaries; bundle excludes the support namespace. Choices: `core`, `bundle` (default: `core`) |

## JSON output

`violation`, [validation-profile](../records/validation-profile.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-validate)


