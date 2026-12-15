# okf transfer status

Report changes and conflicts since the last transfer

```sh
okf transfer status transfer.yaml
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<spec>` | positional | yes | YAML specification outside the participating bundles. Bundle paths resolve beside it |

**Aliases** `okf push status`, `okf pull status`, `okf publish status`

## JSON output

[transfer-status](../records/transfer-status.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-transfer-status)

Compare current sources and destinations with the private ledger. Inspect blocked and each item even on exit 0. A status digest cannot authorize apply.
