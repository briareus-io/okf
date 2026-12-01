---
type: Command
group: mutate
mutates: true
title: okf refresh
description: >-
  Re-records source fingerprints after a change has been acknowledged, clearing the drift
  that stale would report.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/mutate.rs
  kind: git-path
- resource: crates/okf-core/src/mutate/refresh.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf refresh

After checking a changed source against the concept that cites it, record the source's current fingerprint. The [source maintenance guide](../guides/maintain-source-backed-knowledge.md) creates a practice note and its source. After reviewing both, record the new fingerprint.

```sh
okf refresh notes/service bundle
```

Refresh prepares every required fingerprint before publishing. A missing, unavailable or unsupported required source blocks the whole update. Kindless sources record provenance only. Use `--fail-on skipped` to reject skips as well.

The new fingerprint clears drift against the old baseline. An expired `stale_after` and the standard source modification time stay in place. Record a document review separately with [verify](verify.md).

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<concept>` | positional | yes | Concept id to refresh |
| `<bundle>` | positional | no | Bundle directory |
| `--fail-on <value>` | string | no | Fail (exit 1) when any source is skipped: never \| skipped \| any (default: `never`) |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

[Global options and command support](../reference/cli-contracts.md#options-for-refresh)
