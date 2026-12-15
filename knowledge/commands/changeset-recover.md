---
type: Command
group: mutate
mutates: true
title: okf changeset recover
description: Recover interrupted publication without overwriting intervening edits.
sources:
- resource: crates/okf-core/src/mutate/transaction.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
---
# okf changeset recover

Recover interrupted publication without overwriting intervening edits.

If [transfer apply](transfer-apply.md) stopped, start with [transfer recover](transfer-recover.md).
It also checks the pending transfer ledger update.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |

[Global options and command support](../reference/cli-contracts.md#options-for-changeset-recover)

## Recover an interrupted write

After a write to the manual is interrupted, run recovery on that same bundle.

```sh
okf changeset recover knowledge
```

## Output

Reports the recovery outcome and affected paths. Recovery rolls back an uncommitted publication or
finishes cleanup of a committed one.

A `no-pending-transaction` result means there was nothing to recover. If recovery reports an intervening edit, inspect the named path and preserve the newer work before reconciling it. See [recover an interrupted write](../reference/troubleshooting.md#recover-an-interrupted-write).
