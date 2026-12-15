# okf transfer apply

Apply a reviewed plan after rechecking its inputs

```sh
okf transfer apply plan.json --expect REVIEWED_DIGEST
```

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<plan>` | positional | yes | Reviewed JSON plan from transfer plan |
| `--expect <value>` | string | yes | Exact digest from the reviewed, unblocked plan. Inputs are checked again before writing |

**Aliases** `okf push apply`, `okf pull apply`, `okf publish apply`

## JSON output

[transfer-apply](../records/transfer-apply.md)

NDJSON starts with [operation-start](../records/operation-start.md) and ends with [operation-complete](../records/operation-complete.md). Check the trailer and process exit.

[Global options and command support](../globals.md#options-for-transfer-apply)

This writes whole destination concepts and updates the private ledger. Replace REVIEWED_DIGEST with digest from the accepted [plan](transfer-plan.md). Keep any candidates file unchanged. After interruption use [transfer recover](transfer-recover.md).
