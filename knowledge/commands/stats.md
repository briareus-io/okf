---
type: Command
group: check
mutates: false
title: okf stats
description: >-
  Bundle summary: counts by type, trust-tier distribution, count of concepts with stale
  findings, and orphan count.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf stats

Bundle summary: counts by type, trust-tier distribution, count of concepts with stale findings, and
orphan count.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--fail-on <value>` | string | no | Fail on any result: never or any; info/warn/error are compatibility aliases (default: `never`) |

[Global options and command support](../reference/cli-contracts.md#options-for-stats)
