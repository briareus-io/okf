---
type: Command
group: mutate
mutates: true
title: okf artifact put
description: Writes opaque artifacts and conforming reserved Markdown within a selected bundle.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/artifact.rs
  kind: git-path
- resource: crates/okf-core/src/query/artifact.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf artifact put

Writes bytes to a bundle-relative artifact path. Replacing an existing file requires `--replace`.
For reserved `index.md` and `log.md` files, the content must be UTF-8 and pass structural
validation. Use [okf edit](edit.md) for changes to concept documents.

Writing bytes does not execute them or refresh their citing concepts. Inspect affected provenance,
reconcile meaning, then deliberately refresh reviewed source baselines through the update workflow.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<resource>` | positional | yes | Destination path relative to the bundle root (opaque or reserved artifacts only) |
| `<input>` | positional | yes | Read artifact bytes from @file (file path is relative to the current directory) |
| `<bundle>` | positional | no | Bundle directory |
| `--create-only` | flag | no | Require a new destination file |
| `--replace` | flag | no | Allow replacement of an existing artifact, leaving source fingerprints for drift checks |

[Global options and command support](../reference/cli-contracts.md#options-for-artifact-put)

## Example

With `schema.json` in the current directory, create an artifact inside the bundle.

```sh
okf artifact put references/schema.json @schema.json knowledge
```
