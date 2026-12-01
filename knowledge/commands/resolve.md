---
type: Command
group: query
mutates: false
title: okf resolve
description: Resolves a link or concept id to a concrete bundle-relative file path.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf resolve

Resolve a concept ID or relative Markdown link to its target. For a relative link, supply the ID of the concept containing it with `--from`. Use [okf artifact resolve](artifact-resolve.md) for arbitrary path-valued resources.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<link>` | positional | yes | Link or concept id to resolve |
| `<bundle>` | positional | no | Bundle directory |
| `--from <value>` | string | no | Resolve a relative link against this containing concept id |

[Global options and command support](../reference/cli-contracts.md#options-for-resolve)

## Example

```sh
okf resolve read.md knowledge --from commands/index
```

Here `read.md` is relative to `commands/index`. The repository catalog reports the qualified target `okf.docs:/commands/read@working-tree` with status `resolved`. Its Markdown file is `commands/read.md` within the bundle.
