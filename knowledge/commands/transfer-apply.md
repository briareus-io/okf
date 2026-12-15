---
type: Command
group: mutate
mutates: true
title: okf transfer apply
description: Write reviewed destination concepts and record the accepted transfer baseline.
sources:
- resource: crates/okf-cli/src/commands/transfer.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/mod.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/changes.rs
  kind: git-path
- resource: crates/okf-core/src/transfer/state.rs
  kind: git-path
---
# okf transfer apply

Apply the [reviewed plan](transfer-plan.md) to its destination bundle. Replace `REVIEWED_DIGEST`
with the `digest` you accepted when reviewing `plan.json`. The
[`base_digest`](../reference/command-contracts.md#review-a-transfer-between-bundles)
identifies only the changeset baseline. Keep the original specification and any candidates
available.

```sh
okf transfer apply plan.json --expect REVIEWED_DIGEST
```

`applied` records the accepted baseline in the transfer ledger and writes any changed
destination concepts in full. `unchanged` leaves concepts and the ledger untouched.
If the inputs changed, create and inspect a fresh plan. If execution stopped midway, use
[recover](transfer-recover.md) with the original specification. After success, run
[status](transfer-status.md) to check the new baseline.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<plan>` | positional | yes | Reviewed JSON plan from transfer plan |
| `--expect <value>` | string | yes | Exact digest from the reviewed, unblocked plan. Inputs are checked again before writing |

**Aliases** `okf push apply`, `okf pull apply`, `okf publish apply`

[Global options and command support](../reference/cli-contracts.md#options-for-transfer-apply)
