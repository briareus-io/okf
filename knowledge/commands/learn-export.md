---
type: Command
group: meta
mutates: false
title: okf learn export
description: Preview a local destination and draft, then confirm the exact copy.
sources:
- resource: crates/okf-cli/src/learn.rs
  kind: git-path
---
# okf learn export

Copy a reviewed draft to a new local file in two steps. See the [feedback guide](../guides/capture-local-feedback.md#preview-and-export-the-reviewed-text).

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<draft>` | positional | yes | Managed draft filename returned by learn draft |
| `--output <value>` | string | yes | Explicit new file to create |
| `--confirm <value>` | string | no | Digest from the reviewed preview, binding content and destination |

[Global options and command support](../reference/cli-contracts.md#options-for-learn-export)

## Output

The first invocation previews the export and returns a confirmation digest. Repeat it with `--confirm` and that digest to create the destination file.

## Example

Use the managed filename returned by `okf learn draft` to preview the export.

```sh
okf learn export draft-AbCd12.md --output feedback.md
```

After reviewing the text and destination, substitute the digest printed by that preview:

```sh
okf learn export draft-AbCd12.md --output feedback.md --confirm "DIGEST_FROM_REVIEWED_PREVIEW"
```
