---
type: Command
group: mutate
mutates: true
title: okf transfer recover
description: Reconcile interrupted destination writes with the pending transfer ledger.
sources:
- resource: crates/okf-cli/src/commands/transfer.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/state.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/changes.rs
  kind: git-path
---
# okf transfer recover

Use the original [transfer specification](../reference/transfers.md) after an interrupted
apply. Preserve the destination, ledger and pending state for inspection before recovery.
Recovery can change destination files and finalize the ledger.

```sh
okf transfer recover report.yaml
```

Recovery checks that any interrupted transaction belongs to this transfer before rolling it
back. Inspect unrelated transactions separately with [changeset recovery](changeset-recover.md).

| Outcome | Meaning |
| --- | --- |
| `completed` | The destination matches the planned result and the ledger is current. |
| `rolled-back` | Recovery found the original baseline and cleared pending state. |
| `no-pending-transfer` | No pending transfer file was present. Check the destination to determine what happened. |

If neither baseline matches, inspect intervening edits before retrying. Check
[status](transfer-status.md) before starting another transfer.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<spec>` | positional | yes | YAML specification outside the participating bundles. Bundle paths resolve beside it |

**Aliases** `okf push recover`, `okf pull recover`, `okf publish recover`

[Global options and command support](../reference/cli-contracts.md#options-for-transfer-recover)
