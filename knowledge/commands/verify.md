---
type: Command
group: mutate
mutates: true
title: okf verify
description: Record a document-level verification event with the reviewer and time.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf verify

Appends a valid document-level `{by, at}` verification event after content has been checked against its sources or resource. This is distinct from per-run computation attestation.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<concept>` | positional | yes | Concept id to verify |
| `<bundle>` | positional | no | Bundle directory |
| `--by <value>` | string | yes | The reviewing actor (e.g. `human:andrey` or `process:ci`) |
| `--require-ontology-gate` | flag | no | Require the ontology write gate even when bundle policy leaves it disabled |

[Global options and command support](../reference/cli-contracts.md#options-for-verify)

## Example

The [source maintenance guide](../guides/maintain-source-backed-knowledge.md) creates `notes/service` in a practice bundle named `bundle`. After comparing its retry claim with the service configuration, replace `YOUR_REVIEWER_ID` with your own reviewer identity, including the actor prefix (for example, `human:` followed by your name).

```sh
okf verify notes/service bundle --by YOUR_REVIEWER_ID
```
