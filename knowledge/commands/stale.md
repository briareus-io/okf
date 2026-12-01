---
type: Command
group: check
mutates: false
title: okf stale
description: >-
  Detects extension fingerprint drift and lifecycle expiry using offset-aware, inclusive
  stale_after comparison.
sources:
- resource: crates/okf-cli/src/commands/schema.rs
  kind: git-path
- resource: crates/okf-cli/src/cli.rs
  kind: git-path
- resource: crates/okf-cli/src/commands/check.rs
  kind: git-path
- resource: crates/okf-core/src/check/stale.rs
  kind: git-path
last_modified: 2026-10-04T20:39:29Z
---
# okf stale

Find concepts whose source fingerprints have changed or whose review date has arrived. A concept expires at its `stale_after` instant, including equality, with the timestamp offset taken into account.

Both `--only` and `--fail-on-state` accept `drifted`, `unrecorded`, `missing`, `unavailable`, `unsupported`, and `expired`. See [source-health observations and next steps](../reference/command-contracts.md#check-source-health-and-accept-reviewed-baselines).
Kindless provenance makes no fingerprint-health claim. `--only` filters
display, `--summary` counts examined and displayed states, and
`--fail-on-state` sets an independent failure predicate. These observations
do not change OKF document conformance.

## Example

Show changed or missing sources and summarize the findings.

```sh
okf stale knowledge --only drifted,missing --summary
```

Use `--fail-on-state drifted,missing` to return exit 1 when either state occurs.

## Arguments

| Argument | Type | Required | Description |
|----------|------|----------|-------------|
| `<bundle>` | positional | no | Bundle directory |
| `--fail-on <value>` | string | no | Existing discovery failure threshold; state policy is separate. Choices: `never`, `info`, `warn`, `error`, `any` (default: `never`) |
| `--only <value>` | repeatable text | no | Display only these source-health states (comma-separated or repeatable). Choices: `drifted`, `unrecorded`, `missing`, `unavailable`, `unsupported`, `expired` |
| `--summary` | flag | no | Emit a count of examined, displayed, and omitted findings |
| `--fail-on-state <value>` | repeatable text | no | Exit 1 when an examined finding matches a listed state, including findings hidden by --only. Choices: `drifted`, `unrecorded`, `missing`, `unavailable`, `unsupported`, `expired` |

[Global options and command support](../reference/cli-contracts.md#options-for-stale)
