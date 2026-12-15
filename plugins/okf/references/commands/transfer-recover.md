# okf transfer recover

Reconcile an interrupted transfer with its ledger

```sh
okf transfer recover transfer.yaml
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<spec>` | positional | yes | YAML specification outside the participating bundles. Bundle paths resolve beside it |

**Aliases** `okf push recover`, `okf pull recover`, `okf publish recover`

## JSON output

[transfer-recover](../records/transfer-recover.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-transfer-recover)

Use the original specification after an interrupted [apply](transfer-apply.md). Recovery can roll back destination files or complete the ledger update. Preserve pending state if recovery reports a conflict.
