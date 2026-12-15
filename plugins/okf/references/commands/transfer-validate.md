# okf transfer validate

Check a transfer specification and its bundle mappings

```sh
okf transfer validate transfer.yaml
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<spec>` | positional | yes | YAML specification outside the participating bundles. Bundle paths resolve beside it |

**Aliases** `okf push validate`, `okf pull validate`, `okf publish validate`

## JSON output

[transfer-validate](../records/transfer-validate.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-transfer-validate)

Check source selection and destination mappings. Validation can succeed even when conflicts block a transfer. Check [status](transfer-status.md) before planning.
