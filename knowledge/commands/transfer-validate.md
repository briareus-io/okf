---
type: Command
group: query
mutates: false
title: okf transfer validate
description: Check a transfer specification against its source and destination bundles.
sources:
- resource: crates/okf-cli/src/commands/transfer.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/mod.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/mapping.rs
  kind: git-path
---
# okf transfer validate

Check a [transfer specification](../reference/transfers.md) before planning. Use the
[project reporting example](../guides/transfer-between-bundles.md) to prepare both bundles and
`report.yaml`.

```sh
okf transfer validate report.yaml
```

`valid` means the specification passed the checks for the current selection. An empty selection
provides no sample values to check against the destination fields. The plan can still
have conflicts, missing reports or summaries awaiting review. Use [status](transfer-status.md)
to inspect those actions and [plan](transfer-plan.md) to check the proposed content for
disclosure. A blocked preview skips preparation of the destination changeset.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<spec>` | positional | yes | YAML specification outside the participating bundles. Bundle paths resolve beside it |

**Aliases** `okf push validate`, `okf pull validate`, `okf publish validate`

[Global options and command support](../reference/cli-contracts.md#options-for-transfer-validate)
