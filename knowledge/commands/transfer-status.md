---
type: Command
group: query
mutates: false
title: okf transfer status
description: Compare selected concepts and destination content with the transfer ledger.
sources:
- resource: crates/okf-cli/src/commands/transfer.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/mod.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/state.rs
  kind: git-path
---
# okf transfer status

Find out what would change without saving a plan or updating the ledger. Run this before
or after publishing the [project reporting example](../guides/transfer-between-bundles.md).

```sh
okf transfer status report.yaml --json
```

Inspect `items` and `blocked` in the [transfer-status record](../reference/cli-contracts.md#transfer-status).
A successful comparison can still report conflicts or missing content. An unblocked result can
include private diffs, so protect saved output. See [transfer actions](../reference/transfers.md#interpret-the-actions)
before preparing a [plan](transfer-plan.md). Only the saved plan supplies the digest for apply.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<spec>` | positional | yes | YAML specification outside the participating bundles. Bundle paths resolve beside it |

**Aliases** `okf push status`, `okf pull status`, `okf publish status`

[Global options and command support](../reference/cli-contracts.md#options-for-transfer-status)
