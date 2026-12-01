---
type: Command
group: query
mutates: false
title: okf browse
description: Reads a directory's index.md for progressive disclosure, synthesizing it when absent.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/query.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf browse

Read a bundle’s directory index. Start at the root to see which directories are available, then pass
a bundle-relative directory to see its entries.

## Example

```sh
okf browse knowledge
okf browse knowledge --directory guides
```

OKF reads the directory’s checked-in `index.md` when present. If it is absent, OKF builds a listing in memory from the bundle concepts. JSON output identifies which source supplied the listing.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--directory <value>` | string | no | Directory within the bundle to browse. Use / for its root (default: `/`) |

[Global options and command support](../reference/cli-contracts.md#options-for-browse)
