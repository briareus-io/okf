---
type: Command
group: check
mutates: false
title: okf scan
description: >-
  Walks the physical bundle tree and reports every Markdown file without parsing
  concepts.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf scan

Walks the physical bundle tree and reports every Markdown file, including reserved and Git-ignored files, without parsing concepts. Use [okf source-scan](source-scan.md) for a general repository inventory.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--fail-on <value>` | string | no | Fail on any result: never or any; info/warn/error are compatibility aliases (default: `never`) |

[Global options and command support](../reference/cli-contracts.md#options-for-scan)
