---
type: Command
group: mutate
mutates: true
title: okf changeset apply
description: >-
  Publish validated coordinated record changes with guarded inputs and recoverable
  per-file writes.
sources:
- resource: crates/okf-core/src/mutate/changeset.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
---
# okf changeset apply

Publish the changes you reviewed with [changeset plan](changeset-plan.md). In the [practice bundle and changeset file](../guides/reorganize-a-bundle.md), replace `REVIEWED_BASE_DIGEST` with the plan's `base_digest` and use the same document, bundle and scope.

```sh
okf changeset apply bundle --from @reorganize.yaml --expect REVIEWED_BASE_DIGEST
```

A baseline conflict stops publication. Run the plan again and review the new diffs before applying with its new digest. For an interrupted write, use [changeset recover](changeset-recover.md).

With `--json`, inspect the `changeset-file` records and final `changeset-summary` for `files`, `applied`, and `base_digest`. For a preview only, supply `--dry-run`. See the [changeset input and operation fields](../reference/command-contracts.md#preview-and-apply-coordinated-changes) for supported changes.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--from <value>` | string | yes | Version 1 change document: inline YAML/JSON, @file, or stdin (-) |
| `--expect <value>` | string | no | Require the current baseline to match this digest when previewing or applying |
| `--dry-run` | flag | no | Validate and preview without publishing authored files (also the behavior of changeset plan) |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

[Global options and command support](../reference/cli-contracts.md#options-for-changeset-apply)
