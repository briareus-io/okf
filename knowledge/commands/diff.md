---
type: Command
group: check
mutates: false
title: okf diff
description: >-
  Concept-level diff of the working tree against a git ref: which concepts were added,
  removed, or changed.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf diff

Concept-level diff of the working tree against a git ref: which concepts were added, removed, or
changed.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<git_ref>` | positional | yes | Git ref to diff against (e.g. `HEAD`, a branch, or a commit) |
| `<bundle>` | positional | no | Bundle directory |
| `--fail-on <value>` | string | no | Fail (exit 1) on any change: never \| info \| warn \| error \| any (default: `never`) |

[Global options and command support](../reference/cli-contracts.md#options-for-diff)

## Example

```sh
okf diff HEAD knowledge
```
