---
type: Command
group: query
mutates: false
title: okf changeset plan
description: >-
  Validate and preview coordinated single-bundle changes without publishing authored
  files.
sources:
- resource: crates/okf-core/src/mutate/changeset.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
---
# okf changeset plan

Preview a group of changes before writing them. Prepare the [practice bundle and changeset file](../guides/reorganize-a-bundle.md), then preview its move, retarget and removal.

```sh
okf changeset plan bundle --from @reorganize.yaml --json
```

Inspect each `changeset-file` diff and the number of files in `changeset-summary`. Binary changes have a size summary. Copy the final `base_digest` for [changeset apply](changeset-apply.md). The preview can create a lock file and leaves authored files untouched.

For other edits, see the [changeset input and operation fields](../reference/command-contracts.md#preview-and-apply-coordinated-changes).

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--from <value>` | string | yes | Version 1 change document: inline YAML/JSON, @file, or stdin (-) |
| `--expect <value>` | string | no | Require the current baseline to match this digest when previewing or applying |
| `--dry-run` | flag | no | Validate and preview without publishing authored files (also the behavior of changeset plan) |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

[Global options and command support](../reference/cli-contracts.md#options-for-changeset-plan)
